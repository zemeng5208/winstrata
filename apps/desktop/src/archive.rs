//! `archive-v1` 桌面桥接命令：按应用归档档案、共享文件双向关系与固定保护预览。
//!
//! 严格校验请求结构（`#[serde(deny_unknown_fields)]`）、规范有符号 `i64` 纳秒十进制串与安全非负整数；
//! 空工作区返回 `unavailable` 且零落盘/零 `plugins/`；保险库锁定一律返回 `locked`。

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_core::{
    AppDetailQuery, AppsListQuery, ArchiveError, Core, FileRelationsQuery, MAX_NOTE_BYTES,
    MAX_PIN_DEPTH, MAX_RELATION_KINDS, MAX_SAFE_INTEGER, PinCreateRequest, PinPreviewRequest,
    PinReleaseRequest, RecordStatus, SharedFilesQuery, StorageState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    command: String,
    request: Request,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    AppsList {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        confidence: Option<String>,
        #[serde(default)]
        status: Option<RecordStatus>,
        #[serde(default, deserialize_with = "opt_nanos")]
        min_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "opt_nanos")]
        max_unix_ns: Option<i64>,
        #[serde(default)]
        cursor: Option<String>,
        limit: usize,
    },
    AppDetail {
        app_id: String,
        #[serde(default)]
        sessions_cursor: Option<String>,
        sessions_limit: usize,
        facts_limit: usize,
    },
    SharedFiles {
        #[serde(default)]
        text: Option<String>,
        shared_only: bool,
        include_deleted: bool,
        #[serde(default)]
        cursor: Option<String>,
        limit: usize,
    },
    FileRelations {
        file_obj_id: String,
        #[serde(default)]
        direction: Option<String>,
        #[serde(default)]
        verb: Option<String>,
        include_stale: bool,
        #[serde(default)]
        cursor: Option<String>,
        limit: usize,
    },
    PinList {},
    PinPreview {
        root_id: String,
        depth: u8,
        relation_kinds: Vec<String>,
        #[serde(default, deserialize_with = "opt_nanos")]
        min_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "opt_nanos")]
        max_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "opt_nanos")]
        expires_at_ns: Option<i64>,
    },
    PinCreate {
        expected_revision: u64,
        preview_hash: String,
        root_id: String,
        depth: u8,
        relation_kinds: Vec<String>,
        #[serde(default, deserialize_with = "opt_nanos")]
        min_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "opt_nanos")]
        max_unix_ns: Option<i64>,
        #[serde(default, deserialize_with = "opt_nanos")]
        expires_at_ns: Option<i64>,
        #[serde(default)]
        note: Option<String>,
    },
    PinRelease {
        expected_revision: u64,
        pin_id: String,
    },
    PinInspect {
        record_id: String,
    },
}

fn opt_nanos<'de, D: serde::Deserializer<'de>>(raw: D) -> Result<Option<i64>, D::Error> {
    use serde::de::Error;

    let Some(value) = Option::<String>::deserialize(raw)? else {
        return Ok(None);
    };
    let ns = value.parse::<i64>().map_err(Error::custom)?;
    if ns.to_string() != value {
        return Err(Error::custom("expected canonical signed i64 decimal string"));
    }
    Ok(Some(ns))
}

fn valid_text(text: &str, max_bytes: usize) -> bool {
    text.len() <= max_bytes && !text.chars().any(char::is_control)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && valid_text(id, 256)
}

fn valid_cursor(cursor: &str) -> bool {
    !cursor.is_empty() && cursor.trim() == cursor && valid_text(cursor, 256)
}

fn valid_hex16(raw: &str) -> bool {
    raw.len() == 16
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn valid_relation_kinds(kinds: &[String]) -> bool {
    if kinds.len() > MAX_RELATION_KINDS {
        return false;
    }
    for (idx, kind) in kinds.iter().enumerate() {
        if kind.is_empty() || kind.trim() != kind || !valid_text(kind, 32) {
            return false;
        }
        if kinds[..idx].iter().any(|prev| prev == kind) {
            return false;
        }
    }
    true
}

impl Request {
    fn valid(&self) -> bool {
        match self {
            Self::AppsList {
                text,
                confidence,
                min_unix_ns,
                max_unix_ns,
                cursor,
                limit,
                ..
            } => {
                (1..=50).contains(limit)
                    && text.as_deref().is_none_or(|t| valid_text(t, 128))
                    && confidence
                        .as_deref()
                        .is_none_or(|c| matches!(c, "observed" | "inferred" | "unknown"))
                    && cursor.as_deref().is_none_or(valid_cursor)
                    && min_unix_ns.zip(*max_unix_ns).is_none_or(|(a, b)| a <= b)
            }
            Self::AppDetail {
                app_id,
                sessions_cursor,
                sessions_limit,
                facts_limit,
            } => {
                valid_id(app_id)
                    && sessions_cursor.as_deref().is_none_or(valid_cursor)
                    && (1..=50).contains(sessions_limit)
                    && (1..=50).contains(facts_limit)
            }
            Self::SharedFiles {
                text,
                cursor,
                limit,
                ..
            } => {
                (1..=50).contains(limit)
                    && text.as_deref().is_none_or(|t| valid_text(t, 128))
                    && cursor.as_deref().is_none_or(valid_cursor)
            }
            Self::FileRelations {
                file_obj_id,
                direction,
                verb,
                cursor,
                limit,
                ..
            } => {
                valid_id(file_obj_id)
                    && direction
                        .as_deref()
                        .is_none_or(|d| matches!(d, "both" | "in" | "out"))
                    && verb.as_deref().is_none_or(|v| {
                        matches!(
                            v,
                            "creates_file"
                                | "uses_shared_file"
                                | "modifies_file"
                                | "deletes_file"
                        )
                    })
                    && cursor.as_deref().is_none_or(valid_cursor)
                    && (1..=50).contains(limit)
            }
            Self::PinList {} => true,
            Self::PinPreview {
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                ..
            } => {
                valid_id(root_id)
                    && *depth <= MAX_PIN_DEPTH
                    && valid_relation_kinds(relation_kinds)
                    && min_unix_ns.zip(*max_unix_ns).is_none_or(|(a, b)| a <= b)
            }
            Self::PinCreate {
                expected_revision,
                preview_hash,
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                note,
                ..
            } => {
                *expected_revision <= MAX_SAFE_INTEGER
                    && valid_hex16(preview_hash)
                    && valid_id(root_id)
                    && *depth <= MAX_PIN_DEPTH
                    && valid_relation_kinds(relation_kinds)
                    && min_unix_ns.zip(*max_unix_ns).is_none_or(|(a, b)| a <= b)
                    && note.as_deref().is_none_or(|n| valid_text(n, MAX_NOTE_BYTES))
            }
            Self::PinRelease {
                expected_revision,
                pin_id,
            } => {
                *expected_revision <= MAX_SAFE_INTEGER
                    && !pin_id.is_empty()
                    && pin_id.trim() == pin_id
                    && valid_text(pin_id, 64)
            }
            Self::PinInspect { record_id } => valid_id(record_id),
        }
    }

    fn run(self, core: &mut Core) -> Result<Value, ArchiveError> {
        let value = match self {
            Self::AppsList {
                text,
                confidence,
                status,
                min_unix_ns,
                max_unix_ns,
                cursor,
                limit,
            } => serde_json::to_value(core.archive_apps_list(&AppsListQuery {
                text,
                confidence,
                status,
                min_unix_ns,
                max_unix_ns,
                cursor,
                limit,
            })?),
            Self::AppDetail {
                app_id,
                sessions_cursor,
                sessions_limit,
                facts_limit,
            } => serde_json::to_value(core.archive_app_detail(&AppDetailQuery {
                app_id,
                sessions_cursor,
                sessions_limit,
                facts_limit,
            })?),
            Self::SharedFiles {
                text,
                shared_only,
                include_deleted,
                cursor,
                limit,
            } => serde_json::to_value(core.archive_shared_files(&SharedFilesQuery {
                text,
                shared_only,
                include_deleted,
                cursor,
                limit,
            })?),
            Self::FileRelations {
                file_obj_id,
                direction,
                verb,
                include_stale,
                cursor,
                limit,
            } => serde_json::to_value(core.archive_file_relations(&FileRelationsQuery {
                file_obj_id,
                direction,
                verb,
                include_stale,
                cursor,
                limit,
            })?),
            Self::PinList {} => serde_json::to_value(core.pin_list()?),
            Self::PinPreview {
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                expires_at_ns,
            } => serde_json::to_value(core.pin_preview(&PinPreviewRequest {
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                expires_at_ns,
            })?),
            Self::PinCreate {
                expected_revision,
                preview_hash,
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                expires_at_ns,
                note,
            } => serde_json::to_value(core.pin_create(&PinCreateRequest {
                expected_revision,
                preview_hash,
                root_id,
                depth,
                relation_kinds,
                min_unix_ns,
                max_unix_ns,
                expires_at_ns,
                note,
            })?),
            Self::PinRelease {
                expected_revision,
                pin_id,
            } => serde_json::to_value(core.pin_release(&PinReleaseRequest {
                expected_revision,
                pin_id,
            })?),
            Self::PinInspect { record_id } => serde_json::to_value(core.pin_inspect(&record_id)?),
        };
        value.map_err(|err| ArchiveError::Unavailable(err.to_string()))
    }
}

fn error_reply(err: &ArchiveError) -> Value {
    match err {
        ArchiveError::RevisionConflict { current_revision } => json!({
            "ok": false,
            "code": "revision_conflict",
            "current_revision": current_revision,
        }),
        other => json!({
            "ok": false,
            "code": other.code(),
        }),
    }
}

/// 返回 `None` 表示顶层或请求格式畸形/未知字段/未知 action（由桥接返回 HTTP 400 `invalid_record`）。
pub(super) fn respond(slot: Option<&mut Core>, body: &[u8]) -> Option<Value> {
    let Command { command, request } = serde_json::from_slice(body).ok()?;
    if command != "archive-v1" {
        return None;
    }
    if !request.valid() {
        return Some(json!({"ok": false, "code": "invalid_input"}));
    }
    let Some(core) = slot else {
        return Some(json!({"ok": false, "code": "unavailable"}));
    };
    if !matches!(core.storage_state(), StorageState::Ready) {
        return Some(json!({"ok": false, "code": "unavailable"}));
    }
    match core.protection() {
        Ok(state) if state.locked => return Some(json!({"ok": false, "code": "locked"})),
        Err(_) => return Some(json!({"ok": false, "code": "unavailable"})),
        Ok(_) => {}
    }
    Some(match request.run(core) {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(err) => error_reply(&err),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_fields_actions_and_noncanonical_nanos() {
        for bad in [
            json!({"command":"archive-v1","extra":1,"request":{"action":"pin_list"}}),
            json!({"command":"archive-v1","request":{"action":"pin_list","extra":true}}),
            json!({"command":"archive-v1","request":{"action":"delete_all"}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":100}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"+1"}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"01"}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"-0"}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"max_unix_ns":"9223372036854775808"}}),
        ] {
            assert!(
                respond(None, bad.to_string().as_bytes()).is_none(),
                "expected 400 invalid_record for {bad}"
            );
        }

        // 合法负纳秒、零与边界 i64 均通过反序列化，空工作区返回 unavailable。
        for ok_empty in [
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"-9223372036854775808","max_unix_ns":"0"}}),
            json!({"command":"archive-v1","request":{"action":"pin_list"}}),
        ] {
            let reply = respond(None, ok_empty.to_string().as_bytes()).unwrap();
            assert_eq!(reply, json!({"ok": false, "code": "unavailable"}));
        }

        // 域校验失败返回 invalid_input。
        for bad_domain in [
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":0}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":51}}),
            json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"10","max_unix_ns":"5"}}),
            json!({"command":"archive-v1","request":{"action":"pin_preview","root_id":"app:1","depth":4,"relation_kinds":[]}}),
            json!({"command":"archive-v1","request":{"action":"pin_create","expected_revision":0,"preview_hash":"zzzz","root_id":"app:1","depth":1,"relation_kinds":[]}}),
        ] {
            let reply = respond(None, bad_domain.to_string().as_bytes()).unwrap();
            assert_eq!(reply, json!({"ok": false, "code": "invalid_input"}));
        }

        assert_eq!(
            error_reply(&ArchiveError::RevisionConflict {
                current_revision: 7
            }),
            json!({"ok": false, "code": "revision_conflict", "current_revision": 7})
        );
    }
}
