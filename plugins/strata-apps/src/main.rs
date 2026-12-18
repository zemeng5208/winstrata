//! `strata.apps`（计划 035）原生独立插件进程入口。
//!
//! 仅按宿主授权后的显式帧请求工作，无后台常驻轮询线程，不直接修改任何用户或系统文件。

mod engine;
mod model;
mod platform;

use std::fs;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;

use engine::AppsEngine;
use serde::Deserialize;
use winstrata_protocols::{Manifest, PluginFrame, Startup, read_plugin_frame, write_plugin_frame};

const MANIFEST: &str = include_str!("../manifest.json");

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ObserveRequest {
    Scan {
        caller: String,
        roots: Vec<PathBuf>,
        #[serde(default = "default_true")]
        include_os: bool,
    },
    List {
        caller: String,
        sample: String,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        status: String,
    },
    History {
        caller: String,
        sample: String,
        #[serde(default)]
        offset: usize,
    },
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum SessionRequest {
    Begin {
        name: String,
        action: String,
        target: PathBuf,
        roots: Vec<PathBuf>,
        #[serde(default = "default_true")]
        include_os: bool,
    },
    End {
        session: String,
        #[serde(default = "default_true")]
        include_os: bool,
    },
    Cancel {
        session: String,
    },
    Status,
    Diff {
        session: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ProfileRequest {
    Summary {
        app_id: String,
    },
    Usage {
        app_id: String,
    },
    Remnants {
        app_id: String,
        #[serde(default)]
        offset: usize,
    },
    Artifacts {
        app_id: String,
        #[serde(default)]
        offset: usize,
    },
}

fn default_true() -> bool {
    true
}

struct RuntimeState {
    view_only: bool,
    paused: bool,
    engine: AppsEngine,
    state_dir: PathBuf,
}

impl RuntimeState {
    fn new(state_dir: PathBuf, view_only: bool) -> Self {
        Self {
            view_only,
            paused: false,
            engine: AppsEngine::open(state_dir.clone(), view_only),
            state_dir,
        }
    }

    fn dispatch(&mut self, capability: &str, payload: &str) -> Result<String, &'static str> {
        if capability == "apps.observe"
            && let Some(image) = payload.strip_prefix("activity-v1/image/")
        {
            if self.paused {
                return Err("paused");
            }
            return engine::running_image(image);
        }
        if self.view_only {
            return Err("permission_denied");
        }
        if capability == "apps.observe" {
            let req: ObserveRequest =
                serde_json::from_str(payload).map_err(|_| "invalid_input")?;
            if matches!(req, ObserveRequest::Forget) {
                self.engine.forget_cache();
                return Ok("cleared".to_owned());
            }
            if self.paused {
                return Err("paused");
            }
            return match req {
                ObserveRequest::Scan {
                    caller,
                    roots,
                    include_os,
                } => self.engine.scan(&caller, &roots, include_os),
                ObserveRequest::List {
                    caller,
                    sample,
                    offset,
                    status,
                } => self.engine.list_apps(&caller, &sample, offset, &status),
                ObserveRequest::History {
                    caller,
                    sample,
                    offset,
                } => self.engine.list_history(&caller, &sample, offset),
                ObserveRequest::Forget => Ok("cleared".to_owned()),
            };
        }
        if self.paused {
            return Err("paused");
        }
        match capability {
            "apps.session" => {
                let req: SessionRequest =
                    serde_json::from_str(payload).map_err(|_| "invalid_input")?;
                match req {
                    SessionRequest::Begin {
                        name,
                        action,
                        target,
                        roots,
                        include_os,
                    } => self
                        .engine
                        .begin_session(&name, &action, &target, &roots, include_os),
                    SessionRequest::End {
                        session,
                        include_os,
                    } => self.engine.end_session(&session, include_os),
                    SessionRequest::Cancel { session } => self.engine.cancel_session(&session),
                    SessionRequest::Status => self.engine.session_status(),
                    SessionRequest::Diff { session, offset } => {
                        self.engine.session_diff(&session, offset)
                    }
                }
            }
            "apps.profile" => {
                let req: ProfileRequest =
                    serde_json::from_str(payload).map_err(|_| "invalid_input")?;
                match req {
                    ProfileRequest::Summary { app_id } => self.engine.profile_summary(&app_id),
                    ProfileRequest::Usage { app_id } => self.engine.profile_usage(&app_id),
                    ProfileRequest::Remnants { app_id, offset } => {
                        self.engine.profile_remnants(&app_id, offset)
                    }
                    ProfileRequest::Artifacts { app_id, offset } => {
                        self.engine.profile_artifacts(&app_id, offset)
                    }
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
        if raw.len() > 1024 {
            Ok(model::sanitize(&raw, 1024))
        } else {
            Ok(model::sanitize(&raw, raw.len()))
        }
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut view_only = false;
    let mut manifest_path = None;
    let mut state = None;
    while let Some(arg) = args.next() {
        if arg == "--activity-view" && !view_only {
            view_only = true;
            continue;
        }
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
    let mut rt = RuntimeState::new(state_dir, view_only);

    loop {
        let request =
            PluginFrame::from_json(&read_plugin_frame(&mut input)?).map_err(io::Error::other)?;
        let mut exit = None;
        let result = match request.op.as_str() {
            "ping" => Ok(if rt.paused { "paused" } else { "running" }.to_owned()),
            "pause" => {
                rt.paused = true;
                rt.engine.forget_cache();
                Ok("paused".into())
            }
            "resume" => {
                rt.paused = false;
                Ok("running".into())
            }
            "stop" | "disable" | "fault" => {
                exit = Some(if request.op == "fault" { 7 } else { 0 });
                Ok("stopped".into())
            }
            "read_state" if !view_only => rt.read_state(request.name.as_deref().unwrap_or("")),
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
