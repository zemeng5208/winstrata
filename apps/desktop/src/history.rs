//! 官方检索页只借用当前的 Core 会话。快照不授予读取权限，桥接不解释事件游标。

use std::io::{self, ErrorKind};

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_core::{Core, HistoryEvents, HistoryStep, SearchQuery, StorageState};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    command: String,
    request: Request,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Open {
        text: String,
        kind: Option<String>,
        source: Option<String>,
        #[serde(default, deserialize_with = "nanos")]
        min_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "nanos")]
        max_unix_ns: Option<i64>,
        limit: usize,
    },
    Pulse {
        pending_pid: Option<u32>,
        series: String,
        #[serde(default, deserialize_with = "nanos")]
        min_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "nanos")]
        max_unix_ns: Option<i64>,
        limit: usize,
    },
    PulsePage {
        pending_pid: Option<u32>,
        snapshot: String,
        step: HistoryStep,
    },
    Page {
        snapshot: String,
        step: HistoryStep,
    },
    Detail {
        snapshot: String,
        id: String,
    },
    Events {
        snapshot: String,
        id: String,
        step: HistoryStep,
    },
    Gaps {
        snapshot: String,
        step: HistoryStep,
    },
    Close {
        snapshot: String,
    },
}

fn valid_text(text: &str, max: usize) -> bool {
    text.len() <= max && !text.chars().any(char::is_control)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && valid_text(id, 256)
}

fn valid_step(step: &HistoryStep) -> bool {
    match step {
        HistoryStep::First | HistoryStep::Last => true,
        HistoryStep::Next(edge) | HistoryStep::Previous(edge) => valid_id(edge),
    }
}

fn nanos<'de, D: serde::Deserializer<'de>>(raw: D) -> Result<Option<i64>, D::Error> {
    use serde::de::Error;

    let Some(value) = Option::<String>::deserialize(raw)? else {
        return Ok(None);
    };
    let ns = value.parse::<i64>().map_err(Error::custom)?;
    if ns.to_string() != value {
        return Err(Error::custom("expected canonical decimal nanoseconds"));
    }
    Ok(Some(ns))
}

// 关联已由 Core 验证。这个页面不需要事件里的用户和进程标识。
fn pulse_page(page: winstrata_core::PulseHistoryPage) -> Value {
    // JavaScript 的 Number 不能逐位表示纳秒或大的计数器。
    let points: Vec<_> = page
        .points
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let mut value = json!({"unix_ns":p.unix_ns.to_string(),"value":p.value.to_string()});
            if page.pending_count.is_some() {
                value["pending"] = json!(page.pending[index]);
            }
            value
        })
        .collect();
    let mut result = json!({
        "series": page.series, "snapshot": page.snapshot, "commit": page.commit.to_string(),
        "previous": page.previous, "next": page.next, "points": points
    });
    if let Some(count) = page.pending_count {
        result["tail"] = json!({"count":count, "gap":page.gap, "blocked":page.blocked});
    }
    result
}

fn event_page(events: HistoryEvents) -> io::Result<Value> {
    let mut value = serde_json::to_value(events)?;
    if let Some(rows) = value.get_mut("events").and_then(Value::as_array_mut) {
        for row in rows {
            if let Some(record) = row.get_mut("record").and_then(Value::as_object_mut) {
                record.remove("user");
                record.remove("process");
            }
        }
    }
    Ok(value)
}

impl Request {
    fn valid(&self) -> bool {
        let snapshot = match self {
            Self::Open {
                text,
                kind,
                source,
                min_unix_ns,
                max_unix_ns,
                limit,
            } => {
                return valid_text(text, 128)
                    && kind.as_deref().is_none_or(valid_id)
                    && source.as_deref().is_none_or(valid_id)
                    && (1..=50).contains(limit)
                    && min_unix_ns.zip(*max_unix_ns).is_none_or(|(a, b)| a <= b);
            }
            Self::Pulse {
                series,
                min_unix_ns,
                max_unix_ns,
                limit,
                ..
            } => {
                return valid_id(series)
                    && (1..=50).contains(limit)
                    && min_unix_ns.zip(*max_unix_ns).is_none_or(|(a, b)| a <= b);
            }
            Self::Page { snapshot, step }
            | Self::PulsePage { snapshot, step, .. }
            | Self::Gaps { snapshot, step }
                if valid_step(step) =>
            {
                snapshot
            }
            Self::Detail { snapshot, id } if valid_id(id) => snapshot,
            Self::Events { snapshot, id, step } if valid_id(id) && valid_step(step) => snapshot,
            Self::Close { snapshot } => snapshot,
            _ => return false,
        };
        snapshot.len() == 32 && snapshot.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn run(self, core: &mut Core, host: Option<&mut winstrata_core::PluginHost>) -> io::Result<Value> {
        let missing = || io::Error::new(ErrorKind::InvalidInput, "Pulse view expired");
        let reply = match self {
            Self::Open {
                text,
                kind,
                source,
                min_unix_ns,
                max_unix_ns,
                limit,
            } => {
                let query = SearchQuery {
                    text,
                    kinds: kind.into_iter().collect(),
                    sources: source.into_iter().collect(),
                    min_unix_ns,
                    max_unix_ns,
                    limit,
                };
                serde_json::to_value(core.open_history(query)?)?
            }
            Self::Pulse { pending_pid, series, min_unix_ns, max_unix_ns, limit } => {
                pulse_page(match pending_pid {
                    Some(pid) => core.open_monitored_pulse_history(
                        host.ok_or_else(missing)?, pid, &series, min_unix_ns, max_unix_ns, limit,
                    )?,
                    None => core.open_pulse_history(&series, min_unix_ns, max_unix_ns, limit)?,
                })
            }
            Self::PulsePage { pending_pid, snapshot, step } => {
                pulse_page(match pending_pid {
                    Some(pid) => core.monitored_pulse_history_page(host.ok_or_else(missing)?, pid, &snapshot, step)?,
                    None => core.pulse_history_page(&snapshot, step)?,
                })
            }
            Self::Page { snapshot, step } => {
                serde_json::to_value(core.history_page(&snapshot, step)?)?
            }
            Self::Detail { snapshot, id } => {
                let detail = core.history_detail(&snapshot, &id)?;
                let profile = detail.profile;
                // 仅返回一份保留十进制时间和序号的事件页。属性中可能含有超过 JS 安全整数的值。
                json!({
                    "profile": {
                        "id": profile.id, "kind": profile.kind, "label": profile.label,
                        "attributes": serde_json::to_string_pretty(&profile.attributes)?,
                        "ambiguous_device": profile.ambiguous_device,
                        "provenance": profile.provenance, "missing_sources": profile.missing_sources,
                    },
                    "graph": detail.graph,
                    "history": event_page(detail.history)?,
                })
            }
            Self::Events { snapshot, id, step } => {
                event_page(core.history_events(&snapshot, &id, step)?)?
            }
            Self::Gaps { snapshot, step } => event_page(core.history_gaps(&snapshot, step)?)?,
            Self::Close { snapshot } => {
                let closed = match host {
                    Some(host) => core.release_pulse_view(host, &snapshot),
                    None => core.close_history(&snapshot),
                };
                json!({"closed": closed})
            }
        };
        Ok(reply)
    }
}

pub(super) fn respond(
    slot: Option<&mut Core>,
    host: Option<&mut winstrata_core::PluginHost>,
    body: &[u8],
) -> Option<Value> {
    let Command { command, request } = serde_json::from_slice(body).ok()?;
    if command != "history-v1" || !request.valid() {
        return None;
    }
    let failed = |code: &str| json!({"ok": false, "code": code});
    let Some(core) = slot else {
        return Some(failed("unavailable"));
    };
    if !matches!(request, Request::Close { .. }) {
        if !matches!(core.storage_state(), StorageState::Ready) {
            return Some(failed("unavailable"));
        }
        match core.protection() {
            Ok(state) if state.locked => return Some(failed("locked")),
            Err(_) => return Some(failed("unavailable")),
            Ok(_) => {}
        }
    }
    Some(match request.run(core, host) {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(err) => failed(match err.kind() {
            ErrorKind::PermissionDenied if core.protection().is_ok_and(|p| p.locked) => "locked",
            ErrorKind::PermissionDenied => "permission_denied",
            ErrorKind::InvalidInput => "expired",
            ErrorKind::NotFound => "missing",
            ErrorKind::WouldBlock => "busy",
            _ => "unavailable",
        }),
    })
}

#[test]
fn event_page_preserves_evidence_and_exact_values_without_process_or_user_identity() {
    let row = serde_json::from_value(json!({
        "version": {"major": 1, "minor": 0},
        "source": {"device": "host", "provider": "files", "epoch": "run"},
        "sequence": "9007199254740993",
        "time": {"unix_ns": "-9223372036854775808", "precision_ns": "100"},
        "record": {
            "kind": "observation", "event_type": "file.changed",
            "subject": {"kind": "file", "id": "entry"},
            "user": "private-user",
            "process": {"boot": "private-boot", "pid": 100, "started_unix_ns": "-40"},
            "attribution": {"kind": "observed", "evidence": "proof"},
            "completeness": {"kind": "partial", "reason": "interrupted"}
        }
    }))
    .unwrap();
    let page = event_page(HistoryEvents {
        events: vec![row],
        previous: None,
        next: None,
    })
    .unwrap();
    let event = &page["events"][0];
    assert_eq!(event["sequence"], "9007199254740993");
    assert_eq!(event["time"]["unix_ns"], "-9223372036854775808");
    assert_eq!(event["time"]["precision_ns"], "100");
    assert_eq!(event["record"]["attribution"]["evidence"], "proof");
    assert_eq!(event["record"]["completeness"]["reason"], "interrupted");
    assert!(event["record"].get("user").is_none());
    assert!(event["record"].get("process").is_none());
}
