#![deny(unsafe_code)]

//! `strata.net`（StrataNet）核心引擎。
//!
//! 实现真实进程关联的网络流量观测、本地拓扑推断、默认关闭的受限局域网发现，
//! 以及严格的零未标记数据落盘边界（OI-025）。

pub mod platform;
pub mod proto;

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use winstrata_kernel::{Interface, InterfaceKind, Observer, PacketBody};

pub const PLUGIN_ID: &str = "strata.net";

pub const MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.net","name":"StrataNet","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["net.observe","net.topology","net.discover","net.policy","net.tag","net.export"],"#,
    r#""permissions":["event.publish","storage.private","history.read","plugin.call"],"#,
    r#""dependencies":[],"events":["net.flow","net.interface","net.topology","net.discovery","net.gap"],"rescue":false}"#,
);

const MAX_FLOW_HISTORY: usize = 2048;
const MAX_GAPS: usize = 32;
const MAX_DISCOVER_PROBES: usize = 16;
const MAX_DISCOVER_PORTS: usize = 4;
const MAX_DISCOVER_HOSTS: usize = 64;
const MAX_FRAME_JSON: usize = 960;
const STATS_FILE: &str = "stats.json";
const STATS_LIMIT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PersistedStats {
    version: u32,
    observations: u64,
    flows_seen: u64,
    inbound_seen: u64,
    outbound_seen: u64,
    listening_seen: u64,
    suppressed_self: u64,
    filtered_count: u64,
    budget_lost_count: u64,
    unselected_count: u64,
    packets_classified: u64,
    discovery_enabled: bool,
    discovery_scans: u64,
    policy: String,
    cap_bytes: usize,
}

impl Default for PersistedStats {
    fn default() -> Self {
        Self {
            version: 1,
            observations: 0,
            flows_seen: 0,
            inbound_seen: 0,
            outbound_seen: 0,
            listening_seen: 0,
            suppressed_self: 0,
            filtered_count: 0,
            budget_lost_count: 0,
            unselected_count: 0,
            packets_classified: 0,
            discovery_enabled: false,
            discovery_scans: 0,
            policy: "memory_only".to_owned(),
            cap_bytes: 256 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
struct ObservedFlow {
    transport: &'static str,
    local: String,
    remote: String,
    direction: &'static str,
    basis: &'static str,
    pid: Option<u32>,
    process_start_ns: Option<i64>,
    process_name: Option<String>,
    iface: String,
    payload: &'static str,
}

#[derive(Clone, Debug)]
struct TopologyNode {
    id: String,
    kind: &'static str,
    mac_kind: &'static str,
}

#[derive(Clone, Debug)]
struct TopologyEdge {
    from: String,
    to: String,
    relation: &'static str,
    confidence: &'static str,
}

#[derive(Clone, Debug)]
struct TopologyGraph {
    nodes: Vec<TopologyNode>,
    edges: Vec<TopologyEdge>,
    gaps: Vec<String>,
}

impl Default for TopologyGraph {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            gaps: vec!["not_observed_yet".to_owned()],
        }
    }
}

#[derive(Clone, Debug)]
struct DiscoveryConfig {
    targets: Vec<IpAddr>,
    ports: Vec<u16>,
    max_probes: usize,
    min_interval_ms: u64,
    timeout_ms: u64,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            targets: vec![IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)],
            ports: vec![80, 443],
            max_probes: 4,
            min_interval_ms: 100,
            timeout_ms: 35,
        }
    }
}

#[derive(Clone, Debug)]
struct DiscoveredHost {
    ip: IpAddr,
    status: &'static str,
    open_ports: Vec<u16>,
    mac: Option<String>,
    mac_kind: &'static str,
    reachable: bool,
}

#[derive(Debug)]
pub struct EngineError {
    pub code: &'static str,
    pub detail: String,
}

impl EngineError {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub struct NetEngine {
    state_dir: PathBuf,
    paused: bool,
    stop_flag: Arc<AtomicBool>,
    stats: PersistedStats,
    stored: Option<Vec<u8>>,
    scope: Vec<String>,
    first_dirty: Option<(Instant, i64)>,
    save_failed: bool,
    flows: VecDeque<ObservedFlow>,
    last_snapshot: Option<platform::PlatformNetSnapshot>,
    last_capture_state: String,
    last_capture_os_code: Option<i32>,
    last_visibility_gaps: Vec<String>,
    topology: TopologyGraph,
    discovery: DiscoveryConfig,
    last_scan_at: Option<Instant>,
    discovered: BTreeMap<IpAddr, DiscoveredHost>,
}

impl NetEngine {
    pub fn open(state_dir: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(state_dir)?;
        let stats_path = state_dir.join(STATS_FILE);
        let stored = platform::read_private(&stats_path)?;
        let mut stats = match stored.as_deref() {
            None => PersistedStats::default(),
            Some(bytes) => {
                let value: PersistedStats = serde_json::from_slice(bytes)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                if value.version != 1
                    || !matches!(value.policy.as_str(), "memory_only" | "tagged_only")
                    || !(256..=16_777_216).contains(&value.cap_bytes)
                {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid net statistics"));
                }
                value
            }
        };
        // 启动始终回到只存内存，未显式请求前保持局域发现关闭。
        stats.policy = "memory_only".to_owned();
        stats.discovery_enabled = false;
        let mut engine = Self {
            state_dir: state_dir.to_path_buf(),
            paused: false,
            stop_flag: Arc::new(AtomicBool::new(false)),
            stats,
            stored,
            scope: Vec::new(),
            first_dirty: None,
            save_failed: false,
            flows: VecDeque::with_capacity(MAX_FLOW_HISTORY),
            last_snapshot: None,
            last_capture_state: "uncollected".to_owned(),
            last_capture_os_code: None,
            last_visibility_gaps: Vec::new(),
            topology: TopologyGraph::default(),
            discovery: DiscoveryConfig::default(),
            last_scan_at: None,
            discovered: BTreeMap::new(),
        };
        engine.persist_stats()?;
        Ok(engine)
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    pub fn request_stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }

    pub fn release(&mut self) -> io::Result<()> {
        self.request_stop();
        // 清理全部内存连接与拓扑缓存，不在任何文件残留连接信息或包内容。
        self.flows.clear();
        self.discovered.clear();
        self.last_snapshot = None;
        self.stats.policy = "memory_only".to_owned();
        self.stats.discovery_enabled = false;
        self.persist_stats()?;
        platform::write_private(&self.state_dir.join("released"), b"joined")
    }

    pub fn dispatch(&mut self, capability: &str, payload: &str) -> Result<String, EngineError> {
        let value = parse_object_or_empty(payload)?;
        if matches!(capability, "net.observe" | "net.topology") {
            let scope = parse_string_list(value.get("scope_interfaces"));
            if scope != self.scope {
                self.flows.clear();
                self.topology = TopologyGraph::default();
                self.last_snapshot = None;
                self.last_visibility_gaps.clear();
                self.scope = scope;
            }
        }
        let result = match capability {
            "net.observe" => self.observe(&value),
            "net.topology" => self.topology_view(&value),
            "net.discover" => self.discover(&value),
            "net.policy" => self.set_policy(&value),
            "net.tag" => self.authorize_tag(&value),
            "net.export" => self.authorize_export(&value),
            _ => Err(EngineError::new(
                "rejected",
                "capability is not provided by strata.net",
            )),
        }?;
        encode_bounded(result)
    }

    fn observe(&mut self, args: &Value) -> Result<Value, EngineError> {
        if self.paused || self.stop_flag.load(Ordering::SeqCst) {
            return Err(EngineError::new("paused", "strata.net observer is paused"));
        }
        let mode = args
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("collect");
        if mode == "save_stats" {
            self.persist_stats().map_err(|e| EngineError::new("io", e.to_string()))?;
            return Ok(json!({"ok":true,"mode":mode,"stats_state":"saved","observations":self.stats.observations}));
        }
        if mode == "stats_status" {
            return Ok(json!({
                "ok":true,"mode":mode,"stats_state":self.stats_state(),
                "stats_since":self.first_dirty.map(|(_, t)| t.to_string()),
                "observations":self.stats.observations
            }));
        }
        if matches!(mode, "collect" | "refresh") || self.last_snapshot.is_none() {
            self.run_observation(args)?;
        }
        let snap = self
            .last_snapshot
            .as_ref()
            .expect("snapshot populated by run_observation");
        match mode {
            "collect" | "refresh" => Ok(json!({
                "ok": true,
                "mode": mode,
                "privilege": snap.privilege,
                "interfaces": snap.interfaces.len(),
                "flows": self.flows.len(),
                "inbound": self.flows.iter().filter(|f| f.direction == "inbound").count(),
                "outbound": self.flows.iter().filter(|f| f.direction == "outbound").count(),
                "listening": self.flows.iter().filter(|f| f.direction == "listening").count(),
                "routes": snap.routes.len(),
                "neighbors": snap.neighbors.len(),
                "dns": snap.dns_servers.len(),
                "suppressed_self": self.stats.suppressed_self,
                "filtered": self.stats.filtered_count,
                "budget_lost": self.stats.budget_lost_count,
                "unselected": self.stats.unselected_count,
                "capture_state": self.last_capture_state,
                "capture_os_code": self.last_capture_os_code,
                "proxy": snap.proxy.state,
                "proxy_enabled": snap.proxy.enabled,
                "firewall": snap.firewall.state,
                "firewall_profiles": snap.firewall.enabled_profiles,
                "policy": self.stats.policy,
                "cap_bytes": self.stats.cap_bytes,
                "stats_state": self.stats_state(),
                "stats_since": self.first_dirty.map(|(_, t)| t.to_string()),
            })),
            "flows" => {
                let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(4)
                    .min(4) as usize;
                let filter_pid = args.get("pid").and_then(Value::as_u64).map(|p| p as u32);
                let filter_dir = args.get("direction").and_then(Value::as_str);
                let matching: Vec<&ObservedFlow> = self
                    .flows
                    .iter()
                    .filter(|f| filter_pid.is_none_or(|p| f.pid == Some(p)))
                    .filter(|f| filter_dir.is_none_or(|d| f.direction == d))
                    .collect();
                let mut items = Vec::new();
                for flow in matching.iter().skip(offset).take(limit) {
                    let candidate = json!({
                        "t": flow.transport,
                        "d": flow.direction,
                        "b": flow.basis,
                        "l": flow.local,
                        "r": flow.remote,
                        "p": flow.pid,
                        "s": flow.process_start_ns,
                        "pn": flow.process_name.as_deref().unwrap_or(""),
                        "i": flow.iface,
                        "py": flow.payload,
                    });
                    items.push(candidate);
                    if json!({"ok":true,"mode":"flows","total":matching.len(),"items":items})
                        .to_string()
                        .len()
                        > MAX_FRAME_JSON
                    {
                        items.pop();
                        break;
                    }
                }
                Ok(json!({
                    "ok": true,
                    "mode": "flows",
                    "total": matching.len(),
                    "items": items,
                }))
            }
            "interfaces" => {
                let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(3)
                    .min(4) as usize;
                let mut items = Vec::new();
                for iface in snap.interfaces.iter().skip(offset).take(limit) {
                    let ips: Vec<String> =
                        iface.ips.iter().take(2).map(ToString::to_string).collect();
                    let gws: Vec<String> = iface
                        .gateways
                        .iter()
                        .take(1)
                        .map(ToString::to_string)
                        .collect();
                    let candidate = json!({
                        "idx": iface.index,
                        "n": iface.name,
                        "k": iface.kind,
                        "up": iface.admin_up,
                        "op": iface.operational,
                        "mac_k": iface.mac_kind,
                        "ips": ips,
                        "gws": gws,
                        "dns": iface.dns_servers.len(),
                    });
                    items.push(candidate);
                    if json!({"ok":true,"mode":"interfaces","total":snap.interfaces.len(),"items":items})
                        .to_string()
                        .len()
                        > MAX_FRAME_JSON
                    {
                        items.pop();
                        break;
                    }
                }
                Ok(json!({
                    "ok": true,
                    "mode": "interfaces",
                    "total": snap.interfaces.len(),
                    "items": items,
                }))
            }
            "system" => {
                let dns_sample: Vec<String> = snap
                    .dns_servers
                    .iter()
                    .take(3)
                    .map(ToString::to_string)
                    .collect();
                let route_sample: Vec<Value> = snap
                    .routes
                    .iter()
                    .take(2)
                    .map(|r| {
                        json!({
                            "dst": format!("{}/{}", r.destination, r.prefix_len),
                            "gw": r.gateway.map(|g| g.to_string()),
                            "if": r.if_index,
                            "m": r.metric,
                        })
                    })
                    .collect();
                Ok(json!({
                    "ok": true,
                    "mode": "system",
                    "privilege": snap.privilege,
                    "dns": dns_sample,
                    "routes": snap.routes.len(),
                    "route_sample": route_sample,
                    "neighbors": snap.neighbors.len(),
                    "proxy": snap.proxy.state,
                    "proxy_enabled": snap.proxy.enabled,
                    "firewall": snap.firewall.state,
                    "firewall_profiles": snap.firewall.enabled_profiles,
                    "gaps": self.last_visibility_gaps.iter().take(4).collect::<Vec<_>>(),
                }))
            }
            _ => Err(EngineError::new(
                "invalid_input",
                "unknown net.observe mode",
            )),
        }
    }

    fn run_observation(&mut self, args: &Value) -> Result<(), EngineError> {
        let host_pid = args
            .get("host_pid")
            .and_then(Value::as_u64)
            .map(|p| p as u32);
        let include_self = args
            .get("include_self")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let scope_ifaces = parse_string_list(
            args.get("interfaces")
                .or_else(|| args.get("scope_interfaces")),
        );
        let exclude_ports = parse_port_list(args.get("exclude_ports"));
        let exclude_protos = parse_string_list(args.get("exclude_protocols"));
        let sample_limit = args
            .get("sample_limit")
            .and_then(Value::as_u64)
            .map(|v| v as usize);
        let policy = match args.get("policy") {
            None => self.stats.policy.as_str(),
            Some(value) => match value.as_str() {
                Some(mode @ ("memory_only" | "tagged_only")) => mode,
                _ => return Err(EngineError::new("invalid_input", "unknown net policy")),
            },
        };
        let cap = match args.get("cap_bytes") {
            None => self.stats.cap_bytes,
            Some(value) => match value.as_u64() {
                Some(v @ 256..=16_777_216) => v as usize,
                _ => return Err(EngineError::new("invalid_input", "net cap_bytes is out of range")),
            },
        };
        if self.stats.policy != policy || self.stats.cap_bytes != cap {
            let mut updated = self.stats.clone();
            updated.policy = policy.to_owned();
            updated.cap_bytes = cap;
            self.commit_settings(updated)?;
        }

        let observer = Observer::open();
        let wait_ms = args
            .get("wait_ms")
            .and_then(Value::as_u64)
            .unwrap_or(60)
            .clamp(20, 250);
        let kernel_snap = observer
            .collect(Duration::from_millis(wait_ms), 32)
            .map_err(|e| EngineError::new("io", e.to_string()))?;
        let proc_index = kernel_snap.process_owners().unwrap_or_default();
        let mut platform_snap = platform::collect_snapshot();
        if !scope_ifaces.is_empty() {
            // 路由、邻居、DNS 及拓扑沿用同一接口范围，不能从未筛选的快照重新带入。
            platform_snap.interfaces.retain(|iface| {
                scope_ifaces.iter().any(|name| name.eq_ignore_ascii_case(&iface.name))
            });
            let allowed = |index| platform_snap.interfaces.iter().any(|iface| iface.index == index);
            platform_snap.routes.retain(|route| allowed(route.if_index));
            platform_snap.neighbors.retain(|host| allowed(host.if_index));
            platform_snap.dns_servers.retain(|ip| {
                platform_snap.interfaces.iter().any(|iface| iface.dns_servers.contains(ip))
            });
        }

        let mut ip_to_iface: BTreeMap<IpAddr, String> = BTreeMap::new();
        let mut loopback_iface = String::new();
        for iface in &platform_snap.interfaces {
            if iface.kind == "loopback" && loopback_iface.is_empty() {
                loopback_iface = iface.name.clone();
            }
            for ip in &iface.ips {
                ip_to_iface.entry(*ip).or_insert_with(|| iface.name.clone());
            }
        }

        self.flows.clear();
        self.stats.observations = self.stats.observations.saturating_add(1);
        let self_pid = std::process::id();

        let mut kept = 0usize;
        for endpoint in &kernel_snap.endpoints {
            let is_self = endpoint.pid == Some(self_pid)
                || host_pid.is_some_and(|hp| endpoint.pid == Some(hp));
            if is_self && !include_self {
                self.stats.suppressed_self = self.stats.suppressed_self.saturating_add(1);
                continue;
            }

            let iface = resolve_interface_name(
                endpoint.local.ip(),
                &ip_to_iface,
                &loopback_iface,
                &kernel_snap.interfaces,
            );
            if !scope_ifaces.is_empty()
                && !scope_ifaces
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(&iface))
            {
                self.stats.unselected_count = self.stats.unselected_count.saturating_add(1);
                continue;
            }

            let proto_name = endpoint.transport.as_str();
            let matches_filter = exclude_ports.contains(&endpoint.local.port())
                || exclude_ports.contains(&endpoint.remote.port())
                || exclude_protos
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(proto_name));
            if matches_filter {
                self.stats.filtered_count = self.stats.filtered_count.saturating_add(1);
                continue;
            }

            if sample_limit.is_some_and(|limit| kept >= limit) {
                self.stats.budget_lost_count = self.stats.budget_lost_count.saturating_add(1);
                continue;
            }

            let (process_start_ns, process_name) = endpoint
                .pid
                .and_then(|pid| proc_index.get(&pid))
                .map(|(start, name)| (*start, Some(name.clone())))
                .unwrap_or((None, None));
            let dir = endpoint.direction.as_str();
            self.stats.flows_seen = self.stats.flows_seen.saturating_add(1);
            match dir {
                "inbound" => self.stats.inbound_seen = self.stats.inbound_seen.saturating_add(1),
                "outbound" => self.stats.outbound_seen = self.stats.outbound_seen.saturating_add(1),
                "listening" => {
                    self.stats.listening_seen = self.stats.listening_seen.saturating_add(1);
                }
                _ => {}
            }
            if self.flows.len() < MAX_FLOW_HISTORY {
                self.flows.push_back(ObservedFlow {
                    transport: proto_name,
                    local: endpoint.local.to_string(),
                    remote: endpoint.remote.to_string(),
                    direction: dir,
                    basis: endpoint.direction.basis(),
                    pid: endpoint.pid,
                    process_start_ns,
                    process_name,
                    iface,
                    payload: endpoint.payload,
                });
            }
            kept += 1;
        }

        for pkt in &kernel_snap.packets {
            let summary = proto::classify_ip(pkt.body.frame());
            if summary.protocol != "unknown" {
                self.stats.packets_classified = self.stats.packets_classified.saturating_add(1);
            }
        }

        let mut gaps: Vec<String> = platform_snap.gaps.iter().map(|s| (*s).to_owned()).collect();
        let mut capture_state = if !kernel_snap.packets.is_empty() {
            if kernel_snap
                .packets
                .iter()
                .any(|p| matches!(p.body, PacketBody::Encrypted { .. }))
            {
                "tls_or_encrypted_classified".to_owned()
            } else {
                "raw_captured".to_owned()
            }
        } else {
            "capture_no_payload".to_owned()
        };
        let mut os_code = None;
        for gap in &kernel_snap.gaps {
            if !gaps.contains(&gap.reason.to_owned()) && gaps.len() < MAX_GAPS {
                gaps.push(gap.reason.to_owned());
            }
            if gap.reason == "capture_inaccessible" {
                capture_state = "capture_inaccessible".to_owned();
                os_code = gap.os_code;
            }
        }
        self.last_capture_state = capture_state;
        self.last_capture_os_code = os_code;
        self.last_visibility_gaps = gaps.clone();
        self.topology = build_topology(&platform_snap, &self.flows, gaps);
        self.last_snapshot = Some(platform_snap);
        self.mark_pending(Instant::now());
        Ok(())
    }

    fn topology_view(&mut self, args: &Value) -> Result<Value, EngineError> {
        if self.paused || self.stop_flag.load(Ordering::SeqCst) {
            return Err(EngineError::new("paused", "strata.net observer is paused"));
        }
        if self.last_snapshot.is_none() {
            // 连接范围、策略和容量由宿主填入。拒绝把拓扑展示字段当成配置保存。
            let mut selected = serde_json::Map::new();
            for key in ["host_pid", "scope_interfaces", "budget_paused"] {
                if let Some(value) = args.get(key) {
                    selected.insert(key.to_owned(), value.clone());
                }
            }
            self.run_observation(&Value::Object(selected))?;
        }
        let view = args
            .get("view")
            .and_then(Value::as_str)
            .unwrap_or("summary");
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(4)
            .min(6) as usize;
        match view {
            "summary" => {
                let observed = self
                    .topology
                    .edges
                    .iter()
                    .filter(|e| e.confidence == "observed")
                    .count();
                let inferred = self
                    .topology
                    .edges
                    .iter()
                    .filter(|e| e.confidence == "inferred")
                    .count();
                let snap = self.last_snapshot.as_ref().expect("snapshot");
                Ok(json!({
                    "ok": true,
                    "view": "summary",
                    "nodes": self.topology.nodes.len(),
                    "edges": self.topology.edges.len(),
                    "observed_links": observed,
                    "inferred_links": inferred,
                    "gateways": snap.interfaces.iter().map(|i| i.gateways.len()).sum::<usize>(),
                    "dns": snap.dns_servers.len(),
                    "neighbors": snap.neighbors.len(),
                    "gaps": self.topology.gaps.iter().take(4).collect::<Vec<_>>(),
                }))
            }
            "nodes" => {
                let mut items = Vec::new();
                for node in self.topology.nodes.iter().skip(offset).take(limit) {
                    items.push(json!({"id": node.id, "k": node.kind, "mk": node.mac_kind}));
                    if json!({"ok":true,"view":"nodes","total":self.topology.nodes.len(),"items":items})
                        .to_string()
                        .len()
                        > MAX_FRAME_JSON
                    {
                        items.pop();
                        break;
                    }
                }
                Ok(json!({
                    "ok": true,
                    "view": "nodes",
                    "total": self.topology.nodes.len(),
                    "items": items,
                }))
            }
            "edges" => {
                let mut items = Vec::new();
                for edge in self.topology.edges.iter().skip(offset).take(limit) {
                    items.push(json!({
                        "f": edge.from,
                        "t": edge.to,
                        "r": edge.relation,
                        "c": edge.confidence,
                    }));
                    if json!({"ok":true,"view":"edges","total":self.topology.edges.len(),"items":items})
                        .to_string()
                        .len()
                        > MAX_FRAME_JSON
                    {
                        items.pop();
                        break;
                    }
                }
                Ok(json!({
                    "ok": true,
                    "view": "edges",
                    "total": self.topology.edges.len(),
                    "items": items,
                }))
            }
            "gaps" => Ok(json!({
                "ok": true,
                "view": "gaps",
                "items": self.topology.gaps.iter().skip(offset).take(limit).collect::<Vec<_>>(),
            })),
            _ => Err(EngineError::new(
                "invalid_input",
                "unknown net.topology view",
            )),
        }
    }

    fn discover(&mut self, args: &Value) -> Result<Value, EngineError> {
        if self.paused || self.stop_flag.load(Ordering::SeqCst) {
            return Err(EngineError::new("paused", "strata.net discovery is paused"));
        }
        let action = args
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("status");
        match action {
            "status" => {
                let hosts: Vec<Value> = self
                    .discovered
                    .values()
                    .take(4)
                    .map(|h| {
                        json!({
                            "ip": h.ip.to_string(),
                            "st": h.status,
                            "ports": h.open_ports,
                            "mac": h.mac.as_deref().unwrap_or(""),
                            "mk": h.mac_kind,
                        })
                    })
                    .collect();
                Ok(json!({
                    "ok": true,
                    "action": "status",
                    "enabled": self.stats.discovery_enabled,
                    "targets": self.discovery.targets.len(),
                    "ports": self.discovery.ports,
                    "max_probes": self.discovery.max_probes,
                    "min_interval_ms": self.discovery.min_interval_ms,
                    "known": self.discovered.len(),
                    "hosts": hosts,
                    "scans": self.stats.discovery_scans,
                    "safety": "none",
                }))
            }
            "configure" => {
                let config = self.parse_discovery_config(args)?;
                let enabled = args
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(self.stats.discovery_enabled);
                let mut updated = self.stats.clone();
                updated.discovery_enabled = enabled;
                self.commit_settings(updated)?;
                self.discovery = config;
                Ok(json!({
                    "ok": true,
                    "action": "configure",
                    "enabled": self.stats.discovery_enabled,
                    "targets": self.discovery.targets.len(),
                    "ports": self.discovery.ports,
                    "max_probes": self.discovery.max_probes,
                    "min_interval_ms": self.discovery.min_interval_ms,
                    "safety": "none",
                }))
            }
            "scan" => {
                if !self.stats.discovery_enabled {
                    return Err(EngineError::new(
                        "discovery_disabled",
                        "local network discovery is disabled by default",
                    ));
                }
                if let Some(last) = self.last_scan_at
                    && last.elapsed() < Duration::from_millis(self.discovery.min_interval_ms)
                {
                    return Err(EngineError::new(
                        "rate_limited",
                        "discovery scan interval has not elapsed",
                    ));
                }
                let cfg = self.parse_discovery_config(args)?;
                let total_pairs = cfg.targets.len().saturating_mul(cfg.ports.len());
                if total_pairs > cfg.max_probes {
                    return Err(EngineError::new(
                        "budget_exceeded",
                        "requested target/port probes exceed max_probes budget",
                    ));
                }
                if self.last_snapshot.is_none() {
                    let _ = self.run_observation(&json!({}));
                }
                let timeout = Duration::from_millis(cfg.timeout_ms);
                let mut probe_count = 0usize;
                let mut joined = 0usize;
                let mut present = 0usize;
                let mut left = 0usize;
                let mut items = Vec::new();
                let neighbors = self
                    .last_snapshot
                    .as_ref()
                    .map(|s| s.neighbors.clone())
                    .unwrap_or_default();

                for ip in &cfg.targets {
                    let mut open_ports = Vec::new();
                    for &port in &cfg.ports {
                        probe_count += 1;
                        let addr = SocketAddr::new(*ip, port);
                        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                            open_ports.push(port);
                        }
                    }
                    let now_reachable = !open_ports.is_empty();
                    let prev_reachable = self.discovered.get(ip).is_some_and(|host| host.reachable);
                    let status = match (prev_reachable, now_reachable) {
                        (false, true) => {
                            joined += 1;
                            "joined"
                        }
                        (true, true) => {
                            present += 1;
                            "present"
                        }
                        (true, false) => {
                            left += 1;
                            "left"
                        }
                        (false, false) => "closed",
                    };
                    let neighbor = neighbors.iter().find(|n| n.ip == *ip);
                    let (mac, mac_kind) = neighbor
                        .map(|n| (Some(n.mac.clone()), n.mac_kind))
                        .unwrap_or((None, if ip.is_loopback() { "loopback" } else { "none" }));
                    if self.discovered.len() < MAX_DISCOVER_HOSTS
                        || self.discovered.contains_key(ip)
                    {
                        self.discovered.insert(
                            *ip,
                            DiscoveredHost {
                                ip: *ip,
                                status,
                                open_ports: open_ports.clone(),
                                mac: mac.clone(),
                                mac_kind,
                                reachable: now_reachable,
                            },
                        );
                    }
                    if items.len() < 4 {
                        items.push(json!({
                            "ip": ip.to_string(),
                            "st": status,
                            "ports": open_ports,
                            "mk": mac_kind,
                        }));
                    }
                }
                self.last_scan_at = Some(Instant::now());
                self.stats.discovery_scans = self.stats.discovery_scans.saturating_add(1);
                self.persist_stats()
                    .map_err(|e| EngineError::new("io", e.to_string()))?;

                Ok(json!({
                    "ok": true,
                    "action": "scan",
                    "probes": probe_count,
                    "joined": joined,
                    "present": present,
                    "left": left,
                    "hosts": items,
                    "safety": "none",
                }))
            }
            _ => Err(EngineError::new(
                "invalid_input",
                "unknown net.discover action",
            )),
        }
    }

    fn parse_discovery_config(&self, args: &Value) -> Result<DiscoveryConfig, EngineError> {
        let targets = if let Some(list) = args.get("targets").and_then(Value::as_array) {
            if list.is_empty() || list.len() > MAX_DISCOVER_PROBES {
                return Err(EngineError::new(
                    "budget_exceeded",
                    "discovery target list must contain 1 to 16 addresses",
                ));
            }
            let mut parsed = Vec::with_capacity(list.len());
            for item in list {
                let raw = item.as_str().ok_or_else(|| {
                    EngineError::new("invalid_input", "discovery target must be an IP string")
                })?;
                let ip: IpAddr = raw.parse().map_err(|_| {
                    EngineError::new(
                        "unauthorized_range",
                        "discovery target is not an IP address",
                    )
                })?;
                if !is_authorized_local_ip(ip) {
                    return Err(EngineError::new(
                        "unauthorized_range",
                        "discovery is restricted to loopback, RFC1918 private, or link-local IP ranges",
                    ));
                }
                parsed.push(ip);
            }
            parsed
        } else {
            self.discovery.targets.clone()
        };

        let ports = if let Some(list) = args.get("ports").and_then(Value::as_array) {
            if list.is_empty() || list.len() > MAX_DISCOVER_PORTS {
                return Err(EngineError::new(
                    "budget_exceeded",
                    "discovery ports must contain 1 to 4 ports",
                ));
            }
            let mut parsed = Vec::with_capacity(list.len());
            for item in list {
                let port = item
                    .as_u64()
                    .and_then(|v| u16::try_from(v).ok())
                    .filter(|p| *p > 0)
                    .ok_or_else(|| {
                        EngineError::new("invalid_input", "discovery port must be 1..=65535")
                    })?;
                parsed.push(port);
            }
            parsed
        } else {
            self.discovery.ports.clone()
        };

        let max_probes = match args.get("max_probes").and_then(Value::as_u64) {
            Some(v) if (1..=MAX_DISCOVER_PROBES as u64).contains(&v) => v as usize,
            Some(_) => {
                return Err(EngineError::new(
                    "budget_exceeded",
                    "max_probes must be between 1 and 16",
                ));
            }
            None => self.discovery.max_probes,
        };
        let min_interval_ms = args
            .get("min_interval_ms")
            .and_then(Value::as_u64)
            .unwrap_or(self.discovery.min_interval_ms)
            .clamp(20, 60_000);
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .unwrap_or(self.discovery.timeout_ms)
            .clamp(10, 80);

        Ok(DiscoveryConfig {
            targets,
            ports,
            max_probes,
            min_interval_ms,
            timeout_ms,
        })
    }

    fn set_policy(&mut self, args: &Value) -> Result<Value, EngineError> {
        let mode = args
            .get("mode")
            .or_else(|| args.get("policy"))
            .and_then(Value::as_str)
            .unwrap_or("");
        match mode {
            "memory_only" | "tagged_only" => {}
            "all" | "persist" | "persist_all" | "full" => {
                return Err(EngineError::new(
                    "policy_rejected",
                    "full packet persistence is prohibited",
                ));
            }
            _ => {
                return Err(EngineError::new(
                    "invalid_input",
                    "net policy mode is not recognized",
                ));
            }
        }
        let cap_bytes = match args.get("cap_bytes").and_then(Value::as_u64) {
            None => self.stats.cap_bytes,
            Some(v) if (256..=16_777_216).contains(&v) => v as usize,
            Some(_) => {
                return Err(EngineError::new(
                    "invalid_input",
                    "net cap_bytes is out of range",
                ));
            }
        };
        let mut updated = self.stats.clone();
        updated.policy = mode.to_owned();
        updated.cap_bytes = cap_bytes;
        self.commit_settings(updated)?;
        Ok(json!({
            "ok": true,
            "policy": self.stats.policy,
            "cap_bytes": self.stats.cap_bytes,
            "safety": "none",
        }))
    }

    fn authorize_tag(&mut self, args: &Value) -> Result<Value, EngineError> {
        if self.paused || self.stop_flag.load(Ordering::SeqCst) {
            return Err(EngineError::new("paused", "strata.net tagging is paused"));
        }
        let packet_id = args.get("packet_id").and_then(Value::as_u64).unwrap_or(0);
        if packet_id == 0 {
            return Err(EngineError::new("invalid_input", "packet_id is missing"));
        }
        Ok(json!({
            "ok": true,
            "authorized": true,
            "packet_id": packet_id,
            "safety": "none",
        }))
    }

    fn authorize_export(&mut self, args: &Value) -> Result<Value, EngineError> {
        if self.stop_flag.load(Ordering::SeqCst) {
            return Err(EngineError::new("paused", "strata.net is stopping"));
        }
        let count = args.get("count").and_then(Value::as_u64).unwrap_or(0);
        Ok(json!({
            "ok": true,
            "authorized": true,
            "count": count,
            "safety": "none",
        }))
    }

    fn stats_state(&self) -> &'static str {
        if self.save_failed {
            "failed"
        } else if self.first_dirty.is_some() {
            "pending"
        } else {
            "saved"
        }
    }

    fn mark_pending(&mut self, started: Instant) {
        self.first_dirty.get_or_insert_with(|| (started, now_unix_ns()));
    }

    pub fn save_wait(&self, now: Instant) -> Option<Duration> {
        if self.save_failed {
            return None;
        }
        let (first, _) = self.first_dirty?;
        Some(STATS_LIMIT.saturating_sub(now.saturating_duration_since(first)))
    }

    pub fn save_if_due(&mut self, now: Instant) {
        if self.save_wait(now) == Some(Duration::ZERO) {
            // 失败时保留累计值和最早未提交时间。等明确保存或会话结束，不自动重试。
            let _ = self.persist_stats();
        }
    }

    fn commit_settings(&mut self, updated: PersistedStats) -> Result<(), EngineError> {
        let before = std::mem::replace(&mut self.stats, updated);
        if let Err(error) = self.persist_stats() {
            self.stats = before;
            return Err(EngineError::new("io", error.to_string()));
        }
        Ok(())
    }

    pub fn persist_stats(&mut self) -> io::Result<()> {
        let result = self.publish();
        self.save_failed = result.is_err();
        if self.save_failed {
            self.mark_pending(Instant::now());
        } else {
            self.first_dirty = None;
        }
        result
    }

    fn publish(&mut self) -> io::Result<()> {
        let path = self.state_dir.join(STATS_FILE);
        let bytes = serde_json::to_vec(&self.stats)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if self.stored.as_ref() == Some(&bytes) {
            if platform::read_private(&path)? == self.stored {
                return Ok(());
            }
            return Err(io::Error::new(io::ErrorKind::InvalidData, "net file changed"));
        }
        platform::replace_private(&path, self.stored.as_deref(), &bytes)?;
        self.stored = Some(bytes);
        Ok(())
    }
}

pub fn is_authorized_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_multicast() || v4.is_broadcast() || v4.is_unspecified() {
                return false;
            }
            v4.is_loopback() || v4.is_private() || v4.is_link_local()
        }
        IpAddr::V6(v6) => {
            if v6.is_multicast() || v6.is_unspecified() {
                return false;
            }
            let seg = v6.segments();
            v6.is_loopback() || (seg[0] & 0xfe00) == 0xfc00 || (seg[0] & 0xffc0) == 0xfe80
        }
    }
}

fn resolve_interface_name(
    local_ip: IpAddr,
    ip_to_iface: &BTreeMap<IpAddr, String>,
    loopback_iface: &str,
    kernel_ifaces: &[Interface],
) -> String {
    if let Some(name) = ip_to_iface.get(&local_ip) {
        return name.clone();
    }
    if local_ip.is_loopback() {
        if !loopback_iface.is_empty() {
            return loopback_iface.to_owned();
        }
        if let Some(iface) = kernel_ifaces
            .iter()
            .find(|i| i.kind == InterfaceKind::Loopback)
        {
            return iface.name.clone();
        }
        return "loopback".to_owned();
    }
    if local_ip.is_unspecified() {
        return "any".to_owned();
    }
    "unknown".to_owned()
}

fn build_topology(
    snap: &platform::PlatformNetSnapshot,
    flows: &VecDeque<ObservedFlow>,
    mut gaps: Vec<String>,
) -> TopologyGraph {
    let mut nodes: Vec<TopologyNode> = Vec::new();
    let mut edges: Vec<TopologyEdge> = Vec::new();

    nodes.push(TopologyNode {
        id: "host".to_owned(),
        kind: "host",
        mac_kind: "none",
    });

    for iface in snap.interfaces.iter().take(16) {
        let iface_id = format!("if:{}", iface.name);
        push_node(
            &mut nodes,
            TopologyNode {
                id: iface_id.clone(),
                kind: iface.kind,
                mac_kind: iface.mac_kind,
            },
        );
        push_edge(
            &mut edges,
            TopologyEdge {
                from: "host".to_owned(),
                to: iface_id.clone(),
                relation: "adapter",
                confidence: "observed",
            },
        );
        for gw in iface.gateways.iter().take(2) {
            let gw_id = format!("gw:{gw}");
            push_node(
                &mut nodes,
                TopologyNode {
                    id: gw_id.clone(),
                    kind: "gateway",
                    mac_kind: "none",
                },
            );
            push_edge(
                &mut edges,
                TopologyEdge {
                    from: iface_id.clone(),
                    to: gw_id,
                    relation: "gateway",
                    confidence: "inferred",
                },
            );
        }
    }

    for dns in snap.dns_servers.iter().take(4) {
        let dns_id = format!("dns:{dns}");
        push_node(
            &mut nodes,
            TopologyNode {
                id: dns_id.clone(),
                kind: "dns",
                mac_kind: "none",
            },
        );
        push_edge(
            &mut edges,
            TopologyEdge {
                from: "host".to_owned(),
                to: dns_id,
                relation: "resolver",
                confidence: "inferred",
            },
        );
    }

    for neighbor in snap.neighbors.iter().take(16) {
        let nbr_id = format!("nbr:{}", neighbor.ip);
        push_node(
            &mut nodes,
            TopologyNode {
                id: nbr_id.clone(),
                kind: "neighbor",
                mac_kind: neighbor.mac_kind,
            },
        );
        let iface_id = snap
            .interfaces
            .iter()
            .find(|i| i.index == neighbor.if_index)
            .map(|i| format!("if:{}", i.name))
            .unwrap_or_else(|| "host".to_owned());
        push_edge(
            &mut edges,
            TopologyEdge {
                from: iface_id,
                to: nbr_id,
                relation: "arp",
                confidence: "inferred",
            },
        );
    }

    for flow in flows.iter().take(16) {
        let src = format!("if:{}", flow.iface);
        let peer_id = format!("peer:{}", flow.remote);
        push_node(
            &mut nodes,
            TopologyNode {
                id: peer_id.clone(),
                kind: "peer",
                mac_kind: "none",
            },
        );
        push_edge(
            &mut edges,
            TopologyEdge {
                from: src,
                to: peer_id,
                relation: flow.direction,
                confidence: flow.basis,
            },
        );
    }

    if snap.proxy.state != "observed" && !gaps.iter().any(|g| g.contains("proxy")) {
        gaps.push(snap.proxy.state.to_owned());
    }
    TopologyGraph { nodes, edges, gaps }
}

fn push_node(nodes: &mut Vec<TopologyNode>, candidate: TopologyNode) {
    if !nodes.iter().any(|n| n.id == candidate.id) && nodes.len() < 64 {
        nodes.push(candidate);
    }
}

fn push_edge(edges: &mut Vec<TopologyEdge>, candidate: TopologyEdge) {
    if !edges.iter().any(|e| {
        e.from == candidate.from && e.to == candidate.to && e.relation == candidate.relation
    }) && edges.len() < 128
    {
        edges.push(candidate);
    }
}

fn parse_object_or_empty(payload: &str) -> Result<Value, EngineError> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|_| EngineError::new("invalid_input", "payload is not JSON"))?;
    if !value.is_object() {
        return Err(EngineError::new(
            "invalid_input",
            "payload must be a JSON object",
        ));
    }
    Ok(value)
}

fn parse_string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_port_list(value: Option<&Value>) -> Vec<u16> {
    value
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_u64)
                .filter_map(|p| u16::try_from(p).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn encode_bounded(value: Value) -> Result<String, EngineError> {
    let text = serde_json::to_string(&value)
        .map_err(|_| EngineError::new("invalid_record", "response failed to encode"))?;
    if text.len() > 1024 || text.chars().any(char::is_control) {
        return Err(EngineError::new(
            "invalid_record",
            "response exceeds plugin frame limit",
        ));
    }
    Ok(text)
}

pub fn now_unix_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod counter_tests {
    use super::*;

    struct State(PathBuf);
    impl State {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "net-counter-test-{}-{}-{:?}", std::process::id(), now_unix_ns(), std::thread::current().id()
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn stats(&self) -> PathBuf { self.0.join(STATS_FILE) }
    }
    impl Drop for State {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn corrupt_unknown_or_oversized_counters_are_never_replaced_with_defaults() {
        let state = State::new();
        let mut future = PersistedStats::default();
        future.version += 1;
        let mut invalid = PersistedStats::default();
        invalid.policy = "not-allowed".into();
        let cases = vec![
            b"{".to_vec(), vec![b' '; 4097], serde_json::to_vec(&future).unwrap(),
            serde_json::to_vec(&invalid).unwrap(),
        ];
        for bytes in cases {
            platform::write_private(&state.stats(), &bytes).unwrap();
            assert!(NetEngine::open(&state.0).is_err());
            assert_eq!(std::fs::read(state.stats()).unwrap(), bytes);
            std::fs::remove_file(state.stats()).unwrap();
        }
    }

    #[test]
    fn five_minutes_start_at_first_observation_and_commit_the_full_count_once() {
        let state = State::new();
        let mut engine = NetEngine::open(&state.0).unwrap();
        let start = Instant::now();
        let bytes = std::fs::read(state.stats()).unwrap();
        for i in 0..10_043 {
            engine.stats.observations += 1;
            engine.stats.flows_seen += 3;
            engine.mark_pending(start + Duration::from_millis(i * 25));
        }
        assert_eq!(engine.stats_state(), "pending");
        assert_eq!(engine.save_wait(start), Some(Duration::from_secs(300)));
        engine.save_if_due(start + Duration::from_millis(299_999));
        assert_eq!(std::fs::read(state.stats()).unwrap(), bytes);
        engine.save_if_due(start + Duration::from_secs(300));
        assert_eq!(engine.stats_state(), "saved");
        assert_eq!(engine.save_wait(start), None);
        let again = NetEngine::open(&state.0).unwrap();
        assert_eq!(again.stats.observations, 10_043);
        assert_eq!(again.stats.flows_seen, 30_129);
        assert_eq!(std::fs::read_dir(&state.0).unwrap().count(), 1);
    }

    #[test]
    fn replacement_conflict_retains_pending_counts_and_stops_automatic_retries() {
        let state = State::new();
        let mut engine = NetEngine::open(&state.0).unwrap();
        let previous = std::fs::read(state.stats()).unwrap();
        let start = Instant::now();
        engine.stats.observations = 9;
        engine.mark_pending(start);
        let first = engine.first_dirty;
        platform::write_private(&state.stats(), b"conflict").unwrap();
        engine.save_if_due(start + STATS_LIMIT);
        assert_eq!(engine.stats_state(), "failed");
        assert_eq!(engine.save_wait(start + STATS_LIMIT), None);
        assert_eq!(engine.first_dirty, first);
        assert_eq!(std::fs::read_dir(&state.0).unwrap().count(), 1);
        assert_eq!(std::fs::read(state.stats()).unwrap(), b"conflict");
        assert!(engine.dispatch("net.policy", r#"{"mode":"tagged_only"}"#).is_err());
        assert_eq!(engine.stats.policy, "memory_only");
        platform::write_private(&state.stats(), &previous).unwrap();
        engine.save_if_due(start + STATS_LIMIT * 2);
        assert_eq!(std::fs::read(state.stats()).unwrap(), previous);
        engine.dispatch("net.observe", r#"{"mode":"save_stats"}"#).unwrap();
        assert_eq!(NetEngine::open(&state.0).unwrap().stats.observations, 9);
    }

    #[test]
    fn topology_payload_cannot_enter_saved_configuration_and_stop_drains() {
        let state = State::new();
        let mut engine = NetEngine::open(&state.0).unwrap();
        let sentinel = "untrusted.invalid";
        let args = json!({"policy":sentinel,"cap_bytes":99,"view":"summary"});
        engine.dispatch("net.topology", &args.to_string()).unwrap();
        assert_eq!(engine.stats.policy, "memory_only");
        assert_eq!(engine.stats.cap_bytes, PersistedStats::default().cap_bytes);
        assert!(engine.dispatch("net.observe", &args.to_string()).is_err());
        assert_eq!(engine.stats_state(), "pending");
        engine.release().unwrap();
        let again = NetEngine::open(&state.0).unwrap();
        assert_eq!(again.stats.observations, 1);
        for file in std::fs::read_dir(&state.0).unwrap() {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains(sentinel));
        }
    }

    #[test]
    fn linked_statistics_are_not_read_or_overwritten() {
        let state = State::new();
        NetEngine::open(&state.0).unwrap();
        let original = std::fs::read(state.stats()).unwrap();
        let link = state.0.join("link");
        std::fs::hard_link(state.stats(), &link).unwrap();
        assert!(NetEngine::open(&state.0).is_err());
        assert!(platform::write_private(&state.stats(), b"replacement").is_err());
        assert_eq!(std::fs::read(link).unwrap(), original);
    }
}
