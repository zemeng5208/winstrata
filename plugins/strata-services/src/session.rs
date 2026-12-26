#![forbid(unsafe_code)]

//! 服务插件的采样线程。
//!
//! 线程只读取服务和驱动状态。禁用时先让线程退出，再写释放标记。
//! 不创建服务，也不加载驱动。

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::sampler_control::{self, Control, Worker};
use winstrata_protocols::Event;
use winstrata_strata_services::{Kind, ServiceSnapshot, ServiceTracker, capture};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);
const MAX_EVENT_BYTES: u64 = 16 * 1024 * 1024;

type Reply = SyncSender<(u64, ServiceSnapshot)>;

struct Waiting {
    reply: Reply,
    after: Option<i64>,
    ticket: Arc<()>,
}

// 只有一个等待位置，不缓存已完成的服务快照。在途扫描完成时刻晚于登记时可直接共享。
#[derive(Default)]
struct Readers(Mutex<Option<Waiting>>);

impl Readers {
    fn request(&self, control: &Control) -> Result<(u64, ServiceSnapshot), &'static str> {
        let (reply, result) = sync_channel(1);
        let ticket = Arc::new(());
        let read = Arc::downgrade(&ticket);
        {
            let mut slot = self.0.lock().map_err(|_| "unavailable")?;
            if slot.is_some() {
                return Err("busy");
            }
            let after = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_nanos()).ok());
            *slot = Some(Waiting { reply, after, ticket });
            control.notify(None, read.clone());
        }
        result.recv_timeout(Duration::from_secs(2)).map_err(|_| {
            if let Ok(mut slot) = self.0.lock() {
                slot.take_if(|reader| read.ptr_eq(&Arc::downgrade(&reader.ticket)));
            }
            "unavailable"
        })
    }

    fn take(&self, completed: Option<i64>) -> Option<Reply> {
        self.0
            .lock()
            .ok()?
            .take_if(|reader| {
                completed.is_none_or(|end| reader.after.is_some_and(|start| start < end))
            })
            .map(|reader| reader.reply)
    }

    fn sample(&self) -> io::Result<(ServiceSnapshot, Option<Reply>)> {
        let waiting = self.take(None);
        let snapshot = capture()?;
        let reader = waiting.or_else(|| self.take(Some(snapshot.sampled_unix_ns)));
        Ok((snapshot, reader))
    }
}

struct Shared {
    readers: Readers,
    samples: AtomicU64,
    events: AtomicU64,
    progress: Option<sampler_control::Progress>,
}

pub struct Session {
    pub control: Control,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    state: PathBuf,
}

impl Session {
    pub fn start(state: &Path, view_only: bool) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            readers: Readers::default(),
            samples: AtomicU64::new(0),
            events: AtomicU64::new(0),
            progress: view_only.then(sampler_control::Progress::default),
        });
        let (control, commands) = sampler_control::channel();
        let worker = Arc::clone(&shared);
        let directory = state.to_path_buf();
        let thread = thread::Builder::new()
            .name("ws-services".to_owned())
            .spawn(move || {
                if let Some(progress) = &worker.progress {
                    let mut sequence = 0u64;
                    progress.observe(commands, SAMPLE_INTERVAL, || {
                        let (snapshot, waiting) = worker.readers.sample()?;
                        sequence += 1;
                        let failed = snapshot.source_failure.is_some();
                        let partial = snapshot.truncated || snapshot.permission_denied;
                        if let Some(reader) = waiting {
                            let _ = reader.try_send((sequence, snapshot));
                        }
                        if failed {
                            return Err(io::Error::other("source unavailable"));
                        }
                        Ok(partial)
                    });
                } else {
                    sample_loop(worker, directory, commands);
                }
            })
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Self {
            control,
            shared,
            thread: Some(thread),
            state: state.to_path_buf(),
        })
    }

    pub fn view_only(&self) -> bool {
        self.shared.progress.is_some()
    }

    pub fn next_shared_sample(&self) -> Result<(u64, ServiceSnapshot), &'static str> {
        self.shared.readers.request(&self.control)
    }

    pub fn status(&self) -> String {
        if let Some(progress) = &self.shared.progress {
            return progress.status();
        }
        format!(
            "samples={} events={}",
            self.shared.samples.load(Ordering::Acquire),
            self.shared.events.load(Ordering::Acquire)
        )
    }

    pub fn release(mut self) -> io::Result<()> {
        self.control.stop();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| io::Error::other("services sampler thread panicked"))?;
        }
        if self.shared.progress.is_none() {
            fs::write(self.state.join("released"), b"joined")?;
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.control.stop();
            let _ = thread.join();
        }
    }
}

fn sample_loop(shared: Arc<Shared>, state: PathBuf, mut commands: Worker) {
    let mut tracker = ServiceTracker::new();
    let mut checkpoint = Checkpoint::default();
    let mut had_error = state.join("sample-error.txt").exists();
    loop {
        match commands.next(SAMPLE_INTERVAL, || {
            checkpoint.count(&state, shared.samples.load(Ordering::Acquire))
        }) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                let _ = write_error(&state, &error);
                return;
            }
        }
        match shared.readers.sample().and_then(|(snapshot, waiting)| {
            let summary = summary(&snapshot);
            tracker
                .observe(&snapshot)
                .map(|events| (snapshot, waiting, events, summary))
        }) {
            Ok((snapshot, waiting, events, summary)) => {
                // 数量不变时，服务状态仍然可能变化，每个事件都必须保留。
                if let Err(error) = append_events(&state.join("events.jsonl"), &events)
                    .and_then(|()| checkpoint.summary(&state, summary))
                {
                    let _ = write_error(&state, &error);
                    return;
                }
                let samples = shared.samples.fetch_add(1, Ordering::Release) + 1;
                shared.events.fetch_add(
                    u64::try_from(events.len()).unwrap_or(u64::MAX),
                    Ordering::Release,
                );
                if checkpoint
                    .last
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
                    && let Err(error) = checkpoint.count(&state, samples)
                {
                    let _ = write_error(&state, &error);
                    return;
                }
                if let Some(reader) = waiting {
                    let _ = reader.try_send((samples, snapshot));
                }
                if had_error {
                    had_error = fs::remove_file(state.join("sample-error.txt")).is_err();
                }
            }
            Err(error) => {
                let _ = write_error(&state, &error);
                had_error = true;
            }
        }
    }
    if let Err(error) = checkpoint.count(&state, shared.samples.load(Ordering::Acquire)) {
        let _ = write_error(&state, &error);
    }
}

#[derive(Default)]
struct Checkpoint {
    summary: Option<String>,
    samples: u64,
    last: Option<Instant>,
}

impl Checkpoint {
    fn summary(&mut self, state: &Path, summary: String) -> io::Result<()> {
        if self.summary.as_ref() != Some(&summary) || !state.join("state.json").try_exists()? {
            write_atomic(state, "state.json", summary.as_bytes())?;
            self.summary = Some(summary);
        }
        Ok(())
    }

    fn count(&mut self, state: &Path, samples: u64) -> io::Result<()> {
        if samples != self.samples {
            write_atomic(state, "samples", samples.to_string().as_bytes())?;
            self.samples = samples;
            self.last = Some(Instant::now());
        }
        Ok(())
    }
}

fn summary(snapshot: &winstrata_strata_services::ServiceSnapshot) -> String {
    let services = snapshot
        .facts
        .iter()
        .filter(|fact| fact.kind == Kind::Service)
        .count();
    let drivers = snapshot
        .facts
        .iter()
        .filter(|fact| fact.kind == Kind::Driver)
        .count();
    format!(
        "{{\"services\":{services},\"drivers\":{drivers},\"truncated\":{},\"permission\":{},\"failure\":{}}}",
        snapshot.truncated,
        snapshot.permission_denied,
        snapshot.source_failure.is_some()
    )
}

fn append_events(path: &Path, events: &[Event]) -> io::Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    rotate_if_full(path)?;
    let mut file = open_private(path, true)?;
    for event in events {
        let line = event
            .to_json()
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))?;
        file.write_all(line.as_bytes())?;
        file.write_all(b"\n")?;
    }
    file.flush()?;
    Ok(())
}

fn rotate_if_full(path: &Path) -> io::Result<()> {
    let Ok(metadata) = fs::metadata(path) else {
        return Ok(());
    };
    if metadata.len() < MAX_EVENT_BYTES {
        return Ok(());
    }
    let previous = path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.prev.jsonl");
    let _ = fs::remove_file(&previous);
    fs::rename(path, previous)?;
    Ok(())
}

fn write_error(state: &Path, error: &io::Error) -> io::Result<()> {
    let mut text: String = error
        .to_string()
        .chars()
        .filter(|character| !character.is_control())
        .take(240)
        .collect();
    if text.is_empty() {
        text.push_str("sample failed");
    }
    write_atomic(state, "sample-error.txt", text.as_bytes())
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let temporary = dir.join(format!("{name}.tmp"));
    {
        let mut file = open_private(&temporary, false)?;
        file.write_all(bytes)?;
        file.flush()?;
    }
    let destination = dir.join(name);
    fs::rename(&temporary, &destination)?;
    Ok(())
}

fn open_private(path: &Path, append: bool) -> io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true);
    if append {
        options.append(true);
    } else {
        options.truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn service_summary_skips_unchanged_writes_and_recovers_after_deletion() {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let state =
            std::env::temp_dir().join(format!("ws-services-{}-{nonce}", std::process::id()));
        fs::create_dir(&state).unwrap();
        let path = state.join("state.json");
        let mut checkpoint = Checkpoint::default();
        let mut snapshot = capture().unwrap();
        let first = summary(&snapshot);
        checkpoint.summary(&state, first.clone()).unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000))
            .unwrap();
        let stamp = fs::metadata(&path).unwrap().modified().unwrap();
        for _ in 0..300 {
            snapshot.sampled_unix_ns += 1;
            checkpoint.summary(&state, summary(&snapshot)).unwrap();
        }
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), stamp);
        snapshot.permission_denied = !snapshot.permission_denied;
        let changed = summary(&snapshot);
        checkpoint.summary(&state, changed.clone()).unwrap();
        assert_ne!(changed, first);
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
        fs::remove_file(&path).unwrap();
        checkpoint.summary(&state, changed.clone()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
        fs::remove_dir_all(state).unwrap();
    }

    #[test]
    fn shared_service_readers_join_in_flight_scans_and_reject_concurrent_slots() {
        let readers = Readers::default();
        let (control, _worker) = sampler_control::channel();
        for (after, joins) in [(None, false), (Some(11), false), (Some(10), false), (Some(9), true)] {
            let (reply, _result) = sync_channel(1);
            *readers.0.lock().unwrap() = Some(Waiting {
                reply,
                after,
                ticket: Arc::new(()),
            });
            assert!(matches!(readers.request(&control), Err("busy")));
            assert_eq!(readers.take(Some(10)).is_some(), joins);
            assert_eq!(readers.take(None).is_some(), !joins);
            assert!(readers.take(None).is_none());
        }
    }
}
