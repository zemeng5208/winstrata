//! 受保护的 Pulse 会话。仅通过官方采集器的原生监督线程接收标量。
//! 写入端不持有文件锁，不从采集器接受路径、序列前缀、密钥或事件。

mod buffer;
pub(crate) use buffer::PendingPulse;
mod live;
pub use live::{PulseFrame, pulse_frame, pulse_readings};

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use winstrata_protocols::{
    Counter, Event, EventTime, GapReason, Id, PluginFrame, Record, SignedNanos, Source, Version,
};

use super::{PULSE_PLUGIN, PluginError, PluginHost};
use crate::{
    Batch, CollectionScope, Hybrid, PluginMetricWriter, Point, crypto, onboarding,
    plugin_workspace, storage, vault,
};

const PERIOD: Duration = Duration::from_millis(1400);
const BATCH: usize = 8;
const MAX_FAILURES: u8 = 3;

pub(crate) const SERIES: &[&str] = &[
    "cpu.usage.ppm",
    "cpu.logical",
    "cpu.frequency.min.khz",
    "cpu.frequency.max.khz",
    "cpu.temperature.millic",
    "memory.total.bytes",
    "memory.available.bytes",
    "memory.used.bytes",
    "memory.swap.total.bytes",
    "load.1m.milli",
    "gpu.usage.ppm",
    "gpu.vram.total.bytes",
    "gpu.vram.used.bytes",
    "battery.capacity.percent",
    "battery.power.microwatts",
    "sensor.temperature.max.millic",
    "rapl.energy.uj",
    "perf.cycles",
    "perf.instructions",
    "perf.cpus",
    "process.count",
];

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PulseArchiveStatus {
    pub active: bool,
    pub failed: bool,
    pub frames: u64,
    pub points: u64,
    pub commit: Option<String>,
    pub first_unsaved_ns: Option<String>,
}

pub(super) type Progress = Arc<Mutex<PulseArchiveStatus>>;

impl PluginHost {
    /// 仅可信宿主可为已选择且正在运行的官方 Pulse 打开本次会话的加密归档。
    pub fn set_pulse_archive(&mut self, enabled: bool) -> Result<PulseArchiveStatus, PluginError> {
        self.running(PULSE_PLUGIN)?;
        let sink = if enabled {
            self.monitor_candidate(PULSE_PLUGIN)?;
            let live = &self.live[PULSE_PLUGIN];
            if live.paused
                || !self.trust_storage.host_restricted
                || self.collection_scope.roots.is_empty()
            {
                return Err(denied());
            }
            let mut seal = self.trust_storage.seal.clone().ok_or_else(denied)?;
            if seal.user() != self.user
                || seal.workspace() != self.trust_storage.workspace
                || seal.is_locked()
            {
                return Err(denied());
            }
            seal.refresh_idle = false;
            let state = self.tree_path("state", PULSE_PLUGIN)?;
            let sink = Sink {
                pid: live.pid(),
                user: self.trust_storage.user.directory_key()?,
                generation: seal.generation(),
                seal,
                scope: self.collection_scope.clone(),
                writer: PluginMetricWriter::new(&state),
                state,
                progress: Progress::default(),
                next: None,
                received: 0,
                missing: None,
                failures: 0,
                halted: false,
            };
            Some(Box::new(sink))
        } else {
            None
        };
        self.live
            .get_mut(PULSE_PLUGIN)
            .ok_or_else(denied)?
            .archive(sink)
    }

    /// 仅返回本次会话的写入进度，不返回已存历史或密钥。
    pub fn pulse_archive_status(&self) -> Option<PulseArchiveStatus> {
        let status = self.live.get(PULSE_PLUGIN)?.progress.as_ref()?;
        Some(status.lock().ok()?.clone())
    }
}

fn denied() -> PluginError {
    PluginError::new(
        "permission_denied",
        "protected Pulse session is unavailable",
    )
}

pub(super) struct Sink {
    pid: u32,
    user: (u64, u128),
    seal: vault::Seal,
    generation: [u8; 12],
    scope: CollectionScope,
    writer: PluginMetricWriter,
    state: PathBuf,
    pub(super) progress: Progress,
    next: Option<Instant>,
    received: u64,
    missing: Option<i64>,
    failures: u8,
    halted: bool,
}

type Row = (u64, i64, Vec<(String, i64)>);
type Transfer<'a> = dyn FnMut(&str) -> io::Result<String> + 'a;

impl Sink {
    fn check(&self) -> io::Result<crate::platform::Anchor> {
        let user = plugin_workspace(&self.state)?;
        if user.directory_key()? != self.user || self.seal.generation() != self.generation {
            return Err(vault::locked_error());
        }
        vault::check_generation(&user, Some(&self.seal))?;
        let config = storage::Config::load(&user, &self.seal.user())?;
        let mut record = onboarding::read_at(&user)?;
        record.scope.roots = config.settings.monitored_roots.clone();
        if !record.complete
            || !record.opted_in.iter().any(|id| id == PULSE_PLUGIN)
            || record.scope != self.scope
            || config.workspace_id() != self.seal.workspace()
        {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "Pulse scope changed",
            ));
        }
        Ok(user)
    }

    fn control(&self, send: &mut Transfer<'_>, op: &str) -> io::Result<String> {
        let mut request = PluginFrame::request("invoke");
        request.capability = Some("pulse.observe".into());
        request.payload = Some(format!("archive-v1/{op}"));
        let body = request.to_json().map_err(|_| invalid())?;
        let reply = PluginFrame::from_json(&send(&body)?).map_err(|_| invalid())?;
        if reply.pid != Some(self.pid) || reply.op != "result" || reply.ok != Some(true) {
            return Err(invalid());
        }
        reply.detail.ok_or_else(invalid)
    }

    pub(super) fn begin(
        &mut self,
        send: &mut Transfer<'_>,
        previous: Option<&Self>,
    ) -> io::Result<()> {
        self.check()?;
        if self.control(send, "begin")? != "ready-v1" {
            return Err(invalid());
        }
        // 只有同一授权范围内的人工恢复才继承未落盘的缺口，不回放旧批次。
        if let Some(old) = previous
            && old.halted
            && old.pid == self.pid
            && old.user == self.user
            && old.scope == self.scope
            && old.generation == self.generation
            && let Some(time) = old.missing
        {
            self.mark_lost(time);
        }
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active = true;
        self.resume();
        Ok(())
    }

    pub(super) fn end(&mut self, send: &mut Transfer<'_>) -> io::Result<()> {
        if self.halted {
            return Ok(());
        }
        if self.control(send, "end")? != "ended-v1" {
            return Err(invalid());
        }
        self.pause(send);
        self.halt();
        Ok(())
    }

    fn halt(&mut self) {
        self.next = None;
        self.halted = true;
        self.writer = PluginMetricWriter::new(&self.state);
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active = false;
    }

    pub(super) fn has_pending_gap(&self) -> bool {
        self.missing.is_some()
    }

    pub(super) fn pause(&mut self, send: &mut Transfer<'_>) {
        self.next = None;
        // 冻结后至多两批。最后的实测帧可能来自 Linux 的低频传感器。
        if self.drain(send) {
            self.drain(send);
        }
        self.writer = PluginMetricWriter::new(&self.state);
    }

    pub(super) fn resume(&mut self) {
        self.next = Some(Instant::now() + PERIOD);
    }

    pub(super) fn wait(&self) -> Option<Duration> {
        self.next
            .map(|at| at.saturating_duration_since(Instant::now()))
    }

    pub(super) fn tick(&mut self, send: &mut Transfer<'_>) {
        self.resume();
        self.drain(send);
        if self.failures >= MAX_FAILURES {
            // 存储持续不可用时停止自动写入。即使子进程失联也不继续轮询。
            let _ = self.control(send, "end");
            self.halt();
        }
    }

    fn mark_lost(&mut self, time: i64) {
        self.missing.get_or_insert(time);
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .first_unsaved_ns
            .get_or_insert_with(|| time.to_string());
    }
    // 普通帧沿用既有请求、身份和超时。暂停先让采样器接收最后一次传感器实测。
    pub(super) fn exchange(&mut self, send: &mut Transfer<'_>, body: &str) -> io::Result<String> {
        if self.halted {
            return send(body);
        }
        let request = PluginFrame::from_json(body).map_err(|_| invalid())?;
        let stop = matches!(request.op.as_str(), "disable" | "stop");
        if stop && self.next.is_some() {
            let pause = PluginFrame::request("pause")
                .to_json()
                .map_err(|_| invalid())?;
            let response = send(&pause)?;
            let reply = PluginFrame::from_json(&response).map_err(|_| invalid())?;
            if reply.pid != Some(self.pid) || reply.ok != Some(true) {
                return Err(invalid());
            }
            self.pause(send);
        }
        let response = send(body)?;
        if matches!(request.op.as_str(), "pause" | "resume") {
            let reply = PluginFrame::from_json(&response).map_err(|_| invalid())?;
            if reply.pid != Some(self.pid) || reply.ok != Some(true) {
                return Err(invalid());
            }
            if request.op == "pause" {
                self.pause(send);
            } else {
                self.resume();
            }
        }
        Ok(response)
    }

    fn drain(&mut self, send: &mut Transfer<'_>) -> bool {
        let mut frames = 0;
        let mut first = None;
        let result = (|| -> io::Result<()> {
            let mut series = BTreeMap::<String, Vec<Point>>::new();
            // 允许一条溢出提示。绝不根据对端给出的长度分配队列或无限读取。
            for _ in 0..=BATCH {
                let row = self.control(send, &format!("take/{}", self.received))?;
                if row == "empty" {
                    break;
                }
                if let Some(value) = row.strip_prefix("gap/") {
                    let ns = value.parse().map_err(|_| invalid())?;
                    if ns < 0 {
                        return Err(invalid());
                    }
                    self.mark_lost(ns);
                    continue;
                }
                let (sequence, ns, values): Row =
                    serde_json::from_str(&row).map_err(|_| invalid())?;
                if self.received.checked_add(1) != Some(sequence) || ns < 0 {
                    return Err(invalid());
                }
                first.get_or_insert(ns);
                self.received = sequence;
                append(&mut series, ns, values)?;
                frames += 1;
                if frames == BATCH {
                    break;
                }
            }
            if frames == 0 && self.missing.is_none() {
                return Ok(());
            }
            let user = self.check()?;
            let mut batch = Batch::new();
            let mut points = 0;
            for (name, mut group) in series {
                points += group.len() as u64;
                group.sort_by_key(|point| point.unix_ns);
                batch.append_metrics(id(&format!("pulse.{name}"))?, group)?;
            }
            let commit = if let Some(ns) = self.missing {
                // 缺口和恢复批次一起提交。事件去重需要完整索引，只在恢复时走此分支。
                batch.append_event(gap_event(ns)?)?;
                let mut store = Hybrid::open_sealed(&user, self.seal.clone())?;
                store.commit(batch)?
            } else if points != 0 {
                self.writer.commit_sealed(batch, self.user, &self.seal)?
            } else {
                return Ok(());
            };
            self.missing = None;
            self.failures = 0;
            let mut status = self.progress.lock().unwrap_or_else(|e| e.into_inner());
            status.frames += frames as u64;
            status.points += points;
            status.commit = Some(commit.to_string());
            status.failed = false;
            Ok(())
        })();
        if result.is_err() {
            self.failures = self.failures.saturating_add(1);
            // 已经接收的帧不重复提交。下一批保留最早缺失时间，磁盘错误不产生明文旁路。
            if let Some(ns) = first {
                self.mark_lost(ns);
            }
            self.progress
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .failed = true;
        }
        frames == BATCH
    }
}

fn append(
    series: &mut BTreeMap<String, Vec<Point>>,
    ns: i64,
    values: Vec<(String, i64)>,
) -> io::Result<()> {
    let mut seen = 0u32;
    for (key, value) in values {
        let index = SERIES.iter().position(|&s| s == key).ok_or_else(invalid)?;
        if seen & (1 << index) != 0 {
            return Err(invalid());
        }
        seen |= 1 << index;
        series
            .entry(key)
            .or_default()
            .push(Point { unix_ns: ns, value });
    }
    Ok(())
}

fn id(value: &str) -> io::Result<Id> {
    Id::new(value).map_err(|_| invalid())
}

fn gap_event(ns: i64) -> io::Result<Event> {
    let mut nonce = [0; 16];
    crypto::random_bytes(&mut nonce)?;
    Ok(Event {
        version: Version::CURRENT,
        source: Source {
            device: id("local-pulse")?,
            provider: id(PULSE_PLUGIN)?,
            epoch: id(&format!("archive-{:032x}", u128::from_be_bytes(nonce)))?,
        },
        sequence: Counter::new(1).map_err(|_| invalid())?,
        time: EventTime {
            unix_ns: SignedNanos::new(ns),
            precision_ns: None,
        },
        record: Record::Gap {
            reason: GapReason::Lost,
            range: None,
        },
    })
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid Pulse archive response")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_input_keeps_equal_times_and_rejects_foreign_or_repeated_series() {
        let mut map = BTreeMap::new();
        let item = ("cpu.usage.ppm".to_owned(), 1024);
        append(&mut map, 21, vec![item.clone()]).unwrap();
        append(&mut map, 21, vec![item.clone()]).unwrap();
        assert_eq!(map["cpu.usage.ppm"].len(), 2);
        assert!(append(&mut map, 23, vec![item.clone(), item]).is_err());
        assert!(append(&mut map, 24, vec![("other.plugin".into(), 0)]).is_err());
        assert!(append(&mut map, 25, vec![("cached".into(), 0)]).is_err());
        assert!(SERIES.len() <= u32::BITS as usize);
        let all = SERIES
            .iter()
            .map(|name| (*name, i64::MIN))
            .collect::<Vec<_>>();
        assert!(
            serde_json::to_string(&(u64::MAX, i64::MAX, all))
                .unwrap()
                .len()
                <= 1024
        );
    }
}
