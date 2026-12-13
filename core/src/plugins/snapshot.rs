//! 计划 038（`strata.snapshot`）宿主作用域核验、导入导出边界、明文转换授权与事件投影。

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.snapshot";
pub(super) const PROGRAM: &str = "winstrata-strata-snapshot";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-snapshot/manifest.json");

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum CaptureReq {
    Create {
        kind: String,
        #[serde(default)]
        base_id: Option<String>,
        #[serde(default)]
        label: String,
    },
    List {
        #[serde(default)]
        offset: usize,
    },
    Get {
        id: String,
    },
    Delete {
        id: String,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum DiffReq {
    Compare {
        from_id: String,
        to_id: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum TransferReq {
    Export {
        id: String,
        dest_path: PathBuf,
        #[serde(default)]
        plaintext: bool,
        #[serde(default)]
        confirm_plaintext: bool,
    },
    Import {
        src_path: PathBuf,
        #[serde(default)]
        confirm_import: bool,
        #[serde(default)]
        expected_sha256: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum PolicyReq {
    Get,
    SetAuto {
        enabled: bool,
    },
    AddRule {
        name: String,
        kind: String,
        interval_sec: u64,
    },
    RemoveRule {
        rule_id: String,
    },
}

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn auth_req(detail: &'static str) -> PluginError {
    PluginError::new("authorization_required", detail)
}

fn verify_export_dest(path: &Path, allowed_roots: &[PathBuf]) -> Result<PathBuf, PluginError> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(denied("export path traversal is not permitted"));
    }
    crate::storage::validate_path(path).map_err(|_| denied("export path is invalid"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| denied("export file name is invalid"))?;
    let parent = path
        .parent()
        .ok_or_else(|| denied("export path requires a parent directory"))?;
    let parent_meta =
        fs::symlink_metadata(parent).map_err(|_| denied("export directory is unavailable"))?;
    if parent_meta.file_type().is_symlink() || !parent_meta.is_dir() {
        return Err(denied("export parent must be a local directory without symlinks"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if parent_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(denied("reparse-point export directory is not permitted"));
        }
    }
    let canon_parent =
        fs::canonicalize(parent).map_err(|_| denied("cannot canonicalize export parent"))?;
    let cleaned_parent = crate::drive_path(&canon_parent);
    if !allowed_roots
        .iter()
        .any(|root| crate::scope::under_root(&cleaned_parent, root))
    {
        return Err(denied("export path is outside authorized scope"));
    }
    let dest = cleaned_parent.join(file_name);
    if let Ok(meta) = fs::symlink_metadata(&dest) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(denied("export target must not be a symlink or directory"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(denied("reparse-point export target is not permitted"));
            }
        }
    }
    Ok(dest)
}

fn verify_import_src(path: &Path, allowed_roots: &[PathBuf]) -> Result<PathBuf, PluginError> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(denied("import path traversal is not permitted"));
    }
    crate::storage::validate_path(path).map_err(|_| denied("import path is invalid"))?;
    let meta = fs::symlink_metadata(path).map_err(|e| {
        PluginError::new(
            if e.kind() == std::io::ErrorKind::NotFound {
                "missing"
            } else {
                "permission_denied"
            },
            "import source is unavailable",
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(denied("import source must be a regular local file"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(denied("reparse-point import source is not permitted"));
        }
    }
    let canon = fs::canonicalize(path).map_err(|_| denied("cannot canonicalize import path"))?;
    let cleaned = crate::drive_path(&canon);
    if !allowed_roots
        .iter()
        .any(|root| crate::scope::under_root(&cleaned, root))
    {
        return Err(denied("import source is outside authorized scope"));
    }
    Ok(cleaned)
}

impl PluginHost {
    pub(super) fn owns_snapshot_caller(&self, id: &str) -> bool {
        self.snapshot_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_snapshot_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_snapshot_caller(id) {
            self.snapshot_caller = None;
        }
    }

    pub(super) fn forget_snapshots(&mut self) -> Result<(), PluginError> {
        if self.snapshot_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "snapshot.capture", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn snapshot_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_snapshot_call(caller, capability, payload);
        if let Err(err) = &result
            && err.code() == "locked"
        {
            self.forget_snapshots()?;
        }
        result
    }

    fn authorized_snapshot_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(
            capability,
            "snapshot.capture" | "snapshot.diff" | "snapshot.transfer" | "snapshot.policy"
        ) {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.snapshot",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "snapshot plugin is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("snapshot payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let vault_encrypted = crate::vault::exists(&self.trust_storage.user)?;
        let scope = self.trust_scope()?;
        let allowed_roots: Vec<PathBuf> = scope
            .roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok().map(|c| crate::drive_path(&c)))
            .collect();
        let device_id = self.trust_storage.workspace.clone();
        let user_id = self.user.clone();

        let (forwarded, ev_hint) = match capability {
            "snapshot.capture" => {
                let req: CaptureReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid snapshot.capture payload"))?;
                match req {
                    CaptureReq::Create {
                        kind,
                        base_id,
                        label,
                    } => {
                        if allowed_roots.is_empty() {
                            return Err(denied("no authorized roots configured"));
                        }
                        self.snapshot_caller = Some(caller.to_owned());
                        (
                            json!({
                                "op": "create",
                                "kind": kind,
                                "base_id": base_id,
                                "label": label,
                                "roots": allowed_roots,
                                "device_id": device_id,
                                "user_id": user_id
                            }),
                            Some("snapshot.created"),
                        )
                    }
                    CaptureReq::List { offset } => (
                        json!({ "op": "list", "offset": offset }),
                        None,
                    ),
                    CaptureReq::Get { id } => (json!({ "op": "get", "id": id }), None),
                    CaptureReq::Delete { id } => (
                        json!({ "op": "delete", "id": id }),
                        Some("snapshot.deleted"),
                    ),
                }
            }
            "snapshot.diff" => {
                let req: DiffReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid snapshot.diff payload"))?;
                match req {
                    DiffReq::Compare {
                        from_id,
                        to_id,
                        offset,
                    } => {
                        self.snapshot_caller = Some(caller.to_owned());
                        (
                            json!({
                                "op": "compare",
                                "from_id": from_id,
                                "to_id": to_id,
                                "offset": offset
                            }),
                            Some("snapshot.diffed"),
                        )
                    }
                }
            }
            "snapshot.transfer" => {
                let req: TransferReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid snapshot.transfer payload"))?;
                match req {
                    TransferReq::Export {
                        id,
                        dest_path,
                        plaintext,
                        confirm_plaintext,
                    } => {
                        if vault_encrypted && plaintext && !confirm_plaintext {
                            return Err(auth_req(
                                "plaintext export of encrypted workspace requires explicit confirmation",
                            ));
                        }
                        let dest = verify_export_dest(&dest_path, &allowed_roots)?;
                        (
                            json!({
                                "op": "export",
                                "id": id,
                                "dest_path": dest,
                                "plaintext": plaintext,
                                "vault_encrypted": vault_encrypted,
                                "device_id": device_id,
                                "user_id": user_id
                            }),
                            Some("snapshot.exported"),
                        )
                    }
                    TransferReq::Import {
                        src_path,
                        confirm_import,
                        expected_sha256,
                    } => {
                        if !confirm_import {
                            return Err(auth_req(
                                "snapshot import requires explicit authorization",
                            ));
                        }
                        let src = verify_import_src(&src_path, &allowed_roots)?;
                        (
                            json!({
                                "op": "import",
                                "src_path": src,
                                "expected_sha256": expected_sha256
                            }),
                            Some("snapshot.imported"),
                        )
                    }
                }
            }
            "snapshot.policy" => {
                let req: PolicyReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid snapshot.policy payload"))?;
                match req {
                    PolicyReq::Get => (json!({ "op": "get" }), None),
                    PolicyReq::SetAuto { enabled } => (
                        json!({ "op": "set_auto", "enabled": enabled }),
                        Some("snapshot.policy"),
                    ),
                    PolicyReq::AddRule {
                        name,
                        kind,
                        interval_sec,
                    } => (
                        json!({
                            "op": "add_rule",
                            "name": name,
                            "kind": kind,
                            "interval_sec": interval_sec
                        }),
                        Some("snapshot.policy"),
                    ),
                    PolicyReq::RemoveRule { rule_id } => (
                        json!({ "op": "remove_rule", "rule_id": rule_id }),
                        Some("snapshot.policy"),
                    ),
                }
            }
            _ => unreachable!(),
        };

        let body = forwarded.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded snapshot payload exceeds 1024-byte limit"));
        }
        let detail = self.invoke_raw(PLUGIN, capability, &body)?;

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during snapshot operation"));
        }

        if let Some(ev_type) = ev_hint
            && !self.budget_paused
            && self.require_grant(PLUGIN, Permission::EventPublish).is_ok()
        {
            self.project_snapshot_event(ev_type, &detail)?;
        }

        Ok(detail)
    }

    fn project_snapshot_event(
        &mut self,
        event_type: &str,
        detail: &str,
    ) -> Result<(), PluginError> {
        let Ok(value) = serde_json::from_str::<Value>(detail) else {
            return Ok(());
        };
        let subject_id = value
            .get("id")
            .or_else(|| value.get("to"))
            .or_else(|| value.get("added"))
            .and_then(Value::as_str)
            .unwrap_or("policy");
        self.snapshot_sequence = self.snapshot_sequence.saturating_add(1);
        let seq = self.snapshot_sequence;
        let ev = snap_event(&self.epoch, seq, event_type, subject_id)?;
        if let Some(bus) = self.bus.clone() {
            bus.publish(ev)
                .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
        }
        Ok(())
    }
}

fn snap_event(
    epoch: &str,
    sequence: u64,
    event_type: &str,
    subject_id: &str,
) -> Result<Event, PluginError> {
    let safe_id: String = subject_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(48)
        .collect();
    let subj = if safe_id.is_empty() {
        "snapshot".to_owned()
    } else {
        safe_id
    };
    let ev = Event {
        version: Version { major: 1, minor: 0 },
        source: Source {
            device: Id::new("local-plugin-host")
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            provider: Id::new(PLUGIN)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            epoch: Id::new(epoch)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        },
        sequence: Counter::new(sequence)
            .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns() as i64),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(event_type)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            subject: Some(ObjectRef {
                kind: Id::new("snapshot")
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
                id: Id::new(subj)
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("snapshot-seq-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            },
            completeness: Completeness::Complete,
        },
    };
    Ok(ev)
}
