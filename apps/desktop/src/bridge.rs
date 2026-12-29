use std::collections::HashMap;
use winstrata_core::{EventBus, LanguageRequirement, Limits, Onboarding, PulseFrame, pulse_frame, pulse_readings};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use winstrata_core::{Core, DiskPolicy, PluginHost, RunState, StorageState};
use winstrata_service::Endpoint;

use crate::observe;
use crate::processes::ProcessSampler;
use crate::startup::Startup;
use crate::prefs::{
    ClosePreference, DashboardLayout, Language, Preferences, Theme, UiStyle, system_locale,
    TRAY_IMMEDIATE, validate_tray_release_secs,
};
use crate::session::{self, FollowUp};

const ACTION_HIDE: u8 = 1;
const ACTION_QUIT: u8 = 2;
const ACTION_MINIMIZE: u8 = 3;
const ACTION_TOGGLE_MAXIMIZE: u8 = 4;
const ACTION_START_DRAG: u8 = 5;
const ACTION_SYNC_APPEARANCE: u8 = 6;

pub const APPEARANCE_DARK: u8 = 1;
pub const APPEARANCE_DESKTOP_BACKDROP: u8 = 2;

pub const WEBVIEW_STATE_UNAVAILABLE: u8 = 0;
pub const WEBVIEW_STATE_ATTACHED: u8 = 1;
pub const WEBVIEW_STATE_HIDDEN_PAUSED: u8 = 2;
pub const WEBVIEW_STATE_RELEASING: u8 = 3;
pub const WEBVIEW_STATE_RELEASED: u8 = 4;
pub const WEBVIEW_STATE_UNSUPPORTED: u8 = 5;

/// 官方静态路由白名单（与 `packages/ui/compose/entry.tsx` 保持同步；
/// 后续与 U05-C 汇合时同步增补 `/history/apps`）。
pub const OFFICIAL_ROUTES: [&str; 20] = [
    "/",
    "/analytics",
    "/history",
    "/history/pulse",
    "/plugins",
    "/activity",
    "/activity/shared",
    "/activity/dependencies",
    "/activity/security",
    "/telemetry",
    "/network",
    "/disks",
    "/service",
    "/self-usage",
    "/settings",
    "/settings/capture-policy",
    "/scripts",
    "/filters",
    "/tags",
    "/storage",
];

// 许可仅对应一次真实的托盘隐藏。不保留任何表单值、路径、令牌或授权资料。
#[derive(Default)]
struct HiddenPage {
    generation: u64,
    hidden: bool,
    ready: bool,
}

pub struct TrayLifecycle {
    page: Mutex<HiddenPage>,
    delay_secs: AtomicU32,
    delay_dirty: AtomicBool,
    webview_state: AtomicU8,
    release_count: AtomicU64,
    last_released_unix_ms: AtomicU64,
}

impl TrayLifecycle {
    pub fn new(delay_secs: u32) -> Self {
        let initial_state = if cfg!(windows) {
            WEBVIEW_STATE_UNAVAILABLE
        } else {
            WEBVIEW_STATE_UNSUPPORTED
        };
        Self {
            page: Mutex::default(),
            delay_secs: AtomicU32::new(delay_secs),
            delay_dirty: AtomicBool::new(false),
            webview_state: AtomicU8::new(initial_state),
            release_count: AtomicU64::new(0),
            last_released_unix_ms: AtomicU64::new(0),
        }
    }

    pub fn delay_secs(&self) -> u32 {
        self.delay_secs.load(Ordering::Acquire)
    }

    pub fn set_delay_secs(&self, seconds: u32) {
        self.delay_secs.store(seconds, Ordering::Release);
        self.delay_dirty.store(true, Ordering::Release);
    }

    #[doc(hidden)]
    pub fn take_delay_dirty(&self) -> bool {
        self.delay_dirty.swap(false, Ordering::AcqRel)
    }

    #[cfg(any(windows, test))]
    pub(crate) fn mark_hidden(&self, hidden: bool) {
        if let Ok(mut page) = self.page.lock() {
            page.generation = page.generation.wrapping_add(1);
            page.hidden = hidden;
            page.ready = false;
        }
    }

    fn current_hide(&self) -> Option<u64> {
        let page = self.page.lock().ok()?;
        (page.hidden && !page.ready).then_some(page.generation)
    }

    fn confirm_hidden(&self, generation: u64) -> bool {
        let Ok(mut page) = self.page.lock() else { return false };
        if !page.hidden || page.ready || page.generation != generation {
            return false;
        }
        page.ready = true;
        self.delay_dirty.store(true, Ordering::Release);
        true
    }

    #[cfg(any(windows, test))]
    pub(crate) fn release_delay(&self) -> Option<std::time::Duration> {
        let page = self.page.lock().ok()?;
        if !page.hidden || !page.ready {
            return None;
        }
        match self.delay_secs() {
            0 => None,
            TRAY_IMMEDIATE => Some(std::time::Duration::ZERO),
            secs => Some(std::time::Duration::from_secs(secs.into())),
        }
    }

    pub fn webview_state(&self) -> u8 {
        self.webview_state.load(Ordering::Acquire)
    }

    #[doc(hidden)]
    pub fn set_webview_state(&self, state: u8) {
        self.webview_state.store(state, Ordering::Release);
    }

    #[doc(hidden)]
    pub fn record_release(&self, unix_ms: u64) {
        self.release_count.fetch_add(1, Ordering::AcqRel);
        self.last_released_unix_ms.store(unix_ms, Ordering::Release);
    }

    pub fn release_count(&self) -> u64 {
        self.release_count.load(Ordering::Acquire)
    }

    pub fn last_released_unix_ms(&self) -> Option<u64> {
        let value = self.last_released_unix_ms.load(Ordering::Acquire);
        (value > 0).then_some(value)
    }

    pub fn webview_state_name(&self) -> &'static str {
        if !cfg!(windows) {
            return "unsupported";
        }
        match self.webview_state() {
            WEBVIEW_STATE_ATTACHED => "attached",
            WEBVIEW_STATE_HIDDEN_PAUSED => "hidden_paused",
            WEBVIEW_STATE_RELEASING => "releasing",
            WEBVIEW_STATE_RELEASED => "released",
            WEBVIEW_STATE_UNSUPPORTED => "unsupported",
            _ => "unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct UiResume {
    route: &'static str,
    sidebar_collapsed: bool,
    plugin_filter: &'static str,
}

// 会话凭据在桥接生命周期内固定。认证和登记无需等待插件采样，也不延长宿主生命。
struct BridgeSession {
    token: String,
    activity: Mutex<Option<winstrata_core::ActivityRequests>>,
}

struct Shared {
    directory: PathBuf,
    assets: PathBuf,
    locator: PathBuf,
    endpoint: Option<Endpoint>,
    preferences: Preferences,
    close_pending: bool,
    core: Option<Core>,
    monitor: Option<Monitor>,
    drivers: String,
    startup: Startup,
    processes: ProcessSampler,
    usage: crate::self_usage::Sampler,
    tray: Arc<TrayLifecycle>,
    ui_resume: Option<UiResume>,
}

impl Shared {
    fn clear_ui_resume_if_unavailable(&mut self) -> bool {
        let unavailable = match self.core.as_mut() {
            Some(core) => {
                !matches!(core.storage_state(), StorageState::Ready)
                    || !core.protection().is_ok_and(|p| !p.locked)
            }
            None => true,
        };
        if unavailable {
            self.ui_resume = None;
        }
        unavailable
    }

    fn check_monitor(&mut self) {
        self.clear_ui_resume_if_unavailable();
        if self.monitor.is_some() && !self.core.as_mut().is_some_and(can_monitor) {
            self.monitor = None;
        }
    }

    fn record_startup(&mut self, server: Option<u32>) {
        self.startup.observe(self.core.as_mut(), server);
    }
}

fn can_monitor(core: &mut Core) -> bool {
    core.run_state() == RunState::Live
        && !core.paused()
        && matches!(core.storage_state(), StorageState::Ready)
        && core.protection().is_ok_and(|p| !p.locked)
}

const SAMPLERS: [&str; 3] = ["strata.process", "strata.services", "strata.startup"];

const ACTIVITY_PLUGINS: [&str; 3] = ["strata.process", "strata.apps", "strata.dependency"];

// All 24 non-rescue official plugins. `strata.rescue` stays strictly excluded (`batch: false`).
// 冷启动先让服务和启动项开始枚举，安全与依赖页仍按原期限取全新的配对样本。
const MONITORS: [&str; 24] = [
    "strata.services",
    "strata.startup",
    "strata.security",
    "strata.apps",
    "strata.dependency",
    "strata.process",
    "strata.pulse",
    "strata.disk",
    "strata.net",
    "strata.health",
    "strata.budget",
    "strata.filter",
    "strata.script",
    "strata.trace",
    "strata.registry",
    "strata.env",
    "strata.tag",
    "strata.storage",
    "strata.trust",
    "strata.update",
    "strata.snapshot",
    "strata.rules",
    "strata.timeline",
    "strata.mcp",
];

struct Monitor {
    host: Box<PluginHost>,
    // 只允许操作本次实时会话中新建、未附加额外权限的脚本。宿主退出后不能用旧 ID 重放。
    drafts: HashMap<String, bool>,
    tools_ready: bool,
}

impl Monitor {
    fn clear_drafts(&mut self) {
        // 脚本启用仅对本次会话有效，先停用本次会话的脚本再释放工作台。
        for (id, enabled) in self.drafts.drain() {
            if enabled {
                let payload = json!({"op":"disable-script", "id":id}).to_string();
                let _ = self
                    .host
                    .call("strata.script", "script.workbench", &payload);
            }
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.clear_drafts();
    }
}

fn bind_script_tools(host: &mut PluginHost) -> Option<()> {
    let version = |text: &str| {
        let mut parts = text.split('.');
        let result = (
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        );
        parts.next().is_none().then_some(result)
    };
    let declared: Value =
        serde_json::from_str(include_str!("../../../toolchains/runtimes.json")).ok()?;
    let package: Value = serde_json::from_str(include_str!("../../../package.json")).ok()?;
    let node_version = package["engines"]["node"].as_str()?;
    let requirement = LanguageRequirement {
        python_minimum: version(declared["python_minimum"].as_str()?)?,
        node_exact: version(node_version)?,
    };
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?;
    let sdk = if bin.join("sdk").is_dir() {
        bin.join("sdk")
    } else {
        project.join("sdk")
    };

    // 显式路径无效时拒绝；未指定时只认程序旁或当前项目构建树内的固定布局。
    // 不按当前工作目录、PATH、用户安装目录或网页输入查找解释器。
    let executable = |key: &str, relative: &str| -> Option<PathBuf> {
        if let Some(value) = std::env::var_os(key).filter(|v| !v.is_empty()) {
            let path = PathBuf::from(value);
            return (path.is_absolute() && path.is_file()).then_some(path);
        }
        #[cfg(windows)]
        {
            let local = bin.join(".winstrata").join(relative);
            if local.is_file() {
                return Some(local);
            }
            let project = project.canonicalize().ok()?;
            let exe = exe.canonicalize().ok()?;
            if exe.starts_with(project.join("target"))
                || exe.starts_with(project.join(".winstrata"))
            {
                let path = project.join(".winstrata").join(relative);
                return path.is_file().then_some(path);
            }
        }
        #[cfg(not(windows))]
        let _ = relative;
        None
    };
    let python = executable("WINSTRATA_PYTHON", "venv/Scripts/python.exe")?;
    let node = executable(
        "WINSTRATA_NODE",
        &format!("toolchain/node-v{node_version}-win-x64/node.exe"),
    )?;
    host.bind_languages(&python, &node, &sdk, &requirement).ok()
}

fn denied(stream: &TcpStream) -> io::Result<()> {
    write_status(stream, 403, "application/json", br#"{"error":"forbidden"}"#)
}

impl Monitor {
    fn open(core: &mut Core) -> io::Result<Self> {
        let runtime = observe::runtime_binary()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "runtime_missing"))?;
        let host = core.open_plugins(&runtime).map_err(io::Error::other)?;
        Ok(Self {
            host: Box::new(host),
            drafts: HashMap::new(),
            tools_ready: false,
        })
    }

    fn start(&mut self, id: &str) -> io::Result<()> {
        if id == "strata.script" {
            self.host
                .attach_bus(EventBus::new(Limits::standard()).map_err(io::Error::other)?);
            // 未绑定解释器的工作台只提供编辑能力，不从页面或 PATH 接受解释器。
            self.tools_ready = bind_script_tools(&mut self.host).is_some();
        }
        if SAMPLERS.contains(&id) || id == "strata.apps" {
            self.host.start_activity_view(id).map_err(io::Error::other)?;
        } else {
            self.host.start(id).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

fn selected(record: &Onboarding, id: &str) -> bool {
    record.opted_in.iter().any(|item| item == id)
}

fn in_scope(record: &Onboarding, id: &str) -> bool {
    !record.scope.roots.is_empty()
        && (id != "strata.net" || !record.scope.interfaces.is_empty())
        && (!ACTIVITY_PLUGINS.contains(&id) || record.scope.watches_processes())
}

// opt-in 是用户唯一的监控选择。先检查新增项目，再保存意向；引导未完成时只记录意向。
// 这里的适配器清单不影响第三方插件的安装、授权和通用生命周期接口。
fn apply_monitor_command(
    core: &mut Core,
    monitor: &mut Option<Monitor>,
    command: &Value,
    name: &str,
) -> io::Result<FollowUp> {
    let before = core.onboarding()?;
    let choosing = name == "opt-in" && before.complete;
    let changed = command.get("changed").and_then(Value::as_str);
    if name == "opt-in"
        && let Some(id) = changed
    {
        let Some(ids) = command["ids"].as_array() else {
            return Err(io::Error::new(ErrorKind::InvalidInput, "invalid record"));
        };
        // 用户重试旧记录中已选择、但未启用的一项时，允许目标集合保持不变。
        // 同一请求不能借该项重试来改变其它插件的状态。
        let valid = choosing
            && (MONITORS.contains(&id) || (selected(&before, id) && !ids.iter().any(|item| item == id)))
            && ids.iter().all(|item| item.as_str().is_some_and(|key| key == id || selected(&before, key)))
            && before.opted_in.iter().all(|key| key == id || ids.iter().any(|item| item == key));
        if !valid {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "invalid selection",
            ));
        }
    }
    let mut fresh = None;
    if choosing {
        if core.protection()?.locked || !matches!(core.storage_state(), StorageState::Ready) {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "workspace_unavailable",
            ));
        }
        for id in MONITORS {
            if (selected(&before, id) && changed != Some(id))
                || !command["ids"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|item| item == id))
            {
                continue;
            }
            if !in_scope(&before, id) {
                return Err(io::Error::new(ErrorKind::InvalidInput, "scope_required"));
            }
            if monitor.is_none() && fresh.is_none() {
                fresh = Some(Monitor::open(core)?);
            }
            let active = monitor.as_ref().or(fresh.as_ref()).expect("monitor opened");
            active
                .host
                .monitor_candidate(id)
                .map_err(|error| io::Error::new(ErrorKind::PermissionDenied, error.code()))?;
        }
    }
    // 先关闭原范围的队列，再写新授权。采集器失联时也不能阻止撤权。
    let mut resume_pulse = false;
    if let Some(active) = monitor.as_mut()
        && selected(&before, "strata.pulse")
        && session::changes_pulse_access(&before, command)?
    {
        if core.protection()?.encrypted {
            if active.host.pulse_archive_status().is_some_and(|s| s.active)
                && active.host.set_pulse_archive(false).is_err()
            {
                let _ = active.host.stop("strata.pulse");
            }
        } else if active.host.report("strata.pulse").is_ok_and(|p| p.phase == "running") {
            // 先交付旧范围的尾批。保留同一个授权实例，直到确定撤选或不再有可用范围。
            if active.host.pause("strata.pulse").is_ok() {
                resume_pulse = true;
            } else {
                // 写入失败不能妨碍撤权，也不允许旧队列跨越授权边界。
                let _ = active.host.stop("strata.pulse");
            }
        }
    }
    let follow = match session::apply(core, command) {
        Ok(follow) => follow,
        Err(error) => {
            if resume_pulse && let Some(active) = monitor.as_mut()
                && core.onboarding().is_ok_and(|record| {
                    record.scope == before.scope && selected(&record, "strata.pulse")
                })
            {
                let _ = active.host.resume("strata.pulse");
            }
            return Err(error);
        }
    };
    let record = core.onboarding()?;
    if !record.complete || core.protection()?.locked {
        return Ok(follow);
    }
    let live = can_monitor(core);
    let finishing = !before.complete;
    let scope_ready = |id: &str| {
        name == "set-scope"
            && (id == "strata.net" || ACTIVITY_PLUGINS.contains(&id))
            && selected(&record, id)
            && !in_scope(&before, id)
            && in_scope(&record, id)
    };
    let any = MONITORS.into_iter().any(|id| {
        selected(&record, id) || selected(&before, id) || (choosing && changed == Some(id))
    });
    if !any || (!finishing && !choosing && !live && !MONITORS.into_iter().any(scope_ready)) {
        return Ok(follow);
    }
    if monitor.is_none() && fresh.is_none() {
        match Monitor::open(core) {
            Ok(host) => fresh = Some(host),
            Err(_) if !choosing => return Ok(follow),
            Err(error) => return Err(error),
        }
    }
    if live && monitor.is_none() {
        *monitor = fresh.take();
    }
    let active = monitor.as_mut().or(fresh.as_mut()).expect("monitor opened");
    active
        .host
        .set_collection_scope(record.scope.clone())
        .map_err(io::Error::other)?;
    if resume_pulse && live && selected(&record, "strata.pulse") && in_scope(&record, "strata.pulse") {
        active.host.resume("strata.pulse").map_err(io::Error::other)?;
    }
    for id in MONITORS {
        let was_selected = selected(&before, id);
        let wanted = selected(&record, id);
        if !wanted {
            if choosing
                && (was_selected || changed == Some(id))
                && active.host.report(id).is_ok_and(|p| p.enabled)
            {
                if id == "strata.script" {
                    active.clear_drafts();
                }
                // 即使权限被撤销、实现故障或采集范围已清空，也能关闭。
                active.host.disable(id).map_err(io::Error::other)?;
            }
            continue;
        }
        if !in_scope(&record, id) {
            if active
                .host
                .report(id)
                .is_ok_and(|p| p.phase == "running" || p.phase == "paused" || p.pid.is_some())
            {
                if id == "strata.script" {
                    active.clear_drafts();
                }
                active.host.stop(id).map_err(io::Error::other)?;
            }
            continue;
        }
        if choosing && was_selected && changed != Some(id) {
            continue;
        }
        let Ok(mut report) = active.host.monitor_candidate(id) else {
            continue;
        };
        if !report.enabled && (choosing || finishing || scope_ready(id)) {
            report = active
                .host
                .set_monitor_enabled(&report, true)
                .map_err(io::Error::other)?;
        }
        if live
            && report.enabled
            && report.phase != "running"
            && let Err(error) = active.start(id)
            && choosing
        {
            return Err(error);
        }
    }
    Ok(follow)
}

// 每条命令绑定插件身份和当前进程。确认前不得切换宿主状态，也不代用户启动实例。
fn sampler_command(
    core: &mut Core,
    host: &mut PluginHost,
    name: &str,
    command: &Value,
) -> Result<Value, &'static str> {
    if command.as_object().is_none_or(|args| args.len() != 3) {
        return Err("forbidden");
    }
    let id = command["plugin"].as_str().ok_or("forbidden")?;
    let pid = command["pid"].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("forbidden")?;
    if !SAMPLERS.contains(&id) {
        return Err("forbidden");
    }
    let record = core.onboarding().map_err(|_| "forbidden")?;
    if !record.complete || !selected(&record, id) || !in_scope(&record, id) {
        return Err("forbidden");
    }
    let report = host.monitor_candidate(id).map_err(|_| "forbidden")?;
    if report.pid != Some(pid) || !report.enabled {
        return Err("forbidden");
    }
    let result = match name {
        "pause-sampler" if report.phase == "running" => host.pause(id),
        "resume-sampler" if report.phase == "paused" => host.resume(id),
        "sampler-status" if matches!(report.phase.as_str(), "running" | "paused") => {
            let capability = match id {
                "strata.process" => "process.observe",
                "strata.services" => "services.observe",
                "strata.startup" => "startup.observe",
                _ => return Err("forbidden"),
            };
            let text = host.call(id, capability, "status").map_err(|_| "sampler_unavailable")?;
            let (samples, quality) = text.strip_prefix("samples=")
                .and_then(|s| s.split_once(" quality="))
                .ok_or("sampler_unavailable")?;
            if samples.parse::<u64>().is_err()
                || !matches!(quality, "ok" | "waiting" | "partial" | "unavailable")
            {
                return Err("sampler_unavailable");
            }
            return Ok(json!({"ok":true,"phase":report.phase,"samples":samples,"quality":quality}));
        }
        _ => return Err("forbidden"),
    };
    let confirmed = result.map_err(|_| "sampler_unavailable")?;
    Ok(json!({"ok":true,"phase":confirmed.phase}))
}

pub struct Bridge {
    address: SocketAddr,
    token: String,
    stop: Arc<AtomicBool>,
    action: Arc<AtomicU8>,
    appearance: Arc<AtomicU8>,
    tray: Arc<TrayLifecycle>,
    thread: Option<JoinHandle<()>>,
}

fn appearance_flags(prefs: &Preferences) -> u8 {
    let mut flags = 0u8;
    let dark = matches!(prefs.theme, Some(Theme::BlackAcrylic))
        || (matches!(prefs.theme, Some(Theme::LiquidGlass))
            && prefs
                .ui_style
                .as_ref()
                .is_some_and(|style| style.glass_preset == "5B"));
    if dark {
        flags |= APPEARANCE_DARK;
    }
    let desktop_backdrop = prefs
        .ui_style
        .as_ref()
        .map(|style| style.backdrop == "desktop")
        .unwrap_or(true);
    if desktop_backdrop {
        flags |= APPEARANCE_DESKTOP_BACKDROP;
    }
    flags
}

impl Bridge {
    pub fn start(
        directory: PathBuf,
        assets: PathBuf,
        locator: PathBuf,
        endpoint: Option<Endpoint>,
    ) -> io::Result<Self> {
        let startup = Startup::begin();
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let address = listener.local_addr()?;
        let token = random_token()?;
        let preferences = Preferences::load(&directory)?;
        let drivers = if endpoint.is_some() {
            "not_requested"
        } else {
            "not_configured"
        };
        let appearance = Arc::new(AtomicU8::new(appearance_flags(&preferences)));
        let tray = Arc::new(TrayLifecycle::new(preferences.effective_tray_release_secs()));
        let session = Arc::new(BridgeSession { token: token.clone(), activity: Mutex::default() });
        let shared = Arc::new(Mutex::new(Shared {
            directory,
            assets,
            locator,
            endpoint,
            preferences,
            close_pending: false,
            core: None,
            monitor: None,
            drivers: drivers.to_owned(),
            startup,
            processes: ProcessSampler::new(),
            usage: crate::self_usage::Sampler::default(),
            tray: Arc::clone(&tray),
            ui_resume: None,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let action = Arc::new(AtomicU8::new(0));
        let thread_stop = Arc::clone(&stop);
        let thread_action = Arc::clone(&action);
        let thread_appearance = Arc::clone(&appearance);
        let thread = thread::spawn(move || {
            accept_loop(listener, shared, session, thread_stop, thread_action, thread_appearance)
        });
        Ok(Self {
            address,
            token,
            stop,
            action,
            appearance,
            tray,
            thread: Some(thread),
        })
    }

    pub fn url(&self) -> String {
        format!("http://{}/?token={}", self.address, self.token)
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn action(&self) -> Arc<AtomicU8> {
        Arc::clone(&self.action)
    }

    pub fn appearance(&self) -> Arc<AtomicU8> {
        Arc::clone(&self.appearance)
    }

    pub fn tray_lifecycle(&self) -> Arc<TrayLifecycle> {
        Arc::clone(&self.tray)
    }

    pub fn request_close(&self) {
        if let Ok(mut stream) = TcpStream::connect(self.address) {
            let _ = stream.write_all(b"GET /close-request HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.address);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn accept_loop(
    listener: TcpListener,
    shared: Arc<Mutex<Shared>>,
    session: Arc<BridgeSession>,
    stop: Arc<AtomicBool>,
    action: Arc<AtomicU8>,
    appearance: Arc<AtomicU8>,
) {
    // 浏览器只需少量并发连接。弱引用让完成的套接字立刻关闭，退出时仍能打断未完成的请求。
    const MAX_CLIENTS: usize = 16;
    let mut workers: Vec<(JoinHandle<()>, std::sync::Weak<TcpStream>)> = Vec::new();
    while !stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, _)) => {
                // 退出时 Drop 主动连接唤醒阻塞中的 accept，空闲时无需轮询。
                if stop.load(Ordering::Acquire) {
                    break;
                }
                // 已关闭连接的线程可能尚在执行平台退出回调，不再占用连接名额。
                workers.retain(|(worker, socket)| socket.strong_count() != 0 && !worker.is_finished());
                if workers.len() >= MAX_CLIENTS {
                    continue;
                }
                let shared = Arc::clone(&shared);
                let session = Arc::clone(&session);
                let action = Arc::clone(&action);
                let appearance = Arc::clone(&appearance);
                let socket = Arc::new(stream);
                let weak = Arc::downgrade(&socket);
                let stopping = Arc::clone(&stop);
                if let Ok(worker) = thread::Builder::new().spawn(move || {
                    let _ = handle(&socket, &shared, &session, &action, &appearance, &stopping);
                }) {
                    workers.push((worker, weak));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    for (_, socket) in &workers {
        if let Some(socket) = socket.upgrade() {
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
    }
    for (worker, _) in workers {
        let _ = worker.join();
    }
    if stop.load(Ordering::Acquire) && let Ok(mut guard) = shared.lock() {
        let Shared { startup, core, locator, .. } = &mut *guard;
        startup.finish(core, locator);
    }
}

#[cfg(test)]
#[test]
fn oversized_command_returns_complete_413_with_unread_body() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    for _ in 0..8 {
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        client.write_all(&[b'x'; 17 * 1024]).unwrap();
        reject_oversize(&server).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 413 "));
        assert_eq!(body, r#"{"error":"too_large"}"#);
    }
}

// Send the rejection first. Closing a socket with unread loopback data can
// reset the peer before it sees the 413. Discard only data already queued,
// with a fixed budget and no wait for a client that stopped sending.
fn reject_oversize(mut stream: &TcpStream) -> io::Result<()> {
    write_status(stream, 413, "application/json", b"{\"error\":\"too_large\"}")?;
    stream.shutdown(std::net::Shutdown::Write)?;
    stream.set_nonblocking(true)?;
    let mut chunk = [0u8; 1024];
    for _ in 0..64 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
    Ok(())
}

fn handle(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    session: &BridgeSession,
    action: &AtomicU8,
    appearance: &AtomicU8,
    stop: &AtomicBool,
) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let read_chunk = |bytes: &mut [u8]| {
        let mut socket = stream;
        loop {
            if stop.load(Ordering::Acquire) {
                return Ok(0);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::Error::from(ErrorKind::TimedOut));
            }
            // Windows 上 shutdown 未必能立即打断另一个线程中已阻塞的读取。
            socket.set_read_timeout(Some(left.min(Duration::from_millis(100))))?;
            match socket.read(bytes) {
                Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                result => return result,
            }
        }
    };
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    let header_end;
    loop {
        let read = read_chunk(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > 16 * 1024 {
            return reject_oversize(stream);
        }
        if let Some(end) = buffer.windows(4).position(|mark| mark == b"\r\n\r\n") {
            header_end = end;
            break;
        }
    }
    let head = String::from_utf8_lossy(&buffer[..header_end]);
    let mut lines = head.lines();
    let request = lines.next().unwrap_or("");
    let mut parts = request.split(' ');
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let Some(length) = content_length(&head) else {
        return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
    };
    if length > 16 * 1024 {
        return reject_oversize(stream);
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < length {
        let read = read_chunk(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        body.extend_from_slice(&chunk[..read]);
        if body.len() > 16 * 1024 {
            return reject_oversize(stream);
        }
    }
    body.truncate(length);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let cookie_ok = cookie_token(&head).is_some_and(|value| value == session.token);
    if path == "/" && method == "GET" {
        let expected = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
        let Some(token) = query_token(query).filter(|t| *t == session.token) else {
            return write_status(stream, 403, "application/json", b"{\"error\":\"forbidden\"}");
        };
        let file = expected.assets.join("index.html");
        drop(expected);
        let page = std::fs::read(&file).unwrap_or_else(|_| b"missing official gui".to_vec());
        return write_page(stream, &page, token);
    }
    if !cookie_ok && path != "/close-request" {
        return write_status(stream, 403, "application/json", b"{\"error\":\"forbidden\"}");
    }
    match (method, path) {
        ("GET", "/state") => state_response(stream, shared),
        ("GET", "/close-request") => close_request(stream, shared),
        ("POST", "/command") => command_response(stream, shared, session, action, appearance, stop, &body),
        ("GET", "/shell.js") => file_response(stream, shared, "shell.js", "text/javascript; charset=utf-8"),
        ("GET", "/layout.css") => file_response(stream, shared, "layout.css", "text/css; charset=utf-8"),
        ("GET", "/glass.css") => file_response(stream, shared, "glass.css", "text/css; charset=utf-8"),
        ("GET", "/shell.css") => file_response(stream, shared, "shell.css", "text/css; charset=utf-8"),
        ("GET", "/moments.css") => file_response(stream, shared, "moments.css", "text/css; charset=utf-8"),
        ("GET", "/NOTICES.txt") => file_response(stream, shared, "NOTICES.txt", "text/plain; charset=utf-8"),
        _ => write_status(stream, 404, "application/json", b"{\"error\":\"not_found\"}"),
    }
}

fn state_response(stream: &TcpStream, shared: &Mutex<Shared>) -> io::Result<()> {
    let mut guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    let mut server = None;
    guard.check_monitor();
    if let Some(active) = guard.monitor.as_mut()
        && active.host.reap_activity_providers().is_err()
    {
        drop(guard);
        return write_status(stream, 503, "application/json", br#"{"error":"host_unavailable"}"#);
    }
    let Shared { core, locator, drivers, endpoint, monitor, .. } = &mut *guard;
    let mut body = session::view(core, locator, endpoint.as_ref(), drivers, &mut server, monitor.as_ref().map(|m| m.host.as_ref()));
    guard.record_startup(server);
    guard.clear_ui_resume_if_unavailable();
    if let Some(object) = body.fields.as_object_mut() {
        let supported = body
            .plugins
            .iter()
            .filter(|p| MONITORS.contains(&p.id.as_str()) && p.kind == "builtin")
            .filter(|p| p.enabled || (p.pending.is_empty() && !p.grants.is_empty()
                && !matches!(p.availability.as_str(), "not_observed" | "implementation_absent" | "unavailable")))
            .map(|p| &p.id)
            .collect::<Vec<_>>();
        object.insert("supportedMonitors".into(), json!(supported));
        object.insert("startup".into(), guard.startup.view());
        let onboarding_language = object
            .get("onboarding")
            .and_then(|value| value.get("language"))
            .and_then(Value::as_str)
            .and_then(|value| match value {
                "zh-CN" => Some(Language::ZhCn),
                "en" => Some(Language::En),
                _ => None,
            });
        let effective_language = guard.preferences.language.or(onboarding_language);
        let last_released = guard.tray.last_released_unix_ms().map(|ms| ms.to_string());
        object.insert("theme".into(), json!(guard.preferences.theme));
        object.insert("language".into(), json!(effective_language));
        object.insert("systemLocale".into(), json!(system_locale()));
        object.insert("close".into(), json!(guard.preferences.close));
        object.insert("closePending".into(), json!(guard.close_pending));
        object.insert("dashboard".into(), json!(guard.preferences.dashboard));
        object.insert("uiStyle".into(), json!(guard.preferences.ui_style));
        object.insert("nativeChrome".into(), json!(cfg!(windows)));
        object.insert("compression".into(), json!(winstrata_core::compression_stats()));
        object.insert(
            "trayRelease".into(),
            json!({
                "delaySecs": if guard.preferences.tray_release_immediate {
                    json!("immediate")
                } else {
                    json!(guard.tray.delay_secs())
                },
                "configured": guard.preferences.tray_release_immediate || guard.preferences.tray_release_secs.is_some(),
                "supported": cfg!(windows),
                "webviewState": guard.tray.webview_state_name(),
                "releaseCount": guard.tray.release_count(),
                "lastReleasedUnixMs": last_released,
            }),
        );
        object.insert("uiResume".into(), json!(guard.ui_resume));
    }
    drop(guard);
    let mut bytes = Vec::with_capacity(8192);
    serde_json::to_writer(&mut bytes, &body).map_err(io::Error::other)?;
    write_status(stream, 200, "application/json", &bytes)
}

fn close_request(stream: &TcpStream, shared: &Mutex<Shared>) -> io::Result<()> {
    let mut guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    match guard.preferences.close {
        Some(ClosePreference::Tray) => {
            write_status(stream, 200, "application/json", b"{\"action\":\"hide\"}")
        }
        Some(ClosePreference::Exit) => {
            write_status(stream, 200, "application/json", b"{\"action\":\"exit\"}")
        }
        Some(ClosePreference::Ask) | None => {
            guard.close_pending = true;
            write_status(stream, 200, "application/json", b"{\"action\":\"ask\"}")
        }
    }
}

fn activity_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    session: &BridgeSession,
    command: &Value,
) -> io::Result<()> {
    // 安全查看只允许明确的文件选择。仅传入真实的进程提供方时才读取模块。
    let security = command["command"] == "security-view";
    let resources = command["command"] == "resource-preview";
    let disk = command["command"] == "disk-preview";
    let fields = if security || resources { 4 } else { 3 };
    if command.as_object().is_none_or(|args| args.len() != fields) { return denied(stream); }
    let pid = |key: &str| command[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|&n| n > 0);
    let (name, key) = if security { ("strata.security", "securityPid") }
        else if resources { ("strata.health", "healthPid") }
        else if disk { ("strata.pulse", "pulsePid") }
        else { ("strata.apps", "appsPid") };
    let Some(consumer) = pid(key) else { return denied(stream); };
    let source = match command.get("sourcePid") {
        Some(Value::Null) if security => None,
        _ => match pid("sourcePid") { Some(id) => Some(id), None => return denied(stream) },
    };
    let intake = session.activity.lock().map_err(|_| io::Error::other("activity lock"))?.clone();
    let Some(intake) = intake else { return denied(stream); };
    let ticket = if resources {
        let (Some(pulse), Some(budget)) = (source, pid("budgetPid")) else { return denied(stream); };
        intake.register_resources(pulse, consumer, budget)
    } else if disk {
        let Some(disk_pid) = source else { return denied(stream); };
        intake.register_disk(disk_pid, consumer)
    } else if security {
        let Some(paths) = command["paths"].as_array().filter(|a| a.len() <= 4) else {
            return denied(stream);
        };
        let Some(paths) = paths.iter().map(|p| p.as_str().map(PathBuf::from)).collect::<Option<Vec<_>>>()
            else { return denied(stream) };
        intake.register_security(source, consumer, &paths)
    } else {
        let Some(source) = source else { return denied(stream) };
        intake.register(source, consumer)
    };
    let request = match ticket {
        Ok(request) => request,
        Err(error) if error.code() == "resource_limit" => {
            return write_status(stream, 400, "application/json", br#"{"error":"busy"}"#);
        }
        Err(error) if error.code() == "invalid_input" => {
            return write_status(stream, 400, "application/json", br#"{"error":"invalid_input"}"#);
        }
        Err(_) => return denied(stream),
    };
    // 登记锁已经释放。所有插件操作仍由当前用户的会话锁保护。
    let mut guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
    let Some(active) = guard.monitor.as_mut() else { return denied(stream); };
    let provider = if resources { "strata.pulse" } else if disk { "strata.disk" } else { "strata.process" };
    for (id, expected) in [(provider, source), (name, Some(consumer))] {
        let Some(expected) = expected else { continue };
        if !active.host.report(id).is_ok_and(|report| report.pid == Some(expected)) {
            return denied(stream);
        }
    }
    let result = if resources {
        active.host.deliver_resources(request).map(|reading| serde_json::to_vec(reading.as_ref()))
    } else if disk {
        active.host.deliver_disk(request).map(|reading| serde_json::to_vec(reading.as_ref()))
    } else if security {
        active.host.deliver_security(request).map(|reading| serde_json::to_vec(reading.as_ref()))
    } else {
        active.host.deliver_activity(request).map(|reading| serde_json::to_vec(reading.as_ref()))
    };
    guard.check_monitor();
    if guard.monitor.is_none() { return denied(stream); }
    let (status, bytes) = match result {
        Ok(bytes) => (200, bytes?),
        Err(error) if matches!(error.code(), "locked" | "permission_denied") => {
            return denied(stream);
        }
        Err(error) => (400, serde_json::to_vec(&json!({"error": error.code()}))?),
    };
    drop(guard);
    write_status(stream, status, "application/json", &bytes)
}

// 只受理有界选择和宿主发布的游标。调用方、传输分块与权限判断全部留在宿主。
fn dependency_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    session: &BridgeSession,
    command: &Value,
) -> io::Result<()> {
    let pid = |key: &str| command[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
    let opt_pid = |key: &str| match command.get(key) {
        Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .map(Some)
            .ok_or(()),
        None => Err(()),
    };
    let (Some(source), Some(consumer)) = (pid("sourcePid"), pid("dependencyPid")) else {
        return denied(stream);
    };
    let op = command["op"].as_str().unwrap_or_default();
    let size = command.as_object().map_or(0, |args| args.len());
    // 读者号仅随续页和释放返回。首次登记不接受客户端指定的组或授权信息。
    let reader = match command.get("reader") {
        None => None,
        Some(value) if matches!(op, "page" | "clear") => {
            let Some(id) = value.as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| *n > 0)
                else { return denied(stream) };
            Some(id)
        }
        _ => return denied(stream),
    };
    let mut extra_services = None;
    let mut extra_startup = None;
    let mut request = match (op, size - usize::from(reader.is_some())) {
        ("programs", 4) | ("activity", 5) => None,
        ("clear", 5) if command["sample"].as_str().is_some_and(|s| !s.is_empty() && s.len() <= 80) => None,
        ("trace", 5) if command["paths"].is_array() => Some(json!({"op":op,"paths":command["paths"]})),
        ("trace", 7) if command["paths"].is_array() => {
            let (Ok(svc), Ok(st)) = (opt_pid("servicesPid"), opt_pid("startupPid")) else {
                return denied(stream);
            };
            if (svc.is_none() && st.is_none())
                || svc.is_some_and(|id| id == source || id == consumer)
                || st.is_some_and(|id| id == source || id == consumer)
                || svc.is_some_and(|id| st == Some(id))
            {
                return denied(stream);
            }
            extra_services = svc;
            extra_startup = st;
            Some(json!({"op":op,"paths":command["paths"]}))
        }
        ("page", 7) if command["paths"].is_array() && command["sample"].is_string()
            && command["offset"].is_u64() => Some(json!({
                "op":op,"paths":command["paths"],"sample":command["sample"],"offset":command["offset"]
            })),
        _ => return denied(stream),
    };
    if let (Some(request), Some(id)) = (&mut request, reader) { request["reader"] = json!(id); }
    enum Pending {
        Single(winstrata_core::ActivityRequest),
        Details([winstrata_core::ActivityRequest; 2]),
    }
    let ticket = if matches!(op, "programs" | "trace" | "activity") {
        let intake = session.activity.lock().map_err(|_| io::Error::other("activity lock"))?.clone();
        let Some(intake) = intake else { return denied(stream) };
        let pending = match &request {
            Some(body) => intake
                .register_dependencies_with_persistence(
                    source,
                    consumer,
                    &body.to_string(),
                    extra_services,
                    extra_startup,
                )
                .map(Pending::Single),
            None if op == "activity" => {
                let Some(apps) = pid("appsPid") else { return denied(stream) };
                intake.register_program_details(source, consumer, apps).map(Pending::Details)
            }
            None => intake.register_programs(source, consumer).map(Pending::Single),
        };
        match pending {
            Ok(ticket) => Some(ticket),
            Err(error) if error.code() == "resource_limit" => {
                return write_status(stream, 400, "application/json", br#"{"error":"busy"}"#);
            }
            Err(error) if matches!(error.code(), "locked" | "permission_denied" | "not_running") => {
                return denied(stream);
            }
            Err(error) => return write_status(stream, 400, "application/json",
                &serde_json::to_vec(&json!({"error":error.code()}))?),
        }
    } else { None };
    let mut guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
    let Some(active) = guard.monitor.as_mut() else { return denied(stream) };
    let host = &mut active.host;
    for (id, expected) in [
        ("strata.process", Some(source)),
        ("strata.dependency", Some(consumer)),
        ("strata.services", extra_services),
        ("strata.startup", extra_startup),
    ] {
        let Some(expected) = expected else { continue };
        if !host.report(id).is_ok_and(|p| p.pid == Some(expected)) { return denied(stream); }
    }
    let result = if let Some(Pending::Details(pair)) = ticket {
        #[derive(serde::Serialize)]
        struct Details<'a> {
            list: &'a winstrata_core::DependencyPrograms,
            activity: &'a winstrata_core::SharedActivity,
        }
        match host.deliver_program_details(pair) {
            Ok((list, activity)) => Ok(serde_json::to_vec(&Details { list: &list, activity: &activity })?),
            Err(error) => Err(error),
        }
    } else if let Some(Pending::Single(ticket)) = ticket {
        if op == "programs" {
            match host.deliver_programs(ticket) {
                Ok(data) => Ok(serde_json::to_vec(data.as_ref())?),
                Err(error) => Err(error),
            }
        } else {
            host.deliver_dependencies(ticket).map(String::into_bytes)
        }
    } else if let Some(request) = request {
        host.shared_dependencies(source, consumer, &request.to_string()).map(String::into_bytes)
    } else {
        host.release_dependency_reader(source, consumer, command["sample"].as_str().unwrap_or_default(), reader)
            .map(|()| br#"{"ok":true}"#.to_vec())
    };
    guard.check_monitor();
    if guard.monitor.is_none() { return denied(stream); }
    drop(guard);
    match result {
        Ok(bytes) => write_status(stream, 200, "application/json", &bytes),
        Err(error) if matches!(error.code(), "locked" | "permission_denied" | "not_running") => denied(stream),
        Err(error) => write_status(stream, 400, "application/json", &serde_json::to_vec(&json!({
            "error": error.code()
        }))?),
    }
}

// 共享服务与启动项持久化视图。op:"open" 固定 6 键且 flaggedOnly 初始为 false。
fn persistence_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    session: &BridgeSession,
    command: &Value,
) -> io::Result<()> {
    let pid = |key: &str| command[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|&n| n > 0);
    let opt_pid = |key: &str| match command.get(key) {
        Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0)
            .map(Some)
            .ok_or(()),
        None => Err(()),
    };
    let Some(security_pid) = pid("securityPid") else {
        return denied(stream);
    };
    let (Ok(services_pid), Ok(startup_pid)) = (opt_pid("servicesPid"), opt_pid("startupPid")) else {
        return denied(stream);
    };
    if (services_pid.is_none() && startup_pid.is_none())
        || services_pid == Some(security_pid)
        || startup_pid == Some(security_pid)
        || services_pid.is_some_and(|svc| startup_pid == Some(svc))
    {
        return denied(stream);
    }
    let op = command["op"].as_str().unwrap_or_default();
    let size = command.as_object().map_or(0, |args| args.len());
    let reader = match command.get("reader") {
        None => None,
        Some(value) if matches!(op, "page" | "clear") => {
            let Some(id) = value
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .filter(|&n| (1..=16).contains(&n))
            else {
                return denied(stream);
            };
            Some(id)
        }
        _ => return denied(stream),
    };
    enum Action<'a> {
        Open {
            kind: &'a str,
            ticket: winstrata_core::ActivityRequest,
        },
        Page {
            sample: &'a str,
            kind: &'a str,
            flagged_only: bool,
            offset: usize,
        },
        Clear {
            sample: &'a str,
        },
    }
    let valid_kind = |k: &str| matches!(k, "all" | "service" | "driver" | "startup" | "task");
    let kind_mismatch = |k: &str| {
        (matches!(k, "service" | "driver") && services_pid.is_none())
            || (matches!(k, "startup" | "task") && startup_pid.is_none())
    };
    let action = match (op, size - usize::from(reader.is_some())) {
        ("open", 6) => {
            let Some(kind) = command["kind"].as_str().filter(|k| valid_kind(k)) else {
                return denied(stream);
            };
            if kind_mismatch(kind) {
                return write_status(stream, 400, "application/json", br#"{"error":"invalid_input"}"#);
            }
            let intake = session
                .activity
                .lock()
                .map_err(|_| io::Error::other("activity lock"))?
                .clone();
            let Some(intake) = intake else {
                return denied(stream);
            };
            match intake.register_persistence(services_pid, startup_pid, security_pid, kind) {
                Ok(ticket) => Action::Open { kind, ticket },
                Err(error) if error.code() == "resource_limit" => {
                    return write_status(stream, 400, "application/json", br#"{"error":"busy"}"#);
                }
                Err(error) if error.code() == "invalid_input" => {
                    return write_status(stream, 400, "application/json", br#"{"error":"invalid_input"}"#);
                }
                Err(_) => return denied(stream),
            }
        }
        ("page", 9) => {
            let Some(sample) = command["sample"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 80)
            else {
                return denied(stream);
            };
            let Some(kind) = command["kind"].as_str().filter(|k| valid_kind(k)) else {
                return denied(stream);
            };
            let Some(flagged_only) = command["flaggedOnly"].as_bool() else {
                return denied(stream);
            };
            let Some(offset) = command["offset"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
            else {
                return denied(stream);
            };
            if kind_mismatch(kind) {
                return write_status(stream, 400, "application/json", br#"{"error":"invalid_input"}"#);
            }
            Action::Page {
                sample,
                kind,
                flagged_only,
                offset,
            }
        }
        ("clear", 6) => {
            let Some(sample) = command["sample"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 80)
            else {
                return denied(stream);
            };
            Action::Clear { sample }
        }
        _ => return denied(stream),
    };
    let mut guard = shared
        .lock()
        .map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
    let Some(active) = guard.monitor.as_mut() else {
        return denied(stream);
    };
    let host = &mut active.host;
    for (id, expected) in [
        ("strata.security", Some(security_pid)),
        ("strata.services", services_pid),
        ("strata.startup", startup_pid),
    ] {
        let Some(expected) = expected else { continue };
        if !host.report(id).is_ok_and(|p| p.pid == Some(expected)) {
            return denied(stream);
        }
    }
    let result = match action {
        Action::Open { kind, ticket } => host.deliver_persistence(ticket, kind).map(String::into_bytes),
        Action::Page {
            sample,
            kind,
            flagged_only,
            offset,
        } => host
            .persistence_page(
                services_pid,
                startup_pid,
                security_pid,
                sample,
                kind,
                flagged_only,
                offset,
                reader,
            )
            .map(String::into_bytes),
        Action::Clear { sample } => host
            .release_persistence_reader(services_pid, startup_pid, security_pid, sample, reader)
            .map(|()| br#"{"ok":true}"#.to_vec()),
    };
    guard.check_monitor();
    if guard.monitor.is_none() {
        return denied(stream);
    }
    drop(guard);
    match result {
        Ok(bytes) => write_status(stream, 200, "application/json", &bytes),
        Err(error) if matches!(error.code(), "locked" | "permission_denied" | "not_running") => {
            denied(stream)
        }
        Err(error) => write_status(
            stream,
            400,
            "application/json",
            &serde_json::to_vec(&json!({ "error": error.code() }))?,
        ),
    }
}

fn command_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    session: &BridgeSession,
    action: &AtomicU8,
    appearance: &AtomicU8,
    stop: &AtomicBool,
    body: &[u8],
) -> io::Result<()> {
    let command: Value = match serde_json::from_slice(body) {
        Ok(command) => command,
        Err(_) => {
            return write_status(
                stream,
                400,
                "application/json",
                b"{\"error\":\"invalid_record\"}",
            );
        }
    };
    let name = command.get("command").and_then(Value::as_str).unwrap_or("");
    if matches!(
        name,
        "subscribe"
            | "release"
            | "audit"
            | "uninstall"
            | "delete"
            | "rescue"
            | "grant"
            | "enable"
            | "disable"
            | "set-plugin-enabled"
            | "review-plugin"
    ) {
        return write_status(
            stream,
            403,
            "application/json",
            b"{\"error\":\"forbidden\"}",
        );
    }
    #[cfg(not(windows))]
    let _ = stop;
    match name {
        #[cfg(windows)]
        "pick-folder" => {
            if command.as_object().is_none_or(|args| args.len() != 1) {
                return denied(stream);
            }
            let token = session.token.clone();
            let path = match crate::host::pick_folder(&token, stop) {
                Ok(path) => path,
                Err(error) => return error_status(stream, &error),
            };
            let bytes = serde_json::to_vec(&json!({"ok":true, "path":path}))?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "shared-activity" | "security-view" | "resource-preview" | "disk-preview" => return activity_response(stream, shared, session, &command),
        "shared-dependencies" => return dependency_response(stream, shared, session, &command),
        "shared-persistence" => return persistence_response(stream, shared, session, &command),
        "filter-apply" | "script-workbench" => {
            return workbench_response(stream, shared, &command, name == "script-workbench");
        }
        _ => {}
    }
    let mut guard = shared
        .lock()
        .map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
    if name == "opt-in"
        && command.as_object().is_none_or(|args| {
            !args.contains_key("ids")
                || args
                    .keys()
                    .any(|k| !matches!(k.as_str(), "command" | "ids" | "changed"))
                || args.get("changed").is_some_and(|value| !value.is_string())
        })
    {
        return denied(stream);
    }
    match name {
        "set-theme" => {
            let Some(theme) = command.get("theme").cloned().and_then(|value| serde_json::from_value(value).ok()) else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            guard.preferences.theme = Some(theme);
            appearance.store(appearance_flags(&guard.preferences), Ordering::Release);
            action.store(ACTION_SYNC_APPEARANCE, Ordering::Release);
        }
        "set-ui-style" => {
            let Some(style) = command
                .get("style")
                .cloned()
                .and_then(|value| serde_json::from_value::<UiStyle>(value).ok())
            else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            if let Err(error) = style.validate() {
                return error_status(stream, &error);
            }
            guard.preferences.ui_style = Some(style);
            appearance.store(appearance_flags(&guard.preferences), Ordering::Release);
            action.store(ACTION_SYNC_APPEARANCE, Ordering::Release);
        }
        "reset-ui-style" => {
            guard.preferences.ui_style = None;
            appearance.store(appearance_flags(&guard.preferences), Ordering::Release);
            action.store(ACTION_SYNC_APPEARANCE, Ordering::Release);
        }
        "window-minimize" => {
            action.store(ACTION_MINIMIZE, Ordering::Release);
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "window-toggle-maximize" => {
            action.store(ACTION_TOGGLE_MAXIMIZE, Ordering::Release);
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "window-drag" => {
            action.store(ACTION_START_DRAG, Ordering::Release);
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "window-close-click" => {
            match guard.preferences.close {
                Some(ClosePreference::Tray) => {
                    action.store(ACTION_HIDE, Ordering::Release);
                }
                Some(ClosePreference::Exit) => {
                    action.store(ACTION_QUIT, Ordering::Release);
                }
                Some(ClosePreference::Ask) | None => {
                    guard.close_pending = true;
                }
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "set-language" => {
            let Some(language) = command.get("language").cloned().and_then(|value| serde_json::from_value::<Language>(value).ok()) else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            guard.preferences.language = Some(language);
            if let Some(core) = guard.core.as_mut() {
                let _ = core.set_onboarding_language(language.fallback());
            }
        }
        "set-close" => {
            let Some(close) = command.get("close").cloned().and_then(|value| serde_json::from_value(value).ok()) else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            guard.preferences.close = Some(close);
            if guard.close_pending {
                action.store(close_action(close), Ordering::Release);
                guard.close_pending = false;
            }
        }
        "tray-hide" | "tray-ready" => {
            let Some(args) = command.as_object() else { return denied(stream) };
            if guard.close_pending || !cfg!(windows) {
                return denied(stream);
            }
            if name == "tray-hide" && args.len() == 1
                && let Some(epoch) = guard.tray.current_hide()
            {
                let bytes = serde_json::to_vec(&json!({"epoch":epoch.to_string()}))
                    .map_err(io::Error::other)?;
                return write_status(stream, 200, "application/json", &bytes);
            }
            if name == "tray-ready" && args.len() == 2
                && let Some(key) = args.get("epoch").and_then(Value::as_str)
                && let Ok(epoch) = key.parse::<u64>()
                && epoch.to_string() == key && guard.tray.confirm_hidden(epoch)
            {
                return write_status(stream, 200, "application/json", br#"{"ok":true}"#);
            }
            return denied(stream);
        }
        "set-tray-release" => {
            let Some(args) = command.as_object() else {
                return denied(stream);
            };
            if args.len() != 2 || !args.contains_key("delaySecs") {
                return denied(stream);
            }
            let immediate = args.get("delaySecs").and_then(Value::as_str) == Some("immediate");
            let delay = args.get("delaySecs").and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .filter(|seconds| validate_tray_release_secs(*seconds).is_ok());
            if !immediate && delay.is_none() {
                return write_status(stream, 400, "application/json", br#"{"error":"invalid_record"}"#);
            }
            if !cfg!(windows) {
                return denied(stream);
            }
            let previous = (guard.preferences.tray_release_secs, guard.preferences.tray_release_immediate);
            if previous != (delay, immediate) {
                guard.preferences.tray_release_secs = delay;
                guard.preferences.tray_release_immediate = immediate;
                if let Err(error) = guard.preferences.save(&guard.directory) {
                    guard.preferences.tray_release_secs = previous.0;
                    guard.preferences.tray_release_immediate = previous.1;
                    return error_status(stream, &error);
                }
                guard.tray.set_delay_secs(delay.unwrap_or(TRAY_IMMEDIATE));
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "set-ui-resume" => {
            let Some(args) = command.as_object() else {
                return denied(stream);
            };
            let keys_ok = match args.len() {
                3 => args.contains_key("route") && args.contains_key("sidebarCollapsed"),
                4 => {
                    args.contains_key("route")
                        && args.contains_key("sidebarCollapsed")
                        && args.contains_key("pluginFilter")
                }
                _ => false,
            };
            if !keys_ok {
                return denied(stream);
            }
            if guard.core.is_none()
                && guard.locator.join("WinStrata").join("location.json").is_file()
            {
                let locator = guard.locator.clone();
                let _ = session::ensure(&mut guard.core, &locator);
            }
            if guard.clear_ui_resume_if_unavailable() {
                return denied(stream);
            }
            let Some(route_raw) = args.get("route").and_then(Value::as_str) else {
                return write_status(
                    stream,
                    400,
                    "application/json",
                    b"{\"error\":\"invalid_record\"}",
                );
            };
            let Some(&route) = OFFICIAL_ROUTES
                .iter()
                .find(|&&candidate| candidate == route_raw)
            else {
                return write_status(
                    stream,
                    400,
                    "application/json",
                    b"{\"error\":\"invalid_record\"}",
                );
            };
            let Some(sidebar_collapsed) = args.get("sidebarCollapsed").and_then(Value::as_bool)
            else {
                return write_status(
                    stream,
                    400,
                    "application/json",
                    b"{\"error\":\"invalid_record\"}",
                );
            };
            let plugin_filter = match args.get("pluginFilter") {
                None => "all",
                Some(value) => match value.as_str() {
                    Some("all") => "all",
                    Some("implemented") => "implemented",
                    Some("planned") => "planned",
                    Some("opted_in") => "opted_in",
                    _ => {
                        return write_status(
                            stream,
                            400,
                            "application/json",
                            b"{\"error\":\"invalid_record\"}",
                        );
                    }
                },
            };
            guard.ui_resume = Some(UiResume {
                route,
                sidebar_collapsed,
                plugin_filter,
            });
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "choose-location" => {
            guard.monitor = None;
            guard.ui_resume = None;
            let chosen_language = if command.get("skipLanguage").and_then(Value::as_bool) == Some(true)
            {
                None
            } else {
                command
                    .get("language")
                    .cloned()
                    .and_then(|value| serde_json::from_value::<Language>(value).ok())
            };
            let locator = guard.locator.clone();
            let follow = {
                let core = match session::ensure(&mut guard.core, &locator) {
                    Ok(core) => core,
                    Err(error) => return error_status(stream, &error),
                };
                session::apply(core, &command)
            };
            match follow {
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    return write_status(stream, 404, "application/json", b"{\"error\":\"not_found\"}");
                }
                Err(error) => return error_status(stream, &error),
            }
            guard.record_startup(None);
            if let Some(language) = chosen_language {
                guard.preferences.language = Some(language);
                if let Err(error) = guard.preferences.save(&guard.directory) {
                    return error_status(stream, &error);
                }
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "set-dashboard" => {
            let Some(layout) = command
                .get("layout")
                .cloned()
                .and_then(|value| serde_json::from_value::<DashboardLayout>(value).ok())
            else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            if let Err(error) = layout.validate() {
                return error_status(stream, &error);
            }
            guard.preferences.dashboard = Some(layout);
        }
        "reset-dashboard" => {
            guard.preferences.dashboard = None;
        }
        "sampler-status" | "pause-sampler" | "resume-sampler" => {
            let Shared { core: Some(core), monitor: Some(active), .. } = &mut *guard else {
                return denied(stream);
            };
            let result = sampler_command(core, &mut active.host, name, &command);
            guard.check_monitor();
            if guard.monitor.is_none() {
                return denied(stream);
            }
            let (status, body) = match result {
                Ok(data) => (200, data),
                Err("forbidden") => return denied(stream),
                Err(error) => (400, json!({"error":error})),
            };
            drop(guard);
            return write_status(stream, status, "application/json", &serde_json::to_vec(&body)?);
        }
        "reload-plugin" => {
            let Some(fields) = command.as_object() else {
                return denied(stream);
            };
            if fields.len() != 2
                || !fields.contains_key("command")
                || !fields.contains_key("plugin")
            {
                return denied(stream);
            }
            let Some(id) = fields.get("plugin").and_then(Value::as_str) else {
                return denied(stream);
            };
            if id == "strata.rescue" || !MONITORS.contains(&id) {
                return denied(stream);
            }
            let reloaded = {
                let Shared { core: Some(core), monitor: Some(active), .. } = &mut *guard else {
                    return denied(stream);
                };
                if !can_monitor(core) {
                    return denied(stream);
                }
                let record = match core.onboarding() {
                    Ok(record) => record,
                    Err(error) => return error_status(stream, &error),
                };
                if !record.complete || !selected(&record, id) || !in_scope(&record, id) {
                    return denied(stream);
                }
                let Ok(report) = active.host.report(id) else {
                    return denied(stream);
                };
                if !report.enabled || !matches!(report.phase.as_str(), "running" | "paused") {
                    return denied(stream);
                }
                if id == "strata.script" {
                    active.clear_drafts();
                }
                active.host.reload(id)
            };
            guard.check_monitor();
            let intake = guard.monitor.as_ref().map(|active| active.host.activity_requests());
            *session.activity.lock().map_err(|_| io::Error::other("activity lock"))? = intake;
            match reloaded {
                Ok(report) => {
                    let plugin = crate::observe::PluginView {
                        plan: winstrata_core::OFFICIAL
                            .iter()
                            .find(|official| official.id == report.id)
                            .map_or(0, |official| official.plan),
                        id: report.id,
                        name: report.name,
                        kind: report.kind,
                        phase: report.phase,
                        availability: report.availability,
                        enabled: report.enabled,
                        grants: report.grants,
                        pending: report.pending,
                        pid: report.pid,
                    };
                    drop(guard);
                    let bytes = serde_json::to_vec(&json!({"ok": true, "plugin": plugin}))
                        .map_err(io::Error::other)?;
                    return write_status(stream, 200, "application/json", &bytes);
                }
                Err(error) => {
                    let code = error.code();
                    let status = match code {
                        "permission_denied" | "rejected" | "builtin_closed" | "locked"
                        | "not_installed" | "disabled" => 403,
                        "unavailable" | "implementation_absent" | "runtime_missing"
                        | "unhealthy" | "faulted" | "not_running" | "timeout" => 503,
                        _ => 400,
                    };
                    drop(guard);
                    let bytes = serde_json::to_vec(&json!({"ok": false, "error": code}))
                        .map_err(io::Error::other)?;
                    return write_status(stream, status, "application/json", &bytes);
                }
            }
        }
        "vault-lock" => {
            guard.monitor = None;
            guard.ui_resume = None;
            guard.usage = Default::default();
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            if let Err(error) = core.lock() {
                return error_status(stream, &error);
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "vault-unlock" => {
            let Some(password) = command.get("password").and_then(Value::as_str) else {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            };
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            if let Err(error) = core.unlock(password) {
                let mut detail = error.to_string();
                if !password.is_empty() {
                    detail = detail.replace(password, "[redacted]");
                }
                let redacted = io::Error::new(error.kind(), detail);
                return error_status(stream, &redacted);
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "skip-onboarding" | "opt-in" | "set-rescue" | "set-scope"
        | "confirm-retention" | "set-boot" | "enable-encryption" | "set-mcp" | "build-baseline"
        | "pause" | "resume" | "start-live" | "enter-history" | "stop" => {
            let locator = guard.locator.clone();
            let follow = {
                let Shared { core, monitor, .. } = &mut *guard;
                let core = match session::ensure(core, &locator) {
                    Ok(core) => core,
                    Err(error) => return error_status(stream, &error),
                };
                if matches!(
                    name,
                    "opt-in"
                        | "skip-onboarding"
                        | "build-baseline"
                        | "start-live"
                        | "resume"
                        | "set-scope"
                ) {
                    apply_monitor_command(core, monitor, &command, name)
                } else {
                    session::apply(core, &command)
                }
            };
            guard.check_monitor();
            let intake = guard.monitor.as_ref().map(|active| active.host.activity_requests());
            *session.activity.lock().map_err(|_| io::Error::other("activity lock"))? = intake;
            match follow {
                Ok(FollowUp::None) => {}
                Err(error) if name == "opt-in" && error.kind() == ErrorKind::PermissionDenied
                    && error.raw_os_error().is_none() => return denied(stream),
                #[cfg(windows)]
                Err(error) if name == "opt-in" && control_busy(&error) => {
                    // 保留原始错误，桌面按稳定的代码提示重试，无需解析系统语言。
                    let body = json!({"error": error.to_string(), "code": "control_busy"});
                    return write_status(stream, 400, "application/json", &serde_json::to_vec(&body)?);
                }
                Ok(FollowUp::ReleaseDrivers) => {
                    let endpoint = guard.endpoint.take();
                    guard.drivers = match endpoint.as_ref() {
                        Some(endpoint) => session::release_subscribed(endpoint),
                        None => "not_configured".to_owned(),
                    };
                    guard.endpoint = endpoint;
                }
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    return write_status(stream, 404, "application/json", b"{\"error\":\"not_found\"}");
                }
                Err(error) => return error_status(stream, &error),
            }
            return write_status(stream, 200, "application/json", b"{\"ok\":true}");
        }
        "tag-apply" => {
            // 页面不能启用插件，也不能打开全量落盘。插件没有在跑时只回答空闲。
            let payload = command.get("payload").and_then(Value::as_str).unwrap_or("{}");
            if payload.len() > 1024 || payload.chars().any(char::is_control) {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            }
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            let body = tag_apply(core, payload)?;
            let bytes = serde_json::to_vec(&body)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "storage-status" | "storage-configure" | "storage-decline" | "storage-propose"
        | "storage-confirm" => {
            // 页面不能启用插件。未选择存储时只回答不可用，并且不创建插件目录。
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            let body = match storage_command(core, name, &command) {
                Ok(body) => body,
                Err(error) => return error_status(stream, &error),
            };
            let bytes = serde_json::to_vec(&body)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "self-usage" => {
            if command.as_object().is_none_or(|args| args.len() != 1) {
                return denied(stream);
            }
            if let Some(core) = guard.core.as_mut()
                && matches!(core.storage_state(), StorageState::Ready)
                && !core.protection().is_ok_and(|state| !state.locked)
            {
                guard.usage = Default::default();
                return denied(stream);
            }
            let Shared { usage, monitor, .. } = &mut *guard;
            let snapshot = usage.read(monitor.as_ref().map(|m| m.host.as_ref()));
            drop(guard);
            let bytes = serde_json::to_vec(&snapshot).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "process-query" => {
            if command.as_object().is_none_or(|args| args.len() != 1) {
                return denied(stream);
            }
            let snapshot = guard.processes.sample();
            drop(guard);
            let bytes = serde_json::to_vec(&snapshot).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "history-v1" => {
            let Shared { core, monitor, .. } = &mut *guard;
            let host = monitor.as_mut().map(|m| m.host.as_mut());
            let reply = crate::history::respond(core.as_mut(), host, body);
            drop(guard);
            let Some(reply) = reply else {
                return denied(stream);
            };
            let bytes = serde_json::to_vec(&reply).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "policy-v1" => {
            let locator = guard.locator.clone();
            let reply = crate::policy::respond(&mut guard.core, &locator, body);
            drop(guard);
            let Some(reply) = reply else {
                return write_status(
                    stream,
                    400,
                    "application/json",
                    b"{\"error\":\"invalid_record\"}",
                );
            };
            let bytes = serde_json::to_vec(&reply).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "index-search" => {
            let query_text = command
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("");
            if query_text.len() > 128 || query_text.chars().any(char::is_control) {
                return denied(stream);
            }
            let kind = command
                .get("kind")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 48 && !s.chars().any(char::is_control))
                .map(str::to_owned);
            let limit = command
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(24)
                .clamp(1, 50) as usize;
            let body = match guard.core.as_mut() {
                Some(core) => {
                    let req = winstrata_core::SearchQuery {
                        text: query_text.to_owned(),
                        kinds: kind.into_iter().collect(),
                        limit,
                        ..Default::default()
                    };
                    match core.search_index(&req) {
                        Ok(res) => json!({ "ok": true, "result": res }),
                        Err(err) => json!({
                            "ok": false,
                            "code": if err.kind() == ErrorKind::PermissionDenied { "locked" } else { "unavailable" },
                            "detail": err.to_string()
                        }),
                    }
                }
                None => json!({ "ok": false, "code": "unavailable", "detail": "workspace not initialized" }),
            };
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "object-profile" => {
            let Some(id) = command
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
            else {
                return denied(stream);
            };
            let id = id.to_owned();
            let body = match guard.core.as_mut() {
                Some(core) => match core.object_profile(&id) {
                    Ok(Some(profile)) => {
                        let graph = core.relation_graph(&id, 2).ok();
                        json!({ "ok": true, "profile": profile, "graph": graph })
                    }
                    Ok(None) => json!({ "ok": false, "code": "missing", "detail": "object not found" }),
                    Err(err) => json!({
                        "ok": false,
                        "code": if err.kind() == ErrorKind::PermissionDenied { "permission_denied" } else { "unavailable" },
                        "detail": err.to_string()
                    }),
                },
                None => json!({ "ok": false, "code": "unavailable", "detail": "workspace not initialized" }),
            };
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "dashboard-widgets" => {
            let layout = guard.preferences.dashboard.clone();
            let language = guard.preferences.language;
            let active_plugins: Vec<String> = guard
                .monitor
                .as_ref()
                .map(|m| {
                    m.host
                        .list()
                        .into_iter()
                        .filter(|r| r.phase == "running")
                        .map(|r| r.id)
                        .collect()
                })
                .unwrap_or_default();
            let catalog = [
                ("cpu-overview", "strata.pulse", "core"),
                ("memory-matrix", "strata.pulse", "core"),
                ("gpu-thermal", "strata.pulse", "core"),
                ("disk-volumes", "strata.disk", "storage"),
                ("network-topology", "strata.net", "network"),
                ("apps-lifecycle", "strata.apps", "lifecycle"),
                ("update-posture", "strata.update", "system"),
                ("security-posture", "strata.security", "security"),
                ("snapshot-diffs", "strata.snapshot", "recovery"),
                ("rules-alerts", "strata.rules", "automation"),
                ("timeline-tracks", "strata.timeline", "analysis"),
            ];
            let widgets: Vec<Value> = catalog
                .iter()
                .map(|(wid, plugin, group)| {
                    json!({
                        "id": wid,
                        "plugin": plugin,
                        "group": group,
                        "active": active_plugins.iter().any(|p| p == plugin),
                        "visible": !layout.as_ref().is_some_and(|l| l.hidden.iter().any(|h| h == wid))
                    })
                })
                .collect();
            let body = json!({
                "ok": true,
                "language": language,
                "layout": layout,
                "widgets": widgets
            });
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "export-report" => {
            let Some(fmt_str) = command.get("format").and_then(Value::as_str) else {
                return denied(stream);
            };
            let Ok(format) = winstrata_core::ExportFormat::parse(fmt_str) else {
                return denied(stream);
            };
            let Some(dest_str) = command
                .get("destPath")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 260 && !s.chars().any(char::is_control))
            else {
                return denied(stream);
            };
            let query = command
                .get("query")
                .and_then(Value::as_str)
                .filter(|s| s.len() <= 128 && !s.chars().any(char::is_control))
                .unwrap_or("")
                .to_owned();
            let title = command
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| s.len() <= 96 && !s.chars().any(char::is_control))
                .unwrap_or("")
                .to_owned();
            let confirm_plaintext = command
                .get("confirmPlaintext")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let req = winstrata_core::ExportRequest {
                format,
                dest_path: PathBuf::from(dest_str),
                query,
                start_ns: None,
                end_ns: None,
                confirm_plaintext,
                title,
            };
            let body = match guard.core.as_mut() {
                Some(core) => match core.export_report(&req) {
                    Ok(report) => json!({ "ok": true, "report": report }),
                    Err(err) => json!({
                        "ok": false,
                        "code": if err.kind() == ErrorKind::PermissionDenied { "permission_denied" } else { "unavailable" },
                        "detail": err.to_string()
                    }),
                },
                None => json!({ "ok": false, "code": "unavailable", "detail": "workspace not initialized" }),
            };
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "market-query" => {
            let body = match guard.core.as_mut() {
                Some(core) => match core.market_view() {
                    Ok(view) => json!({ "ok": true, "market": view }),
                    Err(err) => json!({ "ok": false, "code": "unavailable", "detail": err.to_string() }),
                },
                None => json!({ "ok": false, "code": "unavailable", "detail": "workspace not initialized" }),
            };
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "net-save-stats" | "net-stats-status" => {
            // 计数的状态与显式提交都绑定当前实例。只允许固定请求，不转发网页提供的字段。
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct NetCounters {
                command: String,
                pid: u32,
            }
            let Ok(request) = serde_json::from_slice::<NetCounters>(body) else {
                return denied(stream);
            };
            const NET: &str = "strata.net";
            if request.command != name || !guard.core.as_mut().is_some_and(|core| {
                can_monitor(core) && core.onboarding().is_ok_and(|r| {
                    r.complete && selected(&r, NET) && in_scope(&r, NET)
                })
            }) {
                return denied(stream);
            }
            let Some(host) = running_host(guard.monitor.as_mut().map(|m| m.host.as_mut()), NET) else {
                return denied(stream);
            };
            if !host.report(NET).is_ok_and(|p| p.enabled && p.pid == Some(request.pid)) {
                return denied(stream);
            }
            let (payload, mode) = if name == "net-save-stats" {
                (r#"{"mode":"save_stats"}"#, "save_stats")
            } else {
                (r#"{"mode":"stats_status"}"#, "stats_status")
            };
            let result = match host.call(NET, "net.observe", payload) {
                Ok(reply) => net_counter_reply(&reply, mode, request.pid),
                Err(error) => json!({"ok":false, "code":error.code()}),
            };
            guard.check_monitor();
            if guard.monitor.is_none() {
                return denied(stream);
            }
            drop(guard);
            let bytes = serde_json::to_vec(&result).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "pulse-buffer-status" | "pulse-buffer-save" | "pulse-buffer-interval" => {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Request {
                command: String,
                pid: u32,
                seconds: Option<u32>,
                revision: Option<String>,
            }
            const PULSE: &str = "strata.pulse";
            let Ok(request) = serde_json::from_slice::<Request>(body) else {
                return denied(stream);
            };
            let change = name == "pulse-buffer-interval";
            if request.command != name
                || command.as_object().is_none_or(|args| args.len() != if change { 4 } else { 2 })
                || !guard.core.as_mut().is_some_and(|core| {
                    can_monitor(core)
                        && core.protection().is_ok_and(|p| !p.encrypted && !p.locked)
                        && core.onboarding().is_ok_and(|r| {
                            r.complete && selected(&r, PULSE) && in_scope(&r, PULSE)
                        })
                })
            {
                return denied(stream);
            }
            let Some(host) = running_host(guard.monitor.as_mut().map(|m| m.host.as_mut()), PULSE) else {
                return denied(stream);
            };
            if !host.report(PULSE).is_ok_and(|p| p.enabled && p.pid == Some(request.pid)) {
                return denied(stream);
            }
            let response = match (change, request.seconds, request.revision.as_deref()) {
                (true, Some(seconds @ (60 | 300 | 1800)), Some(revision)) => {
                    host.set_pulse_history_interval(request.pid, revision, seconds)
                }
                (false, None, None) => host.pulse_history_buffer(request.pid, name == "pulse-buffer-save"),
                _ => return denied(stream),
            };
            let result = match response {
                Ok(buffer) => json!({"ok":true, "pid":request.pid, "buffer":buffer}),
                Err(error) if error.code() == "permission_denied" => return denied(stream),
                Err(error) => json!({"ok":false, "code":error.code()}),
            };
            guard.check_monitor();
            if guard.monitor.is_none() {
                return denied(stream);
            }
            drop(guard);
            return write_status(stream, 200, "application/json", &serde_json::to_vec(&result)?);
        }
        "pulse-archive-v1" => {
            // 写入意向和只读轮询分开。使用当前实时会话的进程身份，旧页面不能操作新实例。
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct SetArchive {
                command: String,
                pid: u32,
                enabled: bool,
            }
            let Ok(request) = serde_json::from_slice::<SetArchive>(body) else {
                return denied(stream);
            };
            if request.command != name || !guard.core.as_mut().is_some_and(|core| {
                core.protection().is_ok_and(|p| p.encrypted && !p.locked)
            }) {
                return denied(stream);
            }
            let Some(host) = running_host(guard.monitor.as_mut().map(|m| m.host.as_mut()), "strata.pulse") else {
                return denied(stream);
            };
            if !host.report("strata.pulse").is_ok_and(|p| p.pid == Some(request.pid)) {
                return denied(stream);
            }
            let result = match host.set_pulse_archive(request.enabled) {
                Ok(status) => json!({"ok":true, "archive":status}),
                Err(error) => json!({"ok":false, "code":error.code()}),
            };
            drop(guard);
            return write_status(stream, 200, "application/json", &serde_json::to_vec(&result).map_err(io::Error::other)?);
        }
        "pulse-query" | "disk-query" | "net-query" | "health-query" | "budget-query" => {
            if name == "pulse-query" && command.as_object().is_none_or(|args| args.len() != 1) {
                return denied(stream);
            }
            // 绝不透传网页自定义参数。用固定的只读请求或现有限额评估。
            if let Some(value) = command.get("payload")
                && !matches!(value.as_str(), Some("") | Some("{}"))
            {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            }
            let capability = command.get("capability").and_then(Value::as_str);
            let monitor = guard.monitor.as_mut().map(|m| m.host.as_mut());
            let body = match name {
                "pulse-query" => {
                    let live = pulse_query(monitor);
                    guard.check_monitor();
                    if guard.monitor.is_none() {
                        json!({"enabled":false, "status":"idle"})
                    } else {
                        live
                    }
                }
                "disk-query" => {
                    let op = capability.unwrap_or("disk.observe");
                    if !matches!(op, "disk.observe" | "disk.smart" | "disk.io" | "disk.budget") {
                        return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
                    }
                    plugin_json_query(monitor, "strata.disk", op)?
                }
                "net-query" => {
                    let op = capability.unwrap_or("net.observe");
                    if !matches!(op, "net.observe" | "net.topology" | "net.policy" | "net.discover") {
                        return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
                    }
                    plugin_json_query(monitor, "strata.net", op)?
                }
                "health-query" => plugin_kv_query(monitor, "strata.health", "health.observe")?,
                _ => plugin_kv_query(monitor, "strata.budget", "budget.regulate")?,
            };
            drop(guard);
            let bytes = serde_json::to_vec(&body).map_err(io::Error::other)?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        _ => return write_status(stream, 404, "application/json", b"{\"error\":\"not_found\"}"),
    }
    if let Err(error) = guard.preferences.save(&guard.directory) {
        return error_status(stream, &error);
    }
    write_status(stream, 200, "application/json", b"{\"ok\":true}")
}

fn invoke(host: &mut PluginHost, plugin: &str, capability: &str, payload: &Value) -> Value {
    let mut result = match host.call(plugin, capability, &payload.to_string()) {
        Ok(detail) => serde_json::from_str::<Value>(&detail)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({"ok":false, "code":"invalid_record"})),
        Err(error) => json!({"ok":false, "code":error.code()}),
    };
    if plugin == "strata.script"
        && let Some(enabled) = result["enabled"].as_bool()
    {
        result["scriptEnabled"] = json!(enabled);
    }
    result["enabled"] = Value::Bool(true);
    result
}

fn workbench_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    command: &Value,
    script: bool,
) -> io::Result<()> {
    let invalid = || {
        write_status(
            stream,
            400,
            "application/json",
            br#"{"error":"invalid_record"}"#,
        )
    };
    let Some(raw) = command["payload"].as_str() else {
        return invalid();
    };
    if raw.len() > 1024 || raw.chars().any(char::is_control) {
        return invalid();
    }
    let Ok(payload) = serde_json::from_str::<Value>(raw) else {
        return invalid();
    };
    let Some(fields) = payload.as_object() else {
        return invalid();
    };
    let Some(op) = payload["op"].as_str() else {
        return invalid();
    };
    // 仅开放当前页面明确使用的字段，禁止传递权限、事件、解释器、模块和跨插件调用。
    let allowed: &[&str] = match (script, op) {
        (false, "show") | (true, "empty" | "debug-step" | "debug-continue" | "debug-stop") => &[],
        (false, "rule") => &["field", "mode", "value"],
        (true, "create") => &["language", "name", "data", "part", "end"],
        (true, "edit") => &["id", "data", "part", "end"],
        (true, "complete") => &["id", "prefix"],
        (true, "diagnose" | "highlight" | "enable-script" | "disable-script" | "run") => &["id"],
        (true, "debug-start")
            if payload["line"]
                .as_u64()
                .is_some_and(|line| (1..=16384).contains(&line)) =>
        {
            &["id", "line"]
        }
        (true, "trigger") if payload["kind"] == "manual" => &["id", "kind"],
        _ => return denied(stream),
    };
    if fields
        .keys()
        .any(|key| key != "op" && !allowed.contains(&key.as_str()))
        || command.as_object().is_none_or(|args| args.len() != 2)
    {
        return denied(stream);
    }
    let id = payload["id"].as_str().unwrap_or_default();
    if allowed.contains(&"id") && id.is_empty() {
        return invalid();
    }
    let mut guard = shared
        .lock()
        .map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
    let plugin = if script {
        "strata.script"
    } else {
        "strata.filter"
    };
    let Some(monitor) = guard
        .monitor
        .as_mut()
        .filter(|m| m.host.report(plugin).is_ok_and(|p| p.phase == "running"))
    else {
        let idle = if script {
            json!({"enabled":false, "presets":0})
        } else {
            json!({"enabled":false, "kept":0, "avoided":0, "overhead":0})
        };
        return write_status(stream, 200, "application/json", &serde_json::to_vec(&idle)?);
    };
    let result = if !script {
        invoke(&mut monitor.host, plugin, "filter.apply", &payload)
    } else {
        if op == "create" && monitor.drafts.len() >= 64 {
            return denied(stream);
        }
        if allowed.contains(&"id") {
            let Some(&enabled) = monitor.drafts.get(id) else {
                return denied(stream);
            };
            if op == "enable-script" && !monitor.tools_ready {
                return write_status(
                    stream,
                    200,
                    "application/json",
                    br#"{"enabled":true,"ok":false,"toolsReady":false,"code":"toolchain_missing"}"#,
                );
            }
            if (matches!(op, "edit" | "enable-script") && enabled)
                || (matches!(op, "run" | "trigger" | "debug-start") && !enabled)
            {
                return denied(stream);
            }
        }
        let mut result = invoke(&mut monitor.host, plugin, "script.workbench", &payload);
        result["toolsReady"] = json!(monitor.tools_ready);
        if result["ok"] == true && result["pending"] != true {
            match op {
                "create" => {
                    if let Some(created) = result["id"].as_str() {
                        monitor.drafts.insert(created.to_owned(), false);
                    }
                }
                "enable-script" | "disable-script" => {
                    if let Some(enabled) = monitor.drafts.get_mut(id) {
                        *enabled = op == "enable-script";
                    }
                }
                // 手动触发只执行指定脚本一次。不能通过通用 ingest 影响其它脚本。
                "trigger" => {
                    result = invoke(
                        &mut monitor.host,
                        plugin,
                        "script.workbench",
                        &json!({"op":"run","id":id}),
                    );
                }
                _ => {}
            }
        }
        result
    };
    drop(guard);
    write_status(
        stream,
        200,
        "application/json",
        &serde_json::to_vec(&result)?,
    )
}

fn tag_apply(core: &mut Core, payload: &str) -> io::Result<Value> {
    let idle = json!({"enabled": false, "safety": "none"});
    if !matches!(core.storage_state(), StorageState::Ready) {
        return Ok(idle);
    }
    let Some(runtime) = observe::runtime_binary() else {
        return Ok(idle);
    };
    let mut host = match core.open_plugins(&runtime) {
        Ok(host) => host,
        Err(_) => return Ok(idle),
    };
    let report = match host.report("strata.tag") {
        Ok(report) => report,
        Err(_) => return Ok(idle),
    };
    if report.phase != "running" && report.phase != "paused" {
        return Ok(idle);
    }
    let detail = match host.call("strata.tag", "tag.apply", payload) {
        Ok(detail) => detail,
        Err(error) => {
            return Ok(json!({"enabled": true, "ok": false, "code": error.code(), "safety": "none"}));
        }
    };
    Ok(serde_json::from_str(&detail).unwrap_or(idle))
}

fn storage_command(core: &mut Core, name: &str, command: &Value) -> io::Result<Value> {
    let text = match name {
        "storage-status" => core.storage_notice()?,
        "storage-configure" => core.configure_storage(
            command.get("capture_first").and_then(Value::as_u64).unwrap_or(0),
            command.get("capture_repeat").and_then(Value::as_u64).unwrap_or(0),
            command.get("log_first").and_then(Value::as_u64).unwrap_or(0),
            command.get("log_repeat").and_then(Value::as_u64).unwrap_or(0),
        )?,
        "storage-decline" => {
            core.decline_storage(command.get("category").and_then(Value::as_str).unwrap_or(""))?
        }
        "storage-propose" => {
            let payload = command.get("payload").and_then(Value::as_str).unwrap_or("");
            if payload.len() > 1024 || payload.chars().any(char::is_control) {
                return Err(io::Error::new(ErrorKind::InvalidInput, "invalid_record"));
            }
            core.propose_storage(payload)?
        }
        "storage-confirm" => core.confirm_storage(
            command.get("proposal").and_then(Value::as_str).unwrap_or(""),
            command.get("confirm").and_then(Value::as_bool) == Some(true),
        )?,
        _ => return Err(io::Error::new(ErrorKind::InvalidInput, "not_found")),
    };
    let mut body: Value =
        serde_json::from_str(&text).map_err(|error| io::Error::other(error.to_string()))?;
    if let Some(object) = body.as_object_mut() {
        object.entry("enabled").or_insert(json!(false));
    }
    Ok(body)
}

fn pulse_query(monitor: Option<&mut PluginHost>) -> Value {
    let idle = || json!({"enabled":false, "status":"idle"});
    let Some(host) = monitor else { return idle() };
    let Some(pid) = host.report("strata.pulse").ok()
        .filter(|plugin| plugin.phase == "running").and_then(|plugin| plugin.pid)
    else { return idle() };
    let mut read = |op: &str| host.call("strata.pulse", "pulse.observe", op);
    let frame = match read("live-v1") {
        // 旧版对未知请求返回计数。行本身能装入而加上帧头超长时，也保留原接口。
        Ok(detail) if detail.starts_with("samples=") || detail == "too_wide" => {
            let rows = match read("summary") {
                Ok(rows) => rows,
                Err(error) => return json!({"enabled":true,"ok":false,"code":error.code()}),
            };
            pulse_readings(&rows).map(|readings| PulseFrame {
                measured: None,
                storage: read("storage").unwrap_or_default(),
                readings,
            })
        }
        Ok(detail) => pulse_frame(&detail),
        Err(error) => return json!({"enabled":true,"ok":false,"code":error.code()}),
    };
    let Some(frame) = frame else {
        return json!({"enabled":true,"ok":false,"code":"invalid_record"});
    };
    let mode = match frame.storage.as_str() {
        value @ ("pending" | "saved" | "live_only" | "failed" | "gap") => value,
        _ => "unknown",
    };
    let archive = host.pulse_archive_status();
    let history = match &archive {
        Some(status) if status.active && status.failed => "failed",
        Some(status) if !status.active && status.failed => "halted",
        Some(status) if status.active && status.first_unsaved_ns.is_some() && status.commit.is_some() => "gap",
        Some(status) if status.active && status.points > 0 => "saved",
        Some(status) if status.active => "pending",
        _ => mode,
    };
    // 在整数域解析。序号与纳秒不经过网页浮点数，旧响应不推测采样时间。
    let sample = frame.measured.map(|(ordinal, ns)| json!({
        "sequence": ordinal.to_string(), "sampledNs": ns.to_string()
    }));
    json!({"enabled":true, "ok":true, "sourcePid":pid, "sample":sample,
        "readings":frame.readings, "history":history, "archive":archive})
}

fn running_host<'a>(monitor: Option<&'a mut PluginHost>, plugin_id: &str) -> Option<&'a mut PluginHost> {
    let host = monitor?;
    (host.report(plugin_id).ok()?.phase == "running").then_some(host)
}

fn net_counter_reply(reply: &str, mode: &str, pid: u32) -> Value {
    let invalid = || json!({"ok":false, "code":"invalid_record"});
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return invalid();
    };
    let Some(count) = value["observations"].as_u64() else {
        return invalid();
    };
    if value["ok"] != true || value["mode"] != mode {
        return invalid();
    }
    let state = value["stats_state"].as_str();
    let since = value["stats_since"].as_str().filter(|s| {
        s.len() <= 19 && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<i64>().is_ok_and(|t| t > 0)
    });
    match state {
        Some("saved") if value["stats_since"].is_null() => {}
        Some("pending" | "failed") if since.is_some() && mode == "stats_status" => {}
        _ => return invalid(),
    }
    json!({"ok":true, "pid":pid, "state":state, "since":since, "observations":count.to_string()})
}

fn plugin_json_query(
    monitor: Option<&mut PluginHost>,
    plugin_id: &str,
    capability: &str,
) -> io::Result<Value> {
    let Some(host) = running_host(monitor, plugin_id) else {
        return Ok(json!({"enabled": false, "status": "idle"}));
    };
    if capability == "disk.observe" {
        return Ok(volume_query(|payload| host.call(plugin_id, capability, payload).map_err(|e| e.code())));
    }
    if capability == "net.policy" {
        let (mode, cap, retained, staged, discarded) = host.net_ledger_stats();
        let policy = match mode {
            DiskPolicy::MemoryOnly => "memory_only",
            DiskPolicy::TaggedOnly => "tagged_only",
        };
        return Ok(json!({"enabled": true, "ok": true, "policy": policy, "cap_bytes": cap,
                         "retained_bytes": retained, "staged": staged, "discarded": discarded}));
    }
    // topology 在没有快照时会自行采集，先让宿主注入用户选定的接口。
    if capability == "net.topology"
        && let Err(error) = host.call(plugin_id, "net.observe", "{}")
    {
        return Ok(json!({"enabled": true, "ok": false, "code": error.code()}));
    }
    let payload = match capability {
        "net.discover" => r#"{"action":"status"}"#,
        _ => "{}",
    };
    let called = host.call(plugin_id, capability, payload).map_err(|e| e.code());
    let detail = match called {
        Ok(detail) => detail,
        Err(code) => return Ok(json!({"enabled": true, "ok": false, "code": code})),
    };
    let mut body = serde_json::from_str::<Value>(&detail).unwrap_or_else(|_| json!({"raw": detail}));
    if let Some(object) = body.as_object_mut() {
        object.entry("enabled").or_insert(Value::Bool(true));
        object.entry("ok").or_insert(Value::Bool(true));
    }
    if plugin_id == "strata.net"
        && matches!(capability, "net.observe" | "net.topology")
        && body.get("ok").and_then(Value::as_bool) == Some(true)
    {
        enrich_net_snapshot(host, &mut body);
    }
    Ok(body)
}

fn enrich_net_snapshot(host: &mut PluginHost, body: &mut Value) {
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct AppAgg {
        pids: Vec<u64>,
        flows: u64,
        outbound: u64,
        inbound: u64,
        listening: u64,
        transports: Vec<String>,
        ifaces: Vec<String>,
        remotes: Vec<String>,
    }

    let mut apps: BTreeMap<String, AppAgg> = BTreeMap::new();
    let mut flow_samples: Vec<Value> = Vec::new();
    let mut offset: usize = 0;

    for _ in 0..16 {
        let req = json!({"mode": "flows", "offset": offset, "limit": 4}).to_string();
        let Ok(raw) = host.call("strata.net", "net.observe", &req) else {
            break;
        };
        let Ok(page) = serde_json::from_str::<Value>(&raw) else {
            break;
        };
        let Some(items) = page.get("items").and_then(Value::as_array) else {
            break;
        };
        if items.is_empty() {
            break;
        }
        for item in items {
            let pid = item.get("p").and_then(Value::as_u64);
            let raw_name = item
                .get("pn")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let app_name = if !raw_name.is_empty() {
                raw_name.to_owned()
            } else if let Some(p) = pid {
                if p == 0 {
                    "System Idle / Kernel".to_owned()
                } else if p == 4 {
                    "System (Kernel)".to_owned()
                } else {
                    format!("PID {p}")
                }
            } else {
                "System / Unattributed".to_owned()
            };
            let transport = item.get("t").and_then(Value::as_str).unwrap_or("tcp");
            let direction = item.get("d").and_then(Value::as_str).unwrap_or("outbound");
            let local = item.get("l").and_then(Value::as_str).unwrap_or("");
            let remote = item.get("r").and_then(Value::as_str).unwrap_or("");
            let iface = item.get("i").and_then(Value::as_str).unwrap_or("");

            let entry = apps.entry(app_name.clone()).or_default();
            entry.flows = entry.flows.saturating_add(1);
            match direction {
                "inbound" => entry.inbound = entry.inbound.saturating_add(1),
                "listening" => entry.listening = entry.listening.saturating_add(1),
                _ => entry.outbound = entry.outbound.saturating_add(1),
            }
            if let Some(p) = pid
                && !entry.pids.contains(&p)
                && entry.pids.len() < 4
            {
                entry.pids.push(p);
            }
            if !transport.is_empty()
                && !entry.transports.iter().any(|t| t == transport)
                && entry.transports.len() < 3
            {
                entry.transports.push(transport.to_owned());
            }
            if !iface.is_empty()
                && !entry.ifaces.iter().any(|x| x == iface)
                && entry.ifaces.len() < 3
            {
                entry.ifaces.push(iface.to_owned());
            }
            if !remote.is_empty()
                && remote != "0.0.0.0:0"
                && remote != "[::]:0"
                && !entry.remotes.iter().any(|x| x == remote)
                && entry.remotes.len() < 5
            {
                entry.remotes.push(remote.to_owned());
            }
            if flow_samples.len() < 24 {
                flow_samples.push(json!({
                    "app": app_name,
                    "pid": pid,
                    "transport": transport,
                    "direction": direction,
                    "local": local,
                    "remote": remote,
                    "iface": iface,
                }));
            }
        }
        offset = offset.saturating_add(items.len());
        let total = page.get("total").and_then(Value::as_u64).unwrap_or(0) as usize;
        if offset >= total || offset >= 64 {
            break;
        }
    }

    let mut ranked_apps: Vec<(String, AppAgg)> = apps.into_iter().collect();
    ranked_apps.sort_by(|a, b| b.1.flows.cmp(&a.1.flows).then_with(|| a.0.cmp(&b.0)));
    let app_rows: Vec<Value> = ranked_apps
        .into_iter()
        .take(12)
        .map(|(name, agg)| {
            json!({
                "name": name,
                "pids": agg.pids,
                "flows": agg.flows,
                "outbound": agg.outbound,
                "inbound": agg.inbound,
                "listening": agg.listening,
                "transports": agg.transports,
                "ifaces": agg.ifaces,
                "remotes": agg.remotes,
            })
        })
        .collect();

    let mut iface_details: Vec<Value> = Vec::new();
    let mut if_offset: usize = 0;
    for _ in 0..2 {
        let req = json!({"mode": "interfaces", "offset": if_offset, "limit": 4}).to_string();
        let Ok(raw) = host.call("strata.net", "net.observe", &req) else {
            break;
        };
        let Ok(page) = serde_json::from_str::<Value>(&raw) else {
            break;
        };
        let Some(items) = page.get("items").and_then(Value::as_array) else {
            break;
        };
        if items.is_empty() {
            break;
        }
        for item in items {
            iface_details.push(json!({
                "name": item.get("n").and_then(Value::as_str).unwrap_or(""),
                "kind": item.get("k").and_then(Value::as_str).unwrap_or("other"),
                "up": item.get("up").and_then(Value::as_bool).unwrap_or(false),
                "ips": item.get("ips").cloned().unwrap_or_else(|| json!([])),
                "gateways": item.get("gws").cloned().unwrap_or_else(|| json!([])),
            }));
        }
        if_offset = if_offset.saturating_add(items.len());
        let total = page.get("total").and_then(Value::as_u64).unwrap_or(0) as usize;
        if if_offset >= total || iface_details.len() >= 8 {
            break;
        }
    }

    if let Some(object) = body.as_object_mut() {
        object.insert("apps".to_owned(), Value::Array(app_rows));
        object.insert("flow_samples".to_owned(), Value::Array(flow_samples));
        if !iface_details.is_empty() {
            object.insert("iface_details".to_owned(), Value::Array(iface_details));
        }
    }
}

// 查询卷列表时分页参数只由宿主根据上一帧实际行数生成，限制最多 26 个 Windows 盘符。
// 热插拔造成页间总数改变时放弃本次结果，避免拼接不同时间点的卷。
fn volume_query(mut query: impl FnMut(&str) -> Result<String, &'static str>) -> Value {
    let invalid = || json!({"enabled":true,"ok":false,"code":"invalid_record"});
    let mut volumes = Vec::new();
    let mut total = None;
    loop {
        let offset = volumes.len();
        let payload = json!({"volumes_only":true, "offset":offset}).to_string();
        let response = match query(&payload) {
            Ok(detail) => detail,
            Err(code) => return json!({"enabled":true,"ok":false,"code":code}),
        };
        let Ok(mut page) = serde_json::from_str::<Value>(&response) else {
            return invalid();
        };
        let Some(count) = page["volume_count"].as_u64() else {
            return invalid();
        };
        if total
            .replace(count)
            .is_some_and(|previous| previous != count)
        {
            return json!({"enabled":true,"ok":false,"code":"volumes_changed"});
        }
        let Some(rows) = page.get_mut("volumes").and_then(Value::as_array_mut) else {
            return invalid();
        };
        if offset + rows.len() > count as usize {
            return invalid();
        }
        volumes.extend(rows.drain(..).take(26 - offset));
        if volumes.len() == (count as usize).min(26) {
            return json!({"enabled":true,"ok":true,"volume_count":count,"volumes":volumes});
        }
        if volumes.len() <= offset || page["next_offset"].as_u64() != Some(volumes.len() as u64) {
            return invalid();
        }
    }
}

#[test]
fn volume_pages_are_bounded_and_never_accept_an_untrusted_offset() {
    let mut calls = 0;
    let reply = volume_query(|payload| {
        let request: Value = serde_json::from_str(payload).unwrap();
        assert_eq!(request, json!({"volumes_only":true, "offset":calls}));
        calls += 1;
        Ok(json!({"volumes":[{"mount":calls}],"volume_count":27,"next_offset":calls}).to_string())
    });
    assert_eq!(calls, 26);
    assert_eq!(reply["volumes"].as_array().unwrap().len(), 26);
    let invalid =
        volume_query(|_| Ok(json!({"volumes":[{}],"volume_count":2,"next_offset":0}).to_string()));
    assert_eq!(invalid["code"], "invalid_record");
    let mut count = 3;
    let changed = volume_query(|_| {
        count -= 1;
        Ok(json!({"volumes":[{}],"volume_count":count,"next_offset":1}).to_string())
    });
    assert_eq!(changed["code"], "volumes_changed");
}

fn plugin_kv_query(
    monitor: Option<&mut PluginHost>,
    plugin_id: &str,
    capability: &str,
) -> io::Result<Value> {
    let Some(host) = running_host(monitor, plugin_id) else {
        return Ok(json!({"enabled": false, "status": "idle"}));
    };
    let called = host.call(plugin_id, capability, "").map_err(|e| e.code());
    let detail = match called {
        Ok(detail) => detail,
        Err(code) => return Ok(json!({"enabled": true, "ok": false, "code": code})),
    };
    let mut fields = serde_json::Map::new();
    for token in detail.split(' ') {
        if let Some((key, value)) = token.split_once('=') {
            fields.insert(key.to_owned(), json!(value));
        }
    }
    Ok(json!({
        "enabled": true,
        "ok": true,
        "raw": detail,
        "fields": fields,
    }))
}

#[cfg(windows)]
fn control_busy(error: &io::Error) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
    matches!(
        error.raw_os_error().map(|code| code as u32),
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
    )
}

fn error_status(stream: &TcpStream, error: &std::io::Error) -> io::Result<()> {
    let body = serde_json::to_vec(&json!({"error": error.to_string()}))
        .unwrap_or_else(|_| b"{\"error\":\"invalid_record\"}".to_vec());
    let status = if error.kind() == ErrorKind::NotFound { 404 } else { 400 };
    write_status(stream, status, "application/json", &body)
}

fn close_action(close: ClosePreference) -> u8 {
    match close {
        ClosePreference::Tray => ACTION_HIDE,
        ClosePreference::Exit => ACTION_QUIT,
        ClosePreference::Ask => 0,
    }
}

fn file_response(mut stream: &TcpStream, shared: &Mutex<Shared>, name: &str, content_type: &str) -> io::Result<()> {
    let guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    let path = guard.assets.join(name);
    drop(guard);
    // 流式返回资源，避免把整个桌面包分配到每个请求线程。
    let file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    write_header(stream, 200, content_type, length)?;
    if io::copy(&mut file.take(length), &mut stream)? != length {
        return Err(io::Error::new(ErrorKind::UnexpectedEof, "asset changed during read"));
    }
    Ok(())
}

fn write_page(mut stream: &TcpStream, page: &[u8], token: &str) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store, no-cache, max-age=0\r\nPragma: no-cache\r\nSet-Cookie: winstrata_gui={token}; HttpOnly; SameSite=Strict; Path=/\r\nConnection: close\r\n\r\n",
        page.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(page)?;
    Ok(())
}

fn write_status(mut stream: &TcpStream, status: u16, content_type: &str, body: &[u8]) -> io::Result<()> {
    write_header(stream, status, content_type, body.len() as u64)?;
    stream.write_all(body)
}

fn write_header(mut stream: &TcpStream, status: u16, content_type: &str, length: u64) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store, no-cache, max-age=0\r\nPragma: no-cache\r\nConnection: close\r\n\r\n",
        length
    );
    stream.write_all(header.as_bytes())
}

fn content_length(head: &str) -> Option<usize> {
    let mut length = None;
    for line in head.lines().skip(1) {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return None;
        }
        if name.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return None;
            }
            length = Some(value.trim().parse().ok()?);
        }
    }
    Some(length.unwrap_or(0))
}

fn cookie_token(head: &str) -> Option<&str> {
    let cookie = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("cookie").then(|| value.trim())
    })?;
    for part in cookie.split(';') {
        let (name, value) = part.trim().split_once('=')?;
        if name == "winstrata_gui" {
            return Some(value);
        }
    }
    None
}

fn query_token(query: &str) -> Option<&str> {
    for part in query.split('&') {
        let (name, value) = part.split_once('=')?;
        if name == "token" && !value.is_empty() {
            return Some(value);
        }
    }
    None
}

pub(crate) fn random_token() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    #[cfg(unix)]
    {
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Security::Cryptography::{
            BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
        };
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            return Err(io::Error::other(format!("random generation failed ({status:#x})")));
        }
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg_attr(not(windows), allow(dead_code))]
pub const HIDE: u8 = ACTION_HIDE;
#[cfg_attr(not(windows), allow(dead_code))]
pub const QUIT: u8 = ACTION_QUIT;
#[cfg_attr(not(windows), allow(dead_code))]
pub const MINIMIZE: u8 = ACTION_MINIMIZE;
#[cfg_attr(not(windows), allow(dead_code))]
pub const TOGGLE_MAXIMIZE: u8 = ACTION_TOGGLE_MAXIMIZE;
#[cfg_attr(not(windows), allow(dead_code))]
pub const START_DRAG: u8 = ACTION_START_DRAG;
#[cfg_attr(not(windows), allow(dead_code))]
pub const SYNC_APPEARANCE: u8 = ACTION_SYNC_APPEARANCE;

#[test]
fn pulse_frame_preserves_identity_and_rejects_mixed_or_unknown_fields() {
    let row = r#"["cpu.usage.ppm","measured",0,"ppm","test",null]"#;
    let detail = format!(r#"[9007199254740993,1700000000000000009,"saved",[{row}]]"#);
    let frame = pulse_frame(&detail).unwrap();
    assert_eq!(frame.measured, Some((9_007_199_254_740_993, 1_700_000_000_000_000_009)));
    assert_eq!(frame.readings[0]["value"], 0);
    assert_eq!(frame.storage, "saved");
    assert!(pulse_frame(r#"[0,0,"pending",[]]"#).unwrap().measured.is_none());
    assert!(pulse_frame(r#"[0,1,"pending",[]]"#).is_none());
    assert!(pulse_frame(r#"[1,1,"saved",[]]"#).is_none());
    assert!(pulse_frame(&format!(r#"[0,0,"pending",[{row}]]"#)).is_none());
    assert!(pulse_frame(&format!(r#"[1,-1,"saved",[{row}]]"#)).is_none());
    assert!(pulse_frame(&format!(r#"[1,1,"saved",[{row},{row}]]"#)).is_none());
    assert!(pulse_frame(&detail.replace("cpu.usage.ppm", "process.count")).is_none());
    assert!(pulse_frame(&detail.replace("measured", "unsupported")).is_none());
    assert!(pulse_frame(&detail.replace("\"ppm\"", "\"bytes\"")).is_none());
}

#[test]
fn pulse_preserves_cached_observation_time_only_for_temperatures() {
    let rows = pulse_readings(
        r#"[["cpu.usage.ppm","measured",0,"ppm","test",null],
            ["cpu.temperature.millic","unsupported",null,"millic","absent","no_cpu_zone"],
            ["sensor.temperature.max.millic","cached",0,"millic","sysfs.hwmon","1234567890987654321"]]"#,
    )
    .unwrap();
    assert_eq!(rows[0]["value"], 0);
    assert!(rows[0].get("observedAtMs").is_none());
    assert_eq!(rows[1]["reason"], "no_cpu_zone");
    assert!(rows[1].get("value").is_none());
    assert_eq!(rows[2]["status"], "cached");
    assert_eq!(rows[2]["observedAtMs"], 1_234_567_890_987_i64);
    assert_eq!(rows[2]["value"], 0);
    assert!(rows[2].get("reason").is_none());
    for malformed in [
        r#"[["cpu.usage.ppm","cached",2,"ppm","test","123"]]"#,
        r#"[["cpu.temperature.millic","cached",2,"millic","test",null]]"#,
        r#"[["cpu.temperature.millic","cached",2,"millic","test","-1"]]"#,
        r#"[["cpu.temperature.millic","cached",null,"millic","test","123"]]"#,
    ] {
        assert!(pulse_readings(malformed).is_none());
    }
}

#[test]
fn official_routes_whitelist_is_static_and_sanitized() {
    assert_eq!(OFFICIAL_ROUTES.len(), 20);
    for route in OFFICIAL_ROUTES {
        assert!(route.starts_with('/'), "{route}");
        assert!(!route.contains('?') && !route.contains('#') && !route.contains(' '), "{route}");
    }
}

#[test]
fn tray_release_requires_a_fresh_confirmation_and_keeps_off_distinct() {
    let tray = TrayLifecycle::new(TRAY_IMMEDIATE);
    assert!(tray.current_hide().is_none());
    assert!(!tray.confirm_hidden(0));
    tray.mark_hidden(true);
    let first = tray.current_hide().unwrap();
    assert_eq!(tray.release_delay(), None);
    tray.mark_hidden(false);
    assert!(!tray.confirm_hidden(first));
    tray.mark_hidden(true);
    assert!(!tray.confirm_hidden(first));
    assert!(tray.confirm_hidden(tray.current_hide().unwrap()));
    assert_eq!(tray.release_delay(), Some(std::time::Duration::ZERO));
    assert!(!tray.confirm_hidden(first));
    tray.set_delay_secs(0);
    assert_eq!(tray.release_delay(), None);
    tray.set_delay_secs(300);
    assert_eq!(tray.release_delay(), Some(std::time::Duration::from_secs(300)));
    tray.mark_hidden(false);
    assert_eq!(tray.release_delay(), None);
}

#[test]
fn tray_lifecycle_tracks_delay_dirty_state_and_release_counters() {
    let lifecycle = TrayLifecycle::new(300);
    assert_eq!(lifecycle.delay_secs(), 300);
    assert!(!lifecycle.take_delay_dirty());
    assert_eq!(lifecycle.release_count(), 0);
    assert_eq!(lifecycle.last_released_unix_ms(), None);
    if cfg!(windows) {
        assert_eq!(lifecycle.webview_state(), WEBVIEW_STATE_UNAVAILABLE);
        assert_eq!(lifecycle.webview_state_name(), "unavailable");
    } else {
        assert_eq!(lifecycle.webview_state(), WEBVIEW_STATE_UNSUPPORTED);
        assert_eq!(lifecycle.webview_state_name(), "unsupported");
    }
    lifecycle.set_delay_secs(60);
    assert_eq!(lifecycle.delay_secs(), 60);
    assert!(lifecycle.take_delay_dirty());
    assert!(!lifecycle.take_delay_dirty());
    lifecycle.record_release(1_798_275_000_123);
    assert_eq!(lifecycle.release_count(), 1);
    assert_eq!(lifecycle.last_released_unix_ms(), Some(1_798_275_000_123));
}
