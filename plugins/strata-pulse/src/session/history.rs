//! 原始实测点受限排队。只保留测量值、时刻和兼容计数，不复制进程列表和实时缓存。

mod read;

use super::{Shared, write_atomic};
use crate::sample::{Sample, Status, update_peaks};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{Duration, Instant};

use winstrata_core::{Batch, PluginMetricWriter, Point};
use winstrata_protocols::Id;

const BATCH_SAMPLES: usize = 8;
const MAX_WAIT: Duration = Duration::from_secs(2);
const HIGH_WATER: usize = 3 * 1024 * 1024;
const SERIES_LIMIT: usize = 8192;

type Peaks = BTreeMap<String, i64>;

#[derive(Default)]
struct Window {
    first_ns: Option<i64>,
    frames: u64,
    points: u64,
}

impl Window {
    fn record(&mut self, time: i64, frames: u64, points: u64) {
        self.first_ns.get_or_insert(time);
        self.frames += frames;
        self.points += points;
    }
}

struct Submission {
    slot: Option<Batch>,
    first_ns: i64,
    frames: u64,
    points: u64,
    allocated: usize,
    ordinal: u64,
    maxima: Peaks,
    compatibility_only: bool,
}

#[derive(Default)]
pub(super) struct Pending {
    writer: Option<PluginMetricWriter>,
    first: Option<Instant>,
    first_ns: i64,
    points: BTreeMap<&'static str, Vec<Point>>,
    maxima: Peaks,
    frames: usize,
    point_count: u64,
    ordinal: u64,
    allocated: usize,
    longest: usize,
    period: u32,
    retry: Option<Submission>,
    view: Option<read::View>,
    failures: u8,
    uncertain: Window,
    missed: Window,
    saved: u64,
    commit: Option<u64>,
}

impl Pending {
    pub(super) fn new(writer: PluginMetricWriter, period: u32) -> Self {
        Self { writer: Some(writer), period, ..Self::default() }
    }

    pub(super) fn starts_window(&self) -> bool {
        self.period != 0 && self.frames == 0 && self.failures == 0
    }

    fn allocated_bytes(&self) -> usize {
        self.allocated + self.retry.as_ref().map_or(0, |s| s.allocated)
    }

    pub(super) fn push(&mut self, ordinal: u64, sample: Sample) {
        if self.view.is_some() {
            self.expire_read(Instant::now());
        }
        if self.allocated_bytes() >= HIGH_WATER || self.longest >= SERIES_LIMIT {
            let count = sample.readings.iter().filter(|r| {
                r.status == Status::Measured && r.value.is_some()
            }).count() as u64;
            self.missed.record(sample.unix_ns, 1, count);
            return;
        }
        if self.first.is_none() {
            self.first = Some(Instant::now());
            self.first_ns = sample.unix_ns;
        }
        self.frames += 1;
        self.ordinal = ordinal;
        update_peaks(&mut self.maxima, &sample.readings);
        for reading in sample.readings {
            if reading.status != Status::Measured {
                continue;
            }
            if let Some(value) = reading.value {
                let points = self.points.entry(reading.id).or_default();
                let before = points.capacity();
                // 一次只增加一小段。多条序列同时增长时也不把缓冲整体翻倍。
                if before == points.len() {
                    points.reserve_exact(before.clamp(4, 256));
                }
                points.push(Point { unix_ns: sample.unix_ns, value });
                self.allocated += (points.capacity() - before) * std::mem::size_of::<Point>();
                self.longest = self.longest.max(points.len());
                self.point_count += 1;
            }
        }
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        // 新周期在故障后等显式重试。兼容旧周期最多尝试三次，未知提交绝不重放。
        if self.failures > 0 && (self.period != 0 || self.failures >= 3 || self.uncertain.frames != 0) {
            return false;
        }
        let limit = if self.period == 0 { MAX_WAIT } else { Duration::from_secs(self.period as u64) };
        (self.period == 0 && self.frames >= BATCH_SAMPLES)
            || self.longest >= SERIES_LIMIT
            || self.allocated_bytes() >= HIGH_WATER
            || self.first.is_some_and(|time| now.saturating_duration_since(time) >= limit)
    }

    pub(super) fn status(&self) -> String {
        let retry = self.retry.as_ref().filter(|s| !s.compatibility_only);
        let first = retry.map(|s| s.first_ns).or(self.first.map(|_| self.first_ns));
        let stamp = |t: Option<i64>| t.map(|n| n.to_string());
        serde_json::json!({
            "seconds": self.period,
            "frames": self.frames as u64 + retry.map_or(0, |s| s.frames),
            "points": self.point_count + retry.map_or(0, |s| s.points),
            "bytes": self.allocated_bytes(),
            "since": stamp(first),
            "confirmed": self.saved.to_string(),
            "commit": self.commit.map(|seq| seq.to_string()),
            "issue": if self.retry.as_ref().is_some_and(|s| s.compatibility_only) {
                "metadata"
            } else if self.failures > 0 {
                "blocked"
            } else {
                "none"
            },
            "uncertainSince": stamp(self.uncertain.first_ns),
            "uncertainFrames": self.uncertain.frames.to_string(),
            "uncertainPoints": self.uncertain.points.to_string(),
            "missedSince": stamp(self.missed.first_ns),
            "missedFrames": self.missed.frames.to_string(),
            "missedPoints": self.missed.points.to_string(),
        }).to_string()
    }

    pub(super) fn publish(&mut self, state: &Path, peaks: &mut Option<Peaks>, shared: &Shared) -> bool {
        if self.frames == 0 && self.retry.is_none() {
            return self.failures == 0;
        }
        let result = self.flush(state, peaks);
        let success = result.is_ok();
        if let Ok(mut mode) = shared.storage.lock() {
            *mode = match result {
                Ok(()) if *mode == "gap" || (self.period == 0 && *mode == "failed")
                    || self.missed.frames != 0
                    || self.uncertain.frames != 0 => "gap",
                Ok(()) => "saved",
                Err(error)
                    if error.kind() == ErrorKind::PermissionDenied
                        && error.to_string() == "storage is locked" =>
                {
                    // 保护状态改变后绝不把原队列提交到明文路径。
                    *self = Self::default();
                    shared.protected.get_or_init(Default::default);
                    "live_only"
                }
                Err(_) => "failed",
            };
        }
        success
    }

    fn seal_window(&mut self) -> io::Result<Submission> {
        let batch = metric_batch(std::mem::take(&mut self.points));
        let window = Submission {
            slot: None,
            first_ns: self.first_ns,
            frames: std::mem::take(&mut self.frames) as u64,
            points: std::mem::take(&mut self.point_count),
            allocated: std::mem::take(&mut self.allocated),
            ordinal: self.ordinal,
            maxima: std::mem::take(&mut self.maxima),
            compatibility_only: false,
        };
        self.longest = 0;
        self.first = None;
        match batch {
            Ok(batch) => Ok(Submission { slot: Some(batch), ..window }),
            Err(error) => {
                self.missed.record(window.first_ns, window.frames, window.points);
                Err(error)
            }
        }
    }

    fn flush(&mut self, state: &Path, peaks: &mut Option<Peaks>) -> io::Result<()> {
        // 最多一次待重试提交和一次当前批次，先旧后新。一次失败结束本轮。
        let result = self.drain(state, peaks);
        if result.is_err() {
            *peaks = None;
            self.failures = self.failures.saturating_add(1);
        } else {
            self.failures = 0;
        }
        result
    }

    fn drain(&mut self, state: &Path, peaks: &mut Option<Peaks>) -> io::Result<()> {
        if let Some(old) = self.retry.take() {
            self.submit(old, state, peaks)?;
        }
        if self.frames != 0 {
            let window = self.seal_window()?;
            self.submit(window, state, peaks)?;
        }
        Ok(())
    }

    fn submit(&mut self, mut window: Submission, state: &Path, peaks: &mut Option<Peaks>) -> io::Result<()> {
        let writer = self.writer.get_or_insert_with(|| PluginMetricWriter::new(state));
        let mut committed = None;
        let result = writer.commit_buffered(&mut window.slot, |sequence| {
            committed = Some(sequence);
            let peaks = peaks.get_or_insert_with(|| load_peaks(state));
            save_history(state, &window.maxima, peaks, window.ordinal)
        });
        if let Some(sequence) = committed.filter(|_| !window.compatibility_only) {
            self.saved += window.frames;
            if window.points != 0 {
                self.commit = Some(sequence);
            }
        }
        match result {
            Ok(_) => Ok(()),
            Err(error) => {
                if committed.is_some() {
                    // 指标已经提交。仅保留重写兼容文件所需的峰值和序号。
                    window.compatibility_only = true;
                    window.slot = Some(Batch::new());
                    window.allocated = 0;
                    self.retry = Some(window);
                } else if window.slot.is_some() {
                    self.retry = Some(window);
                } else {
                    // 已开始追加日志，结果未知。即使用户要求重试，也不能重发这一批。
                    self.uncertain.record(window.first_ns, window.frames, window.points);
                }
                Err(error)
            }
        }
    }
}

pub(super) enum Action {
    Read(String),
    Status,
    Save,
    Period(u32),
}

impl Action {
    pub(super) fn parse(op: &str) -> Option<Self> {
        match op {
            _ if op.starts_with("read/") && op.len() < 1024 => Some(Self::Read(op[5..].to_owned())),
            "status" => Some(Self::Status),
            "save" => Some(Self::Save),
            "period/60" => Some(Self::Period(60)),
            "period/300" => Some(Self::Period(300)),
            "period/1800" => Some(Self::Period(1800)),
            _ => None,
        }
    }
}

impl Pending {
    pub(super) fn release_cursor(&mut self) {
        self.view = None;
        if let Some(writer) = &mut self.writer {
            writer.release_cursor();
        }
    }

    pub(super) fn command(
        &mut self,
        action: Action,
        state: &Path,
        peaks: &mut Option<Peaks>,
        shared: &Shared,
    ) -> Option<String> {
        if shared.protected.get().is_some() || self.period == 0 {
            return None;
        }
        match action {
            Action::Read(op) => return self.read(&op),
            Action::Status => {}
            Action::Save => {
                self.publish(state, peaks, shared);
            }
            Action::Period(seconds) => {
                if self.period != seconds && self.publish(state, peaks, shared) {
                    self.period = seconds;
                }
            }
        }
        shared.protected.get().is_none().then(|| self.status())
    }
}

fn save_history(
    state: &Path,
    maxima: &Peaks,
    peaks: &mut BTreeMap<String, i64>,
    ordinal: u64,
) -> io::Result<()> {
    let mut next_peaks = peaks.clone();
    for (id, &value) in maxima {
        let maximum = next_peaks.entry(id.clone()).or_insert(value);
        *maximum = (*maximum).max(value);
    }
    write_atomic(state, "samples", ordinal.to_string().as_bytes())?;
    // 仅在峰值实际变化时重写 peaks.json，避免每批无谓写盘；历史真值仅存于压缩 Hybrid 分段。
    if next_peaks != *peaks {
        let peaks_text = serde_json::to_vec(&next_peaks)
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))?;
        write_atomic(state, "peaks.json", &peaks_text)?;
    }
    *peaks = next_peaks;
    Ok(())
}

fn metric_batch(series: BTreeMap<&'static str, Vec<Point>>) -> io::Result<Batch> {
    let mut batch = Batch::new();
    for (name, mut points) in series {
        let id = Id::new(format!("pulse.{name}"))
            .map_err(|_| io::Error::new(ErrorKind::InvalidData, "invalid metric ID"))?;
        points.sort_by_key(|point| point.unix_ns);
        // 同一帧可能提供多个同名实测值。保持原顺序，单序列不过 8192 点。
        while points.len() > SERIES_LIMIT {
            let rest = points.split_off(SERIES_LIMIT);
            batch.append_metrics(id.clone(), points)?;
            points = rest;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{CPU_TEMPERATURE, CPU_USAGE};
    use winstrata_core::Core;

    #[test]
    fn long_batch_reopens_every_real_measurement_with_only_two_commits() {
        use crate::sample::{Processes, Reading};
        let dir = std::env::temp_dir().join(format!(
            "ws-bounded-pulse-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let locator = dir.join("locator");
        let data = dir.join("data");
        fs::create_dir(&locator).unwrap();
        fs::create_dir(&data).unwrap();
        let mut core = Core::open_at(&locator, None).unwrap();
        core.select_directory(&data).unwrap();
        let state = data.join(core.current_user()).join("plugins/state/strata.pulse");
        fs::create_dir_all(&state).unwrap();
        let original = core.open_hybrid().unwrap().commits();
        let mut pending = Pending { period: 1800, ..Pending::default() };
        let mut peaks = None;
        let mut expected = Vec::new();
        let mut sensors = Vec::new();
        let mut maximum_allocated = 0;
        for i in 0..10_043i64 {
            let time = 1_735_000_000_000_000_000i64 + (i / 2) * 200_000_000;
            let usage = (i / 5) % 103;
            let mut readings = vec![
                Reading::measured(CPU_USAGE, usage, "ppm", "test"),
                Reading::baseline("test.baseline", "units", "test"),
            ];
            expected.push((time, usage));
            if i % 50 == 0 {
                readings.push(Reading::measured(CPU_TEMPERATURE, 37_000 + i, "millic", "test"));
                sensors.push((time, 37_000 + i));
            }
            pending.push(i as u64 + 1, Sample {
                unix_ns: time, readings, processes: Processes::failed(),
            });
            assert!(pending.allocated <= 4 * 1024 * 1024);
            maximum_allocated = maximum_allocated.max(pending.allocated);
            let first = pending.first.unwrap();
            assert!(pending.due(first + Duration::from_secs(1800)));
            if pending.due(first + Duration::from_secs(1800) - Duration::from_millis(1)) {
                assert_eq!(i + 1, SERIES_LIMIT as i64);
                pending.flush(&state, &mut peaks).unwrap();
                assert_eq!(pending.allocated, 0);
                assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "8192");
            }
        }
        assert_eq!(pending.frames, 10_043 - SERIES_LIMIT);
        pending.flush(&state, &mut peaks).unwrap();
        pending.flush(&state, &mut peaks).unwrap();
        drop(pending);
        drop(core);
        let mut core = Core::open_at(&locator, None).unwrap();
        let store = core.open_hybrid().unwrap();
        assert_eq!(store.commits(), original + 2);
        let history = |name: &str| {
            let id = Id::new(format!("pulse.{name}")).unwrap();
            store.metrics(&id, 0, i64::MAX).unwrap().into_iter()
                .map(|p| (p.unix_ns, p.value)).collect::<Vec<_>>()
        };
        // Hybrid::metrics 的既有次序是 (unix_ns, value)。仅排列预期向量，不改读回结果。
        // 刻意保留相同时间、相同值及逆序的值对，逐点验证重复次数、取值和顺序。
        assert_eq!(expected.len(), 10_043);
        assert_eq!(sensors.len(), 201);
        assert!(expected.windows(2).any(|pair| pair[0].0 == pair[1].0 && pair[0].1 > pair[1].1));
        expected.sort_unstable();
        let reopened = history(CPU_USAGE);
        assert_eq!(reopened.len(), 10_043);
        for (i, (actual, reference)) in reopened.iter().zip(&expected).enumerate() {
            assert_eq!(actual, reference, "unexpected point at query position {i}");
        }
        assert_eq!(history(CPU_TEMPERATURE), sensors);
        assert!(history("test.baseline").is_empty());
        assert_eq!(load_peaks(&state).get("pulse.cpu.temperature.millic").copied(), Some(47_000));
        assert_eq!(load_peaks(&state).get("pulse.cpu.usage.ppm").copied(), Some(102));
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "10043");
        assert!(!state.join("latest.json").exists());
        assert!(!state.join("history.jsonl").exists());
        println!("WS_BOUNDED_BATCH frames={} sensors={} commits=2 point_capacity_bytes={maximum_allocated}", expected.len(), sensors.len());
        drop(store);
        drop(core);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn payload_high_water_and_original_short_interval_are_independent() {
        let stamp = Instant::now();
        let mut pending = Pending { first: Some(stamp), period: 1800, ..Pending::default() };
        pending.allocated = HIGH_WATER - 1;
        assert!(!pending.due(stamp));
        pending.allocated += 1;
        assert!(pending.due(stamp));
        pending.allocated = 0;
        pending.frames = BATCH_SAMPLES;
        assert!(!pending.due(stamp + MAX_WAIT));
        pending.period = 0;
        assert!(pending.due(stamp));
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
        assert!(!state.join("history.jsonl").exists());
        assert!(!state.join("latest.json").exists());
        assert_eq!(load_peaks(&state).get("pulse.x").copied(), Some(3));
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "3");
        // 无峰值变化时再次 flush 不重写 peaks.json。
        let peaks_before = fs::metadata(state.join("peaks.json")).unwrap().modified().ok();
        pending.push(
            4,
            Sample {
                unix_ns: 110,
                readings: vec![Reading::measured("x", 2, "units", "test")],
                processes: Processes::failed(),
            },
        );
        pending.flush(&state, &mut peaks).unwrap();
        assert_eq!(
            fs::metadata(state.join("peaks.json")).unwrap().modified().ok(),
            peaks_before
        );
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "4");
        assert!(!state.join("history.jsonl").exists());
        assert!(!state.join("latest.json").exists());
        drop(pending);
        drop(store);
        drop(core);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_preflight_keeps_the_original_points_and_metadata_failure_never_replays() {
        use crate::sample::{Processes, Reading};
        let dir = std::env::temp_dir().join(format!(
            "ws-pulse-buffer-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let locator = dir.join("locator");
        let data = dir.join("data");
        fs::create_dir(&locator).unwrap();
        fs::create_dir(&data).unwrap();
        let mut core = Core::open_at(&locator, None).unwrap();
        core.select_directory(&data).unwrap();
        let state = data.join(core.current_user()).join("plugins/state/strata.pulse");
        fs::create_dir_all(&state).unwrap();
        let original = core.open_hybrid().unwrap().commits();
        let writer = PluginMetricWriter::new(&state);
        assert!(!writer.protected().unwrap());
        let mut pending = Pending::new(writer, 0);
        pending.period = 60;
        let mut peaks = None;
        let first = 1_735_000_000_000_000_000i64;
        let frame = |value| Sample {
            unix_ns: first + value,
            readings: vec![Reading::measured(CPU_USAGE, value, "ppm", "test")],
            processes: Processes::failed(),
        };
        let check = |core: &mut Core, extra, values: &[i64]| {
            let store = core.open_hybrid().unwrap();
            assert_eq!(store.commits(), original + extra);
            let id = Id::new(format!("pulse.{CPU_USAGE}")).unwrap();
            let points = store.metrics(&id, 0, i64::MAX).unwrap();
            assert_eq!(points.iter().map(|p| p.value).collect::<Vec<_>>(), values);
        };
        let status = |pending: &Pending| serde_json::from_str::<serde_json::Value>(&pending.status()).unwrap();
        pending.push(1, frame(10));
        let parked = state.with_file_name("paused-pulse");
        fs::rename(&state, &parked).unwrap();
        assert!(pending.flush(&state, &mut peaks).is_err());
        assert!(!state.exists());
        assert_eq!(status(&pending)["issue"], "blocked");
        assert_eq!(status(&pending)["since"], (first + 10).to_string());
        assert_eq!(status(&pending)["points"], 1);
        pending.push(2, frame(20));
        assert!(!pending.due(Instant::now() + Duration::from_secs(4_000)));
        assert_eq!(status(&pending)["frames"], 2);
        fs::rename(parked, &state).unwrap();
        check(&mut core, 0u64, &[]);
        pending.flush(&state, &mut peaks).unwrap();
        check(&mut core, 2, &[10, 20]);
        assert_eq!(status(&pending)["confirmed"], "2");
        assert_eq!(status(&pending)["commit"], (original + 2).to_string());

        let blocked = state.join("samples.tmp");
        fs::create_dir(&blocked).unwrap();
        pending.push(3, frame(30));
        assert!(pending.flush(&state, &mut peaks).is_err());
        assert_eq!(status(&pending)["issue"], "metadata");
        assert_eq!(status(&pending)["commit"], (original + 3).to_string());
        assert_eq!(status(&pending)["points"], 0);
        assert_eq!(status(&pending)["confirmed"], "3");
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "2");
        check(&mut core, 3, &[10, 20, 30]);
        fs::remove_dir(blocked).unwrap();
        pending.flush(&state, &mut peaks).unwrap();
        check(&mut core, 3, &[10, 20, 30]);
        assert_eq!(status(&pending)["commit"], (original + 3).to_string());
        assert_eq!(status(&pending)["issue"], "none");
        assert_eq!(status(&pending)["confirmed"], "3");
        assert_eq!(load_peaks(&state).get("pulse.cpu.usage.ppm"), Some(&30));
        pending.push(4, frame(40));
        pending.flush(&state, &mut peaks).unwrap();
        drop(pending);
        drop(core);
        let mut reopened = Core::open_at(&locator, None).unwrap();
        check(&mut reopened, 4, &[10, 20, 30, 40]);
        assert_eq!(fs::read_to_string(state.join("samples")).unwrap(), "4");
        drop(reopened);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn each_period_uses_the_first_measurement_and_the_original_precision() {
        let now = Instant::now();
        for period in [60, 300, 1800] {
            let mut pending = Pending { first: Some(now), period, ..Pending::default() };
            let due = now + Duration::from_secs(period as u64);
            assert!(!pending.due(due - Duration::from_nanos(1)));
            assert!(pending.due(due));
            pending.allocated = HIGH_WATER;
            assert!(pending.due(now));
        }
    }
}
