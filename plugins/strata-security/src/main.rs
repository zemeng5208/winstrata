//! `strata.security`（计划 037）原生只读安全配置、权限与证书观测插件入口。

#[path = "../../activity_transfer.rs"]
mod wire;
mod engine;
mod model;
mod platform;

use std::fs;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;

use engine::{PersistenceCache, SecurityEngine};
use serde::Deserialize;
use winstrata_protocols::persistence_view::{
    MAX_TRANSFER, PersistencePageRequest, ServiceSample, StartupSample, valid_kind_filter,
};
use winstrata_protocols::{Manifest, PluginFrame, Startup, read_plugin_frame, write_plugin_frame};

const MANIFEST: &str = include_str!("../manifest.json");

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ObserveReq {
    Scan {
        caller: String,
        #[serde(default = "default_true")]
        include_os: bool,
        #[serde(default)]
        include_modules: bool,
        #[serde(default)]
        audit_paths: Vec<PathBuf>,
    },
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ItemsReq {
    List {
        caller: String,
        sample: String,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        offset: usize,
    },
    Changes {
        caller: String,
        sample: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum AuditReq {
    Summary,
}

#[derive(Default)]
struct PersistenceState {
    services: String,
    startup: String,
    wire: wire::Transfer,
    sequence: u64,
    cache: Option<PersistenceCache>,
}

impl PersistenceState {
    fn clear_transfer(&mut self) {
        self.services.clear();
        self.startup.clear();
        self.wire = wire::Transfer::default();
    }

    fn forget(&mut self) {
        self.clear_transfer();
        self.cache = None;
    }

    fn respond(&mut self, paused: bool, command: &str) -> Result<String, &'static str> {
        if command == "forget" {
            self.forget();
            return Ok("cleared".to_owned());
        }
        if command == "clear" {
            self.clear_transfer();
            return Ok("cleared".to_owned());
        }
        if paused {
            self.clear_transfer();
            return Err("paused");
        }
        if let Some(chunk) = command.strip_prefix("services/") {
            if chunk.is_empty() || self.services.len() + chunk.len() > MAX_TRANSFER {
                self.clear_transfer();
                return Err("invalid_input");
            }
            self.services.push_str(chunk);
            return Ok("accepted".to_owned());
        }
        if let Some(chunk) = command.strip_prefix("startup/") {
            if chunk.is_empty() || self.startup.len() + chunk.len() > MAX_TRANSFER {
                self.clear_transfer();
                return Err("invalid_input");
            }
            self.startup.push_str(chunk);
            return Ok("accepted".to_owned());
        }
        if command == "next" {
            return self.wire.respond("next", |_, _| Err("invalid_input"));
        }
        if command == "build" || command.starts_with("build/") {
            let kind = command.strip_prefix("build/").unwrap_or("all");
            if !valid_kind_filter(kind) {
                self.clear_transfer();
                return Err("invalid_input");
            }
            let raw_services = std::mem::take(&mut self.services);
            let raw_startup = std::mem::take(&mut self.startup);
            if raw_services.is_empty() && raw_startup.is_empty() {
                self.clear_transfer();
                return Err("invalid_input");
            }
            let services = if raw_services.is_empty() {
                None
            } else {
                Some(serde_json::from_str::<ServiceSample>(&raw_services).map_err(|_| {
                    self.clear_transfer();
                    "invalid_record"
                })?)
            };
            let startup = if raw_startup.is_empty() {
                None
            } else {
                Some(serde_json::from_str::<StartupSample>(&raw_startup).map_err(|_| {
                    self.clear_transfer();
                    "invalid_record"
                })?)
            };
            self.sequence = self.sequence.checked_add(1).ok_or("unavailable")?;
            let cache = PersistenceCache::build(self.sequence, services, startup).inspect_err(|_| {
                self.clear_transfer();
            })?;
            let page = cache.page(kind, false, 0).inspect_err(|_| {
                self.clear_transfer();
            })?;
            let body = serde_json::to_string(&page).map_err(|_| {
                self.clear_transfer();
                "invalid_record"
            })?;
            self.cache = Some(cache);
            self.wire = wire::Transfer::default();
            return self.wire.respond("take", |_, _| Ok(body));
        }
        if let Some(raw) = command.strip_prefix("page/") {
            if !self.services.is_empty() || !self.startup.is_empty() {
                self.clear_transfer();
                return Err("invalid_input");
            }
            let req: PersistencePageRequest =
                serde_json::from_str(raw).map_err(|_| "invalid_input")?;
            let Some(cache) = &self.cache else {
                return Err("missing");
            };
            if req.sample.is_empty() || req.sample != cache.sample() {
                return Err("missing");
            }
            let page = cache.page(&req.kind, req.flagged_only, req.offset)?;
            let body = serde_json::to_string(&page).map_err(|_| "invalid_record")?;
            self.wire = wire::Transfer::default();
            return self.wire.respond("take", |_, _| Ok(body));
        }
        self.clear_transfer();
        Err("invalid_input")
    }
}

struct Runtime {
    paused: bool,
    engine: SecurityEngine,
    live: wire::Transfer,
    persistence: PersistenceState,
    state_dir: PathBuf,
}

impl Runtime {
    fn new(state_dir: PathBuf) -> Self {
        Self {
            paused: false,
            engine: SecurityEngine::open(state_dir.clone()),
            live: wire::Transfer::default(),
            persistence: PersistenceState::default(),
            state_dir,
        }
    }

    fn dispatch(&mut self, cap: &str, payload: &str) -> Result<String, &'static str> {
        if cap == "security.observe" {
            if let Some(command) = payload.strip_prefix("persistence-v1/") {
                return self.persistence.respond(self.paused, command);
            }
            if let Some(command) = payload.strip_prefix("activity-v1/") {
                if self.paused && command != "clear" { return Err("paused"); }
                return self.live.respond(command, |op, input| {
                    if op != "take" { return Err("invalid_input"); }
                    engine::live(&input)
                });
            }
            let req: ObserveReq = serde_json::from_str(payload).map_err(|_| "invalid_input")?;
            if matches!(req, ObserveReq::Forget) {
                self.live = wire::Transfer::default();
                self.persistence.forget();
                self.engine.forget_cache();
                return Ok("cleared".to_owned());
            }
            if self.paused {
                return Err("paused");
            }
            return match req {
                ObserveReq::Scan {
                    caller,
                    include_os,
                    include_modules,
                    audit_paths,
                } => self
                    .engine
                    .scan(&caller, include_os, include_modules, &audit_paths),
                ObserveReq::Forget => Ok("cleared".to_owned()),
            };
        }
        if self.paused {
            return Err("paused");
        }
        match cap {
            "security.items" => {
                let req: ItemsReq = serde_json::from_str(payload).map_err(|_| "invalid_input")?;
                match req {
                    ItemsReq::List {
                        caller,
                        sample,
                        kind,
                        offset,
                    } => self.engine.list_items(&caller, &sample, &kind, offset),
                    ItemsReq::Changes {
                        caller,
                        sample,
                        offset,
                    } => self.engine.list_changes(&caller, &sample, offset),
                }
            }
            "security.audit" => {
                let req: AuditReq = serde_json::from_str(payload).map_err(|_| "invalid_input")?;
                match req {
                    AuditReq::Summary => self.engine.audit_summary(),
                }
            }
            _ => Err("rejected"),
        }
    }

    fn read_state(&self, name: &str) -> Result<String, &'static str> {
        if name.is_empty()
            || name.len() > 48
            || name.contains("..")
            || name.contains('/')
            || name.contains('\\')
        {
            return Err("invalid_input");
        }
        let target = self.state_dir.join(name);
        let meta = fs::symlink_metadata(&target).map_err(|_| "missing")?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err("permission_denied");
        }
        let raw = fs::read_to_string(&target).map_err(|_| "unavailable")?;
        Ok(model::sanitize(&raw, raw.len().min(1024)))
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut manifest_path = None;
    let mut state = None;
    while let Some(arg) = args.next() {
        let value = args
            .next()
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other("missing argument"))?;
        if arg == "--manifest" {
            manifest_path = Some(value);
        } else if arg == "--state" {
            state = Some(value);
        } else {
            return Err(io::Error::other("unknown argument"));
        }
    }
    let path = manifest_path
        .filter(|p| p.is_absolute() && p.file_name().is_some_and(|n| n == "manifest.json"))
        .ok_or_else(|| io::Error::other("invalid manifest path"))?;
    let state_dir = state
        .filter(|p| p.is_absolute() && p.is_dir())
        .ok_or_else(|| io::Error::other("invalid state directory"))?;
    if fs::read_to_string(&path)? != MANIFEST {
        return Err(io::Error::other("invalid plugin package"));
    }
    match fs::read_to_string(path.with_file_name("startup.json")) {
        Ok(text) if !Startup::from_json(&text).is_ok_and(|s| s.ready) => {
            return Err(io::Error::other("startup declined"));
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let manifest = Manifest::from_json(MANIFEST).map_err(io::Error::other)?;
    let mut input = BufReader::new(io::stdin().lock());
    let mut output = io::stdout().lock();
    let mut rt = Runtime::new(state_dir);

    loop {
        let request =
            PluginFrame::from_json(&read_plugin_frame(&mut input)?).map_err(io::Error::other)?;
        let mut exit = None;
        let result = match request.op.as_str() {
            "ping" => Ok(if rt.paused { "paused" } else { "running" }.to_owned()),
            "pause" => {
                rt.paused = true;
                rt.live = wire::Transfer::default();
                rt.persistence.forget();
                rt.engine.forget_cache();
                Ok("paused".into())
            }
            "resume" => {
                rt.paused = false;
                Ok("running".into())
            }
            "stop" | "disable" | "fault" => {
                rt.persistence.forget();
                exit = Some(if request.op == "fault" { 7 } else { 0 });
                Ok("stopped".into())
            }
            "read_state" => rt.read_state(request.name.as_deref().unwrap_or("")),
            "invoke" => {
                let cap = request.capability.as_deref().unwrap_or("");
                let payload = request.payload.as_deref().unwrap_or("");
                rt.dispatch(cap, payload)
            }
            _ => Err("rejected"),
        };

        let mut reply = PluginFrame::request("result");
        reply.pid = Some(std::process::id());
        reply.plugin_version = Some(manifest.plugin_version);
        reply.phase = Some(if rt.paused { "paused" } else { "running" }.into());
        reply.ok = Some(result.is_ok());
        let (code, detail) = match result {
            Ok(text) => ("ok", text),
            Err(code) => (code, code.to_owned()),
        };
        reply.code = Some(code.into());
        reply.detail = Some(detail);
        write_plugin_frame(&mut output, &reply.to_json().map_err(io::Error::other)?)?;
        output.flush()?;

        if let Some(code) = exit {
            if code != 0 {
                std::process::exit(code);
            }
            return Ok(());
        }
    }
}

#[cfg(test)]
mod persistence_transfer_tests {
    use super::*;

    #[test]
    fn forget_drops_both_partial_inputs_and_any_pending_reply() {
        let mut state = PersistenceState::default();
        state.respond(false, "services/partial").unwrap();
        state.respond(false, "startup/partial").unwrap();
        let first = state.wire.respond("take", |_, _| Ok("a".repeat(2048))).unwrap();
        assert!(first.starts_with('+'));
        assert_eq!(state.respond(false, "forget").unwrap(), "cleared");
        assert!(state.services.is_empty() && state.startup.is_empty());
        assert!(state.cache.is_none());
        assert!(state.respond(false, "next").is_err());
        assert_eq!(state.respond(false, "build").unwrap_err(), "invalid_input");
    }
}
