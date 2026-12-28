use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, DiskPolicy, EventBus, Filter, Limits};
use winstrata_protocols::{Completeness, GapReason, Record};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "winstrata-net-{name}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn net_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_winstrata-strata-net"))
}

fn stage_bin_dir(dir: &Path, include_net: bool) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let src_net = net_bin();
    let src_dir = src_net.parent().expect("bin dir");
    let runtime_name = if cfg!(windows) {
        "winstrata-runtime.exe"
    } else {
        "winstrata-runtime"
    };
    let runtime_dst = dir.join(runtime_name);
    let src_runtime = src_dir.join(runtime_name);
    if src_runtime.is_file() {
        fs::copy(&src_runtime, &runtime_dst).unwrap();
    } else {
        // 单独运行本 crate 测试时，复制占位可执行文件以构造可隔离的 runtime 目录。
        fs::copy(&src_net, &runtime_dst).unwrap();
    }
    let net_name = if cfg!(windows) {
        "winstrata-strata-net.exe"
    } else {
        "winstrata-strata-net"
    };
    let net_dst = dir.join(net_name);
    if include_net {
        fs::copy(&src_net, &net_dst).unwrap();
    } else if net_dst.exists() {
        fs::remove_file(&net_dst).unwrap();
    }
    let tag_name = if cfg!(windows) {
        "winstrata-strata-tag.exe"
    } else {
        "winstrata-strata-tag"
    };
    let src_tag = src_dir.join(tag_name);
    if src_tag.is_file() {
        fs::copy(&src_tag, dir.join(tag_name)).unwrap();
    }
    runtime_dst
}

fn open_core(root: &Path) -> Core {
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir_all(&locator).unwrap();
    fs::create_dir_all(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    core
}

fn call_json(host: &mut winstrata_core::PluginHost, capability: &str, payload: Value) -> Value {
    let encoded = payload.to_string();
    let detail = host
        .call("strata.net", capability, &encoded)
        .unwrap_or_else(|e| panic!("{capability} failed ({}): {}", e.code(), e.detail()));
    assert!(
        detail.len() <= 1024,
        "plugin frame reply exceeded 1024 bytes: {}",
        detail.len()
    );
    serde_json::from_str(&detail).unwrap_or_else(|e| panic!("invalid json reply ({e}): {detail}"))
}

fn ipv4_tcp_frame(src_port: u16, dst_port: u16, app: &[u8]) -> Vec<u8> {
    let total_len = (20 + 20 + app.len()) as u16;
    let mut pkt = vec![0u8; 40 + app.len()];
    pkt[0] = 0x45;
    pkt[2..4].copy_from_slice(&total_len.to_be_bytes());
    pkt[9] = 6;
    pkt[12..16].copy_from_slice(&[127, 0, 0, 1]);
    pkt[16..20].copy_from_slice(&[127, 0, 0, 1]);
    pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
    pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
    pkt[32] = 0x50;
    pkt[40..].copy_from_slice(app);
    pkt
}

fn ethernet_ipv4_udp_dns() -> Vec<u8> {
    let dns = [
        0x11, 0x22, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 7, b'w', b'i', b'n', b's', b't',
        b'r', b'a', 0, 0, 1, 0, 1,
    ];
    let udp_len = (8 + dns.len()) as u16;
    let total_len = 20 + udp_len;
    let mut ip = vec![0u8; 28 + dns.len()];
    ip[0] = 0x45;
    ip[2..4].copy_from_slice(&total_len.to_be_bytes());
    ip[9] = 17;
    ip[12..16].copy_from_slice(&[192, 0, 2, 10]);
    ip[16..20].copy_from_slice(&[192, 0, 2, 53]);
    ip[20..22].copy_from_slice(&51000u16.to_be_bytes());
    ip[22..24].copy_from_slice(&53u16.to_be_bytes());
    ip[24..26].copy_from_slice(&udp_len.to_be_bytes());
    ip[28..].copy_from_slice(&dns);

    let mut eth = vec![
        0x02, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x00, 0x00, 0x00, 0x00, 0x02,
    ];
    eth.extend_from_slice(&0x0800u16.to_be_bytes());
    eth.extend_from_slice(&ip);
    eth
}

fn scan_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn parse_pcapng_blocks(bytes: &[u8]) -> (Vec<u16>, Vec<(u32, Vec<u8>, String)>) {
    let mut pos = 0usize;
    let mut link_types = Vec::new();
    let mut packets = Vec::new();
    let mut saw_shb = false;

    while pos + 12 <= bytes.len() {
        let block_type = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
        let total = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        assert!(total >= 12 && pos + total <= bytes.len());
        let trailer =
            u32::from_le_bytes(bytes[pos + total - 4..pos + total].try_into().unwrap()) as usize;
        assert_eq!(trailer, total);
        let body = &bytes[pos + 8..pos + total - 4];

        match block_type {
            0x0A0D_0D0A => {
                saw_shb = true;
                assert_eq!(
                    u32::from_le_bytes(body[..4].try_into().unwrap()),
                    0x1A2B_3C4D
                );
            }
            0x0000_0001 => {
                link_types.push(u16::from_le_bytes(body[..2].try_into().unwrap()));
            }
            0x0000_0006 => {
                let if_id = u32::from_le_bytes(body[0..4].try_into().unwrap());
                let cap_len = u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
                let payload = body[20..20 + cap_len].to_vec();
                let pad = (4 - (cap_len % 4)) % 4;
                let mut opt_pos = 20 + cap_len + pad;
                let mut comment = String::new();
                while opt_pos + 4 <= body.len() {
                    let code = u16::from_le_bytes(body[opt_pos..opt_pos + 2].try_into().unwrap());
                    let len = u16::from_le_bytes(body[opt_pos + 2..opt_pos + 4].try_into().unwrap())
                        as usize;
                    opt_pos += 4;
                    if code == 0 {
                        break;
                    }
                    if code == 1 {
                        comment = String::from_utf8(body[opt_pos..opt_pos + len].to_vec()).unwrap();
                    }
                    let opt_pad = (4 - (len % 4)) % 4;
                    opt_pos += len + opt_pad;
                }
                packets.push((if_id, payload, comment));
            }
            other => panic!("unexpected pcapng block type: 0x{other:08x}"),
        }
        pos += total;
    }
    assert!(saw_shb, "missing PCAPNG Section Header Block");
    (link_types, packets)
}

#[test]
fn net_stays_absent_until_beside_runtime_and_isolates_faults() {
    let temp = TempDir::new("absent");
    let bin_dir = temp.path().join("bin");
    let runtime = stage_bin_dir(&bin_dir, false);
    let mut core = open_core(temp.path());

    {
        let mut host = core.open_plugins(&runtime).unwrap();
        let report = host.report("strata.net").unwrap();
        assert_eq!(report.availability, "implementation_absent");
        assert!(!report.enabled);
        assert_eq!(
            host.enable("strata.net").unwrap_err().code(),
            "implementation_absent"
        );
    }

    let runtime = stage_bin_dir(&bin_dir, true);
    let mut host = core.open_plugins(&runtime).unwrap();
    let seeded = host.report("strata.net").unwrap();
    assert_eq!(seeded.kind, "builtin");
    assert_eq!(seeded.availability, "ready");
    assert_eq!(seeded.phase, "disabled");
    assert!(!seeded.enabled);

    assert_eq!(
        host.uninstall("strata.net").unwrap_err().code(),
        "builtin_retained"
    );

    let fake_pkg = temp.path().join("fake-net-pkg");
    fs::create_dir_all(&fake_pkg).unwrap();
    fs::write(
        fake_pkg.join("manifest.json"),
        winstrata_strata_net::MANIFEST.replace(r#""kind":"builtin""#, r#""kind":"third_party""#),
    )
    .unwrap();
    assert_eq!(
        host.install(&fake_pkg).unwrap_err().code(),
        "builtin_closed"
    );

    let startup = temp
        .path()
        .join("data")
        .join(core.current_user())
        .join("plugins")
        .join("packages")
        .join("strata.net")
        .join("startup.json");
    fs::write(
        &startup,
        r#"{"version":{"major":1,"minor":0},"ready":false}"#,
    )
    .unwrap();
    assert_eq!(host.enable("strata.net").unwrap_err().code(), "unavailable");
    assert_eq!(
        host.report("strata.net").unwrap().availability,
        "unavailable"
    );
    let _ = fs::remove_file(&startup);

    let active = host.enable("strata.net").unwrap();
    assert!(active.enabled);
    assert_eq!(active.phase, "running");
    let (pid, version) = host.ping("strata.net").unwrap();
    assert!(pid > 0);
    assert_eq!(version.major, 1);

    let disabled = host.disable("strata.net").unwrap();
    assert!(!disabled.enabled);
    assert_eq!(disabled.phase, "disabled");
    let released = temp
        .path()
        .join("data")
        .join(core.current_user())
        .join("plugins")
        .join("state")
        .join("strata.net")
        .join("released");
    assert_eq!(fs::read_to_string(&released).unwrap(), "joined");
}

#[test]
fn only_one_runtime_can_publish_network_counters_per_workspace() {
    use winstrata_strata_net::platform::claim_counters;

    let temp = TempDir::new("one-writer");
    let runtime = stage_bin_dir(&temp.path().join("bin"), true);
    let mut core = open_core(temp.path());
    let state = temp.path().join("data").join(core.current_user()).join("plugins/state/strata.net");
    let mut host = core.open_plugins(&runtime).unwrap();
    host.enable("strata.net").unwrap();
    let lock = state.join("stats.lock");
    let original = fs::metadata(&lock).unwrap();
    assert_eq!(original.len(), 0);
    assert!(claim_counters(&state).is_err());
    // 另一工作区独立，原进程的热重载按正常次序释放和重新取得。
    let separate = TempDir::new("other-writer");
    let _other = claim_counters(separate.path()).unwrap();
    let first = host.ping("strata.net").unwrap().0;
    host.reload("strata.net").unwrap();
    assert_ne!(host.ping("strata.net").unwrap().0, first);
    assert!(claim_counters(&state).is_err());
    host.disable("strata.net").unwrap();
    let guard = claim_counters(&state).unwrap();
    assert!(claim_counters(&state).is_err());
    drop(guard);
    assert_eq!(fs::metadata(&lock).unwrap().modified().unwrap(), original.modified().unwrap());
    fs::write(&lock, b"unexpected").unwrap();
    assert!(claim_counters(&state).is_err());
    assert_eq!(fs::read(&lock).unwrap(), b"unexpected");
}

#[test]
fn live_traffic_attribution_scope_topology_discovery_and_zero_untagged_disk_writes() {
    let temp = TempDir::new("live");
    let runtime = stage_bin_dir(&temp.path().join("bin"), true);
    let mut core = open_core(temp.path());
    let bus = EventBus::new(Limits::standard()).unwrap();
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let mut host = core.open_plugins(&runtime).unwrap();
    host.attach_bus(bus);
    host.enable("strata.net").unwrap();

    // 在真实回环网络栈上建立监听、出站与入站会话。
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let listener_addr = listener.local_addr().unwrap();
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut client = TcpStream::connect(listener_addr).unwrap();
    let (mut accepted, _) = listener.accept().unwrap();
    client.set_nodelay(true).unwrap();
    accepted.set_nodelay(true).unwrap();
    client.write_all(b"GET /ping HTTP/1.1\r\n\r\n").unwrap();
    let mut buf = [0u8; 32];
    let _ = accepted.read(&mut buf).unwrap();
    let _ = udp.local_addr().unwrap();

    // 1. 默认启用自流量抑制（REQ-13.01）：抑制来自本宿主进程与插件自身的套接字。
    let suppressed_summary = call_json(&mut host, "net.observe", json!({"mode": "collect"}));
    assert!(suppressed_summary["interfaces"].as_u64().unwrap() >= 1);
    assert!(suppressed_summary["suppressed_self"].as_u64().unwrap() >= 1);
    assert!(matches!(
        suppressed_summary["privilege"].as_str().unwrap(),
        "ordinary" | "elevated" | "unprivileged" | "root"
    ));

    // 2. 放开自流量观察，核验真实入站/出站/监听流与当前进程 PID + start_unix_ns 关联。
    let full = call_json(
        &mut host,
        "net.observe",
        json!({"mode": "collect", "include_self": true}),
    );
    assert!(full["flows"].as_u64().unwrap() >= 3);
    assert!(full["inbound"].as_u64().unwrap() >= 1);
    assert!(full["outbound"].as_u64().unwrap() >= 1);
    assert!(full["listening"].as_u64().unwrap() >= 1);
    let capture_state = full["capture_state"].as_str().unwrap();
    assert!(matches!(
        capture_state,
        "raw_captured"
            | "tls_or_encrypted_classified"
            | "capture_no_payload"
            | "capture_inaccessible"
    ));
    if capture_state == "capture_inaccessible" {
        assert!(full["capture_os_code"].as_i64().is_some());
    }

    let self_pid = std::process::id();
    let mut saw_outbound = false;
    let mut saw_inbound = false;
    let mut saw_listening = false;
    let mut offset = 0u64;
    for _ in 0..32 {
        let flows = call_json(
            &mut host,
            "net.observe",
            json!({"mode": "flows", "offset": offset, "limit": 4, "pid": self_pid}),
        );
        let total = flows["total"].as_u64().unwrap_or(0);
        let items = flows["items"].as_array().unwrap();
        if items.is_empty() {
            break;
        }
        for item in items {
            assert_eq!(item["p"].as_u64(), Some(u64::from(self_pid)));
            assert!(item["s"].as_i64().is_some_and(|ns| ns > 0));
            match item["d"].as_str() {
                Some("outbound") if item["r"] == listener_addr.to_string() => saw_outbound = true,
                Some("inbound") if item["l"] == listener_addr.to_string() => saw_inbound = true,
                Some("listening") if item["l"] == listener_addr.to_string() => saw_listening = true,
                _ => {}
            }
        }
        offset += items.len() as u64;
        if offset >= total {
            break;
        }
    }
    assert!(saw_outbound, "missing outbound test flow with pid+start_ns");
    assert!(saw_inbound, "missing inbound test flow with pid+start_ns");
    assert!(saw_listening, "missing listening socket with pid+start_ns");

    let ifaces = call_json(
        &mut host,
        "net.observe",
        json!({"mode": "interfaces", "limit": 4}),
    );
    assert!(!ifaces["items"].as_array().unwrap().is_empty());
    let sys_view = call_json(&mut host, "net.observe", json!({"mode": "system"}));
    assert!(sys_view["routes"].is_u64());

    // 3. 接口范围隔离（CollectionScope）：未选中接口产生 unselected_interface 缺口。
    host.set_collection_scope(CollectionScope {
        interfaces: vec!["strata-unselected0".to_owned()],
        ..CollectionScope::default()
    })
    .unwrap();
    let scoped = call_json(
        &mut host,
        "net.observe",
        json!({"mode": "collect", "include_self": true}),
    );
    assert_eq!(scoped["flows"].as_u64(), Some(0));
    assert!(scoped["unselected"].as_u64().unwrap() >= 1);
    assert_eq!(scoped["interfaces"], 0);
    assert_eq!(scoped["routes"], 0);
    assert_eq!(scoped["neighbors"], 0);
    assert_eq!(scoped["dns"], 0);
    for invalid in [
        json!({"interfaces":[]}),
        json!({"interfaces":["lo"]}),
        json!({"scope_interfaces":["lo"]}),
        json!({"interfaces":[null]}),
    ] {
        assert!(host.call("strata.net", "net.observe", &invalid.to_string()).is_err());
    }
    let scoped_list = call_json(&mut host, "net.observe", json!({"mode":"interfaces"}));
    assert!(scoped_list["items"].as_array().unwrap().is_empty());
    host.set_collection_scope(CollectionScope::default())
        .unwrap();

    // 4. 过滤规则与样本预算区别记账（Filtered vs Lost）。
    let filtered = call_json(
        &mut host,
        "net.observe",
        json!({
            "mode": "collect",
            "include_self": true,
            "exclude_ports": [listener_addr.port()],
        }),
    );
    assert!(filtered["filtered"].as_u64().unwrap() >= 1);

    let budgeted = call_json(
        &mut host,
        "net.observe",
        json!({
            "mode": "collect",
            "include_self": true,
            "sample_limit": 1,
        }),
    );
    assert!(budgeted["budget_lost"].as_u64().unwrap() >= 1);

    let batch = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    assert!(batch.iter().any(|e| matches!(
        &e.record,
        Record::Observation {
            completeness: Completeness::Partial { reason },
            ..
        } if reason.as_str() == "unselected_interface"
    )));
    assert!(batch.iter().any(|e| matches!(
        &e.record,
        Record::Gap {
            reason: GapReason::Filtered,
            ..
        }
    )));
    assert!(batch.iter().any(|e| matches!(
        &e.record,
        Record::Gap {
            reason: GapReason::Lost,
            ..
        }
    )));

    // 5. 本地拓扑推断与显式可见性缺口。
    let topo = call_json(&mut host, "net.topology", json!({"view": "summary"}));
    assert!(topo["nodes"].as_u64().unwrap() >= 2);
    assert!(topo["observed_links"].as_u64().unwrap() >= 1);
    let edges = call_json(
        &mut host,
        "net.topology",
        json!({"view": "edges", "limit": 4}),
    );
    assert!(!edges["items"].as_array().unwrap().is_empty());

    // 6. 默认关闭的受限本地发现（拒绝公网/组播/超限，追踪上下线变更）。
    assert_eq!(
        host.call("strata.net", "net.discover", r#"{"action":"scan"}"#)
            .unwrap_err()
            .code(),
        "discovery_disabled"
    );
    assert_eq!(
        host.call(
            "strata.net",
            "net.discover",
            r#"{"action":"configure","enabled":true,"targets":["8.8.8.8"]}"#
        )
        .unwrap_err()
        .code(),
        "unauthorized_range"
    );
    assert_eq!(
        host.call(
            "strata.net",
            "net.discover",
            r#"{"action":"configure","enabled":true,"targets":["224.0.0.1"]}"#
        )
        .unwrap_err()
        .code(),
        "unauthorized_range"
    );
    assert_eq!(
        host.call(
            "strata.net",
            "net.discover",
            r#"{"action":"configure","enabled":true,"max_probes":64}"#
        )
        .unwrap_err()
        .code(),
        "budget_exceeded"
    );

    call_json(
        &mut host,
        "net.discover",
        json!({
            "action": "configure",
            "enabled": true,
            "targets": ["127.0.0.1"],
            "ports": [listener_addr.port()],
            "max_probes": 2,
            "min_interval_ms": 80,
            "timeout_ms": 40,
        }),
    );
    let scan1 = call_json(&mut host, "net.discover", json!({"action": "scan"}));
    assert_eq!(scan1["safety"], "none");
    assert_eq!(scan1["joined"], 1);
    assert_eq!(scan1["hosts"][0]["st"], "joined");

    assert_eq!(
        host.call("strata.net", "net.discover", r#"{"action":"scan"}"#)
            .unwrap_err()
            .code(),
        "rate_limited"
    );

    thread::sleep(Duration::from_millis(95));
    let scan2 = call_json(&mut host, "net.discover", json!({"action": "scan"}));
    assert_eq!(scan2["present"], 1);
    assert_eq!(scan2["hosts"][0]["st"], "present");

    drop(accepted);
    drop(client);
    drop(listener);
    thread::sleep(Duration::from_millis(95));
    let scan3 = call_json(&mut host, "net.discover", json!({"action": "scan"}));
    assert_eq!(scan3["left"], 1);
    assert_eq!(scan3["hosts"][0]["st"], "left");

    // 7. 严格核验 OI-025 边界：磁盘不得存在任何未标记包内容或连接元数据（IP/端口）。
    let stats_path = temp
        .path()
        .join("data")
        .join(core.current_user())
        .join("plugins")
        .join("state")
        .join("strata.net")
        .join("stats.json");
    let stats_text = fs::read_to_string(&stats_path).unwrap();
    assert!(!stats_text.contains("127.0.0.1"));
    assert!(!stats_text.contains(&listener_addr.port().to_string()));
    assert!(!stats_text.contains("GET /ping"));

    let mut data_files = Vec::new();
    scan_files(&temp.path().join("data"), &mut data_files);
    for file in &data_files {
        let name = file.file_name().unwrap().to_string_lossy();
        if name.starts_with('s') && name.ends_with(".wsg") {
            panic!("untagged net traffic unexpectedly created Hybrid segment {file:?}");
        }
    }
    host.disable("strata.net").unwrap();
}

#[test]
fn risk_only_captures_commit_to_hybrid_integrate_with_storage_and_export_valid_pcapng() {
    let temp = TempDir::new("pcapng");
    let runtime = stage_bin_dir(&temp.path().join("bin"), true);
    let mut core = open_core(temp.path());
    let bus = EventBus::new(Limits::standard()).unwrap();
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let mut host = core.open_plugins(&runtime).unwrap();
    host.attach_bus(bus);
    host.enable("strata.net").unwrap();
    let tag_bus_active = host.enable("strata.tag").is_ok();

    assert_eq!(
        host.call("strata.net", "net.policy", r#"{"mode":"all"}"#)
            .unwrap_err()
            .code(),
        "policy_rejected"
    );

    let tls_pkt = ipv4_tcp_frame(
        50000,
        8080,
        &[0x16, 0x03, 0x01, 0x00, 0x05, 0x01, 0, 0, 1, 0],
    );
    let tls_id = host.stage_net_packet(101, "tls", tls_pkt.clone()).unwrap();
    assert_eq!(host.net_ledger_stats().0, DiskPolicy::MemoryOnly);
    assert_eq!(
        host.call(
            "strata.net",
            "net.tag",
            &json!({"packet_id": tls_id, "reason": "beacon", "source": "strata.net", "confidence": "stated"}).to_string()
        )
        .unwrap_err()
        .code(),
        "memory_only"
    );

    call_json(
        &mut host,
        "net.policy",
        json!({"mode": "tagged_only", "cap_bytes": 256}),
    );
    assert_eq!(host.net_ledger_stats().0, DiskPolicy::TaggedOnly);

    assert_eq!(
        host.call(
            "strata.net",
            "net.tag",
            &json!({"packet_id": tls_id}).to_string()
        )
        .unwrap_err()
        .code(),
        "untagged"
    );
    assert_eq!(
        host.call(
            "strata.net",
            "net.tag",
            &json!({"packet_id": tls_id, "reason": " ", "source": "strata.net", "confidence": "stated"}).to_string()
        )
        .unwrap_err()
        .code(),
        "tag_rejected"
    );

    // 用更大报文把 tls_id 挤出内存上限，验证太晚标记返回 too_late。
    let _fill = host.stage_net_packet(101, "quic", vec![0xC3; 220]).unwrap();
    assert!(host.net_ledger_stats().4 >= 1);
    assert_eq!(
        host.call(
            "strata.net",
            "net.tag",
            &json!({"packet_id": tls_id, "reason": "late", "source": "strata.net", "confidence": "stated"}).to_string()
        )
        .unwrap_err()
        .code(),
        "too_late"
    );

    let tls2_id = host.stage_net_packet(101, "tls", tls_pkt.clone()).unwrap();
    let dns_eth = ethernet_ipv4_udp_dns();
    let dns_id = host.stage_net_packet(1, "dns", dns_eth.clone()).unwrap();

    let res_tls = call_json(
        &mut host,
        "net.tag",
        json!({
            "packet_id": tls2_id,
            "reason": "tls-nonstandard-port",
            "source": "strata.net",
            "confidence": "stated",
        }),
    );
    assert_eq!(res_tls["committed"], true);
    assert_eq!(res_tls["safety"], "none");

    let res_dns = call_json(
        &mut host,
        "net.tag",
        json!({
            "packet_id": dns_id,
            "reason": "dns-risk-sample",
            "source": "strata.net",
            "confidence": "inferred",
        }),
    );
    assert_eq!(res_dns["committed"], true);
    assert_eq!(res_dns["safety"], "none");

    if tag_bus_active {
        let events = sub.recv_batch(16, Duration::from_millis(50)).unwrap();
        assert!(events.iter().any(|e| matches!(
            &e.record,
            Record::Observation { event_type, .. } if event_type.as_str() == "tag.applied"
        )));
        assert!(events.iter().any(|e| matches!(
            &e.record,
            Record::Observation { event_type, .. } if event_type.as_str() == "tag.late"
        )));
        assert!(events.iter().any(|e| matches!(
            &e.record,
            Record::Observation { event_type, .. } if event_type.as_str() == "tag.rejected"
        )));
    }

    let export_dir = temp.path().join("exports");
    fs::create_dir_all(&export_dir).unwrap();
    let single_path = export_dir.join("single.pcapng");
    let single_res = call_json(
        &mut host,
        "net.export",
        json!({
            "ids": [res_tls["capture_id"].as_str().unwrap()],
            "path": single_path.to_string_lossy(),
        }),
    );
    assert_eq!(single_res["exported"], true);
    assert_eq!(single_res["packets"], 1);
    assert_eq!(single_res["safety"], "none");

    // 关闭宿主后由 Core 核对 Hybrid 存储容量通知与全量受限 PCAPNG 导出。
    host.disable("strata.net").unwrap();
    assert_eq!(host.net_ledger_stats().0, DiskPolicy::TaggedOnly);
    drop(host);

    let capture_ids = core.capture_ids().unwrap();
    assert_eq!(capture_ids.len(), 2);

    let notice: Value = serde_json::from_str(&core.storage_notice().unwrap()).unwrap();
    assert!(notice["capture"]["usage"].as_u64().unwrap() > 0);

    // 路径越界、相对路径、非 .pcapng 与工作区内部路径均被拒绝。
    assert!(core.export_pcapng(&[], Path::new("rel.pcapng")).is_err());
    assert!(
        core.export_pcapng(&[], &export_dir.join("..").join("x.pcapng"))
            .is_err()
    );
    assert!(
        core.export_pcapng(&[], &export_dir.join("wrong.pcap"))
            .is_err()
    );
    let user_dir = temp.path().join("data").join(core.current_user());
    assert!(
        core.export_pcapng(&[], &user_dir.join("data").join("in.pcapng"))
            .is_err()
    );
    assert!(
        core.export_pcapng(&[], &user_dir.join("plugins").join("in.pcapng"))
            .is_err()
    );

    let all_path = export_dir.join("all.pcapng");
    let report = core.export_pcapng(&[], &all_path).unwrap();
    assert_eq!(report.packets, 2);
    assert!(report.bytes > 0);

    let exported = fs::read(&all_path).unwrap();
    let (link_types, packets) = parse_pcapng_blocks(&exported);
    assert_eq!(link_types, vec![101, 1]);
    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0].1, tls_pkt);
    assert!(packets[0].2.contains("tls-nonstandard-port"));
    assert_eq!(packets[1].1, dns_eth);
    assert!(packets[1].2.contains("dns-risk-sample"));

    // 若运行环境安装了 Wireshark/tshark/editcap，做真实外部 PCAPNG 读取验证。
    let tshark_name = if cfg!(windows) {
        "tshark.exe"
    } else {
        "tshark"
    };
    if let Ok(output) = Command::new(tshark_name)
        .args([
            "-r",
            all_path.to_str().unwrap(),
            "-T",
            "fields",
            "-e",
            "frame.number",
            "-e",
            "frame.len",
            "-e",
            "frame.comment",
        ])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "tshark failed: status={:?}, stderr={stderr}",
            output.status
        );
        let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 2, "unexpected tshark output: {stdout}");
        println!("tshark verified 2 frames:\n{stdout}");
    }

    let editcap_name = if cfg!(windows) {
        "editcap.exe"
    } else {
        "editcap"
    };
    let copy_path = export_dir.join("editcap-check.pcapng");
    if let Ok(output) = Command::new(editcap_name)
        .args([
            "-F",
            "pcapng",
            all_path.to_str().unwrap(),
            copy_path.to_str().unwrap(),
        ])
        .output()
    {
        assert!(
            output.status.success(),
            "editcap failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(copy_path.is_file());
    }
}
