//! 保存周期属于可信宿主。插件只接收已校验的秒数，不接收工作区路径或任意设置。

use super::super::{PULSE_PLUGIN, PluginError, PluginHost};
use crate::files;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::ErrorKind;

const SETTINGS: &str = "pulse-interval.json";
const DEFAULT_SECONDS: u32 = 300;

#[derive(Deserialize, Serialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: u8,
    revision: u64,
    seconds: u32,
}

impl Policy {
    fn initial() -> Self {
        Self { version: 1, revision: 0, seconds: DEFAULT_SECONDS }
    }

    fn update(&self, expected: &str, seconds: u32) -> Result<Self, PluginError> {
        if !matches!(seconds, 60 | 300 | 1800) {
            return Err(invalid());
        }
        if self.revision.to_string() != expected {
            return Err(PluginError::new("revision_conflict", "refresh the save interval"));
        }
        let revision = if self.seconds == seconds {
            self.revision
        } else {
            self.revision.checked_add(1).ok_or_else(invalid)?
        };
        Ok(Self { version: 1, revision, seconds })
    }
}

fn invalid() -> PluginError {
    PluginError::new("invalid_record", "unexpected Pulse history setting or status")
}

fn denied() -> PluginError {
    PluginError::new("permission_denied", "not an authorized Pulse history session")
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Status {
    seconds: u32,
    frames: u64,
    points: u64,
    bytes: u64,
    since: Option<String>,
    confirmed: String,
    commit: Option<String>,
    issue: String,
    uncertain_since: Option<String>,
    uncertain_frames: String,
    uncertain_points: String,
    missed_since: Option<String>,
    missed_frames: String,
    missed_points: String,
}

impl Status {
    fn parse(text: &str) -> Result<Self, PluginError> {
        let s: Self = serde_json::from_str(text).map_err(|_| invalid())?;
        let count = |value: &String| value.parse::<u64>().is_ok_and(|n| n.to_string() == *value);
        let time = |value: &String| count(value) && value.parse::<i64>().is_ok();
        if !matches!(s.seconds, 60 | 300 | 1800)
            || !matches!(s.issue.as_str(), "none" | "blocked" | "metadata")
            || ![&s.confirmed, &s.uncertain_frames, &s.uncertain_points, &s.missed_frames, &s.missed_points]
                .into_iter().all(count)
            || !s.commit.as_ref().is_none_or(count)
            || ![s.since.as_ref(), s.uncertain_since.as_ref(), s.missed_since.as_ref()]
                .into_iter().flatten().all(time)
            || (s.frames > 0) != s.since.is_some()
            || (s.missed_frames != "0") != s.missed_since.is_some()
            || (s.uncertain_frames != "0") != s.uncertain_since.is_some()
            || s.bytes > 4 * 1024 * 1024
            || s.points > s.bytes / 16
            || (s.points == 0) != (s.bytes == 0)
            || (s.frames == 0 && s.points != 0)
            || (s.missed_frames == "0" && s.missed_points != "0")
            || (s.uncertain_frames == "0" && s.uncertain_points != "0")
            || s.commit.as_ref().is_some_and(|v| v == "0" || s.confirmed == "0")
            || s.frames > 4 * 1024 * 1024
        {
            return Err(invalid());
        }
        Ok(s)
    }
}

impl PluginHost {
    fn pulse_policy(&self) -> Result<Policy, PluginError> {
        match files::read_json::<Policy>(self.anchor(), SETTINGS) {
            Ok(p) if p.version == 1 && matches!(p.seconds, 60 | 300 | 1800) => Ok(p),
            Ok(_) => Err(invalid()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Policy::initial()),
            Err(e) => Err(e.into()),
        }
    }

    pub(in crate::plugins) fn pulse_period(&self) -> Result<u32, PluginError> {
        Ok(self.pulse_policy()?.seconds)
    }

    fn check_history_access(&mut self, pid: u32) -> Result<(), PluginError> {
        let report = self.monitor_candidate(PULSE_PLUGIN)?;
        if !self.trust_storage.host_restricted || report.pid != Some(pid)
            || !report.enabled || report.phase != "running"
            || crate::vault::exists(&self.trust_storage.user)?
        {
            return Err(denied());
        }
        self.trust_access(false)?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !saved.complete || !saved.opted_in.iter().any(|id| id == PULSE_PLUGIN)
            || scope.roots.is_empty() || scope != self.collection_scope || scope != saved.scope
        {
            return Err(denied());
        }
        Ok(())
    }

    fn read_buffer(&mut self, pid: u32, op: &str) -> Result<Status, PluginError> {
        self.check_history_access(pid)?;
        let text = self.invoke_raw(PULSE_PLUGIN, "pulse.observe", &format!("buffer-v1/{op}"))?;
        self.check_history_access(pid)?;
        Status::parse(&text)
    }

    /// Return true when an unencrypted `strata.pulse` instance has pending, uncertain,
    /// or blocked buffered frames/points (fail-closed if status read fails).
    pub(in crate::plugins) fn pulse_buffer_busy(&mut self, pid: u32) -> bool {
        if self.check_history_access(pid).is_err() {
            return false;
        }
        match self.read_buffer(pid, "status") {
            Ok(s) => {
                s.frames > 0
                    || s.points > 0
                    || s.uncertain_frames != "0"
                    || s.issue != "none"
            }
            Err(_) => true,
        }
    }

    /// 仅向当前的可信会话返回有界计数。状态请求本身不触发保存，也不刷新保险库空闲时间。
    pub fn pulse_history_buffer(&mut self, pid: u32, save: bool) -> Result<Value, PluginError> {
        let status = self.read_buffer(pid, if save { "save" } else { "status" })?;
        let policy = self.pulse_policy()?;
        Ok(serde_json::json!({
            "status": status, "configured": policy.seconds, "revision": policy.revision.to_string()
        }))
    }

    /// 先交付旧周期的待存数据。只在新周期与配置都确认后向界面报告成功。
    pub fn set_pulse_history_interval(
        &mut self,
        pid: u32,
        expected_revision: &str,
        seconds: u32,
    ) -> Result<Value, PluginError> {
        self.check_history_access(pid)?;
        let previous = self.pulse_policy()?;
        let next = previous.update(expected_revision, seconds)?;
        let current = self.read_buffer(pid, &format!("period/{seconds}"))?;
        if current.seconds != seconds || current.issue != "none" {
            return Err(PluginError::new("save_failed", "previous interval is still pending"));
        }
        if previous != next {
            let stored = self.pulse_policy().and_then(|policy| {
                if previous != policy {
                    return Err(PluginError::new("revision_conflict", "save interval changed"));
                }
                files::write_json(self.anchor(), SETTINGS, &next)?;
                Ok(())
            });
            if let Err(error) = stored {
                // 返回原错误。状态区分正在使用的周期和重新打开后的配置。
                let _ = self.read_buffer(pid, &format!("period/{}", previous.seconds));
                return Err(error);
            }
        }
        self.check_history_access(pid)?;
        Ok(serde_json::json!({
            "status": current, "configured": next.seconds, "revision": next.revision.to_string()
        }))
    }
}

// 对同一工作区、授权和进程取一条待存序列。这里不创建新写者，不唤醒已停用的插件。
pub(crate) struct Mark {
    saved: u64,
    uncertain: u64,
    missed: u64,
    blocked: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct PendingPulse {
    pub(crate) pid: u32,
    pub(crate) count: usize,
    pub(crate) gap: bool,
    pub(crate) blocked: bool,
}

fn unavailable() -> std::io::Error {
    std::io::Error::new(ErrorKind::InvalidInput, "Pulse view changed")
}

impl PluginHost {
    pub(crate) fn check_pulse_reader(
        &mut self,
        pid: u32,
        user: &crate::platform::Anchor,
        workspace: &str,
    ) -> std::io::Result<()> {
        if self.trust_storage.user.directory_key()? != user.directory_key()?
            || self.trust_storage.workspace != workspace
            || self.check_history_access(pid).is_err()
        {
            return Err(std::io::Error::new(ErrorKind::PermissionDenied, "Pulse view is no longer authorized"));
        }
        Ok(())
    }

    pub(crate) fn pulse_mark(&mut self, pid: u32) -> std::io::Result<Mark> {
        let status = self.read_buffer(pid, "status").map_err(|_| unavailable())?;
        Ok(Mark {
            saved: status.confirmed.parse().map_err(|_| unavailable())?,
            uncertain: status.uncertain_frames.parse().map_err(|_| unavailable())?,
            missed: status.missed_frames.parse().map_err(|_| unavailable())?,
            blocked: status.issue != "none",
        })
    }

    fn read_tail(&mut self, pid: u32, op: &str) -> std::io::Result<String> {
        self.check_history_access(pid).map_err(|_| unavailable())?;
        let text = self.invoke_raw(PULSE_PLUGIN, "pulse.observe", &format!("buffer-v1/read/{op}"))
            .map_err(|_| unavailable())?;
        self.check_history_access(pid).map_err(|_| unavailable())?;
        Ok(text)
    }

    pub(crate) fn capture_pulse_tail(
        &mut self,
        pid: u32,
        token: &str,
        series: &str,
        mark: Mark,
        range: (i64, i64),
    ) -> std::io::Result<PendingPulse> {
        let request = (token, series, mark.saved, mark.uncertain, mark.missed, mark.blocked, range.0, range.1);
        let text = self.read_tail(pid, &format!("capture/{}", serde_json::to_string(&request)?))?;
        if text == "changed" {
            return Err(std::io::Error::new(ErrorKind::WouldBlock, "Pulse commit moved during capture"));
        }
        let count = text.parse::<usize>().map_err(|_| unavailable())?;
        if count > 2 * 8192 {
            return Err(unavailable());
        }
        Ok(PendingPulse {
            pid, count, gap: mark.uncertain != 0 || mark.missed != 0, blocked: mark.blocked,
        })
    }

    pub(crate) fn close_pulse_tail(&mut self, pid: u32, token: &str) {
        let _ = self.read_tail(pid, &format!("close/{token}"));
    }

    pub(crate) fn pulse_tail_page(
        &mut self,
        source: PendingPulse,
        token: &str,
        edge: Option<crate::hybrid::MetricPosition>,
        backwards: bool,
        limit: usize,
    ) -> std::io::Result<Vec<crate::hybrid::MetricPosition>> {
        use crate::hybrid::MetricPosition;
        if !(1..=50).contains(&limit) {
            return Err(unavailable());
        }
        let mut result: Vec<MetricPosition> = Vec::with_capacity(limit + 1);
        // 即使该序列没有待存点，也要让原采样进程确认视图仍存在。
        loop {
            let take = (limit + 1 - result.len()).min(18);
            let request = (token, edge.map(MetricPosition::tail_edge), backwards, result.len(), take);
            let reply = self.read_tail(source.pid, &format!("slice/{}", serde_json::to_string(&request)?))?;
            let points: Vec<(i64, i64, usize)> = serde_json::from_str(&reply).map_err(|_| unavailable())?;
            let got = points.len();
            if got > take || result.len() + got > source.count {
                return Err(unavailable());
            }
            for (unix_ns, value, id) in points {
                let item = MetricPosition::pending(crate::Point { unix_ns, value }, id);
                let previous = result.last().copied().or(edge);
                if id == 0 || id > source.count || previous.is_some_and(|p| {
                    if backwards { item >= p } else { item <= p }
                }) {
                    return Err(unavailable());
                }
                result.push(item);
            }
            if got < take || result.len() > limit || result.len() == source.count {
                return Ok(result);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inconsistent_counters_cannot_reach_a_history_reader() {
        let valid = serde_json::json!({
            "seconds": 300, "frames": 1, "points": 1, "bytes": 16, "since": "1000",
            "confirmed": "2", "commit": "17", "issue": "metadata",
            "uncertainSince": null, "uncertainFrames": "0", "uncertainPoints": "0",
            "missedSince": null, "missedFrames": "0", "missedPoints": "0"
        });
        assert!(Status::parse(&valid.to_string()).is_ok());
        for (key, value) in [
            ("frames", Value::from(0)), ("bytes", Value::from(15)),
            ("points", Value::from(0)), ("points", Value::from(2)),
            ("uncertainPoints", Value::from("1")), ("missedPoints", Value::from("2")),
            ("confirmed", Value::from("0")), ("commit", Value::from("0")),
            ("seconds", Value::from(301)), ("since", Value::from("01")),
        ] {
            let mut row = valid.clone();
            row[key] = value;
            assert!(Status::parse(&row.to_string()).is_err(), "{key}");
        }
    }

    #[test]
    fn interval_has_an_explicit_default_noop_and_strict_revision() {
        let first = Policy::initial();
        assert_eq!(first.seconds, 300);
        assert_eq!(first.update("0", 300).unwrap(), first);
        assert!(first.update("0", 0).is_err());
        assert!(first.update("0", 301).is_err());
        assert!(first.update("00", 60).is_err());
        let minute = first.update("0", 60).unwrap();
        assert_eq!(minute.revision, 1);
        assert!(minute.update("0", 300).is_err());
        assert_eq!(minute.update("1", 1800).unwrap().revision, 2);
    }
}
