//! U05-A：采集与保存策略桥接命令（`policy-v1`）。
//!
//! 全程仅访问 `Core` 策略与纯内存预览接口，绝不触碰 `PluginHost`，不启用任何插件，
//! 空工作区不创建 `plugins/` 或任何磁盘文件。

use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_core::{
    Core, MAX_CUSTOM_JSON_BYTES, PolicyDraft, PreviewSample, StorageState, is_unsupported_version,
    revision_conflict_current, validate_preview_sample,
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
    Get {},
    Preview {
        #[serde(default)]
        draft: Option<PolicyDraft>,
        sample: PreviewSample,
    },
    Save {
        expected_revision: u64,
        draft: PolicyDraft,
        activate: bool,
    },
    Activate {
        expected_revision: u64,
        version_id: String,
    },
    RestoreOfficial {
        expected_revision: u64,
    },
    Rollback {
        expected_revision: u64,
    },
    ExportPortable {
        #[serde(default)]
        version_id: Option<String>,
    },
    ImportPortable {
        portable_json: String,
        apply: bool,
        #[serde(default)]
        expected_revision: Option<u64>,
    },
}

fn ensure_existing_core<'a>(slot: &'a mut Option<Core>, locator: &Path) -> Option<&'a mut Core> {
    if slot.is_none() {
        // 空工作区（尚无 location.json）直接返回不可用，绝不创建 WinStrata/ 或 plugins/。
        if !locator.join("WinStrata").join("location.json").is_file() {
            return None;
        }
        if crate::session::ensure(slot, locator).is_err() {
            return None;
        }
    }
    slot.as_mut()
}

fn error_reply(core: &mut Core, error: &std::io::Error) -> Value {
    if let Some(current_revision) = revision_conflict_current(error) {
        return json!({
            "ok": false,
            "code": "revision_conflict",
            "current_revision": current_revision,
        });
    }
    if is_unsupported_version(error) {
        return json!({"ok": false, "code": "unsupported_version"});
    }
    let code = match error.kind() {
        ErrorKind::PermissionDenied
            if error.to_string() == "storage is locked"
                || core.protection().is_ok_and(|p| p.locked) =>
        {
            "locked"
        }
        ErrorKind::PermissionDenied => "permission_denied",
        ErrorKind::InvalidInput => "invalid_input",
        ErrorKind::NotFound => "not_found",
        _ => "unavailable",
    };
    json!({"ok": false, "code": code})
}

/// 返回 `None` 表示请求体非合法 `policy-v1` 契约（未知字段/非法 JSON/未知 action），
/// 由 `bridge.rs` 统一返回 HTTP `400 {"error":"invalid_record"}`。
pub(super) fn respond(slot: &mut Option<Core>, locator: &Path, body: &[u8]) -> Option<Value> {
    let Command { command, request } = serde_json::from_slice(body).ok()?;
    if command != "policy-v1" {
        return None;
    }

    let Some(core) = ensure_existing_core(slot, locator) else {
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

    let result = match request {
        Request::Get {} => core
            .capture_policy()
            .and_then(|store| serde_json::to_value(store).map_err(std::io::Error::other)),
        Request::Preview { draft, sample } => {
            // Count fields explicitly supplied by a client before normalizing
            // defaults. A short request cannot exceed the item budget.
            if body.len() > MAX_CUSTOM_JSON_BYTES && matches!(&sample, PreviewSample::Custom { .. })
            {
                let raw: Value = serde_json::from_slice(body).ok()?;
                let items = raw.pointer("/request/sample/items")?;
                if serde_json::to_vec(items).ok()?.len() > MAX_CUSTOM_JSON_BYTES {
                    return Some(json!({"ok": false, "code": "invalid_input"}));
                }
            }
            if let Err(err) = validate_preview_sample(&sample) {
                return Some(error_reply(core, &err));
            }
            core.preview_capture_policy(draft.as_ref(), &sample)
                .and_then(|res| serde_json::to_value(res).map_err(std::io::Error::other))
        }
        Request::Save {
            expected_revision,
            draft,
            activate,
        } => core
            .save_capture_policy(expected_revision, draft, activate)
            .and_then(|store| serde_json::to_value(store).map_err(std::io::Error::other)),
        Request::Activate {
            expected_revision,
            version_id,
        } => core
            .activate_capture_policy(expected_revision, &version_id)
            .and_then(|store| serde_json::to_value(store).map_err(std::io::Error::other)),
        Request::RestoreOfficial { expected_revision } => core
            .restore_official_capture_policy(expected_revision)
            .and_then(|store| serde_json::to_value(store).map_err(std::io::Error::other)),
        Request::Rollback { expected_revision } => core
            .rollback_capture_policy(expected_revision)
            .and_then(|store| serde_json::to_value(store).map_err(std::io::Error::other)),
        Request::ExportPortable { version_id } => core
            .export_portable_capture_policy(version_id.as_deref())
            .and_then(|res| serde_json::to_value(res).map_err(std::io::Error::other)),
        Request::ImportPortable {
            portable_json,
            apply,
            expected_revision,
        } => core
            .import_portable_capture_policy(&portable_json, apply, expected_revision)
            .and_then(|res| serde_json::to_value(res).map_err(std::io::Error::other)),
    };

    Some(match result {
        Ok(value) => json!({"ok": true, "result": value}),
        Err(error) => error_reply(core, &error),
    })
}
