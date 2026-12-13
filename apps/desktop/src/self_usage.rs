//! 按需读取桌面进程树。只保留上一次计数，不写日志、不调用业务插件。
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use winstrata_core::{PluginHost, ProcessResources, StartupFootprint};

#[derive(Default)]
pub(crate) struct Sampler {
    previous: BTreeMap<(u32, u64), (Instant, ProcessResources)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Snapshot {
    gaps: Option<u32>,
    rows: Vec<Row>,
    shared: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    pid: u32,
    host: bool,
    plugin: Option<String>,
    #[serde(flatten)]
    usage: ProcessResources,
    cores: Option<f64>,
    write_bps: Option<f64>,
}

// 计数回退、首帧、休眠和长时间离开页面后必须重新建立基线。
fn rate(old: Option<u64>, new: Option<u64>, elapsed: Duration) -> Option<f64> {
    if !(Duration::from_millis(100)..=Duration::from_secs(20)).contains(&elapsed) {
        return None;
    }
    Some(new?.checked_sub(old?)? as f64 / elapsed.as_secs_f64())
}

impl Sampler {
    pub(crate) fn read(&mut self, plugins: Option<&PluginHost>) -> Snapshot {
        let mut names = BTreeMap::new();
        let mut shared = Vec::new();
        if let Some(plugins) = plugins {
            for p in plugins.list() {
                if p.enabled && matches!(p.phase.as_str(), "running" | "paused") {
                    if let Some(pid) = p.pid {
                        names.insert(pid, p.name);
                    } else {
                        shared.push(p.name);
                    }
                }
            }
        }
        let mut rows = Vec::new();
        let mut next = BTreeMap::new();
        let gaps = StartupFootprint::sample_tree(|pid, birth, usage| {
            let now = Instant::now();
            let key = (pid, birth);
            let last = self.previous.get(&key);
            let cores = last.and_then(|(time, old)| {
                rate(old.cpu_us, usage.cpu_us, now.duration_since(*time)).map(|v| v / 1e6)
            });
            let write_bps = last.and_then(|(time, old)| {
                rate(old.write_bytes, usage.write_bytes, now.duration_since(*time))
            });
            rows.push(Row {
                pid,
                host: pid == std::process::id(),
                plugin: names.remove(&pid),
                usage,
                cores,
                write_bps,
            });
            next.insert(key, (now, usage));
        });
        self.previous = next;
        // 采样期间退出的插件不能默认为零开销。
        let gaps = gaps.map(|n| n.saturating_add(names.len() as u32));
        Snapshot { gaps, rows, shared }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_require_two_comparable_counters() {
        let dt = Duration::from_secs(2);
        assert_eq!(rate(Some(50), Some(100), dt), Some(25.0));
        assert_eq!(rate(Some(50), Some(50), dt), Some(0.0));
        assert_eq!(rate(Some(50), Some(10), dt), None);
        assert_eq!(rate(None, Some(5), dt), None);
        assert_eq!(rate(Some(1), None, dt), None);
        assert_eq!(rate(Some(1), Some(5), Duration::ZERO), None);
        assert_eq!(rate(Some(1), Some(5), Duration::from_secs(60)), None);
    }
}
