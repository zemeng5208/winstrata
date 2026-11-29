//! 计划 032（`strata.disk`）的宿主登记、预算传入与总线事件构建。
//!
//! 磁盘与进程 I/O 原始采集运行在独立进程 `winstrata-strata-disk` 中，
//! 宿主仅注入调用者环境字段（`host_pid`、`budget_paused`）并将响应摘要投影为版本 1 协议事件。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, ObjectRef, Record,
    SignedNanos, Source, Version,
};

use super::PluginError;

pub(super) const PLUGIN: &str = "strata.disk";

pub(super) const MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.disk","name":"StrataDisk","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["disk.observe","disk.smart","disk.io","disk.budget"],"#,
    r#""permissions":["event.publish","storage.private","history.read","plugin.call"],"#,
    r#""dependencies":[],"events":["disk.health","disk.io","disk.warning","disk.gap"],"rescue":false}"#,
);

pub(super) fn beside(runtime: &Path) -> Option<PathBuf> {
    super::collector_beside(runtime, "winstrata-strata-disk")
}

pub(super) fn inject_host_context(
    raw: &str,
    host_pid: u32,
    budget_paused: bool,
) -> Result<String, PluginError> {
    let trimmed = raw.trim();
    let mut obj = if trimmed.is_empty() {
        json!({})
    } else {
        let parsed: Value = serde_json::from_str(trimmed)
            .map_err(|_| PluginError::new("invalid_input", "disk payload is not valid JSON"))?;
        if !parsed.is_object() {
            return Err(PluginError::new(
                "invalid_input",
                "disk payload must be a JSON object",
            ));
        }
        parsed
    };
    let map = obj.as_object_mut().expect("object");
    map.insert("host_pid".to_owned(), json!(host_pid));
    map.insert("budget_paused".to_owned(), json!(budget_paused));
    let encoded = serde_json::to_string(&obj)
        .map_err(|_| PluginError::new("invalid_record", "disk payload encoding failed"))?;
    if encoded.len() > 1024 || encoded.chars().any(char::is_control) {
        return Err(PluginError::new(
            "invalid_record",
            "disk payload exceeds plugin frame limit",
        ));
    }
    Ok(encoded)
}

pub(super) fn build_disk_events(
    epoch: &str,
    sequence: &mut u64,
    capability: &str,
    detail: &str,
) -> Result<Vec<Event>, PluginError> {
    let Ok(value) = serde_json::from_str::<Value>(detail) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let lost_delta = value
        .get("budget_lost_delta")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if lost_delta > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(gap_event(epoch, *sequence, GapReason::Lost)?);
    }
    let warnings = value.get("warnings").and_then(Value::as_u64).unwrap_or(0);
    if warnings > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(obs_event(
            epoch,
            *sequence,
            "disk.warning",
            "drive",
            &format!("warnings={warnings}"),
        )?);
    }
    if matches!(capability, "disk.observe" | "disk.smart") {
        let drives = value
            .get("drives")
            .and_then(Value::as_u64)
            .or_else(|| {
                value
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|a| a.len() as u64)
            })
            .unwrap_or(0);
        if drives > 0 {
            *sequence = sequence.saturating_add(1);
            out.push(obs_event(
                epoch,
                *sequence,
                "disk.health",
                "drive",
                &format!("drives={drives}"),
            )?);
        }
    }
    if matches!(capability, "disk.observe" | "disk.io") {
        let procs = value
            .get("processes")
            .and_then(Value::as_u64)
            .or_else(|| value.get("total").and_then(Value::as_u64))
            .unwrap_or(0);
        if procs > 0 {
            *sequence = sequence.saturating_add(1);
            out.push(obs_event(
                epoch,
                *sequence,
                "disk.io",
                "process_io",
                &format!("processes={procs}"),
            )?);
        }
    }
    Ok(out)
}

fn obs_event(
    epoch: &str,
    sequence: u64,
    event_type: &str,
    subject_kind: &str,
    evidence: &str,
) -> Result<Event, PluginError> {
    Ok(Event {
        version: Version::CURRENT,
        source: Source {
            device: id("local-plugin-host")?,
            provider: id(PLUGIN)?,
            epoch: id(epoch)?,
        },
        sequence: Counter::new(sequence)
            .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        time: EventTime {
            unix_ns: SignedNanos::new(super::unix_ns()),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: id(event_type)?,
            subject: Some(ObjectRef {
                kind: id(subject_kind)?,
                id: id(subject_kind)?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: id(evidence)?,
            },
            completeness: Completeness::Complete,
        },
    })
}

fn gap_event(epoch: &str, sequence: u64, reason: GapReason) -> Result<Event, PluginError> {
    Ok(Event {
        version: Version::CURRENT,
        source: Source {
            device: id("local-plugin-host")?,
            provider: id(PLUGIN)?,
            epoch: id(epoch)?,
        },
        sequence: Counter::new(sequence)
            .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        time: EventTime {
            unix_ns: SignedNanos::new(super::unix_ns()),
            precision_ns: None,
        },
        record: Record::Gap {
            reason,
            range: None,
        },
    })
}

fn id(text: &str) -> Result<Id, PluginError> {
    Id::new(text).map_err(|_| PluginError::new("invalid_record", "disk id is invalid"))
}
