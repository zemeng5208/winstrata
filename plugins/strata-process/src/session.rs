#![forbid(unsafe_code)]

//! 进程插件的采样线程。
//!
//! 线程只调用计划 010 的采样和跟踪。禁用时先让线程退出，再写释放标记。
//! 不读取命令行，不打开 ETW，也不加载驱动。

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use winstrata_core::{PROCESS_EXITED, PROCESS_STARTED, ProcessTracker};
use winstrata_kernel::{SystemSnapshot, capture};
use crate::sampler_control::{self, Control, Readers, Worker};
use winstrata_protocols::{Event, Record};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(30);
const MAX_EVENT_BYTES: u64 = 16 * 1024 * 1024;

struct Shared {
    readers: Readers<SystemSnapshot>,
    samples: AtomicU64,
    events: AtomicU64,
    progress: Option<sampler_control::Progress>,
    #[cfg(all(windows, test))]
    detail_scans: AtomicU64,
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
            #[cfg(all(windows, test))]
            detail_scans: AtomicU64::new(0),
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
                        // 只在桌面查看模式下按需取明细。过程中的新请求等待下一次完整采样。
                        #[cfg(windows)]
                        let (snapshot, waiting) = match worker.readers.take(None) {
                            Some(reply) => {
                                #[cfg(test)]
                                worker.detail_scans.fetch_add(1, Ordering::Relaxed);
                                (capture()?, Some(reply))
                            }
                            None => {
                                let partial = winstrata_kernel::process_list_limited()?;
                                sequence += 1;
                                return Ok(partial);
                            }
                        };
                        #[cfg(not(windows))]
                        let (snapshot, waiting) = worker.readers.sample(capture, |s| s.sampled_unix_ns)?;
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
        self.shared.readers.request(&self.control, false)
    }

    pub fn module_sample(&self) -> Result<(u64, SystemSnapshot), &'static str> {
        self.shared.readers.request(&self.control, true)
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
        match shared.readers.sample(capture, |s| s.sampled_unix_ns).and_then(|(snapshot, waiting)| {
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
                // 事件已追加并刷新且样本序号已发布，先唤醒等待本轮快照的实时读者，再写兼容检查点。
                if let Some(reader) = waiting {
                    let _ = reader.try_send((samples, snapshot));
                }
                if checkpoint.due(Instant::now(), &events)
                    && let Err(error) = checkpoint.save(&state, &tracker, samples)
                {
                    let _ = write_error(&state, &error);
                    return;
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
        if !same_tree(&state.join("tree.json"), &tree)? {
            write_atomic(state, "tree.json", &tree)?;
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
    // 直接流式序列化到缓冲写入器，避免每条事件重复校验和分配临时字符串；发布计数前显式刷新。
    let mut file = io::BufWriter::with_capacity(64 * 1024, open_private(path, true)?);
    for event in events {
        serde_json::to_writer(&mut file, event).map_err(|error| {
            if error.is_io() {
                io::Error::from(error)
            } else {
                io::Error::new(ErrorKind::InvalidData, error.to_string())
            }
        })?;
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

fn write_json_str(out: &mut Vec<u8>, value: &str) -> io::Result<()> {
    serde_json::to_writer(out, value)
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))
}

fn tree_json(tracker: &ProcessTracker) -> io::Result<Vec<u8>> {
    // 直接按固定字母序写出紧凑 JSON，避免为全机进程和模块构造临时 serde_json::Value DOM。
    let nodes = tracker.tree();
    let mut out = Vec::with_capacity(nodes.len().saturating_mul(256).max(1024));
    out.extend_from_slice(br#"{"nodes":["#);
    for (index, node) in nodes.iter().enumerate() {
        if index > 0 {
            out.push(b',');
        }
        out.extend_from_slice(br#"{"image":"#);
        match &node.image {
            Some(image) => write_json_str(&mut out, image)?,
            None => out.extend_from_slice(b"null"),
        }
        out.extend_from_slice(br#","modules":["#);
        for (module_index, module) in node.modules.iter().enumerate() {
            if module_index > 0 {
                out.push(b',');
            }
            write!(&mut out, r#"{{"base":"{}","name":"#, module.base)?;
            write_json_str(&mut out, &module.name)?;
            out.push(b'}');
        }
        out.extend_from_slice(br#"],"name":"#);
        write_json_str(&mut out, &node.name)?;
        out.extend_from_slice(br#","parent_pid":"#);
        match node.parent_pid {
            Some(parent_pid) => write!(&mut out, "{parent_pid}")?,
            None => out.extend_from_slice(b"null"),
        }
        out.extend_from_slice(br#","parent_start_unix_ns":"#);
        match node.parent_start_unix_ns {
            Some(parent_start) => write!(&mut out, r#""{parent_start}""#)?,
            None => out.extend_from_slice(b"null"),
        }
        write!(&mut out, r#","pid":{},"services":["#, node.pid)?;
        for (service_index, service) in node.services.iter().enumerate() {
            if service_index > 0 {
                out.push(b',');
            }
            write_json_str(&mut out, service)?;
        }
        write!(&mut out, r#"],"start_unix_ns":"{}","threads":["#, node.start_unix_ns)?;
        for (thread_index, thread) in node.threads.iter().enumerate() {
            if thread_index > 0 {
                out.push(b',');
            }
            write!(&mut out, "{thread}")?;
        }
        out.extend_from_slice(b"]}");
    }
    out.extend_from_slice(b"]}");
    Ok(out)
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

    #[cfg(windows)]
    #[test]
    fn idle_view_reads_the_table_and_only_delivers_full_requested_scans() {
        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
        let state = std::env::temp_dir().join(format!("ws-process-view-{}-{nonce}", std::process::id()));
        fs::create_dir(&state).unwrap();
        let session = Session::start(&state, true).unwrap();
        let samples = || {
            let status = session.status();
            status.strip_prefix("samples=").unwrap().split_whitespace().next().unwrap()
                .parse::<u64>().unwrap()
        };
        let start = Instant::now();
        while samples() < 2 {
            assert!(start.elapsed() < Duration::from_secs(2), "{}", session.status());
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(session.shared.detail_scans.load(Ordering::Relaxed), 0);
        let verify = |(sequence, snapshot): (u64, SystemSnapshot), before| {
            assert!(sequence > before && snapshot.sampled_unix_ns > 0);
            let row = snapshot.processes.iter().find(|p| p.pid == std::process::id()).unwrap();
            assert!(row.start_unix_ns.is_some() && row.image.is_some());
            assert!(!row.threads.is_empty() && !row.modules.is_empty());
            sequence
        };
        let before = samples();
        let first = verify(session.next_sample().unwrap(), before);
        assert!(session.control.set_paused(true));
        let paused = samples();
        thread::sleep(SAMPLE_INTERVAL + Duration::from_millis(50));
        assert_eq!(samples(), paused);
        assert_eq!(session.shared.detail_scans.load(Ordering::Relaxed), 1);
        assert!(session.control.set_paused(false));
        let second = verify(session.module_sample().unwrap(), paused);
        assert!(second > first);
        assert_eq!(session.shared.detail_scans.load(Ordering::Relaxed), 2);
        session.release().unwrap();
        assert_eq!(fs::read_dir(&state).unwrap().count(), 0);
        fs::remove_dir(state).unwrap();
    }

    #[test]
    fn only_module_readers_can_join_a_scan_completed_after_registration() {
        Readers::<SystemSnapshot>::assert_join_rules(false);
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
                modules: vec![winstrata_kernel::ModuleRow {
                    name: "demo-library".into(),
                    base: u64::MAX,
                }],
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
        assert_eq!(
            original,
            serde_json::to_vec(&serde_json::json!({"nodes": [{
                "pid": 17, "start_unix_ns": "10", "parent_pid": null,
                "parent_start_unix_ns": null, "name": "demo", "image": null,
                "services": [], "threads": [1],
                "modules": [{"name": "demo-library", "base": u64::MAX.to_string()}],
            }]})).unwrap()
        );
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
            fs::read(&path).unwrap(),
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

    #[test]
    fn tree_json_matches_serde_json_with_escaped_fields_and_relations() {
        let mut tracker = ProcessTracker::new();
        let snapshot = SystemSnapshot {
            device: "device".into(),
            boot: "boot".into(),
            sampled_unix_ns: 80,
            precision_ns: None,
            processes: vec![
                ProcessRow {
                    pid: 10,
                    parent_pid: 0,
                    start_unix_ns: Some(5),
                    name: "parent".into(),
                    image: Some(r#"C:\Program Files\Demo\"parent".exe"#.into()),
                    threads: vec![1, 2],
                    modules: vec![
                        winstrata_kernel::ModuleRow { name: r#"C:\mod\a.dll"#.into(), base: 16 },
                        winstrata_kernel::ModuleRow { name: r#"C:\mod\b"x".dll"#.into(), base: 32 },
                    ],
                    modules_truncated: false,
                    threads_truncated: false,
                    limited: false,
                },
                ProcessRow {
                    pid: 20,
                    parent_pid: 10,
                    start_unix_ns: Some(15),
                    name: "child".into(),
                    image: None,
                    threads: vec![3],
                    modules: Vec::new(),
                    modules_truncated: false,
                    threads_truncated: false,
                    limited: false,
                },
            ],
            services: vec![
                winstrata_kernel::ServiceRow { name: "svc-a".into(), pid: 10 },
                winstrata_kernel::ServiceRow { name: "svc-b".into(), pid: 10 },
            ],
            processes_truncated: false,
            services_truncated: false,
            services_unavailable: false,
            evidence: "toolhelp",
        };
        tracker.observe(&snapshot).unwrap();
        let actual = tree_json(&tracker).unwrap();
        let expected = serde_json::to_vec(&serde_json::json!({
            "nodes": [
                {
                    "image": r#"C:\Program Files\Demo\"parent".exe"#,
                    "modules": [
                        {"base": "16", "name": r#"C:\mod\a.dll"#},
                        {"base": "32", "name": r#"C:\mod\b"x".dll"#}
                    ],
                    "name": "parent",
                    "parent_pid": null,
                    "parent_start_unix_ns": null,
                    "pid": 10,
                    "services": ["svc-a", "svc-b"],
                    "start_unix_ns": "5",
                    "threads": [1, 2]
                },
                {
                    "image": null,
                    "modules": [],
                    "name": "child",
                    "parent_pid": 10,
                    "parent_start_unix_ns": "5",
                    "pid": 20,
                    "services": [],
                    "start_unix_ns": "15",
                    "threads": [3]
                }
            ]
        }))
        .unwrap();
        assert_eq!(actual, expected);
    }
}
