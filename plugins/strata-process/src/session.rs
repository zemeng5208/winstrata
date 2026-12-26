#![forbid(unsafe_code)]

//! 进程插件的采样线程。
//!
//! 线程只调用计划 010 的采样和跟踪。禁用时先让线程退出，再写释放标记。
//! 不读取命令行，不打开 ETW，也不加载驱动。

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use winstrata_core::{PROCESS_EXITED, PROCESS_STARTED, ProcessTracker};
use winstrata_kernel::{SystemSnapshot, capture};
use crate::sampler_control::{self, Control, Worker};
use winstrata_protocols::{Event, Record};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(30);
const MAX_EVENT_BYTES: u64 = 16 * 1024 * 1024;

type Reply = SyncSender<(u64, SystemSnapshot)>;

struct Waiting {
    reply: Reply,
    after: Option<i64>,
    ticket: Arc<()>,
}

// 只有一个等待位置，不缓存已完成的快照。普通读取仍在开始枚举前取走。
#[derive(Default)]
struct Readers(Mutex<Option<Waiting>>);

enum ReadKind {
    Next,
    Modules,
}

impl Readers {
    fn register(
        &self,
        control: &Control,
        kind: ReadKind,
        reply: Reply,
    ) -> Result<std::sync::Weak<()>, &'static str> {
        let mut slot = self.0.lock().map_err(|_| "unavailable")?;
        if slot.is_some() {
            return Err("busy");
        }
        // 只有模块读取能加入尚未完成的枚举。时钟不可用时也等下一轮。
        let after = match kind {
            ReadKind::Next => None,
            ReadKind::Modules => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .ok().and_then(|d| i64::try_from(d.as_nanos()).ok()),
        };
        let ticket = Arc::new(());
        let read = Arc::downgrade(&ticket);
        *slot = Some(Waiting { reply, after, ticket });
        // 唤醒只提前原线程的下一轮，不改变本次请求可领取的快照。
        control.notify(None, read.clone());
        Ok(read)
    }

    fn request(&self, control: &Control, kind: ReadKind) -> Result<(u64, SystemSnapshot), &'static str> {
        let (reply, result) = sync_channel(1);
        let read = self.register(control, kind, reply)?;
        result.recv_timeout(Duration::from_secs(2)).map_err(|_| {
            // 超时只撤销自己的等候，不能误删已接手后的新请求。
            if let Ok(mut slot) = self.0.lock() {
                slot.take_if(|reader| read.ptr_eq(&Arc::downgrade(&reader.ticket)));
            }
            "unavailable"
        })
    }

    fn take(&self, completed: Option<i64>) -> Option<Reply> {
        self.0.lock().ok()?.take_if(|reader| {
            completed.is_none_or(|end| reader.after.is_some_and(|start| start < end))
        }).map(|reader| reader.reply)
    }

    fn sample(&self) -> io::Result<(SystemSnapshot, Option<Reply>)> {
        let waiting = self.take(None);
        let snapshot = capture()?;
        // 在跟踪、检查点和投递前关闭本轮。模块读取允许加入尚未完成的实测。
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
            .name("ws-process".to_owned())
            .spawn(move || {
                if let Some(progress) = &worker.progress {
                    let mut sequence = 0;
                    progress.observe(commands, SAMPLE_INTERVAL, || {
                        let (snapshot, waiting) = worker.readers.sample()?;
                        sequence += 1;
                        let partial = snapshot.processes_truncated
                            || snapshot.processes.iter().any(|p| p.limited || p.threads_truncated || p.modules_truncated);
                        if let Some(reader) = waiting {
                            let _ = reader.try_send((sequence, snapshot));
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

    pub fn next_sample(&self) -> Result<(u64, SystemSnapshot), &'static str> {
        self.shared.readers.request(&self.control, ReadKind::Next)
    }

    pub fn module_sample(&self) -> Result<(u64, SystemSnapshot), &'static str> {
        self.shared.readers.request(&self.control, ReadKind::Modules)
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

    /// 停止采样并等待线程结束后才写释放标记。进程此时仍未退出。
    pub fn release(mut self) -> io::Result<()> {
        self.control.stop();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| io::Error::other("process sampler thread panicked"))?;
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

fn sample_loop(
    shared: Arc<Shared>,
    state: PathBuf,
    mut commands: Worker,
) {
    let mut tracker = ProcessTracker::new();
    let mut checkpoint = Checkpoint::default();
    let mut had_error = state.join("sample-error.txt").exists();
    loop {
        match commands.next(SAMPLE_INTERVAL, || {
            checkpoint.save(&state, &tracker, shared.samples.load(Ordering::Acquire))
        }) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                let _ = write_error(&state, &error);
                return;
            }
        }
        match shared.readers.sample().and_then(|(snapshot, waiting)| {
            tracker.observe(&snapshot).map(|events| (snapshot, waiting, events))
        }) {
            Ok((snapshot, waiting, events)) => {
                // 每次采样立即追加事件。完整树只是兼容旧读取方的检查点。
                if let Err(error) = append_events(&state.join("events.jsonl"), &events) {
                    let _ = write_error(&state, &error);
                    return;
                }
                let samples = shared.samples.fetch_add(1, Ordering::Release) + 1;
                shared.events.fetch_add(
                    u64::try_from(events.len()).unwrap_or(u64::MAX),
                    Ordering::Release,
                );
                if checkpoint.due(Instant::now(), &events)
                    && let Err(error) = checkpoint.save(&state, &tracker, samples)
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
    if let Err(error) = checkpoint.save(&state, &tracker, shared.samples.load(Ordering::Acquire)) {
        let _ = write_error(&state, &error);
    }
}

#[derive(Default)]
struct Checkpoint {
    last: Option<Instant>,
    samples: u64,
}

impl Checkpoint {
    fn due(&self, now: Instant, events: &[Event]) -> bool {
        self.last
            .is_none_or(|last| now.duration_since(last) >= CHECKPOINT_INTERVAL)
            || events.iter().any(|event| {
                matches!(
                    &event.record,
                    Record::Observation { event_type, .. }
                        if matches!(event_type.as_str(), PROCESS_STARTED | PROCESS_EXITED)
                )
            })
    }

    fn save(&mut self, state: &Path, tracker: &ProcessTracker, samples: u64) -> io::Result<()> {
        if samples == self.samples {
            return Ok(());
        }
        let tree = tree_json(tracker)?;
        if !same_tree(&state.join("tree.json"), tree.as_bytes())? {
            write_atomic(state, "tree.json", tree.as_bytes())?;
        }
        write_atomic(state, "samples", samples.to_string().as_bytes())?;
        self.samples = samples;
        self.last = Some(Instant::now());
        Ok(())
    }
}

// 树已按实例排序。分块精确比较，不保留第二份树，也不依赖散列碰撞概率。
fn same_tree(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if !meta.is_file() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "invalid process tree file",
        ));
    }
    if meta.len() != bytes.len() as u64 {
        return Ok(false);
    }
    let mut existing = fs::File::open(path)?;
    let mut buffer = [0; 8192];
    for chunk in bytes.chunks(buffer.len()) {
        existing.read_exact(&mut buffer[..chunk.len()])?;
        if &buffer[..chunk.len()] != chunk {
            return Ok(false);
        }
    }
    Ok(existing.read(&mut buffer[..1])? == 0)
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

fn tree_json(tracker: &ProcessTracker) -> io::Result<String> {
    let nodes = tracker
        .tree()
        .into_iter()
        .map(|node| {
            serde_json::json!({
                "pid": node.pid,
                "start_unix_ns": node.start_unix_ns.to_string(),
                "parent_pid": node.parent_pid,
                "parent_start_unix_ns": node.parent_start_unix_ns.map(|value| value.to_string()),
                "name": node.name,
                "image": node.image,
                "services": node.services,
                "threads": node.threads,
                "modules": node.modules.into_iter().map(|module| serde_json::json!({
                    "name": module.name,
                    "base": module.base.to_string(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_string(&serde_json::json!({ "nodes": nodes }))
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))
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
    use winstrata_kernel::{ProcessRow, SystemSnapshot};

    #[test]
    fn strict_read_wakes_the_worker_but_cannot_take_an_in_flight_scan() {
        let readers = Readers::default();
        let (control, worker) = sampler_control::channel();
        let (reply, _result) = sync_channel(1);
        let ticket = readers.register(&control, ReadKind::Next, reply).unwrap();
        assert!(worker.has_pending_read());
        assert!(readers.take(Some(i64::MAX)).is_none());
        assert!(worker.has_pending_read());
        assert!(readers.take(None).is_some());
        assert!(!worker.has_pending_read());
        assert!(ticket.upgrade().is_none());
        assert!(readers.take(None).is_none());
    }

    #[test]
    fn only_module_readers_can_join_a_scan_completed_after_registration() {
        let (control, _worker) = sampler_control::channel();
        let readers = Readers::default();
        for (after, joins) in [(None, false), (Some(11), false), (Some(10), false), (Some(9), true)] {
            let (reply, _result) = sync_channel(1);
            *readers.0.lock().unwrap() = Some(Waiting { reply, after, ticket: Arc::new(()) });
            assert!(matches!(readers.request(&control, ReadKind::Next), Err("busy")));
            assert_eq!(readers.take(Some(10)).is_some(), joins);
            assert_eq!(readers.take(None).is_some(), !joins);
            assert!(readers.take(None).is_none());
        }
    }

    #[test]
    fn unchanged_tree_survives_ticks_and_reopen_but_real_changes_are_checkpointed() {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let state =
            std::env::temp_dir().join(format!("ws-checkpoint-{}-{nonce}", std::process::id()));
        fs::create_dir(&state).unwrap();
        let path = state.join("tree.json");
        let mut snapshot = SystemSnapshot {
            device: "device".into(),
            boot: "boot".into(),
            sampled_unix_ns: 50,
            precision_ns: None,
            processes: vec![ProcessRow {
                pid: 17,
                parent_pid: 0,
                start_unix_ns: Some(10),
                name: "demo".into(),
                image: None,
                threads: vec![1],
                modules: Vec::new(),
                modules_truncated: false,
                threads_truncated: false,
                limited: false,
            }],
            services: Vec::new(),
            processes_truncated: false,
            services_truncated: false,
            services_unavailable: false,
            evidence: "toolhelp",
        };
        let mut tracker = ProcessTracker::new();
        let mut checkpoint = Checkpoint::default();
        let first = tracker.observe(&snapshot).unwrap();
        assert!(checkpoint.due(Instant::now(), &first));
        checkpoint.save(&state, &tracker, 1).unwrap();
        let then = checkpoint.last.unwrap();
        let original = fs::read(&path).unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000))
            .unwrap();
        let stamp = fs::metadata(&path).unwrap().modified().unwrap();
        for _ in 0..150 {
            snapshot.sampled_unix_ns += 1;
            assert!(tracker.observe(&snapshot).unwrap().is_empty());
        }
        assert!(!checkpoint.due(then + Duration::from_secs(29), &[]));
        assert!(checkpoint.due(then + CHECKPOINT_INTERVAL, &[]));
        checkpoint.save(&state, &tracker, 151).unwrap();
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "151");

        // 新会话不依赖上次的内存缓存，也不能重写字节相同的树。
        let mut tracker = ProcessTracker::new();
        let mut checkpoint = Checkpoint::default();
        tracker.observe(&snapshot).unwrap();
        checkpoint.save(&state, &tracker, 1).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), stamp);
        snapshot.processes[0].threads.push(2);
        let threads = tracker.observe(&snapshot).unwrap();
        assert!(!threads.is_empty());
        assert!(!checkpoint.due(Instant::now(), &threads));
        append_events(&state.join("events.jsonl"), &threads).unwrap();
        assert!(!fs::read(state.join("events.jsonl")).unwrap().is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
        checkpoint.save(&state, &tracker, 2).unwrap();
        assert_ne!(fs::read(&path).unwrap(), original);

        snapshot.processes[0].start_unix_ns = Some(20);
        let recycled = tracker.observe(&snapshot).unwrap();
        assert!(checkpoint.due(Instant::now(), &recycled));
        checkpoint.save(&state, &tracker, 3).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["nodes"][0]["start_unix_ns"], "20");
        fs::remove_file(&path).unwrap();
        checkpoint.save(&state, &tracker, 4).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            tree_json(&tracker).unwrap()
        );
        // 比较时遇到不可读的旧文件或跨块差异，不能误报相同。
        let mut bytes = vec![7; 16_385];
        fs::write(&path, &bytes).unwrap();
        assert!(same_tree(&path, &bytes).unwrap());
        bytes[8192] += 1;
        assert!(!same_tree(&path, &bytes).unwrap());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(checkpoint.save(&state, &tracker, 5).is_err());
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "4");
        assert!(path.is_dir());
        fs::remove_dir_all(state).unwrap();
    }
}
