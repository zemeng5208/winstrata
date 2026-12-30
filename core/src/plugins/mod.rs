//! 插件清单、权限、依赖和进程生命周期。
//!
//! 官方 25 个身份保留在目录中。第三方安装不能占用这些身份。
//! `strata.process`、`strata.services`、`strata.startup`、`strata.pulse`、`strata.health` 与 `strata.budget` 只在同目录存在对应程序时登记为已安装且默认禁用。
//! `strata.script` 只在同目录存在 `winstrata-strata-script` 时登记，并且在启用前保持禁用。
//! `strata.filter` 只在同目录存在 `winstrata-strata-filter` 时登记，并且在启用前保持禁用。
//! `strata.tag` 只在同目录存在 `winstrata-strata-tag` 时登记，并且在启用前保持禁用。
//! `strata.storage` 只在同目录存在 `winstrata-strata-storage` 时登记，并且在启用前保持禁用。
//! `strata.disk` 只在同目录存在 `winstrata-strata-disk` 时登记，并且在启用前保持禁用。
//! `strata.registry` 由计划 019 在进程内启动，没有包。
//! `strata.env` 由计划 020 在进程内启动，没有包。
//! `strata.trace` 由计划 021 在进程内启动，没有包。
//! 原生包和 Python、TypeScript、JavaScript 包都以独立进程运行。

mod activity;
mod apps;
mod budget;
mod budget_policy;
mod dependency;
mod disk;
mod env;
mod filter;
mod health;
mod language;
mod lifecycle;
mod mcp;
mod rescue;
mod net;
mod process;
mod pulse;
mod registry;
mod rules;
mod sandbox;
#[cfg(windows)]
pub use sandbox::ScriptChild;
mod security;
mod snapshot;
mod storage;
mod tag;
mod timeline;
mod trace;
mod trust;
pub(crate) use trust::TrustStorage;
mod update;

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Dependency, Event, EventTime, Id, Manifest, Permission,
    PluginFrame, PluginKind, PluginVersion, Record as EventRecord, SignedNanos, Source, Version,
};

use winstrata_strata_env::PLUGIN_ID as ENV_PLUGIN_ID;
use winstrata_strata_registry::PLUGIN_ID as REGISTRY_PLUGIN_ID;
use winstrata_strata_trace::PLUGIN_ID as TRACE_ID;

use crate::bus::{EventBus, Filter};
use crate::files;
use crate::network::{DEFAULT_PACKET_CAP, PacketLedger};
use crate::platform::Anchor;
use crate::schedule::SchedulerHandle;
use crate::scope::CollectionScope;

pub use activity::{
    ActivityProcess, ActivityProgram, ActivityRequest, ActivityRequests, DependencyPrograms,
    DiskMetricState, DiskPreview, DiskPulseSummary, DiskStorageSummary, DiskSummary,
    ResourcePreview, SharedActivity,
};
pub(crate) use activity::ActivitySessions;
pub use budget_policy::{BudgetEvaluation, BudgetLevel, BudgetUsage, PluginBudget};
pub use lifecycle::{FaultPhase, FaultPolicy, PluginLifecycleStatus};
pub use security::SecurityReading;
pub use language::LanguageRequirement;
pub use pulse::{PulseArchiveStatus, PulseFrame, pulse_frame, pulse_readings};
pub(crate) use pulse::{PendingPulse, SERIES as PULSE_SERIES};
use language::{Toolchain, entry_name, language_runtime, shim_beside, supported_runtime};
use process::{Live, native_command};

const MAX_INSTALLED: usize = 256;
const MAX_RUNNING: usize = 64;
const MAX_PACKAGE_FILES: usize = 16;
const MAX_PACKAGE_FILE: u64 = 64 * 1024;
const MAX_HISTORY_LINES: usize = 1024;
const PROCESS_PLUGIN: &str = "strata.process";
const PULSE_PLUGIN: &str = "strata.pulse";
const SCRIPT_PLUGIN: &str = "strata.script";
const SERVICES_PLUGIN: &str = "strata.services";
const STARTUP_PLUGIN: &str = "strata.startup";

// 清单与采集程序共同描述计划 018。宿主不通过第三方安装写入这个身份。
const PROCESS_MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.process","name":"StrataProcess","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["process.observe"],"permissions":["event.publish","storage.private"],"#,
    r#""dependencies":[],"events":["process.started","process.exited","process.thread.started","#,
    r#""process.thread.exited","process.module.loaded","process.module.unloaded","#,
    r#""process.service","process.unresolved"],"rescue":false}"#,
);

// 清单与采集程序共同描述计划 024。宿主不通过第三方安装写入这个身份。
const PULSE_MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.pulse","name":"StrataPulse","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["pulse.observe"],"permissions":["event.publish","storage.private"],"#,
    r#""dependencies":[],"events":["pulse.sample"],"rescue":false}"#,
);

// 清单与工作台程序共同描述计划 027。宿主不通过第三方安装写入这个身份。
const SCRIPT_MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.script","name":"StrataScript","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["script.workbench"],"permissions":["event.subscribe","event.publish","#,
    r#""storage.private","history.read"],"dependencies":[],"events":["script.started","#,
    r#""script.finished","script.faulted"],"rescue":false}"#,
);

// 计划 022 的服务与驱动观察。事件名沿用插件令牌，不含下划线。
const SERVICES_MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.services","name":"StrataServices","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["services.observe"],"permissions":["event.publish","storage.private"],"#,
    r#""dependencies":[],"events":["service.state","service.created","service.deleted","#,
    r#""service.started","service.stopped","service.start-type","service.config","#,
    r#""service.failure","service.permission","driver.state","driver.loaded","#,
    r#""driver.unloaded","driver.removed"],"rescue":false}"#,
);

// 计划 023 的启动项和计划任务观察。事件名沿用插件令牌，不含下划线。
const STARTUP_MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.startup","name":"StrataStartup","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["startup.observe"],"permissions":["event.publish","storage.private"],"#,
    r#""dependencies":[],"events":["startup.state","startup.added","startup.removed","#,
    r#""startup.changed","startup.enabled","startup.disabled","startup.permission","#,
    r#""task.state","task.added","task.removed","task.changed","task.enabled","#,
    r#""task.disabled","task.permission"],"rescue":false}"#,
);

#[derive(Debug)]
pub struct PluginError {
    code: &'static str,
    detail: String,
}

impl PluginError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub const fn code(&self) -> &'static str {
        self.code
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PluginError {}

impl From<io::Error> for PluginError {
    fn from(error: io::Error) -> Self {
        let code = match error.kind() {
            io::ErrorKind::NotFound => "not_found",
            io::ErrorKind::PermissionDenied => "permission_denied",
            io::ErrorKind::InvalidInput => "invalid_input",
            io::ErrorKind::InvalidData => "invalid_record",
            _ => "io",
        };
        Self::new(code, error.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfficialPlugin {
    pub id: &'static str,
    pub name: &'static str,
    pub plan: u16,
    pub batch: bool,
}

pub const OFFICIAL: &[OfficialPlugin] = &[
    OfficialPlugin {
        id: "strata.pulse",
        name: "StrataPulse",
        plan: 24,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.net",
        name: "StrataNet",
        plan: 31,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.trace",
        name: "StrataTrace",
        plan: 21,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.apps",
        name: "StrataApps",
        plan: 35,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.registry",
        name: "StrataRegistry",
        plan: 19,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.env",
        name: "StrataEnv",
        plan: 20,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.process",
        name: "StrataProcess",
        plan: 18,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.services",
        name: "StrataServices",
        plan: 22,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.startup",
        name: "StrataStartup",
        plan: 23,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.security",
        name: "StrataSecurity",
        plan: 37,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.snapshot",
        name: "StrataSnapshot",
        plan: 38,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.rules",
        name: "StrataRules",
        plan: 39,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.health",
        name: "StrataHealth",
        plan: 25,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.timeline",
        name: "StrataTimeline",
        plan: 41,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.budget",
        name: "StrataBudget",
        plan: 26,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.mcp",
        name: "StrataMCP",
        plan: 45,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.rescue",
        name: "StrataRescue",
        plan: 47,
        batch: false,
    },
    OfficialPlugin {
        id: "strata.filter",
        name: "StrataFilter",
        plan: 28,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.disk",
        name: "StrataDisk",
        plan: 32,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.script",
        name: "StrataScript",
        plan: 27,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.dependency",
        name: "StrataDependency",
        plan: 34,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.trust",
        name: "StrataTrust",
        plan: 33,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.update",
        name: "StrataUpdate",
        plan: 36,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.tag",
        name: "StrataTag",
        plan: 29,
        batch: true,
    },
    OfficialPlugin {
        id: "strata.storage",
        name: "StrataStorage",
        plan: 30,
        batch: true,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginReport {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub phase: String,
    pub enabled: bool,
    pub version: Option<PluginVersion>,
    pub pid: Option<u32>,
    pub grants: Vec<String>,
    pub pending: Vec<String>,
    pub pin: Option<PluginVersion>,
    pub availability: String,
    pub batch: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependencyStatus {
    pub id: String,
    pub required: PluginVersion,
    pub range: String,
    pub found: Option<PluginVersion>,
    pub status: String,
}

struct Installed {
    id: String,
    name: String,
    kind: PluginKind,
    version: PluginVersion,
    enabled: bool,
    pin: Option<PluginVersion>,
    grants: Vec<Permission>,
    pending: Vec<Permission>,
    loaded: bool,
    availability: String,
}

#[derive(Serialize, Deserialize)]
struct StoredRegistryKey {
    hive: String,
    subkey: String,
}

fn ready_availability() -> String {
    "ready".to_owned()
}

#[derive(Serialize, Deserialize)]
struct StoredHost {
    version: Version,
    entries: Vec<StoredEntry>,
    #[serde(default)]
    registry_enabled: bool,
    #[serde(default = "ready_availability")]
    registry_availability: String,
    #[serde(default)]
    registry_scope: Vec<StoredRegistryKey>,
    #[serde(default)]
    env_enabled: bool,
    #[serde(default = "ready_availability")]
    env_availability: String,
    #[serde(default)]
    env_scope: Vec<StoredRegistryKey>,
    #[serde(default)]
    trace_enabled: bool,
    #[serde(default = "ready_availability")]
    trace_availability: String,
    #[serde(default)]
    trace_scope: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredEntry {
    id: String,
    name: String,
    kind: String,
    version: PluginVersion,
    enabled: bool,
    #[serde(default)]
    pin: Option<PluginVersion>,
    grants: Vec<String>,
    pending: Vec<String>,
    loaded: bool,
    availability: String,
}

pub struct PluginHost {
    root: Anchor,
    runtime: PathBuf,
    user: String,
    epoch: String,
    packets: PacketLedger,
    packet_cap: usize,
    collection_scope: CollectionScope,
    trust_storage: TrustStorage,
    trust_job: Option<trust::Active>,
    dependency_sample: Option<Box<dependency::Active>>,
    persistence_sample: Option<Box<activity::PersistenceActive>>,
    apps_caller: Option<String>,
    activity_readers: activity::Readers,
    update_caller: Option<String>,
    security_caller: Option<String>,
    snapshot_caller: Option<String>,
    snapshot_sequence: u64,
    rules_caller: Option<String>,
    rules_sequence: u64,
    timeline_caller: Option<String>,
    timeline_sequence: u64,
    mcp_caller: Option<String>,
    mcp_sequence: u64,
    rescue_caller: Option<String>,
    rescue_sequence: u64,
    entries: Vec<Installed>,
    live: HashMap<String, Live>,
    dormant: HashMap<String, lifecycle::DormantPlugin>,
    faults: HashMap<String, lifecycle::FaultState>,
    budget_policy: budget_policy::PluginBudgetState,
    bus: Option<EventBus>,
    scheduler: Option<SchedulerHandle>,
    budget_paused: bool,
    budget_sequence: u64,
    budget_plugin: Option<String>,
    budget_cpu: Option<budget::CpuBase>,
    pending_budget: Option<budget::LimitUpdate>,
    starting: Vec<String>,
    languages: Option<Toolchain>,
    registry: Option<winstrata_strata_registry::Session>,
    registry_enabled: bool,
    registry_paused: bool,
    registry_availability: String,
    registry_epoch: u64,
    registry_scope: Vec<(String, String)>,
    environment: Option<winstrata_strata_env::Session>,
    env_enabled: bool,
    env_paused: bool,
    env_availability: String,
    env_epoch: u64,
    env_scope: Vec<(String, String)>,
    trace: Option<winstrata_strata_trace::Session>,
    trace_enabled: bool,
    trace_paused: bool,
    trace_availability: String,
    trace_epoch: u64,
    trace_scope: Vec<String>,
    trace_scope_implicit: bool,
}

impl Drop for PluginHost {
    fn drop(&mut self) {
        self.dormant.clear();
        let ids: Vec<String> = self.live.keys().cloned().collect();
        for id in ids {
            if let Some(live) = self.live.remove(&id) {
                if matches!(id.as_str(), PULSE_PLUGIN | PROCESS_PLUGIN | SERVICES_PLUGIN | STARTUP_PLUGIN | net::PLUGIN) {
                    // 按原有期限提交 Pulse 尾批、Net 累计量或采样检查点，再回收子进程。
                    Self::stop_live(live, "stop");
                } else {
                    live.finish();
                }
            }
            self.release_environment(&id);
        }
    }
}

impl PluginHost {
    pub(crate) fn open(
        dir: Anchor,
        runtime: &Path,
        user: &str,
        trust_storage: TrustStorage,
        activity_readers: activity::Readers,
    ) -> Result<Self, PluginError> {
        let runtime = fs::canonicalize(runtime).map_err(|error| {
            PluginError::new(
                "runtime_missing",
                format!("plugin runtime is not available: {error}"),
            )
        })?;
        if !runtime.is_file() {
            return Err(PluginError::new(
                "runtime_missing",
                "plugin runtime is not a file",
            ));
        }
        // 目录已经由调用方固定。再按路径打开会与现有共享模式冲突，Windows 返回占用错误。
        let epoch = crate::platform::fresh_id()?;
        let budget_policy = budget_policy::PluginBudgetState::load(&dir)?;
        let mut host = Self {
            root: dir,
            runtime,
            user: user.to_owned(),
            epoch,
            packets: PacketLedger::memory_only(),
            packet_cap: DEFAULT_PACKET_CAP,
            collection_scope: CollectionScope::default(),
            trust_storage,
            trust_job: None,
            dependency_sample: None,
            persistence_sample: None,
            apps_caller: None,
            activity_readers,
            update_caller: None,
            security_caller: None,
            snapshot_caller: None,
            snapshot_sequence: 0,
            rules_caller: None,
            rules_sequence: 0,
            timeline_caller: None,
            timeline_sequence: 0,
            mcp_caller: None,
            mcp_sequence: 0,
            rescue_caller: None,
            rescue_sequence: 0,
            entries: Vec::new(),
            live: HashMap::new(),
            dormant: HashMap::new(),
            faults: HashMap::new(),
            budget_policy,
            bus: None,
            scheduler: None,
            budget_paused: false,
            budget_sequence: 0,
            budget_plugin: None,
            budget_cpu: None,
            pending_budget: None,
            starting: Vec::new(),
            languages: None,
            registry: None,
            registry_enabled: false,
            registry_paused: false,
            registry_availability: ready_availability(),
            registry_epoch: 0,
            registry_scope: Vec::new(),
            environment: None,
            env_enabled: false,
            env_paused: false,
            env_availability: ready_availability(),
            env_epoch: 0,
            env_scope: Vec::new(),
            trace: None,
            trace_enabled: false,
            trace_paused: false,
            trace_availability: ready_availability(),
            trace_epoch: 0,
            trace_scope: Vec::new(),
            trace_scope_implicit: false,
        };
        host.read_entries()?;
        host.seed_process_collector()?;
        host.seed_script_workbench()?;
        host.seed_filter()?;
        host.seed_services_collector()?;
        host.seed_startup_collector()?;
        host.seed_pulse_collector()?;
        host.seed_health_collector()?;
        host.seed_budget_collector()?;
        host.seed_tag_collector()?;
        host.seed_storage_collector()?;
        host.seed_net_collector()?;
        host.seed_disk_collector()?;
        host.seed_builtin(trust::PLUGIN, trust::MANIFEST, trust::PROGRAM, "invalid trust manifest")?;
        host.seed_builtin(
            dependency::PLUGIN,
            dependency::MANIFEST,
            dependency::PROGRAM,
            "invalid dependency manifest",
        )?;
        host.seed_builtin(
            apps::PLUGIN,
            apps::MANIFEST,
            apps::PROGRAM,
            "invalid apps manifest",
        )?;
        host.seed_builtin(
            update::PLUGIN,
            update::MANIFEST,
            update::PROGRAM,
            "invalid update manifest",
        )?;
        host.seed_builtin(
            security::PLUGIN,
            security::MANIFEST,
            security::PROGRAM,
            "invalid security manifest",
        )?;
        host.seed_builtin(
            snapshot::PLUGIN,
            snapshot::MANIFEST,
            snapshot::PROGRAM,
            "invalid snapshot manifest",
        )?;
        host.seed_builtin(
            rules::PLUGIN,
            rules::MANIFEST,
            rules::PROGRAM,
            "invalid rules manifest",
        )?;
        host.seed_builtin(
            timeline::PLUGIN,
            timeline::MANIFEST,
            timeline::PROGRAM,
            "invalid timeline manifest",
        )?;
        host.seed_builtin(
            mcp::PLUGIN,
            mcp::MANIFEST,
            mcp::PROGRAM,
            "invalid mcp manifest",
        )?;
        host.seed_builtin(
            rescue::PLUGIN,
            rescue::MANIFEST,
            rescue::PROGRAM,
            "invalid rescue manifest",
        )?;
        Ok(host)
    }

    /// 更新网络与采集接口范围配置，仅在内存生效。
    pub fn set_collection_scope(&mut self, scope: CollectionScope) -> Result<(), PluginError> {
        scope.validate()?;
        self.cancel_trust_on_scope_change(&scope)?;
        if scope != self.collection_scope && self.pulse_archive_status().is_some_and(|s| s.active) {
            self.set_pulse_archive(false)?;
        }
        let resume_pulse = self.trust_storage.host_restricted
            && self.trust_storage.seal.is_none()
            && scope != self.collection_scope
            && self.live.get(PULSE_PLUGIN).is_some_and(|live| !live.paused);
        let resume_pulse = if resume_pulse {
            if self.pause(PULSE_PLUGIN).is_ok() {
                !scope.roots.is_empty()
            } else {
                let _ = self.finish_process(PULSE_PLUGIN, "stop", "ready");
                false
            }
        } else {
            false
        };
        if !self.trust_storage.host_restricted || scope != self.collection_scope {
            self.dormant.clear();
            self.activity_readers.clear();
            self.forget_dependencies()?;
            self.forget_persistence()?;
            self.forget_apps()?;
            self.forget_updates()?;
            self.forget_security()?;
            self.forget_snapshots()?;
            self.forget_rules()?;
            self.forget_timeline()?;
            self.forget_mcp()?;
            self.forget_rescue()?;
        }
        self.trust_storage.host_restricted = true;
        self.collection_scope = scope;
        if resume_pulse {
            self.resume(PULSE_PLUGIN)?;
        }
        Ok(())
    }

    /// 把原始报文与链路元数据暂存在宿主的内存账本中，不写入磁盘。
    pub fn stage_net_packet(
        &mut self,
        link_type: u16,
        protocol: &str,
        bytes: Vec<u8>,
    ) -> Result<u64, PluginError> {
        if bytes.is_empty() || bytes.len() > 65_536 || protocol.trim().is_empty() {
            return Err(PluginError::new(
                "invalid_input",
                "packet bytes or protocol token are invalid",
            ));
        }
        let class = net::packet_class(protocol);
        Ok(self
            .packets
            .stage_with_meta(class, link_type, unix_ns(), protocol, bytes))
    }

    /// 返回当前网络抓包账本的落盘策略、容量上限、已占字节、可标记报文数及淘汰计数。
    pub fn net_ledger_stats(&self) -> (crate::network::DiskPolicy, usize, usize, usize, u64) {
        (
            self.packets.policy(),
            self.packets.cap_bytes(),
            self.packets.retained_bytes(),
            self.packets.staged_count(),
            self.packets.discarded(),
        )
    }

    /// 把原始字节留在内存。这不会创建文件。
    pub fn stage_packet(&mut self, bytes: Vec<u8>) -> Result<u64, PluginError> {
        if bytes.is_empty() || bytes.len() > 65_536 {
            return Err(PluginError::new(
                "invalid_input",
                "packet bytes are empty or too large",
            ));
        }
        Ok(self
            .packets
            .stage(crate::network::PacketClass::Plain, bytes))
    }

    pub fn attach_bus(&mut self, bus: EventBus) {
        self.bus = Some(bus);
    }

    /// 只保存读取计数的句柄。丢弃句柄不会关闭调度器，也不改变任务队列。
    pub fn attach_scheduler(&mut self, scheduler: SchedulerHandle) {
        self.scheduler = Some(scheduler);
    }

    /// 绑定项目声明的解释器和 SDK。语言插件在绑定前不能安装。
    pub fn bind_languages(
        &mut self,
        python: &Path,
        node: &Path,
        sdk: &Path,
        requirement: &LanguageRequirement,
    ) -> Result<(), PluginError> {
        let shim = shim_beside(&self.runtime);
        self.languages = Some(Toolchain::bind(python, node, sdk, &shim, requirement)?);
        Ok(())
    }

    pub fn list(&self) -> Vec<PluginReport> {
        let mut reports: Vec<_> = OFFICIAL
            .iter()
            .map(|plugin| self.report_official(plugin))
            .collect();
        let mut extra: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| official(entry.id.as_str()).is_none())
            .map(|entry| self.report_entry(entry))
            .collect();
        extra.sort_by(|left, right| left.id.cmp(&right.id));
        reports.extend(extra);
        reports
    }

    pub fn report(&self, id: &str) -> Result<PluginReport, PluginError> {
        if let Some(plugin) = official(id) {
            return Ok(self.report_official(plugin));
        }
        let entry = self.entry(id)?;
        Ok(self.report_entry(entry))
    }

    pub fn install(&mut self, package: &Path) -> Result<PluginReport, PluginError> {
        let files = read_package(package)?;
        let manifest = manifest_from(&files)?;
        self.reject_install(&manifest)?;
        self.require_entry(&manifest, &files)?;
        if self.entries.len() >= MAX_INSTALLED {
            return Err(PluginError::new(
                "resource_limit",
                "installed plugin limit has been reached",
            ));
        }
        self.write_tree("packages", manifest.id.as_str(), &files)?;
        self.write_tree("recovery", manifest.id.as_str(), &files)?;
        self.ensure_dir("state", manifest.id.as_str())?;
        self.entries.push(Installed {
            id: manifest.id.as_str().to_owned(),
            name: manifest.name.as_str().to_owned(),
            kind: manifest.kind,
            version: manifest.plugin_version,
            enabled: false,
            pin: None,
            grants: manifest.permissions.clone(),
            pending: Vec::new(),
            loaded: false,
            availability: "ready".to_owned(),
        });
        self.save()?;
        self.audit(manifest.id.as_str(), "install", "ok", "installed")?;
        self.report(manifest.id.as_str())
    }

    pub fn load(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        self.absent(id)?;
        self.ensure_dependencies(id, false)?;
        let entry = self.entry_mut(id)?;
        entry.loaded = true;
        entry.availability = "ready".to_owned();
        self.save()?;
        self.audit(id, "load", "ok", "loaded")?;
        self.report(id)
    }

    /// 核对桌面可选的内置进程与其编译时清单。该检查不会安装、授权或启动插件。
    pub fn monitor_candidate(&self, id: &str) -> Result<PluginReport, PluginError> {
        // 进程内官方插件不写入 self.entries，单独核对现有授权与待决权限。
        match id {
            REGISTRY_PLUGIN_ID => {
                let report = self.report_registry();
                if !report.pending.is_empty() || report.grants.is_empty() {
                    return Err(PluginError::new(
                        "permission_denied",
                        "existing permissions do not match",
                    ));
                }
                return Ok(report);
            }
            ENV_PLUGIN_ID => {
                let report = self.report_environment();
                if !report.pending.is_empty() || report.grants.is_empty() {
                    return Err(PluginError::new(
                        "permission_denied",
                        "existing permissions do not match",
                    ));
                }
                return Ok(report);
            }
            TRACE_ID => {
                let report = self.report_trace();
                if !report.pending.is_empty() || report.grants.is_empty() {
                    return Err(PluginError::new(
                        "permission_denied",
                        "existing permissions do not match",
                    ));
                }
                return Ok(report);
            }
            _ => {}
        }
        let (manifest, binary) = match id {
            PROCESS_PLUGIN => (
                PROCESS_MANIFEST,
                collector_beside(&self.runtime, "winstrata-strata-process"),
            ),
            SERVICES_PLUGIN => (
                SERVICES_MANIFEST,
                collector_beside(&self.runtime, "winstrata-strata-services"),
            ),
            STARTUP_PLUGIN => (
                STARTUP_MANIFEST,
                collector_beside(&self.runtime, "winstrata-strata-startup"),
            ),
            apps::PLUGIN => (apps::MANIFEST, collector_beside(&self.runtime, apps::PROGRAM)),
            security::PLUGIN => (security::MANIFEST, collector_beside(&self.runtime, security::PROGRAM)),
            dependency::PLUGIN => (
                dependency::MANIFEST,
                collector_beside(&self.runtime, dependency::PROGRAM),
            ),
            PULSE_PLUGIN => (PULSE_MANIFEST, pulse_beside(&self.runtime)),
            health::PLUGIN => (health::MANIFEST, health::beside(&self.runtime)),
            budget::PLUGIN => (budget::MANIFEST, budget::beside(&self.runtime)),
            disk::PLUGIN => (disk::MANIFEST, disk::beside(&self.runtime)),
            net::PLUGIN => (net::MANIFEST, net::beside(&self.runtime)),
            filter::PLUGIN => (
                winstrata_strata_filter::MANIFEST,
                filter::beside(&self.runtime),
            ),
            SCRIPT_PLUGIN => (
                SCRIPT_MANIFEST,
                collector_beside(&self.runtime, "winstrata-strata-script"),
            ),
            tag::PLUGIN => (tag::MANIFEST, tag::beside(&self.runtime)),
            storage::PLUGIN => (storage::MANIFEST, storage::beside(&self.runtime)),
            trust::PLUGIN => (
                trust::MANIFEST,
                collector_beside(&self.runtime, trust::PROGRAM),
            ),
            update::PLUGIN => (
                update::MANIFEST,
                collector_beside(&self.runtime, update::PROGRAM),
            ),
            snapshot::PLUGIN => (
                snapshot::MANIFEST,
                collector_beside(&self.runtime, snapshot::PROGRAM),
            ),
            rules::PLUGIN => (
                rules::MANIFEST,
                collector_beside(&self.runtime, rules::PROGRAM),
            ),
            timeline::PLUGIN => (
                timeline::MANIFEST,
                collector_beside(&self.runtime, timeline::PROGRAM),
            ),
            mcp::PLUGIN => (
                mcp::MANIFEST,
                collector_beside(&self.runtime, mcp::PROGRAM),
            ),
            _ => {
                return Err(PluginError::new(
                    "builtin_closed",
                    "not a selectable monitor",
                ));
            }
        };
        let expected = Manifest::from_json(manifest).map_err(manifest_error)?;
        let entry = self.entry(id)?;
        if entry.kind != PluginKind::Builtin
            || entry.name != expected.name.as_str()
            || entry.version != expected.plugin_version
            || self.manifest_file(id)? != expected
        {
            return Err(PluginError::new(
                "invalid_manifest",
                "builtin identity changed",
            ));
        }
        if binary.is_none() {
            return Err(PluginError::new(
                "implementation_absent",
                "monitor binary is missing",
            ));
        }
        if !entry.pending.is_empty()
            || entry.grants.len() != expected.permissions.len()
            || expected
                .permissions
                .iter()
                .any(|p| !entry.grants.contains(p))
        {
            return Err(PluginError::new(
                "permission_denied",
                "existing permissions do not match",
            ));
        }
        self.report(id)
    }

    /// 保存当前工作区的内置监控选择。仅校验已有权限，不授权、不启动，且不干扰其它运行实例。
    pub fn set_monitor_enabled(
        &mut self,
        reviewed: &PluginReport,
        enabled: bool,
    ) -> Result<PluginReport, PluginError> {
        let id = reviewed.id.as_str();
        if matches!(id, REGISTRY_PLUGIN_ID | ENV_PLUGIN_ID | TRACE_ID) {
            let running = match id {
                REGISTRY_PLUGIN_ID => self.registry.is_some(),
                ENV_PLUGIN_ID => self.environment.is_some(),
                TRACE_ID => self.trace.is_some(),
                _ => unreachable!(),
            };
            if running || reviewed.enabled == enabled || self.monitor_candidate(id)? != *reviewed {
                return Err(PluginError::new("rejected", "monitor selection is stale"));
            }
            let action = if enabled { "enable" } else { "disable" };
            self.audit(id, action, "requested", "stopped")?;
            let (prev_enabled, prev_availability) = match id {
                REGISTRY_PLUGIN_ID => {
                    let prev = (self.registry_enabled, self.registry_availability.clone());
                    self.registry_enabled = enabled;
                    self.registry_availability = ready_availability();
                    prev
                }
                ENV_PLUGIN_ID => {
                    let prev = (self.env_enabled, self.env_availability.clone());
                    self.env_enabled = enabled;
                    self.env_availability = ready_availability();
                    prev
                }
                TRACE_ID => {
                    let prev = (self.trace_enabled, self.trace_availability.clone());
                    self.trace_enabled = enabled;
                    self.trace_availability = ready_availability();
                    prev
                }
                _ => unreachable!(),
            };
            if let Err(error) = self.save() {
                match id {
                    REGISTRY_PLUGIN_ID => {
                        self.registry_enabled = prev_enabled;
                        self.registry_availability = prev_availability;
                    }
                    ENV_PLUGIN_ID => {
                        self.env_enabled = prev_enabled;
                        self.env_availability = prev_availability;
                    }
                    TRACE_ID => {
                        self.trace_enabled = prev_enabled;
                        self.trace_availability = prev_availability;
                    }
                    _ => unreachable!(),
                }
                let _ = self.audit(id, action, "error", error.code());
                return Err(error);
            }
            self.audit(
                id,
                action,
                "ok",
                if enabled { "stopped" } else { "disabled" },
            )?;
            return self.report(id);
        }
        if self.live.contains_key(id)
            || reviewed.enabled == enabled
            || self.monitor_candidate(id)? != *reviewed
        {
            return Err(PluginError::new("rejected", "monitor selection is stale"));
        }
        let action = if enabled { "enable" } else { "disable" };
        self.audit(id, action, "requested", "stopped")?;
        let entry = self.entry_mut(id)?;
        let loaded = entry.loaded;
        let availability = entry.availability.clone();
        entry.enabled = enabled;
        entry.loaded = false;
        entry.availability = ready_availability();
        if let Err(error) = self.save() {
            let entry = self.entry_mut(id)?;
            entry.enabled = !enabled;
            entry.loaded = loaded;
            entry.availability = availability;
            let _ = self.audit(id, action, "error", error.code());
            return Err(error);
        }
        self.audit(
            id,
            action,
            "ok",
            if enabled { "stopped" } else { "disabled" },
        )?;
        self.report(id)
    }

    pub fn enable(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.enable_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.enable_environment();
        }
        if id == TRACE_ID {
            return self.enable_trace();
        }
        self.absent(id)?;
        {
            let entry = self.entry_mut(id)?;
            entry.enabled = true;
        }
        self.save()?;
        match self.start(id) {
            Ok(report) => {
                self.audit(id, "enable", "ok", "running")?;
                Ok(report)
            }
            Err(error) => {
                let _ = self.audit(id, "enable", "error", error.code());
                Err(error)
            }
        }
    }

    /// 安全热重载单个已启用、处于运行或暂停状态且通过清单校验的官方插件，不影响兄弟插件进程、总线或授权范围。
    pub fn reload(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        let reviewed = self.monitor_candidate(id)?;
        if !reviewed.enabled {
            return Err(PluginError::new("rejected", "plugin is not enabled"));
        }
        let active = match id {
            REGISTRY_PLUGIN_ID => self.registry.is_some(),
            ENV_PLUGIN_ID => self.environment.is_some(),
            TRACE_ID => self.trace.is_some(),
            _ => self.live.contains_key(id),
        };
        if !active {
            return Err(PluginError::new(
                "rejected",
                "plugin is not running or paused",
            ));
        }
        if matches!(id, REGISTRY_PLUGIN_ID | ENV_PLUGIN_ID | TRACE_ID) {
            let started = match id {
                REGISTRY_PLUGIN_ID => {
                    if let Some(mut session) = self.registry.take() {
                        session.stop();
                    }
                    self.registry_paused = false;
                    self.start_registry()
                }
                ENV_PLUGIN_ID => {
                    if let Some(mut session) = self.environment.take() {
                        session.stop();
                    }
                    self.env_paused = false;
                    self.start_environment()
                }
                TRACE_ID => {
                    if let Some(mut session) = self.trace.take() {
                        session.stop();
                    }
                    self.trace_paused = false;
                    self.start_trace_with_fallback()
                }
                _ => unreachable!(),
            };
            return match started {
                Ok(report) => {
                    self.audit(id, "reload", "ok", &report.phase)?;
                    Ok(report)
                }
                Err(error) => {
                    let _ = self.audit(id, "reload", "error", error.code());
                    Err(error)
                }
            };
        }
        let view_only = self.live.get(id).is_some_and(|live| live.view_only);
        self.finish_process(id, "stop", "ready")?;
        self.monitor_candidate(id)?;
        match self.start_mode(id, view_only) {
            Ok(report) => {
                self.audit(id, "reload", "ok", &report.phase)?;
                Ok(report)
            }
            Err(error) => {
                let _ = self.audit(id, "reload", "error", error.code());
                Err(error)
            }
        }
    }

    fn start_trace_with_fallback(&mut self) -> Result<PluginReport, PluginError> {
        if !self.trace_enabled
            || !self.trace_scope.is_empty()
            || self.collection_scope.roots.is_empty()
        {
            return self.start_trace();
        }
        let validated = trace_fallback_scope(&self.collection_scope.roots)?;
        self.trace_scope = validated;
        self.trace_scope_implicit = true;
        let result = self.start_trace();
        self.trace_scope.clear();
        self.trace_scope_implicit = false;
        result
    }

    pub fn start(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        self.start_mode(id, false)
    }

    /// 桌面明确选择的实时来源。只传递运行状态，不打开后台采集器的文件。
    pub fn start_activity_view(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if !matches!(id, PROCESS_PLUGIN | SERVICES_PLUGIN | STARTUP_PLUGIN | apps::PLUGIN) {
            return Err(PluginError::new("rejected", "not an activity provider"));
        }
        self.monitor_candidate(id)?;
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !self.trust_storage.host_restricted || !saved.complete
            || !saved.opted_in.iter().any(|item| item == id)
            || scope != self.collection_scope || scope != saved.scope || scope.roots.is_empty()
            || (matches!(id, PROCESS_PLUGIN | apps::PLUGIN) && !scope.watches_processes())
        {
            return Err(PluginError::new("permission_denied", "activity needs an authorized scope"));
        }
        self.start_mode(id, true)
    }

    fn start_mode(&mut self, id: &str, view_only: bool) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.start_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.start_environment();
        }
        if id == TRACE_ID {
            return self.start_trace_with_fallback();
        }
        self.absent(id)?;
        if let Some(process) = self.live.get(id) {
            if process.view_only != view_only {
                return Err(PluginError::new("busy", "a different collection mode is already active"));
            }
            return self.report(id);
        }
        if !self.entry(id)?.enabled {
            self.dormant.remove(id);
            return Err(PluginError::new("disabled", "plugin is disabled"));
        }
        if self.starting.iter().any(|item| item == id) {
            return Err(PluginError::new(
                "dependency_cycle",
                "plugin dependencies cycle",
            ));
        }
        self.starting.push(id.to_owned());
        let started = self.start_unlocked(id, view_only);
        self.starting.pop();
        started?;
        self.report(id)
    }

    pub fn pause(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.pause_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.pause_environment();
        }
        if id == TRACE_ID {
            return self.pause_trace();
        }
        self.confirm_transition(id, "pause")?;
        self.invalidate_activity(id);
        if id == trust::PLUGIN { self.trust_job = None; }
        self.detach_dependency_caller(id);
        self.detach_persistence_provider(id);
        self.detach_apps_caller(id);
        self.detach_update_caller(id);
        self.detach_security_caller(id);
        self.detach_snapshot_caller(id);
        self.detach_rules_caller(id);
        self.detach_timeline_caller(id);
        self.detach_mcp_caller(id);
        self.detach_rescue_caller(id);
        self.drop_subscriptions(id);
        if let Some(live) = self.live.get_mut(id) {
            live.paused = true;
        }
        self.audit(id, "pause", "ok", "paused")?;
        self.report(id)
    }

    pub fn resume(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.resume_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.resume_environment();
        }
        if id == TRACE_ID {
            return self.resume_trace();
        }
        self.confirm_transition(id, "resume")?;
        self.invalidate_activity(id);
        self.subscribe(id)?;
        if let Some(live) = self.live.get_mut(id) {
            live.paused = false;
        }
        self.audit(id, "resume", "ok", "running")?;
        self.report(id)
    }

    pub fn stop(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.stop_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.stop_environment();
        }
        if id == TRACE_ID {
            return self.stop_trace();
        }
        self.finish_process(id, "stop", "ready")?;
        self.audit(id, "stop", "ok", "stopped")?;
        self.report(id)
    }

    pub fn disable(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return self.disable_registry();
        }
        if id == ENV_PLUGIN_ID {
            return self.disable_environment();
        }
        if id == TRACE_ID {
            return self.disable_trace();
        }
        self.absent(id)?;
        self.dormant.remove(id);
        self.budget_policy.clear_runtime(id);
        if self.live.contains_key(id) {
            self.finish_process(id, "disable", "ready")?;
        }
        let entry = self.entry_mut(id)?;
        entry.enabled = false;
        entry.loaded = false;
        entry.availability = "ready".to_owned();
        self.save()?;
        self.audit(id, "disable", "ok", "disabled")?;
        self.report(id)
    }

    pub fn update(&mut self, id: &str, package: &Path) -> Result<PluginReport, PluginError> {
        self.absent(id)?;
        let files = read_package(package)?;
        let manifest = manifest_from(&files)?;
        self.require_entry(&manifest, &files)?;
        self.prepare_update(id, &manifest)?;
        self.write_tree("staging", id, &files)?;
        if self.live.contains_key(id) {
            match self.probe_staged(&manifest) {
                Ok(candidate) => {
                    self.invalidate_activity(id);
                    self.detach_dependency_caller(id);
                    self.detach_persistence_provider(id);
                    self.detach_apps_caller(id);
                    self.detach_update_caller(id);
                    self.detach_security_caller(id);
                    self.detach_snapshot_caller(id);
                    self.detach_rules_caller(id);
                    self.detach_timeline_caller(id);
                    self.detach_mcp_caller(id);
                    self.detach_rescue_caller(id);
                    let old = self.live.remove(id).expect("running plugin");
                    let code = Self::stop_live(old, "stop");
                    if code != 0 {
                        candidate.finish();
                        let _ = self.remove_tree("staging", id);
                        let _ = self.audit(id, "update", "error", "unhealthy");
                        return Err(PluginError::new(
                            "unhealthy",
                            format!("previous plugin exited with status {code}"),
                        ));
                    }
                    if let Err(error) = self.write_tree("packages", id, &files) {
                        candidate.finish();
                        let _ = self.restore_package(id);
                        let _ = self.remove_tree("staging", id);
                        return Err(error);
                    }
                    let _ = self.write_tree("recovery", id, &files);
                    if let Err(error) = self.adopt(id, &manifest, candidate) {
                        let _ = self.remove_tree("staging", id);
                        return Err(error);
                    }
                }
                Err(error) => {
                    let _ = self.remove_tree("staging", id);
                    let _ = self.audit(id, "update", "error", error.code());
                    return Err(error);
                }
            }
        } else {
            self.write_tree("packages", id, &files)?;
            self.write_tree("recovery", id, &files)?;
            self.apply_manifest(id, &manifest)?;
        }
        let _ = self.remove_tree("staging", id);
        self.audit(id, "update", "ok", &manifest.plugin_version.to_string())?;
        self.report(id)
    }

    pub fn fault(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        self.running(id)?;
        let live = self.live.remove(id).expect("running plugin");
        self.invalidate_activity(id);
        let code = Self::stop_live(live, "fault");
        if id == trust::PLUGIN { self.trust_job = None; }
        self.detach_dependency_caller(id);
        self.detach_persistence_provider(id);
        self.detach_apps_caller(id);
        self.detach_update_caller(id);
        self.detach_security_caller(id);
        self.detach_snapshot_caller(id);
        self.detach_rules_caller(id);
        self.detach_timeline_caller(id);
        self.detach_mcp_caller(id);
        self.detach_rescue_caller(id);
        self.entry_mut(id)?.availability = "faulted".to_owned();
        self.save()?;
        self.audit(id, "fault", "ok", &format!("exit={code}"))?;
        if code != 7 {
            return Err(PluginError::new(
                "unhealthy",
                format!("plugin fault exited with status {code}"),
            ));
        }
        self.report(id)
    }

    pub fn ping(&mut self, id: &str) -> Result<(u32, PluginVersion), PluginError> {
        let reply = self.roundtrip(id, "ping")?;
        let (pid, version) = self
            .live
            .get(id)
            .map(|live| (live.pid(), live.version))
            .ok_or_else(|| PluginError::new("not_running", "plugin is not running"))?;
        if reply.ok == Some(true) && reply.pid == Some(pid) && reply.plugin_version == Some(version)
        {
            Ok((pid, version))
        } else {
            Err(PluginError::new(
                "untrusted_peer",
                "plugin process identity did not match the host",
            ))
        }
    }

    pub fn pin(&mut self, id: &str, version: PluginVersion) -> Result<(), PluginError> {
        self.absent(id)?;
        let entry = self.entry_mut(id)?;
        if entry.version != version {
            return Err(PluginError::new(
                "pinned",
                "pin must match the installed version",
            ));
        }
        entry.pin = Some(version);
        self.save()?;
        self.audit(id, "pin", "ok", &version.to_string())?;
        Ok(())
    }

    pub fn unpin(&mut self, id: &str) -> Result<(), PluginError> {
        self.absent(id)?;
        self.entry_mut(id)?.pin = None;
        self.save()?;
        self.audit(id, "unpin", "ok", "unpinned")?;
        Ok(())
    }

    pub fn grant(&mut self, id: &str, permission: &str) -> Result<(), PluginError> {
        self.absent(id)?;
        let permission = Permission::parse(permission).map_err(|_| {
            PluginError::new("undeclared_permission", "permission is not recognized")
        })?;
        let entry = self.entry_mut(id)?;
        if !entry.pending.contains(&permission) {
            return Err(PluginError::new(
                "undeclared_permission",
                "permission was not requested by the installed manifest",
            ));
        }
        entry.pending.retain(|item| *item != permission);
        if !entry.grants.contains(&permission) {
            entry.grants.push(permission);
        }
        self.invalidate_activity(id);
        self.save()?;
        self.audit(id, "grant", "ok", permission.as_str())?;
        Ok(())
    }

    pub fn revoke(&mut self, id: &str, permission: &str) -> Result<(), PluginError> {
        self.absent(id)?;
        let permission = Permission::parse(permission).map_err(|_| {
            PluginError::new("undeclared_permission", "permission is not recognized")
        })?;
        if self.trust_storage.host_restricted
            && self.trust_storage.seal.is_none()
            && self.live.contains_key(PULSE_PLUGIN)
            && id == PULSE_PLUGIN
            && self.granted(id, permission)
        {
            let _ = self.finish_process(id, "stop", "ready");
        }
        if id == PULSE_PLUGIN && self.granted(id, permission)
            && self.pulse_archive_status().is_some_and(|s| s.active)
        {
            self.set_pulse_archive(false)?;
        }
        {
            let entry = self.entry_mut(id)?;
            if !entry.grants.contains(&permission) {
                return Err(PluginError::new(
                    "permission_denied",
                    "permission is not granted",
                ));
            }
            entry.grants.retain(|item| *item != permission);
        }
        self.invalidate_activity(id);
        let declared = self
            .manifest_file(id)
            .ok()
            .is_some_and(|manifest| manifest.permissions.contains(&permission));
        if declared {
            let entry = self.entry_mut(id)?;
            if !entry.pending.contains(&permission) {
                entry.pending.push(permission);
            }
        }
        self.save()?;
        if permission == Permission::EventSubscribe {
            self.dormant.remove(id);
            self.drop_subscriptions(id);
        }
        if (matches!(permission, Permission::HistoryRead | Permission::PluginCall)
            && (id == dependency::PLUGIN || self.owns_dependency_sample(id)))
            || (id == PROCESS_PLUGIN && self.has_shared_dependencies())
            || (id == SERVICES_PLUGIN && self.dependency_uses_services())
            || (id == STARTUP_PLUGIN && self.dependency_uses_startup())
        {
            self.forget_dependencies()?;
        }
        if (matches!(permission, Permission::HistoryRead | Permission::StoragePrivate)
            && id == security::PLUGIN)
            || (id == SERVICES_PLUGIN && self.persistence_uses_services())
            || (id == STARTUP_PLUGIN && self.persistence_uses_startup())
        {
            self.forget_persistence()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == apps::PLUGIN || self.owns_apps_caller(id))
        {
            self.forget_apps()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == update::PLUGIN || self.owns_update_caller(id))
        {
            self.forget_updates()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == security::PLUGIN || self.owns_security_caller(id))
        {
            self.forget_security()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == snapshot::PLUGIN || self.owns_snapshot_caller(id))
        {
            self.forget_snapshots()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == rules::PLUGIN || self.owns_rules_caller(id))
        {
            self.forget_rules()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == timeline::PLUGIN || self.owns_timeline_caller(id))
        {
            self.forget_timeline()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == mcp::PLUGIN || self.owns_mcp_caller(id))
        {
            self.forget_mcp()?;
        }
        if matches!(
            permission,
            Permission::HistoryRead | Permission::PluginCall | Permission::StoragePrivate
        ) && (id == rescue::PLUGIN || self.owns_rescue_caller(id))
        {
            self.forget_rescue()?;
        }
        self.audit(id, "revoke", "ok", permission.as_str())?;
        Ok(())
    }

    pub fn uninstall(&mut self, id: &str) -> Result<(), PluginError> {
        if official(id).is_some() {
            return Err(PluginError::new(
                "builtin_retained",
                "built-in plugins stay installed",
            ));
        }
        if self.entry(id).is_err() {
            return Err(PluginError::new("not_installed", "plugin is not installed"));
        }
        if self.live.contains_key(id) {
            self.finish_process(id, "stop", "ready")?;
        }
        self.dormant.remove(id);
        self.faults.remove(id);
        self.budget_policy.remove_uninstalled(&self.root, id)?;
        self.remove_tree("packages", id)?;
        self.remove_tree("recovery", id)?;
        self.remove_tree("state", id)?;
        self.remove_tree("staging", id)?;
        self.entries.retain(|entry| entry.id != id);
        self.save()?;
        self.audit(id, "uninstall", "ok", "uninstalled")?;
        Ok(())
    }

    pub fn recover(&mut self, id: &str) -> Result<PluginReport, PluginError> {
        self.absent(id)?;
        let live_ok = self.manifest_file(id).is_ok();
        if live_ok && self.entry(id)?.availability != "faulted" {
            return self.report(id);
        }
        let files = self.read_tree("recovery", id).map_err(|_| {
            PluginError::new(
                "dependency_unrecoverable",
                "no healthy package copy is available",
            )
        })?;
        let manifest = manifest_from(&files).map_err(|_| {
            PluginError::new(
                "dependency_unrecoverable",
                "the saved package copy is not valid",
            )
        })?;
        if manifest.id.as_str() != id {
            return Err(PluginError::new(
                "dependency_unrecoverable",
                "the saved package copy is a different plugin",
            ));
        }
        self.write_tree("packages", id, &files)?;
        {
            let entry = self.entry_mut(id)?;
            entry.availability = "ready".to_owned();
            entry.version = manifest.plugin_version;
            entry.name = manifest.name.as_str().to_owned();
        }
        self.save()?;
        if self.entry(id)?.enabled {
            self.start(id)?;
        }
        self.audit(id, "recover", "ok", "restored")?;
        self.report(id)
    }

    pub fn call(
        &mut self,
        id: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if capability == "filter.apply" {
            return self.filter_call(id, payload);
        }
        if self.dormant.contains_key(id) {
            self.wake_plugin(id)?;
        }
        self.running(id)?;
        let provider = self.resolve_provider(id, capability)?;
        if provider == tag::PLUGIN && capability == "tag.apply" {
            let (actor, actor_id) = tag::actor_for(id, &self.user);
            return self.tag_apply(actor, &actor_id, payload);
        }
        if provider == tag::PLUGIN && capability == "tag.policy" {
            let (actor, actor_id) = tag::actor_for(id, &self.user);
            return self.tag_policy(actor, &actor_id, payload);
        }
        if provider == net::PLUGIN {
            return self.net_call(capability, payload);
        }
        if provider == disk::PLUGIN {
            return self.disk_call(capability, payload);
        }
        if provider == dependency::PLUGIN {
            if payload.starts_with("services-v1/") || payload.starts_with("startup-v1/") {
                return Err(PluginError::new("permission_denied", "host-only dependency transfer"));
            }
            return self.inspect_dependencies(id, payload);
        }
        if provider == apps::PLUGIN {
            return self.apps_call(id, capability, payload);
        }
        if provider == update::PLUGIN {
            return self.update_call(id, capability, payload);
        }
        if provider == security::PLUGIN {
            if payload.starts_with("persistence-v1/") {
                return Err(PluginError::new("permission_denied", "host-only persistence transfer"));
            }
            return self.security_call(id, capability, payload);
        }
        if provider == snapshot::PLUGIN {
            return self.snapshot_call(id, capability, payload);
        }
        if provider == rules::PLUGIN {
            return self.rules_call(id, capability, payload);
        }
        if provider == timeline::PLUGIN {
            return self.timeline_call(id, capability, payload);
        }
        if provider == mcp::PLUGIN {
            return self.mcp_call(id, capability, payload);
        }
        if provider == rescue::PLUGIN {
            return self.rescue_call(id, capability, payload);
        }
        if provider == trust::PLUGIN {
            return self.trust_call(id, payload);
        }
        let mut frame = PluginFrame::request("invoke");
        frame.capability = Some(capability.to_owned());
        frame.payload = Some(self.invoke_payload(&provider, capability, payload)?);
        let reply = self.exchange(&provider, &frame)?;
        if reply.pid != Some(self.live.get(&provider).map(Live::pid).unwrap_or(0)) {
            return Err(PluginError::new(
                "untrusted_peer",
                "plugin process identity did not match the host",
            ));
        }
        if reply.ok != Some(true) {
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                reply
                    .detail
                    .unwrap_or_else(|| "plugin rejected the call".to_owned()),
            ));
        }
        let detail = reply
            .detail
            .ok_or_else(|| PluginError::new("invalid_record", "plugin returned no result"))?;
        if provider == budget::PLUGIN && capability == "budget.regulate" {
            self.apply_budget(&detail)?;
        }
        if provider == SCRIPT_PLUGIN && capability == "script.workbench" {
            if let Some(done) = self.forward_script_tag(&detail)? {
                return Ok(done);
            }
            if let Some(done) = self.forward_script_storage(&detail)? {
                return Ok(done);
            }
        }
        Ok(detail)
    }

    pub fn read_private(&mut self, id: &str, name: &str) -> Result<String, PluginError> {
        self.running(id)?;
        self.require_grant(id, Permission::StoragePrivate)?;
        let mut frame = PluginFrame::request("read_state");
        frame.name = Some(name.to_owned());
        let reply = self.exchange(id, &frame)?;
        if reply.ok != Some(true) {
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                reply
                    .detail
                    .unwrap_or_else(|| "plugin rejected the read".to_owned()),
            ));
        }
        reply
            .detail
            .ok_or_else(|| PluginError::new("missing", "plugin file is absent"))
    }

    pub fn emit(&mut self, id: &str, event_type: &str) -> Result<Event, PluginError> {
        self.running(id)?;
        if self.budget_policy.is_paused(id) {
            return Err(PluginError::new(
                "budget_paused",
                "per-plugin resource budget has paused publication",
            ));
        }
        if self.budget_paused {
            return Err(PluginError::new(
                "budget_paused",
                "resource budget has paused publication",
            ));
        }
        self.require_grant(id, Permission::EventPublish)?;
        let manifest = self.manifest_file(id)?;
        if !manifest
            .events
            .iter()
            .any(|item| item.as_str() == event_type)
        {
            return Err(PluginError::new(
                "undeclared_permission",
                "event type is not declared",
            ));
        }
        let mut frame = PluginFrame::request("emit");
        frame.event_type = Some(event_type.to_owned());
        let reply = self.exchange(id, &frame)?;
        let pid = self.live.get(id).map(Live::pid).unwrap_or(0);
        if reply.ok != Some(true) || reply.pid != Some(pid) {
            return Err(PluginError::new(
                "untrusted_peer",
                "plugin process identity did not match the host",
            ));
        }
        let bus = self
            .bus
            .clone()
            .ok_or_else(|| PluginError::new("bus_unavailable", "plugin host has no event bus"))?;
        let sequence = {
            let live = self.live.get_mut(id).expect("running plugin");
            live.sequence += 1;
            live.sequence
        };
        let event = plugin_event(&self.epoch, id, sequence, event_type, pid)?;
        bus.publish(event.clone())
            .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        Ok(event)
    }

    pub fn poll(&mut self, id: &str) -> Result<Vec<std::sync::Arc<Event>>, PluginError> {
        if self.dormant.contains_key(id) {
            self.wake_plugin(id)?;
        }
        self.running(id)?;
        self.require_grant(id, Permission::EventSubscribe)?;
        let live = self.live.get(id).expect("running plugin");
        let mut events = Vec::new();
        for subscription in &live.subscriptions {
            events.extend(
                subscription
                    .recv_batch(64, std::time::Duration::from_millis(1))
                    .map_err(|error| PluginError::new(error.code(), error.detail()))?,
            );
        }
        Ok(events)
    }

    pub fn dependencies(&self, id: &str) -> Result<Vec<DependencyStatus>, PluginError> {
        self.absent(id)?;
        let manifest = self.manifest_file(id)?;
        Ok(manifest
            .dependencies
            .iter()
            .map(|dependency| self.dependency_status(dependency))
            .collect())
    }

    pub fn history(&self, id: &str) -> Result<Vec<String>, PluginError> {
        let path = self.history_path(id)?;
        match fs::read_to_string(&path) {
            Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn enable_batch(&mut self) -> Result<Vec<String>, PluginError> {
        let ids: Vec<String> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.enabled && batch_allowed(&entry.id) && !self.live.contains_key(&entry.id)
            })
            .map(|entry| entry.id.clone())
            .collect();
        let mut started = Vec::new();
        for id in ids {
            self.start(&id)?;
            started.push(id);
        }
        if self.registry_enabled && self.registry.is_none() && self.registry_availability == "ready"
        {
            self.start_registry()?;
            started.push(REGISTRY_PLUGIN_ID.to_owned());
        }
        if self.env_enabled && self.environment.is_none() && self.env_availability == "ready" {
            self.start_environment()?;
            started.push(ENV_PLUGIN_ID.to_owned());
        }
        if self.trace_enabled && self.trace.is_none() && self.trace_availability == "ready" {
            self.start_trace()?;
            started.push(TRACE_ID.to_owned());
        }
        Ok(started)
    }

    pub fn subscriber_count(&self) -> usize {
        self.bus
            .as_ref()
            .map(|bus| bus.stats().subscribers)
            .unwrap_or(0)
    }

    /// Put an enabled, idle child-process plugin to sleep without dropping its
    /// `EventBus` subscriptions or buffered events.
    pub fn sleep_plugin(&mut self, id: &str) -> Result<PluginLifecycleStatus, PluginError> {
        self.absent(id)?;
        if self.dormant.contains_key(id) {
            return self.lifecycle_status(id);
        }
        let manifest = self.manifest_file(id)?;
        if let Err(code) = lifecycle::check_sleep_eligible(id, manifest.rescue) {
            return Err(PluginError::new(
                code,
                "plugin is excluded from on-demand sleep",
            ));
        }
        if !self.entry(id)?.enabled {
            return Err(PluginError::new("disabled", "plugin is disabled"));
        }
        if self.plugin_busy_for_sleep(id) {
            return Err(PluginError::new(
                "busy",
                "plugin has active sessions or pending writes",
            ));
        }
        let Some(live_pid) = self.live.get(id).map(Live::pid) else {
            return Err(PluginError::new("not_running", "plugin is not running"));
        };
        if id == PULSE_PLUGIN && self.pulse_buffer_busy(live_pid) {
            return Err(PluginError::new(
                "busy",
                "strata.pulse has pending or unconfirmed buffered points",
            ));
        }
        let (subscriptions, sequence, view_only) = {
            let live = self.live.get_mut(id).expect("checked running");
            (
                std::mem::take(&mut live.subscriptions),
                live.sequence,
                live.view_only,
            )
        };
        self.dormant.insert(
            id.to_owned(),
            lifecycle::DormantPlugin {
                subscriptions,
                sequence,
                view_only,
                slept_unix_ns: unix_ns(),
                reason: "manual".to_owned(),
            },
        );
        if let Some(live) = self.take_process(id) {
            Self::stop_live(live, "stop");
        }
        self.release_environment(id);
        self.audit(id, "sleep", "ok", "sleeping")?;
        self.lifecycle_status(id)
    }

    /// Wake a sleeping plugin, re-checking authorization/vault/scope and returning
    /// its retained `EventBus` subscriptions without an unsubscribe gap.
    pub fn wake_plugin(&mut self, id: &str) -> Result<PluginLifecycleStatus, PluginError> {
        self.absent(id)?;
        let Some(view_only) = self.dormant.get(id).map(|d| d.view_only) else {
            return self.lifecycle_status(id);
        };
        if self.trust_storage.host_restricted && self.trust_storage.seal.is_some() {
            self.dormant.remove(id);
            return Err(PluginError::new("locked", "vault is locked"));
        }
        let enabled = self.entry(id)?.enabled;
        if !enabled {
            self.dormant.remove(id);
            return Err(PluginError::new("disabled", "plugin is disabled"));
        }
        let manifest = self.manifest_file(id)?;
        if manifest.rescue {
            self.dormant.remove(id);
            return Err(PluginError::new(
                "rescue_excluded",
                "strata.rescue cannot use on-demand wake",
            ));
        }
        match self.start_mode(id, view_only) {
            Ok(_) => {
                self.audit(id, "wake", "ok", "running")?;
                self.lifecycle_status(id)
            }
            Err(error) => {
                self.dormant.remove(id);
                let _ = self.audit(id, "wake", "error", error.code());
                Err(error)
            }
        }
    }

    /// Wake every dormant plugin whose retained `EventBus` queue has pending events or gaps.
    pub fn wake_pending(&mut self) -> Result<Vec<String>, PluginError> {
        let mut pending: Vec<String> = self
            .dormant
            .iter()
            .filter(|(_, dormant)| dormant.has_pending())
            .map(|(id, _)| id.clone())
            .collect();
        pending.sort();
        let mut woken = Vec::new();
        for id in pending {
            if self.wake_plugin(&id).is_ok() {
                woken.push(id);
            }
        }
        Ok(woken)
    }

    /// Immediately discard all dormant subscriptions (e.g. on vault lock or shutdown).
    pub fn clear_dormant(&mut self) {
        self.dormant.clear();
    }

    /// Record a plugin crash/fault against the deterministic exponential-backoff state machine.
    pub fn record_plugin_fault(
        &mut self,
        id: &str,
        code: &str,
        now: std::time::Instant,
    ) -> Result<PluginLifecycleStatus, PluginError> {
        self.absent(id)?;
        let is_builtin = self.entry(id)?.kind == PluginKind::Builtin;
        let policy = lifecycle::FaultPolicy::with_max_attempts(
            self.budget_policy.get(id).and_then(|b| b.max_retries),
        );
        if let Some(live) = self.take_process(id) {
            Self::stop_live(live, "fault");
            self.release_environment(id);
        }
        self.dormant.remove(id);
        self.entry_mut(id)?.availability = "faulted".to_owned();
        self.save()?;
        let phase = self
            .faults
            .entry(id.to_owned())
            .or_default()
            .record_fault(now, unix_ns(), code, is_builtin, policy);
        if phase == lifecycle::FaultPhase::Quarantined {
            let _ = self.publish_plugin_loss(id);
        }
        self.audit(id, "fault_isolated", "ok", phase.as_str())?;
        self.lifecycle_status(id)
    }

    /// Advance fault retry, single-shot built-in recovery, or healthy stable-window reset.
    pub fn poll_fault_recovery(
        &mut self,
        id: &str,
        now: std::time::Instant,
    ) -> Result<PluginLifecycleStatus, PluginError> {
        self.absent(id)?;
        let policy = lifecycle::FaultPolicy::with_max_attempts(
            self.budget_policy.get(id).and_then(|b| b.max_retries),
        );
        if self.live.contains_key(id) {
            if let Some(state) = self.faults.get_mut(id) {
                state.note_running(now);
                if state.record_healthy_tick(now, policy) {
                    let _ = self.audit(id, "fault_recovered", "ok", "healthy");
                }
            }
            return self.lifecycle_status(id);
        }
        let action = match self.faults.get(id) {
            Some(state) if state.retry_ready(now) => 1,
            Some(state)
                if state.phase == lifecycle::FaultPhase::RecoveryPending
                    && !state.recovery_attempted =>
            {
                2
            }
            _ => 0,
        };
        if action == 1 {
            if let Err(error) = self.start(id) {
                let _ = self.audit(id, "fault_retry", "error", error.code());
            } else if let Some(state) = self.faults.get_mut(id) {
                state.note_running(now);
            }
        } else if action == 2 {
            self.faults
                .entry(id.to_owned())
                .or_default()
                .mark_recovery_attempted(now);
            if let Err(error) = self.recover(id) {
                self.faults
                    .entry(id.to_owned())
                    .or_default()
                    .mark_recovery_failed(error.code());
                let _ = self.publish_plugin_loss(id);
                let _ = self.audit(id, "fault_quarantined", "error", error.code());
            } else {
                let _ = self.audit(id, "fault_recovery_attempt", "ok", "restored");
            }
        }
        self.lifecycle_status(id)
    }

    /// Manually clear fault isolation / quarantine without granting any new permissions.
    pub fn reset_fault(&mut self, id: &str) -> Result<PluginLifecycleStatus, PluginError> {
        self.absent(id)?;
        self.faults.remove(id);
        self.budget_policy.clear_runtime(id);
        if self.entry(id)?.availability == "faulted" {
            self.entry_mut(id)?.availability = "ready".to_owned();
            self.save()?;
        }
        self.audit(id, "reset_fault", "ok", "healthy")?;
        self.lifecycle_status(id)
    }

    /// Read-only lifecycle snapshot for a single plugin (official catalog or third-party).
    pub fn lifecycle_status(&self, id: &str) -> Result<PluginLifecycleStatus, PluginError> {
        let is_builtin = match self.entry(id) {
            Ok(entry) => entry.kind == PluginKind::Builtin,
            Err(_) if official(id).is_some() => true,
            Err(error) => return Err(error),
        };
        let policy = lifecycle::FaultPolicy::with_max_attempts(
            self.budget_policy.get(id).and_then(|b| b.max_retries),
        );
        let dormant = self.dormant.get(id);
        let (buffered_events, buffered_gaps) = dormant.map_or((0, 0), |d| d.backlog());
        let fault = self.faults.get(id);
        let now = std::time::Instant::now();
        let state = if dormant.is_some() {
            "sleeping".to_owned()
        } else if let Some(fault) = fault {
            fault.phase.as_str().to_owned()
        } else {
            "healthy".to_owned()
        };
        Ok(PluginLifecycleStatus {
            id: id.to_owned(),
            state,
            sleeping: dormant.is_some(),
            buffered_events,
            buffered_gaps,
            slept_unix_ns: dormant.map(|d| d.slept_unix_ns),
            slept_reason: dormant.map(|d| d.reason.clone()),
            fault_attempts: fault.map_or(0, |f| f.attempts),
            max_attempts: policy.max_attempts,
            next_retry_ms: fault.and_then(|f| f.next_retry_ms(now)),
            last_code: fault.and_then(|f| f.last_code.clone()),
            first_fault_ns: fault.and_then(|f| f.first_fault_ns),
            recovery_attempted: fault.is_some_and(|f| f.recovery_attempted),
            is_builtin,
        })
    }

    /// Read-only lifecycle snapshot for all official and installed third-party plugins.
    pub fn lifecycle_snapshot(&self) -> Vec<PluginLifecycleStatus> {
        let mut out = Vec::with_capacity(OFFICIAL.len() + self.entries.len());
        for plugin in OFFICIAL {
            if let Ok(status) = self.lifecycle_status(plugin.id) {
                out.push(status);
            }
        }
        let mut extra: Vec<String> = self
            .entries
            .iter()
            .filter(|entry| official(entry.id.as_str()).is_none())
            .map(|entry| entry.id.clone())
            .collect();
        extra.sort();
        for id in extra {
            if let Ok(status) = self.lifecycle_status(&id) {
                out.push(status);
            }
        }
        out
    }

    /// Persist a validated per-plugin budget into `plugin-budgets.json`.
    pub fn set_plugin_budget(
        &mut self,
        id: &str,
        budget: PluginBudget,
    ) -> Result<(), PluginError> {
        self.absent(id)?;
        let is_rescue = self.manifest_file(id).is_ok_and(|m| m.rescue);
        if is_rescue {
            return Err(PluginError::new(
                "rescue_excluded",
                "strata.rescue cannot be configured with per-plugin budgets",
            ));
        }
        self.budget_policy.set(&self.root, id, budget)?;
        self.audit(id, "budget_set", "ok", "saved")
    }

    /// Clear a plugin's persisted budget and lift any per-plugin pause.
    pub fn clear_plugin_budget(&mut self, id: &str) -> Result<(), PluginError> {
        self.absent(id)?;
        self.budget_policy.clear(&self.root, id)?;
        self.audit(id, "budget_clear", "ok", "cleared")
    }

    /// Read the persisted budget for `id`, if configured.
    pub fn plugin_budget(&self, id: &str) -> Option<PluginBudget> {
        self.budget_policy.get(id).cloned()
    }

    /// Sample real per-PID resource usage for `id` (never fabricating `0` when absent)
    /// and apply tiered degradation scoped strictly to `id`.
    pub fn evaluate_plugin_budget(&mut self, id: &str) -> Result<BudgetEvaluation, PluginError> {
        self.absent(id)?;
        let now = std::time::Instant::now();
        let queue_depth = if let Some(live) = self.live.get(id) {
            Some(count_u64(
                live.subscriptions
                    .iter()
                    .map(|sub| sub.backlog().0)
                    .sum::<usize>(),
            ))
        } else {
            self.dormant.get(id).map(|d| count_u64(d.backlog().0))
        };
        let (cpu_ppm, rss_kib, io_bytes_per_sec) = match self.live.get(id).map(Live::pid) {
            Some(pid) => {
                let res = crate::resources::ProcessResources::for_pid(pid);
                let cpu = self.budget_policy.sample_cpu_ppm(
                    id,
                    crate::resources::pid_cpu_ticks(pid),
                    now,
                );
                let io = self
                    .budget_policy
                    .sample_io_rate(id, res.read_bytes, res.write_bytes, now);
                (cpu, res.rss_kib, io)
            }
            None => (None, None, None),
        };
        let usage = BudgetUsage {
            cpu_ppm,
            rss_kib,
            io_bytes_per_sec,
            queue_depth,
        };
        self.evaluate_plugin_budget_with_usage(id, usage, now)
    }

    /// Deterministic budget evaluation against caller-supplied usage measurements.
    pub fn evaluate_plugin_budget_with_usage(
        &mut self,
        id: &str,
        usage: BudgetUsage,
        _now: std::time::Instant,
    ) -> Result<BudgetEvaluation, PluginError> {
        self.absent(id)?;
        let (evaluation, emit_gap) = self.budget_policy.evaluate(id, usage);
        if emit_gap {
            let _ = self.publish_plugin_loss(id);
            let _ = self.audit(
                id,
                "budget_degrade",
                "ok",
                evaluation.reason.as_deref().unwrap_or("limit"),
            );
        }
        if evaluation.level == BudgetLevel::Sleep
            && self.live.contains_key(id)
            && !self.plugin_busy_for_sleep(id)
        {
            let _ = self.sleep_plugin(id);
        }
        Ok(evaluation)
    }

    /// Read-only budget summary for a single plugin without mutating baselines.
    pub fn budget_evaluation_snapshot(&self, id: &str) -> BudgetEvaluation {
        BudgetEvaluation {
            id: id.to_owned(),
            level: self.budget_policy.last_level(id),
            reason: self.budget_policy.last_reason(id),
            warn_count: self.budget_policy.warn_count(id),
            paused: self.budget_policy.is_paused(id),
            usage: self.budget_policy.last_usage(id),
            budget: self.budget_policy.get(id).cloned(),
        }
    }

    fn plugin_busy_for_sleep(&self, id: &str) -> bool {
        if self.activity_readers.has_active_reader(id) {
            return true;
        }
        if id == trust::PLUGIN && self.trust_job.is_some() {
            return true;
        }
        if id == dependency::PLUGIN && self.dependency_sample.is_some() {
            return true;
        }
        if id == PULSE_PLUGIN && self.pulse_archive_status().is_some_and(|s| s.active) {
            return true;
        }
        if self.live.get(id).is_some_and(|live| {
            live.progress
                .as_ref()
                .is_some_and(|p| p.lock().unwrap_or_else(|e| e.into_inner()).active)
        }) {
            return true;
        }
        self.owns_apps_caller(id)
            || self.owns_update_caller(id)
            || self.owns_security_caller(id)
            || self.owns_snapshot_caller(id)
            || self.owns_rules_caller(id)
            || self.owns_timeline_caller(id)
            || self.owns_mcp_caller(id)
            || self.owns_rescue_caller(id)
            || (id == SERVICES_PLUGIN
                && (self.dependency_uses_services() || self.persistence_uses_services()))
            || (id == STARTUP_PLUGIN
                && (self.dependency_uses_startup() || self.persistence_uses_startup()))
    }

    fn publish_plugin_loss(&mut self, id: &str) -> Result<(), PluginError> {
        let Some(bus) = self.bus.clone() else {
            return Ok(());
        };
        let sequence = self.budget_policy.next_loss_sequence(id)?;
        let event = budget_policy::plugin_loss_event(&self.epoch, id, sequence)?;
        bus.publish(event)
            .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        Ok(())
    }

    fn start_unlocked(&mut self, id: &str, view_only: bool) -> Result<(), PluginError> {
        if self.live.len() >= MAX_RUNNING {
            return Err(PluginError::new(
                "resource_limit",
                "running plugin limit has been reached",
            ));
        }
        self.ensure_dependencies(id, true)?;
        let manifest = self.manifest_file(id)?;
        self.capability_free(&manifest)?;
        if manifest.events.iter().any(|_| true)
            && manifest.permissions.contains(&Permission::EventSubscribe)
            && self.bus.is_none()
        {
            return Err(PluginError::new(
                "bus_unavailable",
                "plugin host has no event bus",
            ));
        }
        let manifest_path = self.member_path("packages", id, "manifest.json")?;
        let state_path = self.tree_path("state", id)?;
        let mut live = self.spawn_plugin(&manifest, &manifest_path, &state_path, view_only)?;
        live.view_only = view_only;
        let reply = match live.exchange(&PluginFrame::request("ping")) {
            Ok(reply) => reply,
            Err(error) => {
                let code = live.wait_exit().unwrap_or(1);
                live.finish();
                let availability = if code == 3 { "unavailable" } else { "faulted" };
                self.entry_mut(id)?.availability = availability.to_owned();
                if code != 3 {
                    let is_builtin = self.entry(id).is_ok_and(|e| e.kind == PluginKind::Builtin);
                    let policy = lifecycle::FaultPolicy::with_max_attempts(
                        self.budget_policy.get(id).and_then(|b| b.max_retries),
                    );
                    self.faults.entry(id.to_owned()).or_default().record_fault(
                        std::time::Instant::now(),
                        unix_ns(),
                        &format!("exit={code}"),
                        is_builtin,
                        policy,
                    );
                }
                self.save()?;
                return Err(if code == 3 {
                    PluginError::new("unavailable", "plugin declined to start")
                } else {
                    error
                });
            }
        };
        if reply.ok != Some(true) || reply.pid != Some(live.pid()) {
            let code = live.wait_exit().unwrap_or(1);
            live.finish();
            self.entry_mut(id)?.availability = "unavailable".to_owned();
            self.save()?;
            return Err(PluginError::new(
                if code == 3 {
                    "unavailable"
                } else {
                    "untrusted_peer"
                },
                "plugin did not complete its startup handshake",
            ));
        }
        self.invalidate_activity(id);
        self.live.insert(id.to_owned(), live);
        if let Some(dormant) = self.dormant.remove(id) {
            if self.granted(id, Permission::EventSubscribe) {
                if let Some(live) = self.live.get_mut(id) {
                    live.sequence = dormant.sequence;
                    live.subscriptions = dormant.subscriptions;
                }
            } else {
                // Permission was revoked before wake completed; drop buffered queues.
                drop(dormant);
            }
        } else if let Err(error) = self.subscribe(id) {
            self.finish_process(id, "stop", "ready")?;
            return Err(error);
        }
        let entry = self.entry_mut(id)?;
        entry.loaded = true;
        entry.availability = "ready".to_owned();
        entry.version = manifest.plugin_version;
        self.save()?;
        Ok(())
    }

    fn probe_staged(&self, manifest: &Manifest) -> Result<Live, PluginError> {
        let manifest_path = self.member_path("staging", manifest.id.as_str(), "manifest.json")?;
        let state_path = self.tree_path("state", manifest.id.as_str())?;
        let mut live = self.spawn_plugin(manifest, &manifest_path, &state_path, false)?;
        match live.exchange(&PluginFrame::request("ping")) {
            Ok(reply) if reply.ok == Some(true) && reply.pid == Some(live.pid()) => Ok(live),
            Ok(_) | Err(_) => {
                let code = live.wait_exit().unwrap_or(1);
                live.finish();
                Err(if code == 3 {
                    PluginError::new("unavailable", "replacement plugin declined to start")
                } else {
                    PluginError::new(
                        "unhealthy",
                        "replacement plugin failed its startup handshake",
                    )
                })
            }
        }
    }

    fn prepare_update(&self, id: &str, manifest: &Manifest) -> Result<(), PluginError> {
        if manifest.id.as_str() != id {
            return Err(PluginError::new(
                "invalid_manifest",
                "update package is a different plugin",
            ));
        }
        if !supported_runtime(manifest.runtime.as_str()) {
            return Err(PluginError::new(
                "unsupported_runtime",
                "plugin runtime is not supported",
            ));
        }
        let installed = self.manifest_file(id)?;
        if installed.runtime.as_str() != manifest.runtime.as_str() {
            return Err(PluginError::new(
                "invalid_manifest",
                "plugin runtime cannot change in an update",
            ));
        }
        if language_runtime(manifest.runtime.as_str()) && self.languages.is_none() {
            return Err(PluginError::new(
                "toolchain_missing",
                "language toolchain is not bound",
            ));
        }
        let entry = self.entry(id)?;
        if manifest.plugin_version == entry.version {
            return Err(PluginError::new(
                "same_version",
                "plugin version did not change",
            ));
        }
        if manifest.plugin_version < entry.version {
            return Err(PluginError::new(
                "incompatible_version",
                "plugin version is older than the installed version",
            ));
        }
        if entry.kind != manifest.kind {
            return Err(PluginError::new(
                "invalid_manifest",
                "plugin kind cannot change in an update",
            ));
        }
        if entry.pin.is_some_and(|pin| pin != manifest.plugin_version) {
            return Err(PluginError::new("pinned", "installed version is pinned"));
        }
        self.dependents_accept(id, manifest.plugin_version)?;
        for dependency in &manifest.dependencies {
            let status = self.dependency_status(dependency);
            if status.status == "missing" {
                return Err(PluginError::new(
                    "dependency_missing",
                    format!("dependency {} is not installed", dependency.id.as_str()),
                ));
            }
            if status.status == "incompatible" {
                return Err(PluginError::new(
                    "dependency_incompatible",
                    format!(
                        "dependency {} does not satisfy the required version",
                        dependency.id.as_str()
                    ),
                ));
            }
        }
        Ok(())
    }

    fn adopt(&mut self, id: &str, manifest: &Manifest, live: Live) -> Result<(), PluginError> {
        self.invalidate_activity(id);
        self.live.insert(id.to_owned(), live);
        self.subscribe(id)?;
        self.apply_manifest(id, manifest)
    }

    fn apply_manifest(&mut self, id: &str, manifest: &Manifest) -> Result<(), PluginError> {
        self.sync_permissions(id, manifest)?;
        let entry = self.entry_mut(id)?;
        entry.version = manifest.plugin_version;
        entry.name = manifest.name.as_str().to_owned();
        entry.availability = "ready".to_owned();
        self.save()
    }

    fn sync_permissions(&mut self, id: &str, manifest: &Manifest) -> Result<(), PluginError> {
        let entry = self.entry_mut(id)?;
        entry
            .grants
            .retain(|grant| manifest.permissions.contains(grant));
        entry
            .pending
            .retain(|grant| manifest.permissions.contains(grant));
        for permission in &manifest.permissions {
            if !entry.grants.contains(permission) && !entry.pending.contains(permission) {
                entry.pending.push(*permission);
            }
        }
        Ok(())
    }

    fn take_process(&mut self, id: &str) -> Option<Live> {
        self.invalidate_activity(id);
        if id == trust::PLUGIN { self.trust_job = None; }
        self.detach_dependency_caller(id);
        self.detach_persistence_provider(id);
        self.detach_apps_caller(id);
        self.detach_update_caller(id);
        self.detach_security_caller(id);
        self.detach_snapshot_caller(id);
        self.detach_rules_caller(id);
        self.detach_timeline_caller(id);
        self.detach_mcp_caller(id);
        self.detach_rescue_caller(id);
        self.live.remove(id)
    }

    fn record_process_exit(&mut self, id: &str, availability: &str) -> Result<(), PluginError> {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.availability = availability.to_owned();
        }
        self.save()?;
        self.release_environment(id);
        Ok(())
    }

    fn finish_process(
        &mut self,
        id: &str,
        op: &str,
        availability: &str,
    ) -> Result<(), PluginError> {
        let Some(live) = self.take_process(id) else {
            return Ok(());
        };
        let code = Self::stop_live(live, op);
        self.record_process_exit(id, availability)?;
        if code != 0 {
            return Err(PluginError::new(
                "unhealthy",
                format!("plugin exited with status {code}"),
            ));
        }
        Ok(())
    }

    fn release_environment(&self, id: &str) {
        let Ok(state) = self.tree_path("state", id) else {
            return;
        };
        let environment = state.join("env");
        if environment.exists() {
            let _ = fs::remove_dir_all(environment);
        }
    }

    fn require_entry(
        &self,
        manifest: &Manifest,
        files: &[(String, Vec<u8>)],
    ) -> Result<(), PluginError> {
        if let Some(entry) = entry_name(manifest.runtime.as_str()) {
            if !files.iter().any(|(name, _)| name == entry) {
                return Err(PluginError::new(
                    "invalid_manifest",
                    "language package is missing its entry",
                ));
            }
        }
        Ok(())
    }

    fn spawn_plugin(
        &self,
        manifest: &Manifest,
        manifest_path: &Path,
        state: &Path,
        view_only: bool,
    ) -> Result<Live, PluginError> {
        if manifest.runtime.as_str() == "native" {
            let program = if manifest.id.as_str() == PROCESS_PLUGIN {
                collector_beside(&self.runtime, "winstrata-strata-process").ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "process collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == SCRIPT_PLUGIN {
                collector_beside(&self.runtime, "winstrata-strata-script").ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "script workbench is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == SERVICES_PLUGIN {
                collector_beside(&self.runtime, "winstrata-strata-services").ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "services collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == STARTUP_PLUGIN {
                collector_beside(&self.runtime, "winstrata-strata-startup").ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "startup collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == PULSE_PLUGIN {
                pulse_beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "pulse collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == health::PLUGIN {
                health::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "health collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == budget::PLUGIN {
                budget::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "budget collector is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == filter::PLUGIN {
                filter::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "filter program is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == tag::PLUGIN {
                tag::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "tag program is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == storage::PLUGIN {
                storage::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "storage program is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == net::PLUGIN {
                net::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "net program is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == disk::PLUGIN {
                disk::beside(&self.runtime).ok_or_else(|| {
                    PluginError::new(
                        "runtime_missing",
                        "disk program is not beside the plugin runtime",
                    )
                })?
            } else if manifest.id.as_str() == dependency::PLUGIN {
                collector_beside(&self.runtime, dependency::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "dependency program is absent")
                })?
            } else if manifest.id.as_str() == apps::PLUGIN {
                collector_beside(&self.runtime, apps::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "apps program is absent")
                })?
            } else if manifest.id.as_str() == update::PLUGIN {
                collector_beside(&self.runtime, update::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "update program is absent")
                })?
            } else if manifest.id.as_str() == security::PLUGIN {
                collector_beside(&self.runtime, security::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "security program is absent")
                })?
            } else if manifest.id.as_str() == snapshot::PLUGIN {
                collector_beside(&self.runtime, snapshot::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "snapshot program is absent")
                })?
            } else if manifest.id.as_str() == rules::PLUGIN {
                collector_beside(&self.runtime, rules::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "rules program is absent")
                })?
            } else if manifest.id.as_str() == timeline::PLUGIN {
                collector_beside(&self.runtime, timeline::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "timeline program is absent")
                })?
            } else if manifest.id.as_str() == mcp::PLUGIN {
                collector_beside(&self.runtime, mcp::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "mcp program is absent")
                })?
            } else if manifest.id.as_str() == rescue::PLUGIN {
                collector_beside(&self.runtime, rescue::PROGRAM).ok_or_else(|| {
                    PluginError::new("runtime_missing", "rescue program is absent")
                })?
            } else if manifest.id.as_str() == trust::PLUGIN {
                collector_beside(&self.runtime, trust::PROGRAM).ok_or_else(||
                    PluginError::new("runtime_missing","trust program is not beside the plugin runtime"))?
            } else {
                self.runtime.clone()
            };
            let mut command = native_command(&program, manifest_path, state);
            if view_only {
                command.arg("--activity-view");
            }
            if manifest.id.as_str() == PULSE_PLUGIN
                && self.trust_storage.host_restricted
                && self.trust_storage.seal.is_none()
                && !crate::vault::exists(&self.trust_storage.user)?
            {
                command.arg("--history-period").arg(self.pulse_period()?.to_string());
            }
            if manifest.id.as_str() == SCRIPT_PLUGIN {
                self.pass_script_toolchain(&mut command);
            }
            return Live::spawn(command, manifest.plugin_version);
        }
        let tools = self.languages.as_ref().ok_or_else(|| {
            PluginError::new("toolchain_missing", "language toolchain is not bound")
        })?;
        language::launch(tools, manifest, manifest_path, state, self.root.io_path())
    }

    fn stop_live(mut live: Live, op: &str) -> i32 {
        let frame = PluginFrame::request(op);
        let _ = live.exchange(&frame);
        let code = live.wait_exit().unwrap_or(1);
        live.finish();
        code
    }

    // 拒绝和超时都不能更新宿主阶段或移除订阅。
    fn confirm_transition(&mut self, id: &str, op: &str) -> Result<(), PluginError> {
        let reply = self.roundtrip(id, op)?;
        if reply.pid != self.live.get(id).map(Live::pid) {
            return Err(PluginError::new("untrusted_peer", "plugin process identity changed"));
        }
        if reply.ok != Some(true) {
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                "plugin did not confirm the requested state",
            ));
        }
        let expected = if op == "pause" { "paused" } else { "running" };
        if matches!(id, PROCESS_PLUGIN | SERVICES_PLUGIN | STARTUP_PLUGIN)
            && reply.phase.as_deref() != Some(expected)
        {
            return Err(PluginError::new("invalid_record", "sampler reported a different state"));
        }
        Ok(())
    }

    fn roundtrip(&mut self, id: &str, op: &str) -> Result<PluginFrame, PluginError> {
        self.running(id)?;
        self.exchange(id, &PluginFrame::request(op))
    }

    fn exchange(&mut self, id: &str, frame: &PluginFrame) -> Result<PluginFrame, PluginError> {
        let live = self
            .live
            .get_mut(id)
            .ok_or_else(|| PluginError::new("not_running", "plugin process is not running"))?;
        live.exchange(frame)
    }

    fn subscribe(&mut self, id: &str) -> Result<(), PluginError> {
        self.drop_subscriptions(id);
        let Some(bus) = self.bus.clone() else {
            return Ok(());
        };
        let manifest = self.manifest_file(id)?;
        if !self.granted(id, Permission::EventSubscribe) {
            return Ok(());
        }
        let mut subscriptions = Vec::new();
        for event_type in &manifest.events {
            let filter = Filter {
                device: None,
                provider: None,
                event_type: Some(event_type.clone()),
            };
            subscriptions.push(
                bus.subscribe(1, filter)
                    .map_err(|error| PluginError::new(error.code(), error.detail()))?,
            );
        }
        if let Some(live) = self.live.get_mut(id) {
            live.subscriptions = subscriptions;
        }
        Ok(())
    }

    fn drop_subscriptions(&mut self, id: &str) {
        if let Some(live) = self.live.get_mut(id) {
            live.subscriptions.clear();
        }
    }

    fn ensure_dependencies(&mut self, id: &str, start_enabled: bool) -> Result<(), PluginError> {
        let dependencies = self.manifest_file(id)?.dependencies;
        for dependency in dependencies {
            let status = self.dependency_status(&dependency);
            if status.status == "missing" {
                return Err(PluginError::new(
                    "dependency_missing",
                    format!("dependency {} is not installed", dependency.id.as_str()),
                ));
            }
            if status.status == "incompatible" {
                return Err(PluginError::new(
                    "dependency_incompatible",
                    format!(
                        "dependency {} does not satisfy the required version",
                        dependency.id.as_str()
                    ),
                ));
            }
            if !start_enabled {
                continue;
            }
            if status.status != "ready" {
                return Err(PluginError::new(
                    "dependency_unhealthy",
                    format!("dependency {} is not healthy", dependency.id.as_str()),
                ));
            }
            let dep_id = dependency.id.as_str().to_owned();
            if !self.live.contains_key(&dep_id) {
                self.start(&dep_id)?;
            }
        }
        Ok(())
    }

    fn dependency_status(&self, dependency: &Dependency) -> DependencyStatus {
        let found = self
            .entries
            .iter()
            .find(|entry| entry.id == dependency.id.as_str());
        let (found_version, status) = match found {
            None => (None, "missing"),
            Some(entry) if !dependency.matches(entry.version) => {
                (Some(entry.version), "incompatible")
            }
            Some(entry)
                if !entry.enabled
                    || entry.availability == "faulted"
                    || entry.availability == "unavailable" =>
            {
                (Some(entry.version), "unhealthy")
            }
            Some(entry) => (Some(entry.version), "ready"),
        };
        DependencyStatus {
            id: dependency.id.as_str().to_owned(),
            required: dependency.version,
            range: dependency.range.as_str().to_owned(),
            found: found_version,
            status: status.to_owned(),
        }
    }

    fn dependents_accept(&self, id: &str, version: PluginVersion) -> Result<(), PluginError> {
        for entry in &self.entries {
            if entry.id == id {
                continue;
            }
            let manifest = match self.manifest_file(&entry.id) {
                Ok(manifest) => manifest,
                Err(_) => continue,
            };
            for dependency in &manifest.dependencies {
                if dependency.id.as_str() == id && !dependency.matches(version) {
                    return Err(PluginError::new(
                        "dependency_incompatible",
                        format!("{} requires a different version", entry.id),
                    ));
                }
            }
        }
        Ok(())
    }

    fn resolve_provider(&self, caller: &str, capability: &str) -> Result<String, PluginError> {
        let caller_manifest = self.manifest_file(caller)?;
        if caller_manifest
            .capabilities
            .iter()
            .any(|item| item.as_str() == capability)
        {
            return Ok(caller.to_owned());
        }
        self.require_grant(caller, Permission::PluginCall)?;
        let mut provider = None;
        for id in self.live.keys() {
            let manifest = self.manifest_file(id)?;
            if manifest
                .capabilities
                .iter()
                .any(|item| item.as_str() == capability)
            {
                if provider.is_some() {
                    return Err(PluginError::new(
                        "capability_conflict",
                        "more than one running plugin provides this capability",
                    ));
                }
                provider = Some(id.clone());
            }
        }
        if let Some(id) = provider {
            return Ok(id);
        }
        for entry in &self.entries {
            let Ok(manifest) = self.manifest_file(&entry.id) else {
                continue;
            };
            if manifest
                .capabilities
                .iter()
                .any(|item| item.as_str() == capability)
            {
                return Err(PluginError::new(
                    "dependency_unhealthy",
                    "the providing plugin is not running",
                ));
            }
        }
        Err(PluginError::new(
            "dependency_missing",
            "no installed plugin provides this capability",
        ))
    }

    fn capability_free(&self, manifest: &Manifest) -> Result<(), PluginError> {
        for capability in &manifest.capabilities {
            for id in self.live.keys() {
                if id == manifest.id.as_str() {
                    continue;
                }
                let other = self.manifest_file(id)?;
                if other.capabilities.iter().any(|item| item == capability) {
                    return Err(PluginError::new(
                        "capability_conflict",
                        format!("{} is already provided", capability.as_str()),
                    ));
                }
            }
        }
        Ok(())
    }

    fn reject_install(&self, manifest: &Manifest) -> Result<(), PluginError> {
        if !supported_runtime(manifest.runtime.as_str()) {
            return Err(PluginError::new(
                "unsupported_runtime",
                "plugin runtime is not supported",
            ));
        }
        if language_runtime(manifest.runtime.as_str()) && self.languages.is_none() {
            return Err(PluginError::new(
                "toolchain_missing",
                "language toolchain is not bound",
            ));
        }
        if manifest.kind != PluginKind::ThirdParty {
            return Err(PluginError::new(
                "builtin_closed",
                "built-in implementations are not installed by this package",
            ));
        }
        if official(manifest.id.as_str()).is_some() {
            return Err(PluginError::new(
                "builtin_closed",
                "official plugin ids stay in the catalog",
            ));
        }
        if self
            .entries
            .iter()
            .any(|entry| entry.id == manifest.id.as_str())
        {
            return Err(PluginError::new(
                "duplicate_plugin",
                "plugin is already installed",
            ));
        }
        Ok(())
    }

    fn restore_package(&mut self, id: &str) -> Result<(), PluginError> {
        let files = self.read_tree("recovery", id)?;
        self.write_tree("packages", id, &files)
    }

    fn running(&self, id: &str) -> Result<(), PluginError> {
        self.absent(id)?;
        if self.live.contains_key(id) {
            Ok(())
        } else {
            Err(PluginError::new(
                "not_running",
                "plugin process is not running",
            ))
        }
    }

    fn require_grant(&self, id: &str, permission: Permission) -> Result<(), PluginError> {
        if self.granted(id, permission) {
            Ok(())
        } else {
            Err(PluginError::new(
                "permission_denied",
                "permission is not granted",
            ))
        }
    }

    fn granted(&self, id: &str, permission: Permission) -> bool {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .is_some_and(|entry| entry.grants.contains(&permission))
    }

    fn absent(&self, id: &str) -> Result<(), PluginError> {
        if id == REGISTRY_PLUGIN_ID {
            return Err(PluginError::new(
                "builtin_closed",
                "strata.registry runs in process and has no package",
            ));
        }
        if id == ENV_PLUGIN_ID {
            return Err(PluginError::new(
                "builtin_closed",
                "strata.env runs in process and has no package",
            ));
        }
        if id == TRACE_ID {
            return Err(PluginError::new(
                "builtin_closed",
                "strata.trace runs in process and has no package",
            ));
        }
        if official(id).is_some() && self.entry(id).is_err() {
            return Err(PluginError::new(
                "implementation_absent",
                "official plugin implementation is not part of this plan",
            ));
        }
        self.entry(id).map(|_| ())
    }

    fn entry(&self, id: &str) -> Result<&Installed, PluginError> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| PluginError::new("not_installed", "plugin is not installed"))
    }

    fn entry_mut(&mut self, id: &str) -> Result<&mut Installed, PluginError> {
        self.entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| PluginError::new("not_installed", "plugin is not installed"))
    }

    fn manifest_file(&self, id: &str) -> Result<Manifest, PluginError> {
        let path = self.member_path("packages", id, "manifest.json")?;
        let text = fs::read_to_string(path)?;
        Manifest::from_json(&text).map_err(manifest_error)
    }

    fn report_official(&self, plugin: &OfficialPlugin) -> PluginReport {
        if plugin.id == REGISTRY_PLUGIN_ID {
            return self.report_registry();
        }
        if plugin.id == ENV_PLUGIN_ID {
            return self.report_environment();
        }
        if plugin.id == TRACE_ID {
            return self.report_trace();
        }
        if let Ok(entry) = self.entry(plugin.id) {
            let mut report = self.report_entry(entry);
            report.batch = plugin.batch;
            report.kind = "builtin".to_owned();
            return report;
        }
        PluginReport {
            id: plugin.id.to_owned(),
            name: plugin.name.to_owned(),
            kind: "builtin".to_owned(),
            phase: "implementation_absent".to_owned(),
            enabled: false,
            version: None,
            pid: None,
            grants: Vec::new(),
            pending: Vec::new(),
            pin: None,
            availability: "implementation_absent".to_owned(),
            batch: plugin.batch,
        }
    }

    fn report_entry(&self, entry: &Installed) -> PluginReport {
        let phase = if self.live.get(&entry.id).is_some_and(|live| live.paused) {
            "paused"
        } else if self.live.contains_key(&entry.id) {
            "running"
        } else if entry.availability == "faulted" {
            "faulted"
        } else if entry.availability == "unavailable" {
            "unavailable"
        } else if entry.loaded && !entry.enabled {
            "loaded"
        } else if entry.enabled {
            "stopped"
        } else {
            "disabled"
        };
        PluginReport {
            id: entry.id.clone(),
            name: entry.name.clone(),
            kind: entry.kind.as_str().to_owned(),
            phase: phase.to_owned(),
            enabled: entry.enabled,
            version: Some(entry.version),
            pid: self.live.get(&entry.id).map(Live::pid),
            grants: entry
                .grants
                .iter()
                .map(|item| item.as_str().to_owned())
                .collect(),
            pending: entry
                .pending
                .iter()
                .map(|item| item.as_str().to_owned())
                .collect(),
            pin: entry.pin,
            availability: entry.availability.clone(),
            batch: batch_allowed(&entry.id),
        }
    }

    fn read_entries(&mut self) -> Result<(), PluginError> {
        let anchor = self.anchor();
        let stored = match files::read_json::<StoredHost>(&anchor, "host.json") {
            Ok(stored) => stored,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.save()?;
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
        if stored.version != Version::CURRENT {
            return Err(PluginError::new(
                "unsupported_version",
                "plugin host state version is not supported",
            ));
        }
        for entry in stored.entries {
            self.entries.push(Installed {
                id: entry.id,
                name: entry.name,
                kind: match entry.kind.as_str() {
                    "builtin" => PluginKind::Builtin,
                    "third_party" => PluginKind::ThirdParty,
                    _ => {
                        return Err(PluginError::new(
                            "invalid_record",
                            "stored plugin kind is not recognized",
                        ));
                    }
                },
                version: entry.version,
                enabled: entry.enabled,
                pin: entry.pin,
                grants: parse_permissions(&entry.grants)?,
                pending: parse_permissions(&entry.pending)?,
                loaded: entry.loaded,
                availability: entry.availability,
            });
        }
        self.registry_enabled = stored.registry_enabled;
        self.registry_availability = if matches!(
            stored.registry_availability.as_str(),
            "ready" | "unsupported" | "collector_fault" | "collector_os"
        ) {
            stored.registry_availability
        } else {
            ready_availability()
        };
        if !stored.registry_scope.is_empty() {
            let owned: Vec<(String, String)> = stored
                .registry_scope
                .iter()
                .map(|key| (key.hive.clone(), key.subkey.clone()))
                .collect();
            let pairs: Vec<(&str, &str)> = owned
                .iter()
                .map(|(hive, subkey)| (hive.as_str(), subkey.as_str()))
                .collect();
            winstrata_strata_registry::Scope::from_pairs(&pairs)
                .map_err(|error| PluginError::new("invalid_record", error.detail()))?;
            self.registry_scope = owned;
        }
        self.env_enabled = stored.env_enabled;
        self.env_availability = if matches!(
            stored.env_availability.as_str(),
            "ready" | "unsupported" | "collector_fault" | "collector_os"
        ) {
            stored.env_availability
        } else {
            ready_availability()
        };
        if !stored.env_scope.is_empty() {
            let owned: Vec<(String, String)> = stored
                .env_scope
                .iter()
                .map(|key| (key.hive.clone(), key.subkey.clone()))
                .collect();
            let pairs: Vec<(&str, &str)> = owned
                .iter()
                .map(|(hive, subkey)| (hive.as_str(), subkey.as_str()))
                .collect();
            winstrata_strata_env::Scope::from_pairs(&pairs)
                .map_err(|error| PluginError::new("invalid_record", error.detail()))?;
            self.env_scope = owned;
        }
        self.trace_enabled = stored.trace_enabled;
        self.trace_availability = if matches!(
            stored.trace_availability.as_str(),
            "ready" | "unsupported" | "collector_fault" | "collector_os"
        ) {
            stored.trace_availability
        } else {
            ready_availability()
        };
        if !stored.trace_scope.is_empty() {
            let paths: Vec<PathBuf> = stored.trace_scope.iter().map(PathBuf::from).collect();
            // 无效范围只记记录错误。被拒绝的路径不进入错误文本。
            winstrata_strata_trace::Scope::from_paths(&paths)
                .map_err(|error| PluginError::new("invalid_record", error.detail()))?;
            self.trace_scope = stored.trace_scope;
        }
        Ok(())
    }

    fn seed_process_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            PROCESS_PLUGIN,
            PROCESS_MANIFEST,
            "winstrata-strata-process",
            "process collector manifest is not the official plugin",
        )
    }

    fn seed_services_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            SERVICES_PLUGIN,
            SERVICES_MANIFEST,
            "winstrata-strata-services",
            "services collector manifest is not the official plugin",
        )
    }

    fn seed_startup_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            STARTUP_PLUGIN,
            STARTUP_MANIFEST,
            "winstrata-strata-startup",
            "startup collector manifest is not the official plugin",
        )
    }

    fn seed_builtin(
        &mut self,
        id: &str,
        manifest_json: &str,
        stem: &str,
        mismatch: &str,
    ) -> Result<(), PluginError> {
        if self.entry(id).is_ok() || collector_beside(&self.runtime, stem).is_none() {
            return Ok(());
        }
        let manifest = Manifest::from_json(manifest_json).map_err(manifest_error)?;
        if manifest.id.as_str() != id || manifest.kind != PluginKind::Builtin {
            return Err(PluginError::new("invalid_manifest", mismatch));
        }
        let files = vec![(
            "manifest.json".to_owned(),
            manifest_json.as_bytes().to_vec(),
        )];
        self.write_tree("packages", id, &files)?;
        self.write_tree("recovery", id, &files)?;
        self.ensure_dir("state", id)?;
        self.entries.push(Installed {
            id: id.to_owned(),
            name: manifest.name.as_str().to_owned(),
            kind: PluginKind::Builtin,
            version: manifest.plugin_version,
            enabled: false,
            pin: None,
            grants: manifest.permissions.clone(),
            pending: Vec::new(),
            loaded: false,
            availability: "ready".to_owned(),
        });
        self.save()?;
        self.audit(id, "seed", "ok", "present")?;
        Ok(())
    }

    fn seed_pulse_collector(&mut self) -> Result<(), PluginError> {
        if pulse_beside(&self.runtime).is_none() || self.entry(PULSE_PLUGIN).is_ok() {
            return Ok(());
        }
        let manifest = Manifest::from_json(PULSE_MANIFEST).map_err(manifest_error)?;
        if manifest.id.as_str() != PULSE_PLUGIN || manifest.kind != PluginKind::Builtin {
            return Err(PluginError::new(
                "invalid_manifest",
                "pulse collector manifest is not the official plugin",
            ));
        }
        let files = vec![(
            "manifest.json".to_owned(),
            PULSE_MANIFEST.as_bytes().to_vec(),
        )];
        self.write_tree("packages", PULSE_PLUGIN, &files)?;
        self.write_tree("recovery", PULSE_PLUGIN, &files)?;
        self.ensure_dir("state", PULSE_PLUGIN)?;
        self.entries.push(Installed {
            id: PULSE_PLUGIN.to_owned(),
            name: manifest.name.as_str().to_owned(),
            kind: PluginKind::Builtin,
            version: manifest.plugin_version,
            enabled: false,
            pin: None,
            grants: manifest.permissions.clone(),
            pending: Vec::new(),
            loaded: false,
            availability: "ready".to_owned(),
        });
        self.save()?;
        self.audit(PULSE_PLUGIN, "seed", "ok", "present")?;
        Ok(())
    }

    fn seed_health_collector(&mut self) -> Result<(), PluginError> {
        if health::beside(&self.runtime).is_none() || self.entry(health::PLUGIN).is_ok() {
            return Ok(());
        }
        let manifest = Manifest::from_json(health::MANIFEST).map_err(manifest_error)?;
        if manifest.id.as_str() != health::PLUGIN || manifest.kind != PluginKind::Builtin {
            return Err(PluginError::new(
                "invalid_manifest",
                "health collector manifest is not the official plugin",
            ));
        }
        let files = vec![(
            "manifest.json".to_owned(),
            health::MANIFEST.as_bytes().to_vec(),
        )];
        self.write_tree("packages", health::PLUGIN, &files)?;
        self.write_tree("recovery", health::PLUGIN, &files)?;
        self.ensure_dir("state", health::PLUGIN)?;
        self.entries.push(Installed {
            id: health::PLUGIN.to_owned(),
            name: manifest.name.as_str().to_owned(),
            kind: PluginKind::Builtin,
            version: manifest.plugin_version,
            enabled: false,
            pin: None,
            grants: manifest.permissions.clone(),
            pending: Vec::new(),
            loaded: false,
            availability: "ready".to_owned(),
        });
        self.save()?;
        self.audit(health::PLUGIN, "seed", "ok", "present")?;
        Ok(())
    }

    fn seed_script_workbench(&mut self) -> Result<(), PluginError> {
        if collector_beside(&self.runtime, "winstrata-strata-script").is_none()
            || self.entry(SCRIPT_PLUGIN).is_ok()
        {
            return Ok(());
        }
        let manifest = Manifest::from_json(SCRIPT_MANIFEST).map_err(manifest_error)?;
        if manifest.id.as_str() != SCRIPT_PLUGIN || manifest.kind != PluginKind::Builtin {
            return Err(PluginError::new(
                "invalid_manifest",
                "script workbench manifest is not the official plugin",
            ));
        }
        let files = vec![(
            "manifest.json".to_owned(),
            SCRIPT_MANIFEST.as_bytes().to_vec(),
        )];
        self.write_tree("packages", SCRIPT_PLUGIN, &files)?;
        self.write_tree("recovery", SCRIPT_PLUGIN, &files)?;
        self.ensure_dir("state", SCRIPT_PLUGIN)?;
        self.entries.push(Installed {
            id: SCRIPT_PLUGIN.to_owned(),
            name: manifest.name.as_str().to_owned(),
            kind: PluginKind::Builtin,
            version: manifest.plugin_version,
            enabled: false,
            pin: None,
            grants: manifest.permissions.clone(),
            pending: Vec::new(),
            loaded: false,
            availability: "ready".to_owned(),
        });
        self.save()?;
        self.audit(SCRIPT_PLUGIN, "seed", "ok", "present")?;
        Ok(())
    }

    fn pass_script_toolchain(&self, command: &mut std::process::Command) {
        if let Some(tools) = &self.languages {
            command.arg("--python").arg(&tools.python);
            command.arg("--python-prefix").arg(&tools.python_prefix);
            command.arg("--node").arg(&tools.node);
            command.arg("--node-prefix").arg(&tools.node_prefix);
        }
        #[cfg(unix)]
        let shim = shim_beside(&self.runtime);
        #[cfg(unix)]
        if shim.is_file() {
            command.arg("--shim").arg(shim);
        }
    }

    fn seed_filter(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            filter::PLUGIN,
            winstrata_strata_filter::MANIFEST,
            "winstrata-strata-filter",
            "filter manifest is not the official plugin",
        )
    }

    /// 插件未启用时仍执行基础保护。不写批量文件，也不启动过滤进程。
    pub fn protect_observation(&self, payload: &str) -> Result<bool, PluginError> {
        winstrata_strata_filter::protect_payload(payload)
            .map_err(|_| PluginError::new("rejected", "observation was rejected"))
    }

    fn filter_call(&mut self, id: &str, payload: &str) -> Result<String, PluginError> {
        self.running(id)?;
        let provider = self.resolve_provider(id, "filter.apply")?;
        if provider != filter::PLUGIN {
            return Err(PluginError::new(
                "rejected",
                "filter.apply is provided by strata.filter",
            ));
        }
        let detail = self.invoke_raw(&provider, "filter.apply", payload)?;
        let Some(request) = filter::script_request(&detail) else {
            return Ok(detail);
        };
        let staged =
            fs::read_to_string(self.tree_path("state", filter::PLUGIN)?.join("staged.txt"))
                .map_err(|_| PluginError::new("missing", "filter batch was not staged"))?;
        let staged_lines = staged.lines().filter(|line| !line.is_empty()).count();
        if staged_lines != request.count {
            return self.invoke_raw(
                &provider,
                "filter.apply",
                &filter::fallback_payload("staged_mismatch"),
            );
        }
        match self.script_batch(&request.id, &staged) {
            Ok(lines) if lines.len() == request.count => {
                let payload = filter::verdict_payload(&lines)?;
                self.invoke_raw(&provider, "filter.apply", &payload)
            }
            Ok(_) => self.invoke_raw(
                &provider,
                "filter.apply",
                &filter::fallback_payload("verdict_mismatch"),
            ),
            Err(code) => {
                self.invoke_raw(&provider, "filter.apply", &filter::fallback_payload(code))
            }
        }
    }

    fn script_batch(&mut self, id: &str, staged: &str) -> Result<Vec<String>, &'static str> {
        if !self.live.contains_key(SCRIPT_PLUGIN) {
            return Err("script_unavailable");
        }
        let private = self
            .tree_path("state", SCRIPT_PLUGIN)
            .map_err(|_| "faulted")?
            .join("private");
        fs::create_dir_all(&private).map_err(|_| "faulted")?;
        fs::write(private.join("batch.txt"), staged).map_err(|_| "faulted")?;
        let payload = format!(r#"{{"op":"run","id":"{id}"}}"#);
        let detail = self
            .call(SCRIPT_PLUGIN, "script.workbench", &payload)
            .map_err(|error| error.code())?;
        let text = filter::decode_output(&detail).ok_or("faulted")?;
        filter::verdict_lines(&text).ok_or("verdict_mismatch")
    }

    fn invoke_raw(
        &mut self,
        provider: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(PluginError::new(
                "invalid_record",
                "filter payload does not fit a plugin frame",
            ));
        }
        let mut frame = PluginFrame::request("invoke");
        frame.capability = Some(capability.to_owned());
        frame.payload = Some(payload.to_owned());
        let reply = self.exchange(provider, &frame)?;
        if reply.pid != Some(self.live.get(provider).map(Live::pid).unwrap_or(0)) {
            return Err(PluginError::new(
                "untrusted_peer",
                "plugin process identity did not match the host",
            ));
        }
        if reply.ok != Some(true) {
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                reply
                    .detail
                    .unwrap_or_else(|| "plugin rejected the call".to_owned()),
            ));
        }
        reply
            .detail
            .ok_or_else(|| PluginError::new("invalid_record", "plugin returned no result"))
    }

    fn seed_budget_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            budget::PLUGIN,
            budget::MANIFEST,
            "winstrata-strata-budget",
            "budget collector manifest is not the official plugin",
        )
    }

    fn seed_storage_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            storage::PLUGIN,
            storage::MANIFEST,
            "winstrata-strata-storage",
            "storage manifest is not the official plugin",
        )
    }

    fn seed_tag_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            tag::PLUGIN,
            tag::MANIFEST,
            "winstrata-strata-tag",
            "tag manifest is not the official plugin",
        )
    }

    fn seed_net_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            net::PLUGIN,
            net::MANIFEST,
            "winstrata-strata-net",
            "net manifest is not the official plugin",
        )
    }

    fn seed_disk_collector(&mut self) -> Result<(), PluginError> {
        self.seed_builtin(
            disk::PLUGIN,
            disk::MANIFEST,
            "winstrata-strata-disk",
            "disk manifest is not the official plugin",
        )
    }

    fn disk_call(&mut self, capability: &str, payload: &str) -> Result<String, PluginError> {
        if !matches!(
            capability,
            "disk.observe" | "disk.smart" | "disk.io" | "disk.budget"
        ) {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.disk",
            ));
        }
        let forwarded = disk::inject_host_context(payload, std::process::id(), self.budget_paused)?;
        let detail = self.invoke_raw(disk::PLUGIN, capability, &forwarded)?;
        let mut sequence = self
            .live
            .get(disk::PLUGIN)
            .map(|live| live.sequence)
            .unwrap_or(0);
        let events = disk::build_disk_events(&self.epoch, &mut sequence, capability, &detail)?;
        if let Some(live) = self.live.get_mut(disk::PLUGIN) {
            live.sequence = sequence;
        }
        if let Some(bus) = self.bus.clone() {
            for event in events {
                if self.budget_paused
                    && !matches!(event.record, winstrata_protocols::Record::Gap { .. })
                {
                    continue;
                }
                bus.publish(event)
                    .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
            }
        }
        Ok(detail)
    }

    fn net_call(&mut self, capability: &str, payload: &str) -> Result<String, PluginError> {
        match capability {
            "net.observe" => {
                let forwarded = net::build_observe_payload(
                    payload,
                    std::process::id(),
                    &self.collection_scope.interfaces,
                    self.budget_paused,
                    self.packets.policy(),
                    self.packets.cap_bytes(),
                    self.packets.staged_count(),
                    self.packets.retained_bytes(),
                    self.packets.discarded(),
                )?;
                let detail = self.invoke_raw(net::PLUGIN, capability, &forwarded)?;
                if !self.budget_paused {
                    let mut sequence = self
                        .live
                        .get(net::PLUGIN)
                        .map(|live| live.sequence)
                        .unwrap_or(0);
                    let events = net::build_observe_events(&self.epoch, &mut sequence, &detail)?;
                    if let Some(live) = self.live.get_mut(net::PLUGIN) {
                        live.sequence = sequence;
                    }
                    if let Some(bus) = self.bus.clone() {
                        for event in events {
                            bus.publish(event).map_err(|error| {
                                PluginError::new(error.error.code(), error.error.detail())
                            })?;
                        }
                    }
                }
                Ok(detail)
            }
            "net.topology" | "net.discover" => {
                if payload.len() > 1024 || payload.chars().any(char::is_control) {
                    return Err(PluginError::new(
                        "invalid_record",
                        "net payload does not fit a plugin frame",
                    ));
                }
                // 首次拓扑可能带出一次采样。只接受展示字段，采集范围始终取宿主授权。
                let query;
                let payload = if capability == "net.topology" {
                    query = net::topology_request(
                        payload,
                        std::process::id(),
                        &self.collection_scope.interfaces,
                        self.budget_paused,
                    )?;
                    &query
                } else {
                    payload
                };
                let detail = self.invoke_raw(net::PLUGIN, capability, payload)?;
                if !self.budget_paused
                    && let Some(bus) = self.bus.clone()
                {
                    let event_type = if capability == "net.topology" {
                        "net.topology"
                    } else {
                        "net.discovery"
                    };
                    let subject = if capability == "net.topology" {
                        "topology"
                    } else {
                        "discovery"
                    };
                    let sequence = {
                        let live = self.live.get_mut(net::PLUGIN).ok_or_else(|| {
                            PluginError::new("not_running", "plugin process is not running")
                        })?;
                        live.sequence = live.sequence.saturating_add(1);
                        live.sequence
                    };
                    let event =
                        net::build_simple_event(&self.epoch, sequence, event_type, subject, "ok")?;
                    bus.publish(event).map_err(|error| {
                        PluginError::new(error.error.code(), error.error.detail())
                    })?;
                }
                Ok(detail)
            }
            "net.policy" => {
                let (policy, cap, normalized) =
                    net::parse_policy_request(payload, self.packet_cap)?;
                let detail = self.invoke_raw(net::PLUGIN, capability, &normalized)?;
                self.packets.set_policy(policy);
                if cap != self.packet_cap {
                    self.packets.set_cap(cap);
                    self.packet_cap = cap;
                }
                Ok(detail)
            }
            "net.tag" => {
                if self.budget_paused {
                    return Err(PluginError::new(
                        "budget_paused",
                        "resource budget has paused risk capture tagging",
                    ));
                }
                let now_ns = unix_ns();
                let parsed = net::parse_tag_request(payload, now_ns)?;
                let _ = self.invoke_raw(net::PLUGIN, capability, &parsed.frame_payload)?;
                let (link_type, timestamp_ns, protocol, bytes) = match self
                    .packets
                    .authorize_capture(parsed.packet_id, parsed.net_tag.as_ref())
                {
                    Ok(item) => item,
                    Err(failure) => {
                        let event_name = match &failure {
                            crate::network::PersistFailure::Unavailable => Some("tag.late"),
                            crate::network::PersistFailure::MemoryOnly
                            | crate::network::PersistFailure::Untagged
                            | crate::network::PersistFailure::TagRejected
                            | crate::network::PersistFailure::UnknownPacket => Some("tag.rejected"),
                            crate::network::PersistFailure::Io(_) => None,
                        };
                        if let Some(event_name) = event_name {
                            self.publish_net_tag_event(
                                event_name,
                                parsed.packet_id,
                                failure.code(),
                            )?;
                        }
                        return Err(net::map_persist_failure(failure));
                    }
                };
                if parsed.hybrid_tag.is_none() {
                    self.publish_net_tag_event("tag.rejected", parsed.packet_id, "tag_rejected")?;
                    return Err(PluginError::new("tag_rejected", "risk tag was rejected"));
                }
                let byte_len = bytes.len();
                let (capture_id, write) = net::build_capture_write(
                    &self.epoch,
                    parsed.packet_id,
                    link_type,
                    timestamp_ns,
                    bytes,
                    parsed.hybrid_tag,
                )?;
                let state = self.tree_path("state", net::PLUGIN)?;
                let commit = crate::commit_plugin_capture(&state, write)?;
                self.publish_net_tag_event("tag.applied", parsed.packet_id, "applied")?;
                let response = serde_json::json!({
                    "ok": true,
                    "committed": true,
                    "commit": commit,
                    "capture_id": capture_id,
                    "packet_id": parsed.packet_id,
                    "bytes": byte_len,
                    "link_type": link_type,
                    "protocol": protocol,
                    "safety": "none"
                })
                .to_string();
                Ok(response)
            }
            "net.export" => {
                let parsed = net::parse_export_request(payload)?;
                let _ = self.invoke_raw(net::PLUGIN, capability, &parsed.frame_payload)?;
                let state = self.tree_path("state", net::PLUGIN)?;
                let report = crate::export_plugin_pcapng(&state, &parsed.ids, &parsed.path)?;
                let response = serde_json::json!({
                    "ok": true,
                    "exported": true,
                    "packets": report.packets,
                    "bytes": report.bytes,
                    "safety": "none"
                })
                .to_string();
                Ok(response)
            }
            _ => Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.net",
            )),
        }
    }

    fn publish_net_tag_event(
        &mut self,
        event_type: &str,
        packet_id: u64,
        code: &str,
    ) -> Result<(), PluginError> {
        let Some(bus) = self.bus.clone() else {
            return Ok(());
        };
        let sequence = if let Some(live) = self.live.get_mut(tag::PLUGIN) {
            live.sequence = live.sequence.saturating_add(1);
            live.sequence
        } else {
            return Ok(());
        };
        let event = net::tag_bus_event(&self.epoch, sequence, event_type, packet_id, code)?;
        bus.publish(event)
            .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        Ok(())
    }

    fn tag_apply(
        &mut self,
        actor: &str,
        actor_id: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        self.running(tag::PLUGIN)?;
        let paused = self.live.get(tag::PLUGIN).is_some_and(|live| live.paused);
        let capture = tag_capture(payload)
            .map(|id| self.capture_path(id))
            .transpose()?;
        let prepared = tag::prepare_apply(
            actor,
            actor_id,
            payload,
            paused,
            unix_ns(),
            &mut self.packets,
            capture,
        )?;
        let detail = self.invoke_tag("tag.apply", &prepared.request, prepared.path.as_deref())?;
        self.publish_tag(&detail)?;
        Ok(detail)
    }

    fn tag_policy(
        &mut self,
        actor: &str,
        actor_id: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        self.running(tag::PLUGIN)?;
        let prepared = tag::prepare_policy(actor, actor_id, payload, unix_ns(), self.packet_cap)?;
        let detail = self.invoke_tag("tag.policy", &prepared.request, None)?;
        if let Some((policy, cap)) = prepared.policy {
            self.packets.set_policy(policy);
            if cap != self.packet_cap {
                self.packets.set_cap(cap);
                self.packet_cap = cap;
            }
        }
        Ok(detail)
    }

    fn invoke_tag(
        &mut self,
        capability: &str,
        payload: &str,
        rollback: Option<&std::path::Path>,
    ) -> Result<String, PluginError> {
        let mut frame = PluginFrame::request("invoke");
        frame.capability = Some(capability.to_owned());
        frame.payload = Some(payload.to_owned());
        let reply = match self.exchange(tag::PLUGIN, &frame) {
            Ok(reply) => reply,
            Err(error) => {
                if let Some(path) = rollback {
                    let _ = fs::remove_file(path);
                }
                return Err(error);
            }
        };
        let pid = self.live.get(tag::PLUGIN).map(Live::pid).unwrap_or(0);
        if reply.pid != Some(pid) || reply.ok != Some(true) {
            if let Some(path) = rollback {
                let _ = fs::remove_file(path);
            }
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                reply
                    .detail
                    .unwrap_or_else(|| "plugin rejected the call".to_owned()),
            ));
        }
        reply
            .detail
            .ok_or_else(|| PluginError::new("invalid_record", "plugin returned no result"))
    }

    fn forward_script_tag(&mut self, detail: &str) -> Result<Option<String>, PluginError> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(detail) else {
            return Ok(None);
        };
        if value.get("code").and_then(serde_json::Value::as_str) != Some("tag_request") {
            return Ok(None);
        }
        let script = value
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !self.live.contains_key(tag::PLUGIN) {
            return Ok(Some(
                serde_json::json!({
                    "ok": false,
                    "code": "tag_unavailable",
                    "id": script,
                    "safety": "none"
                })
                .to_string(),
            ));
        }
        let payload = serde_json::json!({
            "kind": value.get("kind").and_then(serde_json::Value::as_str).unwrap_or(""),
            "subject": value.get("subject").and_then(serde_json::Value::as_str).unwrap_or(""),
            "packet": value.get("packet").and_then(serde_json::Value::as_u64).unwrap_or(0),
            "reason": value.get("reason").and_then(serde_json::Value::as_str).unwrap_or(""),
            "source": value.get("source").and_then(serde_json::Value::as_str).unwrap_or(""),
            "confidence": value.get("confidence").and_then(serde_json::Value::as_str).unwrap_or(""),
            "evidence": value.get("evidence").and_then(serde_json::Value::as_str).unwrap_or(""),
            "attribution": value.get("attribution").and_then(serde_json::Value::as_str).unwrap_or(""),
        })
        .to_string();
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(PluginError::new(
                "invalid_record",
                "script tag does not fit a plugin frame",
            ));
        }
        Ok(Some(self.tag_apply("script", script, &payload)?))
    }

    fn forward_script_storage(&mut self, detail: &str) -> Result<Option<String>, PluginError> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(detail) else {
            return Ok(None);
        };
        if value.get("code").and_then(serde_json::Value::as_str) != Some("storage_request") {
            return Ok(None);
        }
        if value.get("confirm").and_then(serde_json::Value::as_bool) == Some(true) {
            return Ok(Some(
                serde_json::json!({"ok": true, "code": "confirmation_required", "deleted": false})
                    .to_string(),
            ));
        }
        let action = value
            .get("action")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let capability = match action {
            "configure" => "storage.configure",
            "decline" => "storage.decline",
            "propose" => "storage.propose",
            "status" => "storage.status",
            _ => {
                return Ok(Some(
                    serde_json::json!({"ok": false, "code": "rejected", "deleted": false})
                        .to_string(),
                ));
            }
        };
        if !self.live.contains_key(storage::PLUGIN) {
            return Ok(Some(
                serde_json::json!({"ok": false, "code": "not_running", "deleted": false})
                    .to_string(),
            ));
        }
        let payload = serde_json::json!({
            "op": action,
            "capture_first": value.get("capture_first").cloned().unwrap_or(serde_json::Value::Null),
            "capture_repeat": value.get("capture_repeat").cloned().unwrap_or(serde_json::Value::Null),
            "log_first": value.get("log_first").cloned().unwrap_or(serde_json::Value::Null),
            "log_repeat": value.get("log_repeat").cloned().unwrap_or(serde_json::Value::Null),
            "category": value.get("category").cloned().unwrap_or(serde_json::Value::Null),
            "scope": value.get("scope").cloned().unwrap_or(serde_json::Value::Null),
            "confirm": false
        })
        .to_string();
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(PluginError::new(
                "invalid_record",
                "script storage request does not fit a plugin frame",
            ));
        }
        let mut frame = PluginFrame::request("invoke");
        frame.capability = Some(capability.to_owned());
        frame.payload = Some(payload);
        let reply = self.exchange(storage::PLUGIN, &frame)?;
        let pid = self.live.get(storage::PLUGIN).map(Live::pid).unwrap_or(0);
        if reply.pid != Some(pid) || reply.ok != Some(true) {
            return Err(PluginError::new(
                static_code(reply.code.as_deref()),
                reply
                    .detail
                    .unwrap_or_else(|| "storage plugin rejected the call".to_owned()),
            ));
        }
        reply
            .detail
            .map(Some)
            .ok_or_else(|| PluginError::new("invalid_record", "storage plugin returned no result"))
    }

    fn publish_tag(&mut self, detail: &str) -> Result<(), PluginError> {
        let value: serde_json::Value = serde_json::from_str(detail)
            .map_err(|_| PluginError::new("invalid_record", "tag result is not json"))?;
        let code = value
            .get("code")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let Some(event_type) = tag::event_type(code) else {
            return Ok(());
        };
        let Some(bus) = self.bus.clone() else {
            return Ok(());
        };
        let sequence =
            {
                let live = self.live.get_mut(tag::PLUGIN).ok_or_else(|| {
                    PluginError::new("not_running", "plugin process is not running")
                })?;
                let next = live.sequence.checked_add(1).ok_or_else(|| {
                    PluginError::new("resource_limit", "tag sequence is exhausted")
                })?;
                live.sequence = next;
                next
            };
        let event = tag::observation(&self.epoch, sequence, event_type, &value)?;
        bus.publish(event)
            .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        Ok(())
    }

    fn capture_path(&self, id: u64) -> Result<PathBuf, PluginError> {
        let dir = self.tree_path("state", tag::PLUGIN)?.join("captures");
        fs::create_dir_all(&dir)?;
        Ok(dir.join(format!("p{id}.bin")))
    }

    fn invoke_payload(
        &mut self,
        provider: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if matches!(provider, PROCESS_PLUGIN | SERVICES_PLUGIN | STARTUP_PLUGIN)
            && payload.starts_with("activity-v1/")
        {
            return Err(PluginError::new("permission_denied", "host-only process transfer"));
        }
        if provider == security::PLUGIN && payload.starts_with("persistence-v1/") {
            return Err(PluginError::new("permission_denied", "host-only persistence transfer"));
        }
        if provider == dependency::PLUGIN
            && (payload.starts_with("services-v1/") || payload.starts_with("startup-v1/"))
        {
            return Err(PluginError::new("permission_denied", "host-only dependency transfer"));
        }
        if provider == PULSE_PLUGIN
            && (payload.starts_with("archive-v1/") || payload.starts_with("buffer-v1/"))
        {
            return Err(PluginError::new("permission_denied", "host-only Pulse transfer"));
        }
        if provider == health::PLUGIN && capability == "health.observe" {
            let counters = self.attached_counters();
            let text = health::snapshot_text(unix_ns(), self.plugin_faults(), counters.bus, counters.scheduler);
            if text.len() > 1024 || text.chars().any(char::is_control) {
                return Err(PluginError::new(
                    "invalid_record",
                    "health snapshot does not fit a plugin frame",
                ));
            }
            return Ok(text);
        }
        if provider == budget::PLUGIN && capability == "budget.regulate" {
            return self.budget_payload(payload);
        }
        Ok(payload.to_owned())
    }

    fn attached_counters(&self) -> health::Counters {
        health::Counters {
            bus: self.bus.as_ref().map(EventBus::stats),
            scheduler: self.scheduler.as_ref().map(SchedulerHandle::stats),
        }
    }

    fn budget_payload(&mut self, caller: &str) -> Result<String, PluginError> {
        let update = budget::parse_limits(caller)?;
        let (cpu, base) = budget::sample_cpu(self.budget_cpu.as_ref());
        self.budget_cpu = base;
        let text = self.pressure_payload(&update, cpu, self.attached_counters())?;
        self.pending_budget = Some(update);
        Ok(text)
    }

    fn pressure_payload(
        &self, update: &budget::LimitUpdate, cpu: budget::CpuView, counters: health::Counters,
    ) -> Result<String, PluginError> {
        // 丢失数和排队数必须来自同一次加锁读取。
        budget::payload(update, &budget::Pressure {
            rss_kib: budget::rss_kib(),
            cpu,
            queued: counters.bus.map(|s| count_u64(s.queued)),
            lost: counters.bus.map(|s| s.lost),
            sched_queued: counters.scheduler.map(|s| count_u64(s.queued)),
            plugin_queued: self.plugin_queue_depth(update),
        })
    }

    fn plugin_queue_depth(&self, update: &budget::LimitUpdate) -> Option<u64> {
        let id = match &update.plugin {
            budget::PluginLimit::Clear => return None,
            budget::PluginLimit::Set { id, .. } => id.as_str(),
            budget::PluginLimit::Keep => self.budget_plugin.as_deref()?,
        };
        let live = self.live.get(id)?;
        let queued = live
            .subscriptions
            .iter()
            .map(|subscription| subscription.backlog().0)
            .sum::<usize>();
        Some(count_u64(queued))
    }

    fn apply_budget(&mut self, detail: &str) -> Result<(), PluginError> {
        let decision = budget::parse_decision(detail)?;
        let update = self.pending_budget.take();
        match decision.action {
            budget::Action::Keep => Ok(()),
            budget::Action::Hold | budget::Action::Resume => {
                self.remember_budget_plugin(update.as_ref());
                if self.budget_paused { self.activity_readers.clear(); }
                self.budget_paused = false;
                Ok(())
            }
            budget::Action::Pause => {
                if decision.loss {
                    self.publish_budget_loss()?;
                }
                self.remember_budget_plugin(update.as_ref());
                self.activity_readers.clear();
                self.forget_persistence()?;
                self.budget_paused = true;
                Ok(())
            }
        }
    }

    fn remember_budget_plugin(&mut self, update: Option<&budget::LimitUpdate>) {
        let Some(update) = update else {
            return;
        };
        match &update.plugin {
            budget::PluginLimit::Keep => {}
            budget::PluginLimit::Clear => self.budget_plugin = None,
            budget::PluginLimit::Set { id, .. } => self.budget_plugin = Some(id.clone()),
        }
    }

    fn publish_budget_loss(&mut self) -> Result<(), PluginError> {
        let bus = self
            .bus
            .clone()
            .ok_or_else(|| PluginError::new("bus_unavailable", "plugin host has no event bus"))?;
        let sequence = self.budget_sequence.checked_add(1).ok_or_else(|| {
            PluginError::new("resource_limit", "budget loss sequence is exhausted")
        })?;
        let event = budget::loss_event(&self.epoch, sequence)?;
        bus.publish(event)
            .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        self.budget_sequence = sequence;
        Ok(())
    }

    fn plugin_faults(&self) -> u64 {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.availability.as_str(), "faulted" | "unavailable"))
            .count() as u64
    }
    fn save(&self) -> Result<(), PluginError> {
        let stored = StoredHost {
            version: Version::CURRENT,
            entries: self
                .entries
                .iter()
                .map(|entry| StoredEntry {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    kind: entry.kind.as_str().to_owned(),
                    version: entry.version,
                    enabled: entry.enabled,
                    pin: entry.pin,
                    grants: entry
                        .grants
                        .iter()
                        .map(|item| item.as_str().to_owned())
                        .collect(),
                    pending: entry
                        .pending
                        .iter()
                        .map(|item| item.as_str().to_owned())
                        .collect(),
                    loaded: entry.loaded,
                    availability: entry.availability.clone(),
                })
                .collect(),
            registry_enabled: self.registry_enabled,
            registry_availability: self.registry_availability.clone(),
            registry_scope: self
                .registry_scope
                .iter()
                .map(|(hive, subkey)| StoredRegistryKey {
                    hive: hive.clone(),
                    subkey: subkey.clone(),
                })
                .collect(),
            env_enabled: self.env_enabled,
            env_availability: self.env_availability.clone(),
            env_scope: self
                .env_scope
                .iter()
                .map(|(hive, subkey)| StoredRegistryKey {
                    hive: hive.clone(),
                    subkey: subkey.clone(),
                })
                .collect(),
            trace_enabled: self.trace_enabled,
            trace_availability: self.trace_availability.clone(),
            trace_scope: if self.trace_scope_implicit {
                Vec::new()
            } else {
                self.trace_scope.clone()
            },
        };
        files::write_json(self.anchor(), "host.json", &stored)?;
        Ok(())
    }

    fn audit(&self, id: &str, action: &str, result: &str, code: &str) -> Result<(), PluginError> {
        let line = serde_json::json!({
            "unix_ns": unix_ns().to_string(),
            "plugin": id,
            "action": action,
            "result": result,
            "code": code,
        });
        let text = serde_json::to_string(&line)
            .map_err(|error| PluginError::new("invalid_record", error.to_string()))?;
        append_line(&self.history_path(id)?, &text)
    }

    fn history_path(&self, id: &str) -> Result<PathBuf, PluginError> {
        if !safe_id(id) {
            return Err(PluginError::new(
                "invalid_input",
                "plugin id is not a safe token",
            ));
        }
        let dir = self
            .anchor()
            .child(std::ffi::OsStr::new("history"), true, true)?;
        // 句柄路径在目录关闭后失效，历史文件必须落在真实目录上。
        Ok(fs::canonicalize(dir.io_path())?.join(format!("{id}.jsonl")))
    }

    fn anchor(&self) -> &Anchor {
        &self.root
    }

    fn ensure_dir(&self, tree: &str, id: &str) -> Result<Anchor, PluginError> {
        if !safe_id(id) || !safe_tree(tree) {
            return Err(PluginError::new("invalid_input", "plugin path is not safe"));
        }
        let parent = self
            .anchor()
            .child(std::ffi::OsStr::new(tree), true, true)?;
        Ok(parent.child(std::ffi::OsStr::new(id), true, true)?)
    }

    fn tree_path(&self, tree: &str, id: &str) -> Result<PathBuf, PluginError> {
        Ok(fs::canonicalize(self.ensure_dir(tree, id)?.io_path())?)
    }

    fn member_path(&self, tree: &str, id: &str, name: &str) -> Result<PathBuf, PluginError> {
        if !allowed_file(name) {
            return Err(PluginError::new(
                "invalid_package",
                "package file name is not allowed",
            ));
        }
        Ok(self.tree_path(tree, id)?.join(name))
    }

    fn write_tree(
        &self,
        tree: &str,
        id: &str,
        files: &[(String, Vec<u8>)],
    ) -> Result<(), PluginError> {
        let dir = fs::canonicalize(self.ensure_dir(tree, id)?.io_path())?;
        if dir.exists() {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let metadata = fs::symlink_metadata(entry.path())?;
                if metadata.file_type().is_file() {
                    fs::remove_file(entry.path())?;
                }
            }
        }
        for (name, bytes) in files {
            if !allowed_file(name) {
                return Err(PluginError::new(
                    "invalid_package",
                    "package file name is not allowed",
                ));
            }
            write_private(&dir.join(name), bytes)?;
        }
        Ok(())
    }

    fn read_tree(&self, tree: &str, id: &str) -> Result<Vec<(String, Vec<u8>)>, PluginError> {
        let dir = self.tree_path(tree, id)?;
        read_package(&dir)
    }

    fn remove_tree(&self, tree: &str, id: &str) -> Result<(), PluginError> {
        if !safe_id(id) || !safe_tree(tree) {
            return Err(PluginError::new("invalid_input", "plugin path is not safe"));
        }
        let parent = self
            .anchor()
            .child(std::ffi::OsStr::new(tree), true, true)?;
        let path = fs::canonicalize(parent.io_path())?.join(id);
        if path.exists() {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }
}

fn tag_capture(payload: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    if value.get("kind").and_then(serde_json::Value::as_str) != Some("packet") {
        return None;
    }
    match value.get("packet").and_then(serde_json::Value::as_u64) {
        Some(id) if id > 0 => Some(id),
        _ => None,
    }
}

fn static_code(code: Option<&str>) -> &'static str {
    match code {
        Some("ok") => "ok",
        Some("rejected") => "rejected",
        Some("missing") => "missing",
        Some("unavailable") => "unavailable",
        Some("faulted") => "faulted",
        Some("disabled") => "disabled",
        Some("timeout") => "timeout",
        Some("toolchain_missing") => "toolchain_missing",
        Some("isolation_unavailable") => "isolation_unavailable",
        Some("preset_present") => "preset_present",
        Some("permission_denied") => "permission_denied",
        Some("pending_script") => "pending_script",
        Some("dependency_missing") => "dependency_missing",
        Some("invalid_input") => "invalid_input",
        Some("invalid_record") => "invalid_record",
        Some("paused") => "paused",
        Some("policy_rejected") => "policy_rejected",
        Some("memory_only") => "memory_only",
        Some("untagged") => "untagged",
        Some("tag_rejected") => "tag_rejected",
        Some("unknown_packet") => "unknown_packet",
        Some("too_late") => "too_late",
        Some("discovery_disabled") => "discovery_disabled",
        Some("unauthorized_range") => "unauthorized_range",
        Some("budget_exceeded") => "budget_exceeded",
        Some("rate_limited") => "rate_limited",
        Some("busy") => "busy",
        Some("changed_during_inspection") => "changed_during_inspection",
        Some("missing_base") => "missing_base",
        Some("has_dependents") => "has_dependents",
        Some("checksum_mismatch") => "checksum_mismatch",
        Some("traversal_denied") => "traversal_denied",
        Some("authorization_required") => "authorization_required",
        Some("read_only_violation") => "read_only_violation",
        Some("remote_rejected") => "remote_rejected",
        Some("action_denied") => "action_denied",
        Some("session_inactive") => "session_inactive",
        Some("protected_target") => "protected_target",
        _ => "rejected",
    }
}

fn trace_fallback_scope(roots: &[PathBuf]) -> Result<Vec<String>, PluginError> {
    let scope = winstrata_strata_trace::Scope::from_paths(roots)
        .map_err(|error| PluginError::new(error.code(), error.detail()))?;
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let profile = std::env::var_os(key).map(PathBuf::from).unwrap_or_default();
    let mut saved = Vec::with_capacity(scope.paths().len());
    for path in scope.paths() {
        let Some(text) = path.to_str() else {
            return Err(PluginError::new("collector_fault", "invalid trace scope"));
        };
        let Ok(metadata) = fs::symlink_metadata(path) else {
            return Err(PluginError::new("collector_fault", "invalid trace scope"));
        };
        if metadata.file_type().is_symlink()
            || !metadata.is_dir()
            || crate::scope::foreign_private(path, Some(&profile))
        {
            return Err(PluginError::new("collector_fault", "invalid trace scope"));
        }
        saved.push(text.to_owned());
    }
    Ok(saved)
}

fn collector_beside(runtime: &Path, stem: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    };
    let path = runtime.parent()?.join(name);
    path.is_file().then_some(path)
}

fn pulse_beside(runtime: &Path) -> Option<PathBuf> {
    collector_beside(runtime, "winstrata-strata-pulse")
}

fn official(id: &str) -> Option<&'static OfficialPlugin> {
    OFFICIAL.iter().find(|plugin| plugin.id == id)
}

fn batch_allowed(id: &str) -> bool {
    official(id).is_none_or(|plugin| plugin.batch)
}

fn parse_permissions(values: &[String]) -> Result<Vec<Permission>, PluginError> {
    values
        .iter()
        .map(|value| {
            Permission::parse(value).map_err(|_| {
                PluginError::new("invalid_record", "stored permission is not recognized")
            })
        })
        .collect()
}

fn manifest_from(files: &[(String, Vec<u8>)]) -> Result<Manifest, PluginError> {
    let bytes = files
        .iter()
        .find(|(name, _)| name == "manifest.json")
        .map(|(_, bytes)| bytes.as_slice())
        .ok_or_else(|| PluginError::new("invalid_manifest", "manifest.json is missing"))?;
    let text = std::str::from_utf8(bytes)
        .map_err(|_| PluginError::new("invalid_manifest", "manifest.json is not UTF-8"))?;
    match Manifest::from_json(text) {
        Ok(manifest) => Ok(manifest),
        Err(_) if claims_rescue(text) => Err(PluginError::new(
            "rescue_isolated",
            "rescue authority is isolated to strata.rescue",
        )),
        Err(error) => Err(manifest_error(error)),
    }
}

/// 协议层会折叠自定义诊断，宿主仍要单独识别越权的救援标记。
fn claims_rescue(text: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return false;
    };
    value.get("rescue").and_then(serde_json::Value::as_bool) == Some(true)
        && value.get("id").and_then(serde_json::Value::as_str) != Some("strata.rescue")
}

fn manifest_error(error: winstrata_protocols::ProtocolError) -> PluginError {
    let code = if error.to_string().contains("rescue authority") {
        "rescue_isolated"
    } else if error.code.as_str() == "unsupported_version" {
        "unsupported_version"
    } else {
        "invalid_manifest"
    };
    PluginError::new(code, error.to_string())
}

fn read_package(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, PluginError> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| {
        PluginError::new(
            "invalid_package",
            format!("package directory cannot be read: {error}"),
        )
    })?;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(PluginError::new(
                "invalid_package",
                "package file name is not UTF-8",
            ));
        };
        if !allowed_file(name) {
            return Err(PluginError::new(
                "invalid_package",
                "package file name is not allowed",
            ));
        }
        let metadata = fs::symlink_metadata(entry.path())?;
        if !metadata.file_type().is_file() {
            return Err(PluginError::new(
                "invalid_package",
                "package entries must be regular files",
            ));
        }
        if metadata.len() > MAX_PACKAGE_FILE {
            return Err(PluginError::new(
                "invalid_package",
                "package file is larger than 64 KiB",
            ));
        }
        files.push((name.to_owned(), fs::read(entry.path())?));
        if files.len() > MAX_PACKAGE_FILES {
            return Err(PluginError::new(
                "invalid_package",
                "package has too many files",
            ));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn allowed_file(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=48).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(*byte, b'.' | b'_' | b'-')
        })
        && !name.contains("..")
        && !name.starts_with('.')
}

fn safe_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(*byte, b'.' | b'-')
        })
        && !id.contains("..")
        && !id.ends_with('.')
}

fn safe_tree(tree: &str) -> bool {
    matches!(
        tree,
        "packages" | "recovery" | "state" | "staging" | "history"
    )
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), PluginError> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)?;
    Ok(())
}

fn append_line(path: &Path, line: &str) -> Result<(), PluginError> {
    let mut existing = match fs::read_to_string(path) {
        Ok(text) => text.lines().map(str::to_owned).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    existing.push(line.to_owned());
    if existing.len() > MAX_HISTORY_LINES {
        let skip = existing.len() - MAX_HISTORY_LINES;
        existing.drain(0..skip);
    }
    let mut body = existing.join("\n");
    body.push('\n');
    write_private(path, body.as_bytes())
}

fn count_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn unix_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn plugin_event(
    epoch: &str,
    plugin: &str,
    sequence: u64,
    event_type: &str,
    pid: u32,
) -> Result<Event, PluginError> {
    let evidence = Id::new(format!("pid={pid}"))
        .map_err(|error| PluginError::new("invalid_record", error.to_string()))?;
    Ok(Event {
        version: Version::CURRENT,
        source: Source {
            device: Id::new("local-plugin-host").map_err(manifest_error)?,
            provider: Id::new(plugin).map_err(manifest_error)?,
            epoch: Id::new(epoch).map_err(manifest_error)?,
        },
        sequence: Counter::new(sequence).map_err(manifest_error)?,
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns()),
            precision_ns: None,
        },
        record: EventRecord::Observation {
            event_type: Id::new(event_type).map_err(manifest_error)?,
            subject: Some(winstrata_protocols::ObjectRef {
                kind: Id::new("plugin").map_err(manifest_error)?,
                id: Id::new(plugin).map_err(manifest_error)?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed { evidence },
            completeness: Completeness::Complete,
        },
    })
}
