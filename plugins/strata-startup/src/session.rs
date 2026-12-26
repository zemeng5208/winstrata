#![forbid(unsafe_code)]

//! 启动项插件的采样线程。
//!
//! 线程只读取启动项和计划任务。禁用时先让线程退出，再写释放标记。
//! 最近一次完整清单留在 inventory.json，下一次启动用它继续归因，而不是把旧项重新记成初次出现。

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
use winstrata_strata_startup::{Kind, StartupSnapshot, StartupTracker, capture, decode_inventory};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);
const MAX_EVENT_BYTES: u64 = 16 * 1024 * 1024;

type Reply = SyncSender<(u64, StartupSnapshot)>;

struct Waiting {
    reply: Reply,
    after: Option<i64>,
    ticket: Arc<()>,
}

// 只有一个等待位置，不缓存已完成的启动项快照。在途扫描完成时刻晚于登记时可直接共享。
#[derive(Default)]
struct Readers(Mutex<Option<Waiting>>);

impl Readers {
    fn request(&self, control: &Control) -> Result<(u64, StartupSnapshot), &'static str> {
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

    fn sample(&self) -> io::Result<(StartupSnapshot, Option<Reply>)> {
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
            .name("ws-startup".to_owned())
            .spawn(move || {
                if let Some(progress) = &worker.progress {
                    let mut sequence = 0u64;
                    progress.observe(commands, SAMPLE_INTERVAL, || {
                        let (snapshot, waiting) = worker.readers.sample()?;
                        sequence += 1;
                        let failed = snapshot.source_failure.is_some();
                        let partial = snapshot.truncated || !snapshot.unreadable_scopes.is_empty();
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

    pub fn next_shared_sample(&self) -> Result<(u64, StartupSnapshot), &'static str> {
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
                .map_err(|_| io::Error::other("startup sampler thread panicked"))?;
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

fn restore(state: &Path, tracker: &mut StartupTracker) -> io::Result<()> {
    match fs::read_to_string(state.join("inventory.json")) {
        Ok(text) => match decode_inventory(&text) {
            Ok((device, facts)) => tracker.resume(&device, facts),
            Err(error) if error.kind() == ErrorKind::Unsupported => return Err(error),
            Err(_) => tracker.note_unreadable_history(),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

fn sample_loop(shared: Arc<Shared>, state: PathBuf, mut commands: Worker) {
    let mut tracker = StartupTracker::new();
    let history_error = restore(&state, &mut tracker).err();
    // 未来版本或无权访问的清单保持原样，实时采集继续，持久化缺口可见。
    if let Some(error) = &history_error {
        tracker.note_unreadable_history();
        let _ = write_error(&state, error);
    }
    let mut previous = None;
    let mut saved = 0;
    let mut last_save = Instant::now();
    let mut had_error = state.join("sample-error.txt").exists();
    let mut save_count = |samples: u64| -> io::Result<()> {
        if samples != saved {
            write_atomic(&state, "samples", samples.to_string().as_bytes())?;
            saved = samples;
        }
        Ok(())
    };
    loop {
        match commands.next(SAMPLE_INTERVAL, || {
            save_count(shared.samples.load(Ordering::Acquire))
        }) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                let _ = write_error(&state, &error);
                return;
            }
        }
        let result = shared.readers.sample().and_then(|(snapshot, waiting)| {
            let summary = summary(&snapshot);
            tracker
                .observe(&snapshot)
                .map(|events| (snapshot, waiting, events, summary))
        });
        match result {
            Ok((snapshot, waiting, events, summary)) => {
                let mut delivered = 0u64;
                let persist = || -> io::Result<()> {
                    append_events(&state.join("events.jsonl"), &events)?;
                    if history_error.is_none() {
                        tracker.save_inventory(
                            !state.join("inventory.json").try_exists()?,
                            |text| write_atomic(&state, "inventory.json", text.as_bytes()),
                        )?;
                    }
                    if previous.as_ref() != Some(&summary)
                        || !state.join("state.json").try_exists()?
                    {
                        write_atomic(&state, "state.json", summary.as_bytes())?;
                        previous = Some(summary);
                    }
                    let samples = shared.samples.fetch_add(1, Ordering::Release) + 1;
                    delivered = samples;
                    shared.events.fetch_add(
                        u64::try_from(events.len()).unwrap_or(u64::MAX),
                        Ordering::Release,
                    );
                    if samples == 1 || last_save.elapsed() >= Duration::from_secs(30) {
                        save_count(samples)?;
                        last_save = Instant::now();
                    }
                    Ok(())
                };
                if let Err(error) = persist() {
                    let _ = write_error(&state, &error);
                    return;
                }
                if let Some(reader) = waiting {
                    let _ = reader.try_send((delivered, snapshot));
                }
                if had_error && history_error.is_none() {
                    had_error = fs::remove_file(state.join("sample-error.txt")).is_err();
                }
            }
            Err(error) => {
                let _ = write_error(&state, &error);
                had_error = true;
            }
        }
    }
    if let Err(error) = save_count(shared.samples.load(Ordering::Acquire)) {
        let _ = write_error(&state, &error);
    }
}

fn summary(snapshot: &winstrata_strata_startup::StartupSnapshot) -> String {
    let startup = snapshot
        .facts
        .iter()
        .filter(|fact| fact.kind == Kind::Startup)
        .count();
    let tasks = snapshot
        .facts
        .iter()
        .filter(|fact| fact.kind == Kind::Task)
        .count();
    format!(
        "{{\"startup\":{startup},\"tasks\":{tasks},\"truncated\":{},\"permission\":{},\"failure\":{}}}",
        snapshot.truncated,
        !snapshot.unreadable_scopes.is_empty(),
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
    fn future_inventory_survives_real_sampling_with_a_visible_gap() {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let state =
            std::env::temp_dir().join(format!("ws-inventory-{}-{nonce}", std::process::id()));
        fs::create_dir(&state).unwrap();
        let path = state.join("inventory.json");
        let future = br#"{"version":2,"facts":[],"unknown":true}"#;
        fs::write(&path, future).unwrap();
        let session = Session::start(&state, false).unwrap();
        let start = Instant::now();
        while session.shared.samples.load(Ordering::Acquire) < 2 {
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(30));
        }
        session.release().unwrap();
        assert_eq!(fs::read(&path).unwrap(), future);
        assert!(state.join("sample-error.txt").is_file());
        assert!(
            fs::read_to_string(state.join("events.jsonl"))
                .unwrap()
                .lines()
                .any(|line| {
                    matches!(
                        Event::from_json(line).unwrap().record,
                        winstrata_protocols::Record::Gap { .. }
                    )
                })
        );
        fs::remove_dir_all(state).unwrap();
    }

    #[test]
    fn shared_startup_readers_join_in_flight_scans_and_reject_concurrent_slots() {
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
