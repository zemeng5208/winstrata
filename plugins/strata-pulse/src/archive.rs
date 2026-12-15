//! 仅受保护工作区的会话级转交。原生监督线程用上一次收到的编号确认下一行。
//! 不接收路径或密钥，不拷贝进程明细和实时摘要中的缓存。

use std::collections::VecDeque;
use std::time::Instant;

#[cfg(target_os = "linux")]
use crate::sample::{BATTERY_CAPACITY, BATTERY_POWER, CPU_TEMPERATURE, SENSOR_TEMPERATURE};
use crate::sample::{Sample, Status};

const QUEUE: usize = 16;

#[derive(Default)]
pub(super) struct Archive {
    since: Option<Instant>,
    #[cfg(target_os = "linux")]
    pub(super) skip_pending_scan: bool,
    sent: u64,
    last: u64,
    lost: Option<i64>,
    rows: VecDeque<(u64, String)>,
}

impl Archive {
    pub(super) fn command(&mut self, command: &str) -> Option<String> {
        match command {
            "begin" if self.since.is_none() => {
                *self = Self {
                    since: Some(Instant::now()),
                    ..Self::default()
                };
                Some("ready-v1".into())
            }
            "end" => {
                self.since = None;
                Some("ended-v1".into())
            }
            _ => {
                let ack = command.strip_prefix("take/")?.parse::<u64>().ok()?;
                if ack != self.sent {
                    return None;
                }
                if let Some(ns) = self.lost.take() {
                    return Some(format!("gap/{ns}"));
                }
                if let Some((sequence, data)) = self.rows.pop_front() {
                    self.sent = sequence;
                    return Some(data);
                }
                Some("empty".into())
            }
        }
    }

    pub(super) fn push(&mut self, sample: &Sample, started: Instant) {
        // 已开始组装的帧即使晚于授权返回也不补录。系统校时不能改变授权边界。
        if self.since.is_none_or(|accepted| started < accepted) {
            return;
        }
        // 首个已在途的低频扫描仍送实时界面。该扫描的四项结果不跨授权进入历史。
        #[cfg(target_os = "linux")]
        let skip_scan = self.skip_pending_scan;
        #[cfg(target_os = "linux")]
        if skip_scan && sample.readings.iter().any(|r| is_sensor(r.id)) {
            self.skip_pending_scan = false;
        }
        if self.rows.len() >= QUEUE {
            self.lost.get_or_insert(sample.unix_ns);
            return;
        }
        let readings: Vec<_> = sample
            .readings
            .iter()
            .filter(|r| r.status == Status::Measured)
            .filter_map(|r| {
                #[cfg(target_os = "linux")]
                if skip_scan && is_sensor(r.id) {
                    return None;
                }
                r.value.map(|value| (r.id, value))
            })
            .collect();
        let Some(next) = self.last.checked_add(1) else {
            self.lost.get_or_insert(sample.unix_ns);
            return;
        };
        if let Ok(row) = serde_json::to_string(&(next, sample.unix_ns, readings))
            && row.len() <= 1024
        {
            self.rows.push_back((next, row));
            self.last = next;
        } else {
            self.lost.get_or_insert(sample.unix_ns);
        }
    }
}

#[cfg(target_os = "linux")]
fn is_sensor(id: &str) -> bool {
    matches!(
        id,
        CPU_TEMPERATURE | SENSOR_TEMPERATURE | BATTERY_CAPACITY | BATTERY_POWER
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{CPU_TEMPERATURE, CPU_USAGE, Processes, Reading};

    #[test]
    #[cfg(target_os = "linux")]
    fn in_flight_sensor_scan_stays_live_while_new_cpu_points_are_saved() {
        let mut archive = Archive::default();
        archive.command("begin").unwrap();
        archive.skip_pending_scan = true;
        let mut frame = Sample {
            unix_ns: 70,
            readings: vec![Reading::measured(CPU_USAGE, 100, "ppm", "test")],
            processes: Processes::failed(),
        };
        archive.push(&frame, Instant::now());
        frame
            .readings
            .push(Reading::measured(CPU_TEMPERATURE, 34000, "millic", "test"));
        frame
            .readings
            .push(Reading::measured(BATTERY_POWER, 600, "microwatts", "test"));
        archive.push(&frame, Instant::now());
        archive.push(&frame, Instant::now());
        assert_eq!(
            archive.command("take/0").unwrap(),
            r#"[1,70,[["cpu.usage.ppm",100]]]"#
        );
        assert_eq!(
            archive.command("take/1").unwrap(),
            r#"[2,70,[["cpu.usage.ppm",100]]]"#
        );
        let next = archive.command("take/2").unwrap();
        assert!(next.contains(CPU_TEMPERATURE) && next.contains(BATTERY_POWER));
    }

    #[test]
    fn only_new_measurements_cross_the_bounded_session() {
        let mut archive = Archive::default();
        let mut sample = Sample {
            unix_ns: 123,
            readings: vec![
                Reading::baseline(CPU_USAGE, "ppm", "test"),
                Reading::measured(CPU_TEMPERATURE, 32100, "millic", "test"),
            ],
            processes: Processes::failed(),
        };
        archive.push(&sample, Instant::now());
        assert_eq!(archive.command("begin").as_deref(), Some("ready-v1"));
        let accepted = archive.since.unwrap();
        archive.push(&sample, accepted - std::time::Duration::from_millis(1));
        assert_eq!(archive.command("take/0").as_deref(), Some("empty"));
        archive.push(&sample, accepted);
        sample.readings[1] = Reading::unsupported(CPU_TEMPERATURE, "millic", "test", "interval");
        sample.unix_ns += 1;
        archive.push(&sample, Instant::now());
        assert!(archive.command("take/1").is_none());
        assert_eq!(
            archive.command("take/0").unwrap(),
            r#"[1,123,[["cpu.temperature.millic",32100]]]"#
        );
        assert!(archive.command("take/0").is_none());
        assert_eq!(archive.command("take/1").unwrap(), "[2,124,[]]");
        for _ in 0..QUEUE + 2 {
            archive.push(&sample, Instant::now());
        }
        assert_eq!(archive.rows.len(), QUEUE);
        assert_eq!(archive.command("take/2").as_deref(), Some("gap/124"));
        assert_eq!(archive.command("end").as_deref(), Some("ended-v1"));
        assert_eq!(archive.command("take/2").unwrap(), "[3,124,[]]");
        archive.push(&sample, Instant::now());
        assert_eq!(archive.rows.len(), QUEUE - 1);
    }
}
