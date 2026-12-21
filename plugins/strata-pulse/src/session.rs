//! 脉冲插件的采样线程。
//!
//! 线程只读取计数器并保留历史。禁用时先让线程退出，再写释放标记。
//! 不新增帧操作，也不发布会把采集进程当成被观测对象的 `emit`。

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use winstrata_core::{Batch, PluginMetricWriter, Point};
use winstrata_protocols::Id;

use crate::archive::Archive;
use crate::platform::Sampler;
use crate::sample::{
    CPU_TEMPERATURE, CPU_USAGE, GPU_USAGE, GPU_VRAM_TOTAL, GPU_VRAM_USED, MEMORY_TOTAL,
    MEMORY_USED, Reading, SENSOR_TEMPERATURE, Sample, Status, sample_document, update_peaks,
};

const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);
// 过渡期继续支持读取私有文件的旧版本，实时摘要不等待批次。
const BATCH_SAMPLES: usize = 8;
const MAX_WAIT: Duration = Duration::from_secs(2);
const MAX_HISTORY_BYTES: u64 = 16 * 1024 * 1024;

struct Shared {
    protected: OnceLock<Mutex<Archive>>,
    samples: AtomicU64,
    measured: AtomicU64,
    unsupported: AtomicU64,
    readings: std::sync::Mutex<LiveReadings>,
    storage: std::sync::Mutex<&'static str>,
}

// 缓存只属于实时摘要。历史、峰值和计数只接收采样器交出的原始帧。
#[derive(Default)]
struct LiveReadings {
    ordinal: u64,
    sampled_ns: i64,
    frame: Vec<Reading>,
    #[cfg(target_os = "linux")]
    temperatures: Option<(String, Vec<Reading>)>,
}

impl LiveReadings {
    fn update(&mut self, ordinal: u64, sample: &Sample) {
        self.ordinal = ordinal;
        self.sampled_ns = sample.unix_ns;
        self.frame.clone_from(&sample.readings);
        #[cfg(target_os = "linux")]
        {
            let mut temperatures = sample
                .readings
                .iter()
                .filter(|r| matches!(r.id, CPU_TEMPERATURE | SENSOR_TEMPERATURE))
                .peekable();
            if temperatures.peek().is_some() {
                // 不支持或失败也要替换旧值，不能把掉线前的数据继续显示为有效。
                self.temperatures =
                    Some((sample.unix_ns.to_string(), temperatures.cloned().collect()));
            }
        }
    }

    fn summary(&self) -> String {
        self.encode(None).unwrap_or_else(|| "[]".into())
    }

    // 序号、时间与行在同一把锁下读取。保存状态仅说明查询时的进度。
    fn encode(&self, storage: Option<&str>) -> Option<String> {
        let mut rows = Vec::with_capacity(8);
        for r in &self.frame {
            if matches!(
                r.id,
                CPU_USAGE
                    | MEMORY_TOTAL
                    | MEMORY_USED
                    | GPU_USAGE
                    | GPU_VRAM_TOTAL
                    | GPU_VRAM_USED
                    | CPU_TEMPERATURE
                    | SENSOR_TEMPERATURE
            ) {
                rows.push((r.id, r.status.as_str(), r.value, r.unit, r.source, r.reason));
            }
        }
        #[cfg(target_os = "linux")]
        if let Some((time, temperatures)) = &self.temperatures {
            for r in temperatures {
                if rows.iter().any(|row| row.0 == r.id) {
                    continue;
                }
                // 六列紧凑行保持兼容。仅 cached 行的末列是原始帧的纳秒时间。
                let (status, detail) = if r.status == Status::Measured {
                    ("cached", Some(time.as_str()))
                } else {
                    (r.status.as_str(), r.reason)
                };
                rows.push((r.id, status, r.value, r.unit, r.source, detail));
            }
        }
        match storage {
            Some(mode) => serde_json::to_string(&(self.ordinal, self.sampled_ns, mode, &rows)),
            None => serde_json::to_string(&rows),
        }
        .ok()
        .filter(|s| s.len() <= 1024)
    }
}

enum Command {
    Begin(mpsc::SyncSender<Option<String>>),
    Pause(mpsc::SyncSender<()>),
    Resume,
    Stop,
}

pub struct Session {
    commands: mpsc::Sender<Command>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    state: PathBuf,
}

impl Session {
    pub fn start(state: &Path) -> io::Result<Self> {
        let protected = OnceLock::new();
        let mode = match PluginMetricWriter::new(state).protected() {
            Ok(false) => "pending",
            result => {
                protected.get_or_init(Mutex::default);
                if result.is_ok() {
                    "live_only"
                } else {
                    "failed"
                }
            }
        };
        let shared = Arc::new(Shared {
            protected,
            samples: AtomicU64::new(0),
            measured: AtomicU64::new(0),
            unsupported: AtomicU64::new(0),
            readings: std::sync::Mutex::default(),
            storage: Mutex::new(mode),
        });
        let (commands, receiver) = mpsc::channel();
        let worker = Arc::clone(&shared);
        let directory = state.to_path_buf();
        let thread = thread::Builder::new()
            .name("ws-pulse".to_owned())
            .spawn(move || sample_loop(worker, directory, receiver))
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Self {
            commands,
            shared,
            thread: Some(thread),
            state: state.to_path_buf(),
        })
    }

    pub fn pause(&self) -> bool {
        // 在宿主的 3 秒请求期限之前返回。仅在采集线程处理完尾批后确认暂停。
        let (ack, received) = mpsc::sync_channel(0);
        self.commands.send(Command::Pause(ack)).is_ok()
            && received.recv_timeout(Duration::from_millis(2600)).is_ok()
    }

    pub fn resume(&self) {
        let _ = self.commands.send(Command::Resume);
    }

    pub fn request_stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// 只读八项实时标量，不传进程明细、路径或历史。
    pub fn summary(&self) -> String {
        self.shared
            .readings
            .lock()
            .map(|readings| readings.summary())
            .unwrap_or_else(|_| "[]".into())
    }

    pub fn live_frame(&self) -> String {
        let mode = self.storage();
        match self.shared.readings.lock() {
            Ok(live) => live.encode(Some(mode)).unwrap_or_else(|| "too_wide".into()),
            Err(_) => "unavailable".into(),
        }
    }

    pub fn archive(&self, command: &str) -> Option<String> {
        let protected = self.shared.protected.get()?;
        if command == "begin" {
            // 只在两帧之间确认新授权。已在组装的实时帧先完成，不能挤占首个归档批次。
            let (ack, received) = mpsc::sync_channel(0);
            self.commands.send(Command::Begin(ack)).ok()?;
            return received.recv_timeout(Duration::from_millis(2600)).ok()?;
        }
        protected.lock().ok()?.command(command)
    }

    pub fn storage(&self) -> &'static str {
        self.shared
            .storage
            .lock()
            .map(|mode| *mode)
            .unwrap_or("failed")
    }

    pub fn status(&self) -> String {
        format!(
            "samples={} measured={} unsupported={}",
            self.shared.samples.load(Ordering::Acquire),
            self.shared.measured.load(Ordering::Acquire),
            self.shared.unsupported.load(Ordering::Acquire)
        )
    }

    /// 停止采样并等待线程结束后才写释放标记。进程此时仍未退出。
    pub fn release(mut self) -> io::Result<()> {
        self.request_stop();
        if let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| io::Error::other("pulse sampler thread panicked"))?;
        }
        fs::write(self.state.join("released"), b"joined")?;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn sample_loop(shared: Arc<Shared>, state: PathBuf, receiver: mpsc::Receiver<Command>) {
    let mut sampler = Sampler::new();
    let mut peaks = None;
    let mut pending = Pending::default();
    let mut had_error = state.join("sample-error.txt").exists();
    let mut command = None;
    let mut due = Instant::now();
    loop {
        let draining = matches!(command, Some(Command::Stop | Command::Pause(_)));
        let started = Instant::now();
        #[cfg(target_os = "linux")]
        if draining && let Some(sample) = sampler.finish_scan() {
            accept_frame(
                sample,
                started,
                &shared,
                &mut pending,
                &state,
                &mut had_error,
            );
        }
        if draining || pending.due(started) {
            pending.publish(&state, &mut peaks, &shared);
        }
        match command.take() {
            Some(Command::Stop) => return,
            Some(Command::Begin(ack)) => {
                if let Some(lock) = shared.protected.get() {
                    let mut archive = lock.lock().unwrap_or_else(|e| e.into_inner());
                    let reply = archive.command("begin");
                    #[cfg(target_os = "linux")]
                    if reply.is_some() {
                        archive.skip_pending_scan = sampler.sensor_scan_pending();
                    }
                    if let Err(mpsc::SendError(Some(_))) = ack.send(reply) {
                        *archive = Archive::default();
                    }
                }
                command = wait_command(&receiver, due.saturating_duration_since(Instant::now()));
                continue;
            }
            Some(Command::Pause(ack)) => {
                pending.writer = None;
                // 暂停前的帧和慢速读数不能在恢复时重新显示。计数和已提交历史独立保留。
                *shared.readings.lock().unwrap_or_else(|e| e.into_inner()) = LiveReadings::default();
                // 超时请求不能让仍显示运行中的采集器永久挂起。
                if ack.send(()).is_ok() {
                    command = Some(receiver.recv().unwrap_or(Command::Stop));
                    continue;
                }
            }
            Some(Command::Resume) | None => {}
        }
        let started = if shared.protected.get().is_some() {
            Instant::now()
        } else {
            started
        };
        accept_frame(
            sampler.sample(),
            started,
            &shared,
            &mut pending,
            &state,
            &mut had_error,
        );
        if pending.due(Instant::now()) {
            pending.publish(&state, &mut peaks, &shared);
        }
        due = Instant::now() + SAMPLE_INTERVAL;
        command = wait_command(&receiver, SAMPLE_INTERVAL);
    }
}

fn accept_frame(
    sample: Sample,
    started: Instant,
    shared: &Shared,
    pending: &mut Pending,
    state: &Path,
    had_error: &mut bool,
) {
    if sample.unix_ns < 0 {
        let _ = write_error(state, &io::Error::other("clock is not available"));
        *had_error = true;
        return;
    }
    let count = |status| {
        sample
            .readings
            .iter()
            .filter(|r| r.status == status)
            .count() as u64
    };
    // 只有采样线程发布帧，实时序号与原批次序号共用同一个计数器。
    let ordinal = shared.samples.load(Ordering::Relaxed) + 1;
    if let Ok(mut readings) = shared.readings.lock() {
        readings.update(ordinal, &sample);
    }
    shared
        .measured
        .store(count(Status::Measured), Ordering::Release);
    shared
        .unsupported
        .store(count(Status::Unsupported), Ordering::Release);
    shared.samples.store(ordinal, Ordering::Release);
    if let Some(archive) = shared.protected.get() {
        archive
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(&sample, started);
    } else {
        pending.push(ordinal, sample);
    }
    if *had_error {
        *had_error = fs::remove_file(state.join("sample-error.txt")).is_err();
    }
}

fn wait_command(receiver: &mpsc::Receiver<Command>, delay: Duration) -> Option<Command> {
    match receiver.recv_timeout(delay) {
        Ok(command) => Some(command),
        Err(mpsc::RecvTimeoutError::Timeout) => None,
        Err(mpsc::RecvTimeoutError::Disconnected) => Some(Command::Stop),
    }
}

#[derive(Default)]
struct Pending {
    writer: Option<PluginMetricWriter>,
    first: Option<Instant>,
    samples: Vec<(u64, Sample)>,
}

impl Pending {
    fn push(&mut self, ordinal: u64, sample: Sample) {
        self.first.get_or_insert_with(Instant::now);
        self.samples.push((ordinal, sample));
    }

    fn due(&self, now: Instant) -> bool {
        self.samples.len() >= BATCH_SAMPLES
            || self
                .first
                .is_some_and(|t| now.duration_since(t) >= MAX_WAIT)
    }

    fn publish(
        &mut self,
        state: &Path,
        peaks: &mut Option<BTreeMap<String, i64>>,
        shared: &Shared,
    ) {
        if self.samples.is_empty() {
            return;
        }
        let result = self.flush(state, peaks);
        if let Ok(mut mode) = shared.storage.lock() {
            *mode = match result {
                Ok(()) if matches!(*mode, "failed" | "gap") => "gap",
                Ok(()) => "saved",
                Err(error)
                    if error.kind() == ErrorKind::PermissionDenied
                        && error.to_string() == "storage is locked" =>
                {
                    shared.protected.get_or_init(Mutex::default);
                    "live_only"
                }
                Err(_) => "failed",
            };
        }
    }

    fn flush(&mut self, state: &Path, peaks: &mut Option<BTreeMap<String, i64>>) -> io::Result<()> {
        let Some(&(ordinal, _)) = self.samples.last() else {
            return Ok(());
        };
        let writer = self
            .writer
            .get_or_insert_with(|| PluginMetricWriter::new(state));
        let samples = &self.samples;
        let result = metric_batch(samples).and_then(|batch| {
            writer.commit_with_history(batch, || {
                let peaks = peaks.get_or_insert_with(|| load_peaks(state));
                save_history(state, samples, peaks, ordinal)
            })
        });
        // 保险库拒绝或写入失败后不积压、不转存，也不重复提交结果不明的指标。
        self.samples.clear();
        self.first = None;
        if result.is_err() {
            *peaks = None;
        }
        result.map(|_| ())
    }
}

fn save_history(
    state: &Path,
    samples: &[(u64, Sample)],
    peaks: &mut BTreeMap<String, i64>,
    ordinal: u64,
) -> io::Result<()> {
    let mut history = String::new();
    let mut latest = 0;
    for (index, sample) in samples {
        // 逐帧更新峰值，早期历史不能带有后续帧的峰值。
        update_peaks(peaks, &sample.readings);
        let status = if sample
            .readings
            .iter()
            .any(|r| r.status == Status::Measured && r.value.is_some())
        {
            "committed"
        } else {
            "private_only"
        };
        latest = history.len();
        history.push_str(&sample_document(sample, peaks, status, *index));
        history.push('\n');
    }
    append_history(&state.join("history.jsonl"), history.as_bytes())?;
    write_atomic(
        state,
        "latest.json",
        &history.as_bytes()[latest..history.len() - 1],
    )?;
    let peaks_text = serde_json::to_vec(peaks)
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))?;
    write_atomic(state, "peaks.json", &peaks_text)?;
    write_atomic(state, "samples", ordinal.to_string().as_bytes())?;
    Ok(())
}

fn metric_batch(samples: &[(u64, Sample)]) -> io::Result<Batch> {
    let mut series = BTreeMap::<&str, Vec<Point>>::new();
    for (_, sample) in samples {
        for reading in &sample.readings {
            if reading.status == Status::Measured
                && let Some(value) = reading.value
            {
                series.entry(reading.id).or_default().push(Point {
                    unix_ns: sample.unix_ns,
                    value,
                });
            }
        }
    }
    let mut batch = Batch::new();
    for (name, mut points) in series {
        let id = Id::new(format!("pulse.{name}"))
            .map_err(|_| io::Error::new(ErrorKind::InvalidData, "invalid metric ID"))?;
        points.sort_by_key(|point| point.unix_ns);
        batch.append_metrics(id, points)?;
    }
    Ok(batch)
}

fn load_peaks(state: &Path) -> BTreeMap<String, i64> {
    let Ok(text) = fs::read_to_string(state.join("peaks.json")) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn append_history(path: &Path, bytes: &[u8]) -> io::Result<()> {
    rotate_if_full(path)?;
    let mut file = open_private(path, true)?;
    file.write_all(bytes)?;
    file.flush()?;
    Ok(())
}

fn rotate_if_full(path: &Path) -> io::Result<()> {
    let Ok(metadata) = fs::metadata(path) else {
        return Ok(());
    };
    if metadata.len() < MAX_HISTORY_BYTES {
        return Ok(());
    }
    let previous = path
        .parent()
        .unwrap_or(Path::new("."))
        .join("history.prev.jsonl");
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
    use winstrata_core::Core;

    #[test]
    fn live_identity_belongs_to_a_sample_even_when_time_and_values_repeat() {
        let mut live = LiveReadings::default();
        assert_eq!(live.encode(Some("pending")).unwrap(), r#"[0,0,"pending",[]]"#);
        let sample = Sample {
            unix_ns: 1_735_000_000_000_000_003,
            readings: vec![
                Reading::measured(CPU_USAGE, 0, "ppm", "test"),
                Reading::measured(crate::sample::PROCESS_COUNT, 99, "count", "test"),
            ],
            processes: crate::sample::Processes::failed(),
        };
        live.update(41, &sample);
        let first = live.encode(Some("live_only")).unwrap();
        assert_eq!(live.encode(Some("live_only")).unwrap(), first);
        assert_eq!(first, format!(r#"[41,{},"live_only",{}]"#, sample.unix_ns, live.summary()));
        assert!(!first.contains(crate::sample::PROCESS_COUNT));
        live.update(42, &sample);
        let second = live.encode(Some("saved")).unwrap();
        assert_eq!(second, format!(r#"[42,{},"saved",{}]"#, sample.unix_ns, live.summary()));
        assert!(live.encode(Some(&"x".repeat(1024))).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cached_temperatures_never_become_measurements_and_failures_replace_them() {
        use crate::sample::Processes;
        let mut live = LiveReadings::default();
        let mut peaks = BTreeMap::new();
        let frame = |unix_ns, readings| Sample {
            unix_ns,
            readings,
            processes: Processes::failed(),
        };
        let measured = Reading::measured(SENSOR_TEMPERATURE, 0, "millic", "test");
        let cpu = Reading::unsupported(CPU_TEMPERATURE, "millic", "absent", "no_cpu_zone");
        let sample = frame(123, vec![cpu.clone(), measured.clone()]);
        live.update(1, &sample);
        let rows = |live: &LiveReadings| {
            serde_json::from_str::<Vec<serde_json::Value>>(&live.summary()).unwrap()
        };
        assert_eq!(rows(&live)[1][1], "measured");
        let fast = frame(456, vec![Reading::measured(CPU_USAGE, 17, "ppm", "test")]);
        live.update(2, &fast);
        for _ in 0..2 {
            let summary = rows(&live);
            assert_eq!(summary.len(), 3);
            assert_eq!(summary[0][1], "measured");
            assert_eq!(summary[1][1], "unsupported");
            assert!(summary[1][2].is_null());
            assert_eq!(
                summary[2],
                serde_json::json!([SENSOR_TEMPERATURE, "cached", 0, "millic", "test", "123"])
            );
        }
        update_peaks(&mut peaks, &fast.readings);
        assert!(!sample_document(&fast, &peaks, "committed", 2).contains("temperature"));
        let same_value = frame(789, vec![cpu.clone(), measured]);
        live.update(3, &same_value);
        assert_eq!(rows(&live)[1][1], "measured");
        live.update(4, &fast);
        assert_eq!(rows(&live)[2][5], "789");
        let failed = Reading::failed(SENSOR_TEMPERATURE, "millic", "test", "sensor_worker");
        live.update(5, &frame(900, vec![cpu, failed]));
        live.update(6, &fast);
        let summary = rows(&live);
        assert_eq!(summary[2][1], "failed");
        assert!(summary[2][2].is_null());
        assert_eq!(summary[2][5], "sensor_worker");
    }

    #[test]
    fn batch_wait_starts_at_the_first_reading_and_history_keeps_per_frame_peaks() {
        use crate::sample::{Processes, Reading};
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("ws-pulse-batch-{}-{nonce}", std::process::id()));
        let locator = root.join("locator");
        let data = root.join("data");
        fs::create_dir_all(&locator).unwrap();
        fs::create_dir(&data).unwrap();
        let mut core = Core::open_at(&locator, None).unwrap();
        core.select_directory(&data).unwrap();
        let state = data
            .join(core.current_user())
            .join("plugins/state/strata.pulse");
        fs::create_dir_all(&state).unwrap();
        let original = core.open_hybrid().unwrap().commits();
        let mut pending = Pending::default();
        let mut peaks = None;
        let mut first = None;
        for (index, (time, value)) in [(100, 2), (90, 3), (100, 1)].into_iter().enumerate() {
            pending.push(
                index as u64 + 1,
                Sample {
                    unix_ns: time,
                    readings: vec![
                        Reading::measured("x", value, "units", "test"),
                        Reading::baseline("missing", "units", "test"),
                    ],
                    processes: Processes::failed(),
                },
            );
            first.get_or_insert(pending.first.unwrap());
            assert_eq!(pending.first, first);
        }
        assert!(!pending.due(first.unwrap() + MAX_WAIT - Duration::from_millis(1)));
        assert!(pending.due(first.unwrap() + MAX_WAIT));
        pending.flush(&state, &mut peaks).unwrap();
        pending.flush(&state, &mut peaks).unwrap();
        assert!(pending.first.is_none());
        let store = core.open_hybrid().unwrap();
        assert_eq!(store.commits(), original + 1);
        let points = store
            .metrics(&Id::new("pulse.x").unwrap(), 0, i64::MAX)
            .unwrap();
        assert_eq!(
            points
                .iter()
                .map(|p| (p.unix_ns, p.value))
                .collect::<Vec<_>>(),
            [(90, 3), (100, 1), (100, 2)]
        );
        assert!(
            store
                .metrics(&Id::new("pulse.missing").unwrap(), 0, i64::MAX)
                .unwrap()
                .is_empty()
        );
        let rows = fs::read_to_string(state.join("history.jsonl")).unwrap();
        let values: Vec<_> = rows
            .lines()
            .map(|s| {
                serde_json::from_str::<serde_json::Value>(s).unwrap()["peaks"]["pulse.x"]
                    .as_i64()
                    .unwrap()
            })
            .collect();
        assert_eq!(values, [2, 3, 3]);
        drop(pending);
        drop(store);
        drop(core);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn metrics_commit_rejects_a_directory_outside_plugin_state() {
        let path =
            std::env::temp_dir().join(format!("winstrata-pulse-reject-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        let error = Core::commit_plugin_metrics(&path, Batch::new()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        let _ = fs::remove_dir_all(&path);
    }
}
