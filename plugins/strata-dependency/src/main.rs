//! 仅按显式请求采样。进程只保留最近一次查询，暂停后清空。
mod graph;
#[path = "../../module_sample.rs"]
mod module_sample;

use std::fs;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;

use graph::Graph;
use serde::Deserialize;
use winstrata_protocols::persistence_view::{ServiceSample, StartupSample};
use winstrata_protocols::process_modules::{MAX_TRANSFER, Sample, Selection};
use winstrata_protocols::{Manifest, PluginFrame, Startup, read_plugin_frame, write_plugin_frame};

const MANIFEST: &str = include_str!("../manifest.json");

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Trace {
        compare: bool,
        selection: Selection,
    },
    #[cfg(windows)]
    Prepare {
        selection: Selection,
    },
    Shared {
        compare: bool,
        selection: Selection,
    },
    Page {
        caller: String,
        sample: String,
        offset: usize,
    },
    Forget,
}

#[cfg(windows)]
struct ServiceQuery {
    selection: Selection,
    targets: Vec<String>,
    result: Option<graph::Configuration>,
}

#[derive(Default)]
struct Session {
    paused: bool,
    cache: Option<(Selection, Graph)>,
    sequence: u64,
    pending: String,
    pending_services: String,
    pending_startup: String,
    #[cfg(windows)]
    services: Option<ServiceQuery>,
}

impl Session {
    fn cancel(&mut self) {
        self.cache = None;
        self.pending = String::new();
        self.pending_services = String::new();
        self.pending_startup = String::new();
        #[cfg(windows)]
        self.services.take();
    }

    #[cfg(windows)]
    fn collect_services(&mut self) {
        if let Some(query) = &mut self.services
            && query.result.is_none()
        {
            query.result = Some(graph::Configuration::read(&query.targets, &query.selection));
        }
    }

    fn dispatch(&mut self, payload: &str) -> Result<String, &'static str> {
        if let Some(part) = payload.strip_prefix("modules-v1/") {
            if self.paused || part.is_empty() || self.pending.len() + part.len() > MAX_TRANSFER {
                self.cancel();
                return Err("invalid_input");
            }
            self.pending.push_str(part);
            return Ok("accepted".into());
        }
        if let Some(part) = payload.strip_prefix("services-v1/") {
            if self.paused
                || part.is_empty()
                || self.pending_services.len() + part.len() > MAX_TRANSFER
            {
                self.cancel();
                return Err("invalid_input");
            }
            self.pending_services.push_str(part);
            return Ok("accepted".into());
        }
        if let Some(part) = payload.strip_prefix("startup-v1/") {
            if self.paused
                || part.is_empty()
                || self.pending_startup.len() + part.len() > MAX_TRANSFER
            {
                self.cancel();
                return Err("invalid_input");
            }
            self.pending_startup.push_str(part);
            return Ok("accepted".into());
        }
        let pending = std::mem::take(&mut self.pending);
        let pending_services = std::mem::take(&mut self.pending_services);
        let pending_startup = std::mem::take(&mut self.pending_startup);
        #[cfg(windows)]
        let services = self.services.take();
        let request: Request = serde_json::from_str(payload).map_err(|_| "invalid_input")?;
        let shared = matches!(&request, Request::Shared { .. });
        match request {
            Request::Forget => {
                self.cancel();
                Ok("cleared".into())
            }
            _ if self.paused => Err("paused"),
            #[cfg(windows)]
            Request::Prepare { selection } => {
                if !pending.is_empty()
                    || !pending_services.is_empty()
                    || !pending_startup.is_empty()
                {
                    return Err("invalid_input");
                }
                let targets = module_sample::targets(&selection)?;
                self.services = Some(ServiceQuery { selection, targets, result: None });
                Ok("accepted".into())
            }
            Request::Trace { selection, compare } | Request::Shared { selection, compare } => {
                let mut old = self.cache.take();
                if let Some((_, graph)) = old.as_mut() {
                    graph.release_pages();
                }
                if selection.paths.is_empty()
                    || selection.paths.len() > 8
                    || selection.paths.iter().any(|p| !p.is_absolute())
                {
                    return Err("invalid_input");
                }
                let previous = old
                    .as_ref()
                    .filter(|(s, _)| compare && *s == selection)
                    .map(|(_, g)| g);
                self.sequence = self.sequence.checked_add(1).ok_or("unavailable")?;
                let graph = if shared {
                    let frame: Sample =
                        serde_json::from_str(&pending).map_err(|_| "invalid_record")?;
                    let shared_services = if pending_services.is_empty() {
                        None
                    } else {
                        let parsed: ServiceSample = serde_json::from_str(&pending_services)
                            .map_err(|_| "invalid_record")?;
                        if !parsed.valid() {
                            return Err("invalid_record");
                        }
                        Some(parsed)
                    };
                    let shared_startup = if pending_startup.is_empty() {
                        None
                    } else {
                        let parsed: StartupSample = serde_json::from_str(&pending_startup)
                            .map_err(|_| "invalid_record")?;
                        if !parsed.valid() {
                            return Err("invalid_record");
                        }
                        Some(parsed)
                    };
                    #[cfg(windows)]
                    let config = if shared_services.is_some() {
                        if services.is_some() {
                            return Err("invalid_record");
                        }
                        None
                    } else {
                        Some(
                            services
                                .filter(|query| query.selection == selection)
                                .and_then(|query| query.result)
                                .ok_or("invalid_record")?,
                        )
                    };
                    Graph::shared(
                        &selection,
                        previous,
                        self.sequence,
                        frame,
                        shared_services,
                        shared_startup,
                        #[cfg(windows)]
                        config,
                    )?
                } else {
                    if !pending.is_empty()
                        || !pending_services.is_empty()
                        || !pending_startup.is_empty()
                    {
                        return Err("invalid_input");
                    }
                    Graph::capture(&selection, previous, self.sequence)?
                };
                let page = graph.page(0)?;
                self.cache = Some((selection, graph));
                Ok(page)
            }
            Request::Page {
                caller,
                sample,
                offset,
            } => {
                let (_, graph) = self
                    .cache
                    .as_ref()
                    .filter(|(s, g)| s.caller == caller && g.sample == sample)
                    .ok_or("missing")?;
                graph.page(offset)
            }
        }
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
    if !state.is_some_and(|p| p.is_absolute() && p.is_dir())
        || fs::read_to_string(&path)? != MANIFEST
    {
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
    let mut session = Session::default();
    loop {
        let request =
            PluginFrame::from_json(&read_plugin_frame(&mut input)?).map_err(io::Error::other)?;
        let mut exit = None;
        let result = match request.op.as_str() {
            "ping" => Ok(if session.paused { "paused" } else { "running" }.to_owned()),
            "pause" => {
                session.paused = true;
                session.cancel();
                Ok("paused".into())
            }
            "resume" => {
                session.paused = false;
                Ok("running".into())
            }
            "stop" | "disable" | "fault" => {
                // 退出由宿主等待进程句柄；阻塞中的系统文件调用随进程终止。
                exit = Some(if request.op == "fault" { 7 } else { 0 });
                Ok("stopped".into())
            }
            "invoke" if request.capability.as_deref() == Some("dependency.inspect") => {
                session.dispatch(request.payload.as_deref().unwrap_or(""))
            }
            _ => Err("rejected"),
        };
        let mut reply = PluginFrame::request("result");
        reply.pid = Some(std::process::id());
        reply.plugin_version = Some(manifest.plugin_version);
        reply.phase = Some(if session.paused { "paused" } else { "running" }.into());
        reply.ok = Some(result.is_ok());
        let (code, detail) = match result {
            Ok(text) => ("ok", text),
            Err(code) => (code, code.to_owned()),
        };
        reply.code = Some(code.into());
        reply.detail = Some(detail);
        write_plugin_frame(&mut output, &reply.to_json().map_err(io::Error::other)?)?;
        output.flush()?;
        // 先确认已登记，让宿主立即向 Process 请求实测。仍在当前线程读取一次 SCM。
        #[cfg(windows)]
        session.collect_services();
        if let Some(code) = exit {
            // 由宿主确认进程退出。同步系统调用也随进程终止，系统回收所有文件句柄。
            if code != 0 {
                std::process::exit(code);
            }
            return Ok(());
        }
    }
}
