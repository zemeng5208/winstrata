//! 计划 047（`strata.rescue`）宿主受限临时救援通道边界、目标路径/进程双重校验与审计事件投影。

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.rescue";
pub(super) const PROGRAM: &str = "winstrata-strata-rescue";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-rescue/manifest.json");

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn protected(detail: &'static str) -> PluginError {
    PluginError::new("protected_target", detail)
}

fn is_protected_os_path(path: &str) -> bool {
    let norm = path.replace('\\', "/").to_ascii_lowercase();
    for prefix in [
        "c:/windows",
        "c:/program files",
        "c:/program files (x86)",
        "c:/programdata",
        "/usr",
        "/etc",
        "/bin",
        "/sbin",
        "/boot",
        "/sys",
        "/proc",
        "/dev",
    ] {
        if norm == prefix || norm.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    false
}

fn has_reparse_or_symlink(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if (meta.file_attributes() & 0x0400) != 0 {
            return true;
        }
    }
    false
}

fn path_within_roots(target: &Path, roots: &[PathBuf]) -> bool {
    let target_norm = target.to_string_lossy().replace('\\', "/");
    for root in roots {
        let root_norm = root.to_string_lossy().replace('\\', "/");
        let root_trim = root_norm.trim_end_matches('/');
        if cfg!(windows) {
            let t = target_norm.to_ascii_lowercase();
            let r = root_trim.to_ascii_lowercase();
            if t == r || t.starts_with(&format!("{r}/")) {
                return true;
            }
        } else if target_norm == root_trim || target_norm.starts_with(&format!("{root_trim}/")) {
            return true;
        }
    }
    false
}

impl PluginHost {
    pub(super) fn owns_rescue_caller(&self, id: &str) -> bool {
        self.rescue_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_rescue_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_rescue_caller(id) {
            self.rescue_caller = None;
        }
    }

    pub(super) fn forget_rescue(&mut self) -> Result<(), PluginError> {
        if self.rescue_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "rescue.session", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn rescue_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_rescue_call(caller, capability, payload);
        if let Err(err) = &result
            && err.code() == "locked"
        {
            self.forget_rescue()?;
        }
        result
    }

    fn authorized_rescue_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(
            capability,
            "rescue.session" | "rescue.action" | "rescue.audit"
        ) {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.rescue",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "rescue plugin is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("rescue payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;

        let body_val: Value =
            serde_json::from_str(payload).map_err(|_| invalid("invalid rescue JSON payload"))?;
        let op = body_val
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        // Host-side defense-in-depth validation for rescue actions.
        if capability == "rescue.action" && op == "execute" {
            let action = body_val
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("");
            if matches!(action, "quarantine_file" | "cleanup_remnant") {
                let raw_path = body_val.get("path").and_then(Value::as_str).unwrap_or("");
                if raw_path.is_empty() || raw_path.contains("..") || is_protected_os_path(raw_path) {
                    return Err(protected("protected system or invalid path blocked by host"));
                }
                let p = Path::new(raw_path);
                if !p.is_absolute() {
                    return Err(invalid("rescue file target must be an absolute path"));
                }
                if has_reparse_or_symlink(p) {
                    return Err(protected("symlink or reparse point target blocked by host"));
                }
                if !path_within_roots(p, &scope.roots) {
                    return Err(denied("rescue file target is outside authorized roots"));
                }
            } else if action == "terminate_process" {
                let pid = body_val.get("pid").and_then(Value::as_u64).unwrap_or(0);
                let host_pid = u64::from(std::process::id());
                let plugin_pid = self
                    .live
                    .get(PLUGIN)
                    .map(|p| u64::from(p.pid()))
                    .unwrap_or(0);
                if pid <= 4 || pid == host_pid || pid == plugin_pid {
                    return Err(protected("system or host process PID blocked by host"));
                }
            }
        }

        self.rescue_caller = Some(caller.to_owned());
        let detail = self.invoke_raw(PLUGIN, capability, payload);

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during rescue call"));
        }

        let ev_name = match (capability, op.as_str(), detail.is_ok()) {
            ("rescue.session", "open", true) => Some("rescue.session-opened"),
            ("rescue.session", "close", true) => Some("rescue.session-closed"),
            ("rescue.action", "execute", true) => Some("rescue.action-executed"),
            ("rescue.session" | "rescue.action", _, false) => Some("rescue.action-denied"),
            _ => None,
        };
        if let Some(ev_type) = ev_name
            && !self.budget_paused
            && self.require_grant(PLUGIN, Permission::EventPublish).is_ok()
            && let Some(bus) = self.bus.clone()
        {
            self.rescue_sequence = self.rescue_sequence.saturating_add(1);
            let ev = rescue_event(&self.epoch, self.rescue_sequence, ev_type)?;
            let _ = bus.publish(ev);
        }

        detail
    }
}

fn rescue_event(epoch: &str, sequence: u64, event_type: &str) -> Result<Event, PluginError> {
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
                kind: Id::new("rescue")
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
                id: Id::new(format!("op-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("rescue-seq-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            },
            completeness: Completeness::Complete,
        },
    })
}
