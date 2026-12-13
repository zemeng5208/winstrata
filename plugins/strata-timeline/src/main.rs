//! `strata.timeline`（计划 041）多轨时间线、仅供分析历史回放、缺口与置信度标注及区间导出插件入口。

mod engine;
mod model;

use std::fs;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;

use engine::TimelineEngine;
use winstrata_protocols::{Manifest, PluginFrame, Startup, read_plugin_frame, write_plugin_frame};

const MANIFEST: &str = include_str!("../manifest.json");

struct Runtime {
    paused: bool,
    engine: TimelineEngine,
    state_dir: PathBuf,
}

impl Runtime {
    fn new(state_dir: PathBuf) -> Self {
        Self {
            paused: false,
            engine: TimelineEngine::open(state_dir.clone()),
            state_dir,
        }
    }

    fn dispatch(&mut self, cap: &str, payload: &str) -> Result<String, (&'static str, String)> {
        if cap == "timeline.query" && payload == r#"{"op":"forget"}"# {
            return self.engine.dispatch(cap, payload);
        }
        if self.paused {
            return Err(("paused", "timeline plugin is paused".into()));
        }
        self.engine.dispatch(cap, payload)
    }

    fn read_state(&self, name: &str) -> Result<String, (&'static str, String)> {
        if name.is_empty()
            || name.len() > 48
            || name.contains("..")
            || name.contains('/')
            || name.contains('\\')
        {
            return Err(("invalid_input", "invalid state file name".into()));
        }
        let target = self.state_dir.join(name);
        let meta =
            fs::symlink_metadata(&target).map_err(|_| ("missing", "state file missing".into()))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err((
                "permission_denied",
                "state file must be a regular file".into(),
            ));
        }
        let raw = fs::read_to_string(&target)
            .map_err(|_| ("unavailable", "unable to read state file".into()))?;
        Ok(model::clean_text(&raw, raw.len().min(1024)))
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
        let result: Result<String, (&'static str, String)> = match request.op.as_str() {
            "ping" => Ok(if rt.paused { "paused" } else { "running" }.to_owned()),
            "pause" => {
                rt.paused = true;
                let _ = rt.engine.dispatch("timeline.query", r#"{"op":"forget"}"#);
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
            "read_state" => rt.read_state(request.name.as_deref().unwrap_or("")),
            "invoke" => {
                let cap = request.capability.as_deref().unwrap_or("");
                let payload = request.payload.as_deref().unwrap_or("");
                rt.dispatch(cap, payload)
            }
            _ => Err(("rejected", "rejected".into())),
        };

        let mut reply = PluginFrame::request("result");
        reply.pid = Some(std::process::id());
        reply.plugin_version = Some(manifest.plugin_version);
        reply.phase = Some(if rt.paused { "paused" } else { "running" }.into());
        reply.ok = Some(result.is_ok());
        let (code, detail) = match result {
            Ok(text) => ("ok", text),
            Err((code, msg)) => (code, msg),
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
