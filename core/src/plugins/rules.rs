//! 计划 039（`strata.rules`）宿主只读规则边界、导入导出范围核验与事件投影。

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.rules";
pub(super) const PROGRAM: &str = "winstrata-strata-rules";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-rules/manifest.json");

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn verify_transfer_path(
    path: &Path,
    allowed_roots: &[PathBuf],
    must_exist: bool,
) -> Result<PathBuf, PluginError> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(denied("rules transfer path traversal is not permitted"));
    }
    crate::storage::validate_path(path).map_err(|_| denied("rules transfer path is invalid"))?;
    if must_exist {
        let meta = fs::symlink_metadata(path).map_err(|_| denied("rules file is unavailable"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(denied("rules import source must be a regular local file"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(denied("reparse-point rules source is not permitted"));
            }
        }
        let canon = fs::canonicalize(path).map_err(|_| denied("cannot canonicalize rules path"))?;
        let cleaned = crate::drive_path(&canon);
        if !allowed_roots
            .iter()
            .any(|root| crate::scope::under_root(&cleaned, root))
        {
            return Err(denied("rules import source is outside authorized scope"));
        }
        Ok(cleaned)
    } else {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
            .ok_or_else(|| denied("rules export file name is invalid"))?;
        let parent = path
            .parent()
            .ok_or_else(|| denied("rules export requires a parent directory"))?;
        let parent_meta =
            fs::symlink_metadata(parent).map_err(|_| denied("rules export directory unavailable"))?;
        if parent_meta.file_type().is_symlink() || !parent_meta.is_dir() {
            return Err(denied("rules export parent must be a local directory"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if parent_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(denied("reparse-point rules export directory is not permitted"));
            }
        }
        let canon_parent =
            fs::canonicalize(parent).map_err(|_| denied("cannot canonicalize export parent"))?;
        let cleaned_parent = crate::drive_path(&canon_parent);
        if !allowed_roots
            .iter()
            .any(|root| crate::scope::under_root(&cleaned_parent, root))
        {
            return Err(denied("rules export path is outside authorized scope"));
        }
        Ok(cleaned_parent.join(file_name))
    }
}

impl PluginHost {
    pub(super) fn owns_rules_caller(&self, id: &str) -> bool {
        self.rules_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_rules_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_rules_caller(id) {
            self.rules_caller = None;
        }
    }

    pub(super) fn forget_rules(&mut self) -> Result<(), PluginError> {
        if self.rules_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "rules.manage", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn rules_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_rules_call(caller, capability, payload);
        if let Err(err) = &result
            && err.code() == "locked"
        {
            self.forget_rules()?;
        }
        result
    }

    fn authorized_rules_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(capability, "rules.manage" | "rules.eval" | "rules.notify") {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.rules",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "rules plugin is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("rules payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
        let allowed_roots: Vec<PathBuf> = scope
            .roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok().map(|c| crate::drive_path(&c)))
            .collect();

        let mut body_val: Value =
            serde_json::from_str(payload).map_err(|_| invalid("invalid rules JSON payload"))?;
        let op = body_val
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        if capability == "rules.manage" && op == "export" {
            let dest = body_val
                .get("dest_path")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("dest_path required"))?;
            let verified = verify_transfer_path(Path::new(dest), &allowed_roots, false)?;
            body_val["dest_path"] = json!(verified);
        } else if capability == "rules.manage" && op == "import" {
            let src = body_val
                .get("src_path")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("src_path required"))?;
            let verified = verify_transfer_path(Path::new(src), &allowed_roots, true)?;
            body_val["src_path"] = json!(verified);
        }

        self.rules_caller = Some(caller.to_owned());
        let body = body_val.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded rules payload exceeds 1024-byte limit"));
        }
        let detail = self.invoke_raw(PLUGIN, capability, &body)?;

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during rules evaluation"));
        }

        if !self.budget_paused && self.require_grant(PLUGIN, Permission::EventPublish).is_ok() {
            self.project_rules_events(capability, &op, &detail)?;
        }

        Ok(detail)
    }

    fn project_rules_events(
        &mut self,
        capability: &str,
        op: &str,
        detail: &str,
    ) -> Result<(), PluginError> {
        let Ok(val) = serde_json::from_str::<Value>(detail) else {
            return Ok(());
        };
        let mut to_emit: Vec<(&'static str, String)> = Vec::new();
        if capability == "rules.eval" {
            let triggered = val.get("triggered").and_then(Value::as_u64).unwrap_or(0);
            let notified = val.get("notified").and_then(Value::as_u64).unwrap_or(0);
            if triggered > 0 {
                to_emit.push(("rules.triggered", format!("hits-{triggered}")));
            }
            if notified > 0 {
                to_emit.push(("rules.notified", format!("notify-{notified}")));
            }
        } else if capability == "rules.manage"
            && matches!(op, "create" | "toggle" | "delete" | "import")
        {
            to_emit.push(("rules.updated", op.to_owned()));
        }
        if let Some(bus) = self.bus.clone() {
            for (ev_type, subj) in to_emit {
                self.rules_sequence = self.rules_sequence.saturating_add(1);
                let ev = rules_event(&self.epoch, self.rules_sequence, ev_type, &subj)?;
                bus.publish(ev)
                    .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
            }
        }
        Ok(())
    }
}

fn rules_event(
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
        "rule".to_owned()
    } else {
        safe_id
    };
    Ok(Event {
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
                kind: Id::new("rule")
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
                id: Id::new(subj)
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("rules-seq-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            },
            completeness: Completeness::Complete,
        },
    })
}
