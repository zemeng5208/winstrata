use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use winstrata_core::{Core, DiskPolicy, PluginHost, RunState, StorageState};
use winstrata_service::Endpoint;

use crate::observe;
use crate::startup::Startup;
use crate::prefs::{ClosePreference, DashboardLayout, Language, Preferences, Theme, UiStyle, system_locale};
use crate::session::{self, FollowUp};

const ACTION_HIDE: u8 = 1;
const ACTION_QUIT: u8 = 2;
const ACTION_MINIMIZE: u8 = 3;
const ACTION_TOGGLE_MAXIMIZE: u8 = 4;
const ACTION_START_DRAG: u8 = 5;
const ACTION_SYNC_APPEARANCE: u8 = 6;

pub const APPEARANCE_DARK: u8 = 1;
pub const APPEARANCE_DESKTOP_BACKDROP: u8 = 2;

struct Shared {
    directory: PathBuf,
    assets: PathBuf,
    locator: PathBuf,
    endpoint: Option<Endpoint>,
    preferences: Preferences,
    close_pending: bool,
    token: String,
    core: Option<Core>,
    monitor: Option<PluginHost>,
    drivers: String,
    startup: Startup,
}

impl Shared {
    fn check_monitor(&mut self) {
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

// 页面只能在明确进入实时模式时恢复宿主已启用且用户选择的内置插件。
// 查询不启动进程，不修改授权、留存策略或采集范围。
fn start_monitor(core: &mut Core) -> Option<PluginHost> {
    if !can_monitor(core) {
        return None;
    }
    let record = core.onboarding().ok()?;
    let selected = ["strata.disk", "strata.net", "strata.health", "strata.budget"]
        .into_iter()
        .filter(|id| record.opted_in.iter().any(|item| item == id))
        .filter(|id| *id != "strata.net" || !record.scope.interfaces.is_empty())
        .collect::<Vec<_>>();
    if selected.is_empty() || record.scope.roots.is_empty() {
        return None;
    }
    let mut host = core.open_plugins(&observe::runtime_binary()?).ok()?;
    host.set_collection_scope(record.scope).ok()?;
    let mut started = false;
    for id in selected {
        if let Ok(report) = host.report(id)
            && report.kind == "builtin" && report.enabled && report.pending.is_empty()
            && host.start(id).is_ok()
        {
            started = true;
        }
    }
    started.then_some(host)
}

pub struct Bridge {
    address: SocketAddr,
    token: String,
    stop: Arc<AtomicBool>,
    action: Arc<AtomicU8>,
    appearance: Arc<AtomicU8>,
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
        let shared = Arc::new(Mutex::new(Shared {
            directory,
            assets,
            locator,
            endpoint,
            preferences,
            close_pending: false,
            token: token.clone(),
            core: None,
            monitor: None,
            drivers: drivers.to_owned(),
            startup,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let action = Arc::new(AtomicU8::new(0));
        let thread_stop = Arc::clone(&stop);
        let thread_action = Arc::clone(&action);
        let thread_appearance = Arc::clone(&appearance);
        let thread = thread::spawn(move || {
            accept_loop(listener, shared, thread_stop, thread_action, thread_appearance)
        });
        Ok(Self {
            address,
            token,
            stop,
            action,
            appearance,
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
                let action = Arc::clone(&action);
                let appearance = Arc::clone(&appearance);
                let socket = Arc::new(stream);
                let weak = Arc::downgrade(&socket);
                let stopping = Arc::clone(&stop);
                if let Ok(worker) = thread::Builder::new().spawn(move || {
                    let _ = handle(&socket, &shared, &action, &appearance, &stopping);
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

fn handle(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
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
            return write_status(stream, 413, "application/json", b"{\"error\":\"too_large\"}");
        }
        if let Some(end) = buffer.windows(4).position(|mark| mark == b"\r\n\r\n") {
            header_end = end;
            break;
        }
    }
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.lines();
    let request = lines.next().unwrap_or("");
    let mut parts = request.split(' ');
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let Some(length) = content_length(&head) else {
        return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
    };
    if length > 16 * 1024 {
        return write_status(stream, 413, "application/json", b"{\"error\":\"too_large\"}");
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < length {
        let read = read_chunk(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        body.extend_from_slice(&chunk[..read]);
        if body.len() > 16 * 1024 {
            return write_status(stream, 413, "application/json", b"{\"error\":\"too_large\"}");
        }
    }
    body.truncate(length);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let cookie_ok = cookie_token(&head).is_some_and(|value| {
        shared.lock().ok().is_some_and(|guard| guard.token == value)
    });
    if path == "/" && method == "GET" {
        let presented = query_token(query);
        let expected = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
        if presented.as_deref() != Some(expected.token.as_str()) {
            return write_status(stream, 403, "application/json", b"{\"error\":\"forbidden\"}");
        }
        let file = expected.assets.join("index.html");
        drop(expected);
        let page = std::fs::read(&file).unwrap_or_else(|_| b"missing official gui".to_vec());
        let token = shared.lock().map_err(|_| io::Error::other("preference lock"))?.token.clone();
        return write_page(stream, &page, &token);
    }
    if !cookie_ok && path != "/close-request" {
        return write_status(stream, 403, "application/json", b"{\"error\":\"forbidden\"}");
    }
    match (method, path) {
        ("GET", "/state") => state_response(stream, shared),
        ("GET", "/close-request") => close_request(stream, shared),
        ("POST", "/command") => command_response(stream, shared, action, appearance, &body),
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
    let locator = guard.locator.clone();
    let drivers = guard.drivers.clone();
    let endpoint = guard.endpoint.take();
    let mut server = None;
    guard.check_monitor();
    let Shared { core, monitor, .. } = &mut *guard;
    let mut body = session::view(core, &locator, endpoint.as_ref(), &drivers, &mut server, monitor.as_ref());
    guard.endpoint = endpoint;
    guard.record_startup(server);
    if let Some(object) = body.as_object_mut() {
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
        object.insert("theme".into(), json!(guard.preferences.theme));
        object.insert("language".into(), json!(effective_language));
        object.insert("systemLocale".into(), json!(system_locale()));
        object.insert("close".into(), json!(guard.preferences.close));
        object.insert("closePending".into(), json!(guard.close_pending));
        object.insert("dashboard".into(), json!(guard.preferences.dashboard));
        object.insert("uiStyle".into(), json!(guard.preferences.ui_style));
        object.insert("nativeChrome".into(), json!(cfg!(windows)));
    }
    drop(guard);
    let bytes = serde_json::to_vec(&body).map_err(|error| io::Error::other(error.to_string()))?;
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

fn command_response(
    stream: &TcpStream,
    shared: &Mutex<Shared>,
    action: &AtomicU8,
    appearance: &AtomicU8,
    body: &[u8],
) -> io::Result<()> {
    let command: Value = match serde_json::from_slice(body) {
        Ok(command) => command,
        Err(_) => {
            return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
        }
    };
    let name = command.get("command").and_then(Value::as_str).unwrap_or("");
    if matches!(
        name,
        "subscribe" | "release" | "audit" | "uninstall" | "delete" | "rescue" | "grant" | "enable"
            | "disable"
    ) {
        return write_status(stream, 403, "application/json", b"{\"error\":\"forbidden\"}");
    }
    let mut guard = shared.lock().map_err(|_| io::Error::other("preference lock"))?;
    guard.check_monitor();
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
        "choose-location" => {
            guard.monitor = None;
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
        "vault-lock" => {
            guard.monitor = None;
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
            if matches!(name, "pause" | "stop" | "enter-history" | "set-scope" | "opt-in" | "enable-encryption") {
                guard.monitor = None;
            }
            let locator = guard.locator.clone();
            let follow = {
                let core = match session::ensure(&mut guard.core, &locator) {
                    Ok(core) => core,
                    Err(error) => return error_status(stream, &error),
                };
                session::apply(core, &command)
            };
            match follow {
                Ok(FollowUp::None) => {
                    if matches!(name, "start-live" | "resume") {
                        guard.monitor = guard.core.as_mut().and_then(start_monitor);
                    }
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
        "filter-apply" => {
            // 页面不能启用插件。插件没有在跑时只回答空计数，并且在未选择存储时不创建插件目录。
            let payload = command
                .get("payload")
                .and_then(Value::as_str)
                .unwrap_or(r#"{"op":"show"}"#);
            if payload.len() > 1024 || payload.chars().any(char::is_control) {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            }
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            let body = filter_apply(core, payload)?;
            let bytes = serde_json::to_vec(&body)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "script-workbench" => {
            // 页面不能启用插件。插件没有在跑时只回答空预设，并且在未选择存储时不创建插件目录。
            let payload = command
                .get("payload")
                .and_then(Value::as_str)
                .unwrap_or(r#"{"op":"empty"}"#);
            if payload.len() > 1024 || payload.chars().any(char::is_control) {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            }
            let locator = guard.locator.clone();
            let core = match session::ensure(&mut guard.core, &locator) {
                Ok(core) => core,
                Err(error) => return error_status(stream, &error),
            };
            let body = script_workbench(core, payload)?;
            let bytes = serde_json::to_vec(&body)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return write_status(stream, 200, "application/json", &bytes);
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
            let body = storage_command(core, name, &command)?;
            let bytes = serde_json::to_vec(&body)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return write_status(stream, 200, "application/json", &bytes);
        }
        "disk-query" | "net-query" | "health-query" | "budget-query" => {
            // 绝不透传网页自定义参数。用固定的只读请求或现有限额评估。
            if let Some(value) = command.get("payload")
                && !matches!(value.as_str(), Some("") | Some("{}"))
            {
                return write_status(stream, 400, "application/json", b"{\"error\":\"invalid_record\"}");
            }
            let capability = command.get("capability").and_then(Value::as_str);
            let monitor = guard.monitor.as_mut();
            let body = match name {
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

fn filter_apply(core: &mut Core, payload: &str) -> io::Result<Value> {
    let idle = json!({"enabled": false, "kept": 0, "avoided": 0, "overhead": 0});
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
    let report = match host.report("strata.filter") {
        Ok(report) => report,
        Err(_) => return Ok(idle),
    };
    if report.phase != "running" && report.phase != "paused" {
        return Ok(idle);
    }
    let detail = match host.call("strata.filter", "filter.apply", payload) {
        Ok(detail) => detail,
        Err(error) => return Ok(json!({"enabled": true, "ok": false, "code": error.code()})),
    };
    let mut body = serde_json::from_str::<Value>(&detail).unwrap_or(idle);
    if let Some(object) = body.as_object_mut() {
        object.insert("enabled".to_owned(), Value::Bool(true));
    }
    Ok(body)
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

fn running_host<'a>(monitor: Option<&'a mut PluginHost>, plugin_id: &str) -> Option<&'a mut PluginHost> {
    let host = monitor?;
    (host.report(plugin_id).ok()?.phase == "running").then_some(host)
}

fn plugin_json_query(
    monitor: Option<&mut PluginHost>,
    plugin_id: &str,
    capability: &str,
) -> io::Result<Value> {
    let Some(host) = running_host(monitor, plugin_id) else {
        return Ok(json!({"enabled": false, "status": "idle"}));
    };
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
    let payload = if capability == "net.discover" { r#"{"action":"status"}"# } else { "{}" };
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
    Ok(body)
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

fn script_workbench(core: &mut Core, payload: &str) -> io::Result<Value> {
    let idle = json!({"enabled": false, "presets": 0});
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
    let report = match host.report("strata.script") {
        Ok(report) => report,
        Err(_) => return Ok(idle),
    };
    if report.phase != "running" && report.phase != "paused" {
        return Ok(idle);
    }
    let detail = match host.call("strata.script", "script.workbench", payload) {
        Ok(detail) => detail,
        Err(error) => return Ok(json!({"enabled": true, "ok": false, "code": error.code()})),
    };
    Ok(serde_json::from_str(&detail).unwrap_or(idle))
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
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nSet-Cookie: winstrata_gui={token}; HttpOnly; SameSite=Strict; Path=/\r\nConnection: close\r\n\r\n",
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
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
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

fn cookie_token(head: &str) -> Option<String> {
    let cookie = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("cookie").then(|| value.trim().to_owned())
    })?;
    for part in cookie.split(';') {
        let (name, value) = part.trim().split_once('=')?;
        if name == "winstrata_gui" {
            return Some(value.to_owned());
        }
    }
    None
}

fn query_token(query: &str) -> Option<String> {
    for part in query.split('&') {
        let (name, value) = part.split_once('=')?;
        if name == "token" && !value.is_empty() {
            return Some(value.to_owned());
        }
    }
    None
}

fn random_token() -> io::Result<String> {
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
