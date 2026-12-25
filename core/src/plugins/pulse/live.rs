//! 复用桌面验证过的实时帧解码。保留原始测量时间，缓存温度不能充作新测量。

use serde_json::{Value, json};

pub struct PulseFrame {
    pub measured: Option<(u64, i64)>,
    pub storage: String,
    pub readings: Vec<Value>,
}

type PulseRow<'a> = (&'a str, &'a str, Option<i64>, &'a str, &'a str, Option<&'a str>);

pub fn pulse_frame(detail: &str) -> Option<PulseFrame> {
    let (ordinal, ns, storage, rows): (u64, i64, String, Vec<PulseRow<'_>>) =
        serde_json::from_str(detail).ok()?;
    if ns < 0 || (ordinal == 0 && ns != 0) || (ordinal == 0) != rows.is_empty() {
        return None;
    }
    Some(PulseFrame {
        measured: (ordinal != 0).then_some((ordinal, ns)),
        storage,
        readings: pulse_rows(rows)?,
    })
}

pub fn pulse_readings(detail: &str) -> Option<Vec<Value>> {
    pulse_rows(serde_json::from_str(detail).ok()?)
}

fn pulse_rows(rows: Vec<PulseRow<'_>>) -> Option<Vec<Value>> {
    if rows.len() > 8 { return None; }
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    rows.into_iter()
        .map(|(id, status, value, unit, source, detail)| {
            let expected = match id {
                "cpu.usage.ppm" | "gpu.usage.ppm" => "ppm",
                "memory.total.bytes" | "memory.used.bytes"
                    | "gpu.vram.total.bytes" | "gpu.vram.used.bytes" => "bytes",
                "cpu.temperature.millic" | "sensor.temperature.max.millic" => "millic",
                _ => return None,
            };
            if !seen.insert(id) || unit != expected
                || !matches!(status, "measured" | "cached" | "baseline" | "failed" | "unsupported")
                || value.is_some() != matches!(status, "measured" | "cached")
            {
                return None;
            }
            let mut reading = json!({"id":id, "status":status, "unit":unit, "source":source});
            if status == "cached" {
                // 缓存仅适用于温度。先在整数域转换成毫秒，避免纳秒转 JS 数字丢失精度。
                if !matches!(id, "cpu.temperature.millic" | "sensor.temperature.max.millic")
                    || unit != "millic"
                {
                    return None;
                }
                let ns = detail?.parse::<i64>().ok().filter(|time| *time >= 0)?;
                reading["observedAtMs"] = json!(ns / 1_000_000);
                reading["value"] = json!(value?);
            } else if status == "measured" {
                reading["value"] = json!(value?);
            } else if let Some(reason) = detail {
                reading["reason"] = json!(reason);
            }
            Some(reading)
        })
        .collect()
}
