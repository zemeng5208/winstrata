//! 一次聚合 Disk 只读快照、Pulse 实时帧与 Core 只读存储阶梯。
//! 不枚举进程、不写盘、不消费推迟标记，也不向页面暴露提案标识或日志文件名。

use std::collections::HashSet;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::{PULSE_PLUGIN, PluginError, PluginHost, Subscription, check_time, denied, disk_plugin, invalid};
use crate::plugins::{pulse_frame, unix_ns};

const WARN_CODES: [&str; 7] = [
    "winstrata_logical_high",
    "drive_critical",
    "drive_warning",
    "smart_predict_failure",
    "wear_high",
    "temp_high",
    "volume_free_low",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskPreview {
    pub source_pid: u32,
    pub pulse_pid: u32,
    pub requests: usize,
    pub disk_sequence: String,
    pub disk_sampled_ns: String,
    pub pulse_sequence: String,
    pub pulse_sampled_ns: String,
    pub checked_ns: String,
    pub pulse: DiskPulseSummary,
    pub disk: DiskSummary,
    pub storage: DiskStorageSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskPulseSummary {
    pub storage: String,
    pub measured: usize,
    pub cached: usize,
    pub unavailable: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSummary {
    pub drives: usize,
    pub volumes: usize,
    pub vol_total_bytes: String,
    pub vol_free_bytes: String,
    pub smart_cached: bool,
    pub ws_logical_bytes: String,
    pub hybrid_bytes: String,
    pub vault_locked: bool,
    pub os_write: DiskMetricState,
    pub smart_write: DiskMetricState,
    pub max_temp_c: Option<i16>,
    pub max_wear_pct: Option<u8>,
    pub warn_codes: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMetricState {
    pub state: String,
    pub value: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskStorageSummary {
    pub capture_usage_bytes: String,
    pub capture_armed_bytes: String,
    pub capture_pending: bool,
    pub logs_usage_bytes: String,
    pub logs_armed_bytes: String,
    pub logs_pending: bool,
    pub pending: bool,
    pub has_proposal: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiskPreview {
    seq: String,
    ns: String,
    drives: usize,
    volumes: usize,
    vol_total: String,
    vol_free: String,
    smart_cached: bool,
    ws_logical_w: String,
    hybrid_b: String,
    vault_locked: bool,
    os_w: RawMetricSum,
    smart_w: RawMetricSum,
    max_temp_c: Option<i16>,
    max_wear_pct: Option<u8>,
    warn_codes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMetricSum {
    s: String,
    v: Option<String>,
}

fn parse_u64(text: &str) -> Result<u64, PluginError> {
    let value = text.parse::<u64>().map_err(|_| invalid())?;
    if value.to_string() != text {
        return Err(invalid());
    }
    Ok(value)
}

fn parse_i64_nonneg(text: &str) -> Result<i64, PluginError> {
    let value = text.parse::<i64>().map_err(|_| invalid())?;
    if value < 0 || value.to_string() != text {
        return Err(invalid());
    }
    Ok(value)
}

fn parse_metric(raw: RawMetricSum, allow_cached: bool) -> Result<DiskMetricState, PluginError> {
    match raw.s.as_str() {
        "ok" => {
            let value = raw.v.ok_or_else(invalid)?;
            parse_u64(&value)?;
            Ok(DiskMetricState {
                state: raw.s,
                value: Some(value),
            })
        }
        "cached" if allow_cached => {
            let value = raw.v.ok_or_else(invalid)?;
            parse_u64(&value)?;
            Ok(DiskMetricState {
                state: raw.s,
                value: Some(value),
            })
        }
        "inaccessible" | "unsupported" => {
            if raw.v.is_some() {
                return Err(invalid());
            }
            Ok(DiskMetricState {
                state: raw.s,
                value: None,
            })
        }
        _ => Err(invalid()),
    }
}

fn parse_disk_preview(raw: &str) -> Result<(String, String, DiskSummary), PluginError> {
    let parsed: RawDiskPreview = serde_json::from_str(raw).map_err(|_| invalid())?;
    if parse_u64(&parsed.seq)? == 0 {
        return Err(invalid());
    }
    parse_i64_nonneg(&parsed.ns)?;
    if parsed.drives > 64 || parsed.volumes > 64 {
        return Err(invalid());
    }
    let vol_total = parse_u64(&parsed.vol_total)?;
    let vol_free = parse_u64(&parsed.vol_free)?;
    if vol_free > vol_total {
        return Err(invalid());
    }
    parse_u64(&parsed.ws_logical_w)?;
    parse_u64(&parsed.hybrid_b)?;

    let os_write = parse_metric(parsed.os_w, false)?;
    let smart_write = parse_metric(parsed.smart_w, parsed.smart_cached)?;

    if parsed
        .max_temp_c
        .is_some_and(|temp| !(-100..=300).contains(&temp))
    {
        return Err(invalid());
    }
    if parsed.max_wear_pct.is_some_and(|wear| wear > 100) {
        return Err(invalid());
    }
    if parsed.warn_codes.len() > WARN_CODES.len() {
        return Err(invalid());
    }
    let mut seen = HashSet::with_capacity(parsed.warn_codes.len());
    for code in &parsed.warn_codes {
        if !WARN_CODES.contains(&code.as_str()) || !seen.insert(code.as_str()) {
            return Err(invalid());
        }
    }

    Ok((
        parsed.seq,
        parsed.ns,
        DiskSummary {
            drives: parsed.drives,
            volumes: parsed.volumes,
            vol_total_bytes: parsed.vol_total,
            vol_free_bytes: parsed.vol_free,
            smart_cached: parsed.smart_cached,
            ws_logical_bytes: parsed.ws_logical_w,
            hybrid_bytes: parsed.hybrid_b,
            vault_locked: parsed.vault_locked,
            os_write,
            smart_write,
            max_temp_c: parsed.max_temp_c,
            max_wear_pct: parsed.max_wear_pct,
            warn_codes: parsed.warn_codes,
        },
    ))
}

fn parse_pulse_summary(detail: &str) -> Result<(u64, i64, DiskPulseSummary), PluginError> {
    let frame = pulse_frame(detail).ok_or_else(invalid)?;
    let (sequence, sampled_ns) = frame
        .measured
        .ok_or_else(|| PluginError::new("unavailable", "no identified Pulse sample yet"))?;
    let measured = frame
        .readings
        .iter()
        .filter(|row| row["status"] == "measured")
        .count();
    let cached = frame
        .readings
        .iter()
        .filter(|row| row["status"] == "cached")
        .count();
    if cached > 2 || measured + cached > 8 {
        return Err(invalid());
    }
    let storage = match frame.storage.as_str() {
        value @ ("pending" | "saved" | "live_only" | "failed" | "gap") => value.to_owned(),
        _ => "unknown".to_owned(),
    };
    Ok((
        sequence,
        sampled_ns,
        DiskPulseSummary {
            storage,
            measured,
            cached,
            unavailable: 8 - measured - cached,
        },
    ))
}

impl PluginHost {
    pub(super) fn disk_access(&mut self, ids: [u32; 2]) -> Result<Subscription, PluginError> {
        self.trust_access(false)?;
        self.reap_activity_providers()?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !self.trust_storage.host_restricted
            || !saved.complete
            || scope != self.collection_scope
            || scope != saved.scope
        {
            return Err(denied());
        }
        let mut paused = self.budget_paused;
        for (id, pid) in [disk_plugin::PLUGIN, PULSE_PLUGIN].into_iter().zip(ids) {
            let current = self.monitor_candidate(id)?;
            if !current.enabled
                || !saved.opted_in.iter().any(|v| v == id)
                || current.pid != Some(pid)
            {
                return Err(denied());
            }
            if current.phase == "paused" {
                paused = true;
            } else if current.phase != "running" {
                return Err(denied());
            }
        }
        if paused {
            return Err(PluginError::new("paused", "disk preview is paused"));
        }
        Ok(Subscription {
            source_pid: ids[0],
            consumer_pid: ids[1],
            graph_generation: 0,
            scope,
        })
    }

    pub(super) fn preview_disk(
        &mut self,
        ids: [u32; 2],
        requests: usize,
        started: Instant,
    ) -> Result<DiskPreview, PluginError> {
        check_time(started)?;
        let pulse_raw = self.invoke_raw(PULSE_PLUGIN, "pulse.observe", "live-v1")?;
        let (pulse_sequence, pulse_sampled_ns, pulse) = parse_pulse_summary(&pulse_raw)?;
        check_time(started)?;
        // 直接走 invoke_raw 绕过 disk_call，不触发 EventBus 发布也不递增 live.sequence。
        let disk_raw = self.invoke_raw(disk_plugin::PLUGIN, "disk.observe", "preview-v1")?;
        let (disk_sequence, disk_sampled_ns, disk) = parse_disk_preview(&disk_raw)?;
        check_time(started)?;
        let storage_raw = crate::storage_policy::preview(&self.trust_storage.user)?;
        if storage_raw.capture_armed_bytes == 0 || storage_raw.logs_armed_bytes == 0 {
            return Err(invalid());
        }
        let checked = unix_ns();
        if checked < 0 {
            return Err(invalid());
        }
        let storage = DiskStorageSummary {
            capture_usage_bytes: storage_raw.capture_usage_bytes.to_string(),
            capture_armed_bytes: storage_raw.capture_armed_bytes.to_string(),
            capture_pending: storage_raw.capture_pending,
            logs_usage_bytes: storage_raw.logs_usage_bytes.to_string(),
            logs_armed_bytes: storage_raw.logs_armed_bytes.to_string(),
            logs_pending: storage_raw.logs_pending,
            pending: storage_raw.pending,
            has_proposal: storage_raw.has_proposal,
        };
        Ok(DiskPreview {
            source_pid: ids[0],
            pulse_pid: ids[1],
            requests,
            disk_sequence,
            disk_sampled_ns,
            pulse_sequence: pulse_sequence.to_string(),
            pulse_sampled_ns: pulse_sampled_ns.to_string(),
            checked_ns: checked.to_string(),
            pulse,
            disk,
            storage,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_disk_json() -> serde_json::Value {
        json!({
            "seq": "3",
            "ns": "1700000000000000001",
            "drives": 2,
            "volumes": 3,
            "vol_total": "1000000",
            "vol_free": "400000",
            "smart_cached": true,
            "ws_logical_w": "8192",
            "hybrid_b": "4096",
            "vault_locked": false,
            "os_w": {"s": "ok", "v": "12345"},
            "smart_w": {"s": "cached", "v": "67890"},
            "max_temp_c": 42,
            "max_wear_pct": 12,
            "warn_codes": ["temp_high", "volume_free_low"]
        })
    }

    #[test]
    fn parse_disk_preview_accepts_valid_and_rejects_fabricated_or_unknown_fields() {
        let base = valid_disk_json();
        let (seq, ns, summary) = parse_disk_preview(&base.to_string()).unwrap();
        assert_eq!(seq, "3");
        assert_eq!(ns, "1700000000000000001");
        assert_eq!(summary.drives, 2);
        assert_eq!(summary.volumes, 3);
        assert_eq!(summary.os_write.state, "ok");
        assert_eq!(summary.os_write.value.as_deref(), Some("12345"));
        assert_eq!(summary.smart_write.state, "cached");
        assert_eq!(summary.smart_write.value.as_deref(), Some("67890"));
        assert_eq!(summary.max_temp_c, Some(42));
        assert_eq!(summary.max_wear_pct, Some(12));

        let mut absent = valid_disk_json();
        absent["os_w"] = json!({"s": "inaccessible", "v": null});
        absent["smart_w"] = json!({"s": "unsupported", "v": null});
        absent["max_temp_c"] = json!(null);
        absent["max_wear_pct"] = json!(null);
        absent["warn_codes"] = json!([]);
        let (_, _, s) = parse_disk_preview(&absent.to_string()).unwrap();
        assert_eq!(s.os_write.value, None);
        assert_eq!(s.smart_write.value, None);

        // 绝不接受缺失/无权限伪造为 0、未知字段、超界或非法缓存状态。
        let cases: Vec<serde_json::Value> = vec![
            { let mut v = valid_disk_json(); v["os_w"] = json!({"s": "inaccessible", "v": "0"}); v },
            { let mut v = valid_disk_json(); v["smart_w"] = json!({"s": "unsupported", "v": "0"}); v },
            { let mut v = valid_disk_json(); v["os_w"] = json!({"s": "ok", "v": null}); v },
            { let mut v = valid_disk_json(); v["os_w"] = json!({"s": "cached", "v": "1"}); v },
            { let mut v = valid_disk_json(); v["smart_cached"] = json!(false); v },
            { let mut v = valid_disk_json(); v["os_w"] = json!({"s": "inaccessible", "v": null, "os_err": 5}); v },
            { let mut v = valid_disk_json(); v["extra"] = json!(1); v },
            { let mut v = valid_disk_json(); v["seq"] = json!("0"); v },
            { let mut v = valid_disk_json(); v["seq"] = json!("01"); v },
            { let mut v = valid_disk_json(); v["ns"] = json!("-1"); v },
            { let mut v = valid_disk_json(); v["vol_free"] = json!("1000001"); v },
            { let mut v = valid_disk_json(); v["drives"] = json!(65); v },
            { let mut v = valid_disk_json(); v["volumes"] = json!(65); v },
            { let mut v = valid_disk_json(); v["max_temp_c"] = json!(301); v },
            { let mut v = valid_disk_json(); v["max_wear_pct"] = json!(101); v },
            { let mut v = valid_disk_json(); v["warn_codes"] = json!(["unknown_code"]); v },
            { let mut v = valid_disk_json(); v["warn_codes"] = json!(["temp_high", "temp_high"]); v },
        ];
        for bad in cases {
            assert!(parse_disk_preview(&bad.to_string()).is_err(), "should reject: {bad}");
        }
    }

    #[test]
    fn parse_pulse_summary_keeps_cached_temperatures_out_of_measured() {
        let raw = r#"[9,1700000000000000005,"live_only",[["cpu.usage.ppm","measured",250,"ppm","cpu",null],["memory.total.bytes","measured",40,"bytes","memory",null],["cpu.temperature.millic","cached",42000,"millic","sensor","42"]]]"#;
        let (seq, ns, summary) = parse_pulse_summary(raw).unwrap();
        assert_eq!(seq, 9);
        assert_eq!(ns, 1_700_000_000_000_000_005);
        assert_eq!(summary.storage, "live_only");
        assert_eq!(summary.measured, 2);
        assert_eq!(summary.cached, 1);
        assert_eq!(summary.unavailable, 5);

        let err = parse_pulse_summary(r#"[0,0,"pending",[]]"#).unwrap_err();
        assert_eq!(err.code(), "unavailable");
    }

    #[test]
    fn public_disk_call_rejects_preview_v1_payload() {
        let err = disk_plugin::inject_host_context("preview-v1", 1234, false).unwrap_err();
        assert_eq!(err.code(), "invalid_input");
    }
}
