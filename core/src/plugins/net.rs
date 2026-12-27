//! 计划 031（`strata.net`）的宿主登记、内存留存协调、抓包提交与导出辅助。
//!
//! 原始报文留在宿主 `PacketLedger` 内存账本中，不经插件标准输入输出帧序列化。
//! 在 `OI-025` 决定之前，未标记原始报文与未标记连接元数据均不落盘；
//! 仅带有效风险标记且策略为 `tagged_only` 的报文会写入 `Hybrid` `captures` 分段，
//! 并支持通过 `net.export` 或 `Core::export_pcapng` 导出标准 `.pcapng` 文件。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, ObjectRef, Record,
    SignedNanos, Source, Version,
};

use super::PluginError;
use crate::hybrid::{CaptureWrite, Confidence, RiskTag as HybridRiskTag};
use crate::network::{DiskPolicy, PersistFailure, RiskTag};

pub(super) const PLUGIN: &str = "strata.net";

pub(super) const MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.net","name":"StrataNet","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["net.observe","net.topology","net.discover","net.policy","net.tag","net.export"],"#,
    r#""permissions":["event.publish","storage.private","history.read","plugin.call"],"#,
    r#""dependencies":[],"events":["net.flow","net.interface","net.topology","net.discovery","net.gap"],"rescue":false}"#,
);

pub(super) fn beside(runtime: &Path) -> Option<PathBuf> {
    super::collector_beside(runtime, "winstrata-strata-net")
}

pub(super) fn packet_class(protocol: &str) -> crate::network::PacketClass {
    if matches!(
        protocol.trim().to_ascii_lowercase().as_str(),
        "tls" | "quic" | "encrypted"
    ) {
        crate::network::PacketClass::Encrypted
    } else {
        crate::network::PacketClass::Plain
    }
}

pub(super) fn build_observe_payload(
    raw: &str,
    host_pid: u32,
    scope_interfaces: &[String],
    budget_paused: bool,
    policy: DiskPolicy,
    cap_bytes: usize,
    staged_count: usize,
    retained_bytes: usize,
    discarded: u64,
) -> Result<String, PluginError> {
    let mut obj = parse_object_or_empty(raw)?;
    let map = obj.as_object_mut().expect("object");
    map.insert("host_pid".to_owned(), json!(host_pid));
    map.insert("budget_paused".to_owned(), json!(budget_paused));
    map.insert(
        "policy".to_owned(),
        json!(match policy {
            DiskPolicy::MemoryOnly => "memory_only",
            DiskPolicy::TaggedOnly => "tagged_only",
        }),
    );
    map.insert("cap_bytes".to_owned(), json!(cap_bytes));
    map.insert("staged_count".to_owned(), json!(staged_count));
    map.insert("retained_bytes".to_owned(), json!(retained_bytes));
    map.insert("discarded".to_owned(), json!(discarded));
    // 接口范围只由宿主提供。允许请求已有范围的非空子集，禁止空数组恢复为全局。
    if map.remove("scope_interfaces").is_some() {
        return Err(PluginError::new("forbidden", "interface scope is host-owned"));
    }
    if !scope_interfaces.is_empty() {
        if let Some(selection) = map.get("interfaces") {
            let valid = selection.as_array().is_some_and(|items| {
                !items.is_empty() && items.iter().all(|item| {
                    item.as_str().is_some_and(|name| {
                        scope_interfaces.iter().any(|allowed| allowed.eq_ignore_ascii_case(name))
                    })
                })
            });
            if !valid {
                return Err(PluginError::new("forbidden", "interface outside collection scope"));
            }
        }
        map.insert("scope_interfaces".to_owned(), json!(scope_interfaces));
    }
    encode_frame_json(&obj, "net.observe payload exceeds plugin frame limit")
}

pub(super) fn topology_request(
    raw: &str,
    host_pid: u32,
    scope: &[String],
    paused: bool,
) -> Result<String, PluginError> {
    let mut query = parse_object_or_empty(raw)?;
    let map = query.as_object_mut().expect("object");
    map.retain(|key, _| matches!(key.as_str(), "view" | "offset" | "limit"));
    map.insert("host_pid".into(), json!(host_pid));
    map.insert("budget_paused".into(), json!(paused));
    map.insert("scope_interfaces".into(), json!(scope));
    encode_frame_json(&query, "net.topology payload exceeds plugin frame limit")
}

pub(super) fn parse_policy_request(
    raw: &str,
    current_cap: usize,
) -> Result<(DiskPolicy, usize, String), PluginError> {
    let obj = parse_object_or_empty(raw)?;
    let mode = obj
        .get("mode")
        .or_else(|| obj.get("policy"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let policy = match mode {
        "memory_only" => DiskPolicy::MemoryOnly,
        "tagged_only" => DiskPolicy::TaggedOnly,
        "all" | "persist" | "persist_all" | "full" => {
            return Err(PluginError::new(
                "policy_rejected",
                "full packet persistence is not permitted",
            ));
        }
        _ => {
            return Err(PluginError::new(
                "invalid_input",
                "net policy mode is not recognized",
            ));
        }
    };
    let cap = match obj
        .get("cap_bytes")
        .or_else(|| obj.get("cap"))
        .and_then(Value::as_u64)
    {
        None => current_cap,
        Some(value) if (256..=16_777_216).contains(&value) => value as usize,
        Some(_) => {
            return Err(PluginError::new(
                "invalid_input",
                "net packet memory cap is outside 256 to 16777216 bytes",
            ));
        }
    };
    let normalized = json!({
        "mode": mode,
        "cap_bytes": cap,
    })
    .to_string();
    Ok((policy, cap, normalized))
}

pub(super) struct ParsedTagCall {
    pub(super) packet_id: u64,
    pub(super) net_tag: Option<RiskTag>,
    pub(super) hybrid_tag: Option<HybridRiskTag>,
    pub(super) frame_payload: String,
}

pub(super) fn parse_tag_request(raw: &str, now_ns: i64) -> Result<ParsedTagCall, PluginError> {
    let obj = parse_object_or_empty(raw)?;
    let packet_id = obj
        .get("packet_id")
        .or_else(|| obj.get("packet"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if packet_id == 0 {
        return Err(PluginError::new("invalid_input", "packet_id is missing"));
    }
    let reason = text(&obj, "reason");
    let source = text(&obj, "source");
    let confidence_raw = text(&obj, "confidence");
    let (net_tag, hybrid_tag) =
        if reason.is_empty() && source.is_empty() && confidence_raw.is_empty() {
            (None, None)
        } else {
            let net = RiskTag {
                reason: reason.to_owned(),
                source: source.to_owned(),
                confidence: confidence_raw.to_owned(),
                time_unix_ns: now_ns,
            };
            let hybrid = build_hybrid_tag(reason, source, confidence_raw, now_ns);
            (Some(net), hybrid)
        };
    let frame_payload = encode_frame_json(
        &json!({
            "packet_id": packet_id,
            "reason": reason,
            "source": source,
            "confidence": confidence_raw,
        }),
        "net.tag payload exceeds plugin frame limit",
    )?;
    Ok(ParsedTagCall {
        packet_id,
        net_tag,
        hybrid_tag,
        frame_payload,
    })
}

pub(super) fn map_persist_failure(failure: PersistFailure) -> PluginError {
    match failure {
        PersistFailure::MemoryOnly => {
            PluginError::new("memory_only", "capture policy is memory_only")
        }
        PersistFailure::Untagged => PluginError::new("untagged", "risk tag is missing"),
        PersistFailure::TagRejected => PluginError::new("tag_rejected", "risk tag was rejected"),
        PersistFailure::UnknownPacket => {
            PluginError::new("unknown_packet", "staged packet id is unknown")
        }
        PersistFailure::Unavailable => {
            PluginError::new("too_late", "staged packet was evicted before tagging")
        }
        PersistFailure::Io(error) => error.into(),
    }
}

pub(super) fn build_capture_write(
    epoch: &str,
    packet_id: u64,
    link_type: u16,
    timestamp_ns: i64,
    bytes: Vec<u8>,
    tag: Option<HybridRiskTag>,
) -> Result<(String, CaptureWrite), PluginError> {
    let tag = tag.ok_or_else(|| PluginError::new("tag_rejected", "risk tag cannot be encoded"))?;
    let short_epoch: String = epoch
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(12)
        .collect();
    let suffix = if short_epoch.is_empty() {
        "host".to_owned()
    } else {
        short_epoch
    };
    let raw_id = format!("net-{suffix}-{packet_id}");
    let id = Id::new(&raw_id).map_err(|e| PluginError::new("invalid_record", e.to_string()))?;
    let write = CaptureWrite {
        id,
        tag: Some(tag),
        link_type,
        timestamp_ns: timestamp_ns.max(0),
        bytes,
    };
    Ok((raw_id, write))
}

pub(super) struct ParsedExportCall {
    pub(super) ids: Vec<Id>,
    pub(super) path: PathBuf,
    pub(super) frame_payload: String,
}

pub(super) fn parse_export_request(raw: &str) -> Result<ParsedExportCall, PluginError> {
    let obj = parse_object_or_empty(raw)?;
    let path_str = obj
        .get("path")
        .or_else(|| obj.get("destination"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if path_str.is_empty() {
        return Err(PluginError::new(
            "invalid_input",
            "export destination path is missing",
        ));
    }
    let mut ids = Vec::new();
    if let Some(array) = obj.get("ids").and_then(Value::as_array) {
        for item in array {
            let raw_id = item
                .as_str()
                .ok_or_else(|| PluginError::new("invalid_input", "capture id must be a string"))?;
            ids.push(
                Id::new(raw_id)
                    .map_err(|_| PluginError::new("invalid_input", "capture id is invalid"))?,
            );
        }
    }
    let frame_payload = json!({
        "action": "authorize_export",
        "count": ids.len(),
    })
    .to_string();
    Ok(ParsedExportCall {
        ids,
        path: PathBuf::from(path_str),
        frame_payload,
    })
}

pub(super) fn build_observe_events(
    epoch: &str,
    sequence: &mut u64,
    detail: &str,
) -> Result<Vec<Event>, PluginError> {
    let Ok(value) = serde_json::from_str::<Value>(detail) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let ifaces = value.get("interfaces").and_then(Value::as_u64).unwrap_or(0);
    let flows = value.get("flows").and_then(Value::as_u64).unwrap_or(0);
    let filtered = value.get("filtered").and_then(Value::as_u64).unwrap_or(0);
    let budget_lost = value
        .get("budget_lost")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let unselected = value.get("unselected").and_then(Value::as_u64).unwrap_or(0);
    if ifaces > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(obs_event(
            epoch,
            *sequence,
            "net.interface",
            "interface",
            &format!("count={ifaces}"),
        )?);
    }
    if flows > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(obs_event(
            epoch,
            *sequence,
            "net.flow",
            "flow",
            &format!("count={flows}"),
        )?);
    }
    if filtered > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(gap_event(epoch, *sequence, GapReason::Filtered)?);
    }
    if budget_lost > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(gap_event(epoch, *sequence, GapReason::Lost)?);
    }
    if unselected > 0 {
        *sequence = sequence.saturating_add(1);
        out.push(partial_obs_event(
            epoch,
            *sequence,
            "net.gap",
            "interface",
            &format!("count={unselected}"),
            "unselected_interface",
        )?);
    }
    Ok(out)
}

pub(super) fn build_simple_event(
    epoch: &str,
    sequence: u64,
    event_type: &str,
    subject_id: &str,
    evidence: &str,
) -> Result<Event, PluginError> {
    obs_event(epoch, sequence, event_type, subject_id, evidence)
}

pub(super) fn tag_bus_event(
    epoch: &str,
    sequence: u64,
    event_type: &str,
    packet_id: u64,
    code: &str,
) -> Result<Event, PluginError> {
    Ok(Event {
        version: Version::CURRENT,
        source: Source {
            device: id("local-plugin-host")?,
            provider: id(super::tag::PLUGIN)?,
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
                kind: id("packet")?,
                id: id(&format!("packet-{packet_id}"))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: id(code)?,
            },
            completeness: Completeness::Complete,
        },
    })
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
                id: id(PLUGIN)?,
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

fn partial_obs_event(
    epoch: &str,
    sequence: u64,
    event_type: &str,
    subject_kind: &str,
    evidence: &str,
    partial_reason: &str,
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
                id: id(PLUGIN)?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: id(evidence)?,
            },
            completeness: Completeness::Partial {
                reason: id(partial_reason)?,
            },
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

fn build_hybrid_tag(
    reason: &str,
    source: &str,
    confidence_raw: &str,
    now_ns: i64,
) -> Option<HybridRiskTag> {
    let reason = Id::new(reason).ok()?;
    let source = Id::new(source).ok()?;
    let confidence = match confidence_raw.trim().to_ascii_lowercase().as_str() {
        "stated" | "high" | "observed" => Confidence::Stated,
        "inferred" | "medium" => Confidence::Inferred,
        "unknown" | "low" => Confidence::Unknown,
        _ => return None,
    };
    Some(HybridRiskTag {
        source,
        reason,
        unix_ns: now_ns,
        confidence,
    })
}

fn parse_object_or_empty(raw: &str) -> Result<Value, PluginError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|_| PluginError::new("invalid_input", "net payload is not valid JSON"))?;
    if !value.is_object() {
        return Err(PluginError::new(
            "invalid_input",
            "net payload must be a JSON object",
        ));
    }
    Ok(value)
}

fn encode_frame_json(value: &Value, err_msg: &'static str) -> Result<String, PluginError> {
    let text =
        serde_json::to_string(value).map_err(|_| PluginError::new("invalid_record", err_msg))?;
    if text.len() > 1024 || text.chars().any(char::is_control) {
        return Err(PluginError::new("invalid_record", err_msg));
    }
    Ok(text)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn id(raw: &str) -> Result<Id, PluginError> {
    Id::new(raw).map_err(|e| PluginError::new("invalid_record", e.to_string()))
}
