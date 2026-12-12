mod inspect;
#[cfg(windows)]
mod windows;

use std::collections::VecDeque;
use std::fs;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};

use inspect::{Cached, Failure};
use serde_json::{Value, json};
use winstrata_protocols::{Manifest, PluginFrame, Startup, read_plugin_frame, write_plugin_frame};

const MANIFEST: &str = include_str!("../manifest.json");

struct Job {
    id: u64,
    path: PathBuf,
    stop: Arc<AtomicBool>,
    task: Option<JoinHandle<Result<(Value, Cached), Failure>>>,
    result: Option<Result<String, Failure>>,
}

#[derive(Default)]
struct Session {
    serial: u64,
    paused: bool,
    job: Option<Job>,
    staged_path: Option<String>,
    cache: VecDeque<(PathBuf, Cached)>,
}

impl Session {
    fn cancel(&mut self) {
        self.staged_path = None;
        if let Some(job) = self.job.take() {
            job.stop.store(true, Ordering::Release);
            if let Some(task) = job.task {
                // 确认取消前释放旧文件，允许下一次已授权核验立即开始。
                let _ = task.join();
            }
        }
    }

    fn dispatch(&mut self, payload: &str) -> Result<String, Failure> {
        if self.paused {
            return Err(Failure("paused"));
        }
        let v: Value = serde_json::from_str(payload).map_err(|_| Failure("invalid_input"))?;
        let action = v["op"].as_str().ok_or(Failure("invalid_input"))?;
        if action == "cancel" {
            self.cancel();
            return Ok("cancelled".into());
        }
        if action == "path_start" {
            self.staged_path = Some(String::new());
            return Ok("ok".into());
        }
        if action == "path_part" {
            let part = v["text"].as_str().ok_or(Failure("invalid_input"))?;
            let path = self.staged_path.as_mut().ok_or(Failure("invalid_input"))?;
            if part.is_empty() || path.len() + part.len() > 128 * 1024 {
                self.staged_path = None;
                return Err(Failure("invalid_input"));
            }
            path.push_str(part);
            return Ok("ok".into());
        }
        if matches!(action, "inspect" | "inspect_staged") {
            let staged = self.staged_path.take();
            if self
                .job
                .as_ref()
                .is_some_and(|j| j.task.as_ref().is_some_and(|t| !t.is_finished()))
            {
                return Err(Failure("busy"));
            }
            let name = if action == "inspect" {
                v["path"].as_str()
            } else {
                staged.as_deref()
            };
            let path = PathBuf::from(name.ok_or(Failure("invalid_input"))?);
            if !path.is_absolute() {
                return Err(Failure("invalid_input"));
            }
            let id = self.serial.checked_add(1).ok_or(Failure("unavailable"))?;
            let cached = self
                .cache
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, c)| c.clone());
            let stop = Arc::new(AtomicBool::new(false));
            let signal = stop.clone();
            let target = path.clone();
            // 宿主固定父目录直至收到应答。先固定文件，再在工作线程内读取内容。
            let file = inspect::open(&target)?;
            let task = thread::Builder::new()
                .name("strata-trust".into())
                .spawn(move || inspect::inspect(&target, file, cached, &signal))?;
            self.serial = id;
            self.job = Some(Job {
                id,
                path,
                stop,
                task: Some(task),
                result: None,
            });
            return Ok(json!({"state":"pending","job":id}).to_string());
        }
        let job = self
            .job
            .as_mut()
            .filter(|j| Some(j.id) == v["job"].as_u64() && !j.stop.load(Ordering::Acquire))
            .ok_or(Failure("missing"))?;
        if action == "poll" {
            if let Some(task) = &job.task
                && !task.is_finished()
            {
                return Ok(json!({"state":"pending","job":job.id}).to_string());
            }
            if let Some(task) = job.task.take() {
                let result = task.join().unwrap_or(Err(Failure("faulted")));
                job.result = Some(result.map(|(snapshot, cached)| {
                    self.cache.retain(|(path, _)| *path != job.path);
                    if self.cache.len() >= 64 {
                        self.cache.pop_front();
                    }
                    self.cache.push_back((job.path.clone(), cached));
                    snapshot.to_string()
                }));
            }
        }
        let data = job
            .result
            .as_ref()
            .ok_or(Failure("invalid_input"))?
            .as_ref()
            .map_err(|err| Failure(err.0))?;
        match action {
            "poll" => Ok(json!({"state":"ready","bytes":data.len(),"job":job.id}).to_string()),
            "part" => {
                let offset = v["offset"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or(Failure("invalid_input"))?;
                let tail = data
                    .get(offset..)
                    .filter(|s| !s.is_empty())
                    .ok_or(Failure("invalid_input"))?;
                let mut n = tail.len().min(1024);
                while !tail.is_char_boundary(n) {
                    n -= 1;
                }
                Ok(tail[..n].to_owned())
            }
            _ => Err(Failure("invalid_input")),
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
            "invoke" if request.capability.as_deref() == Some("trust.inspect") => {
                session.dispatch(request.payload.as_deref().unwrap_or(""))
            }
            _ => Err(Failure("rejected")),
        };
        let mut reply = PluginFrame::request("result");
        reply.pid = Some(std::process::id());
        reply.plugin_version = Some(manifest.plugin_version);
        reply.phase = Some(if session.paused { "paused" } else { "running" }.into());
        reply.ok = Some(result.is_ok());
        let (code, detail) = match result {
            Ok(text) => ("ok", text),
            Err(Failure(code)) => (code, code.to_owned()),
        };
        reply.code = Some(code.into());
        reply.detail = Some(detail);
        write_plugin_frame(&mut output, &reply.to_json().map_err(io::Error::other)?)?;
        output.flush()?;
        if let Some(code) = exit {
            // 由宿主确认进程退出。同步系统调用也随进程终止，系统回收所有文件句柄。
            if code != 0 {
                std::process::exit(code);
            }
            return Ok(());
        }
    }
}
