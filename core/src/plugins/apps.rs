//! 计划 035（`strata.apps`）宿主授权边界、范围核验与生命周期总线事件投影。
//!
//! 宿主在每次 `apps.observe`、`apps.session`、`apps.profile` 调用前后检查：
//! 1. 调用方与提供方处于运行且未暂停状态，具备所需授权；
//! 2. 加密保险库处于解锁状态且采集范围未变化；
//! 3. 仅向子进程转发经过规范化且属于已授权根目录的路径，拒绝重解析点/符号链接与越界目标。

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.apps";
pub(super) const PROGRAM: &str = "winstrata-strata-apps";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-apps/manifest.json");

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ObserveReq {
    Scan {
        #[serde(default = "default_true")]
        include_os: bool,
    },
    List {
        sample: String,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        status: String,
    },
    History {
        sample: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum SessionReq {
    Begin {
        name: String,
        action: String,
        target: PathBuf,
        #[serde(default = "default_true")]
        include_os: bool,
    },
    End {
        session: String,
        #[serde(default = "default_true")]
        include_os: bool,
    },
    Cancel {
        session: String,
    },
    Status,
    Diff {
        session: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ProfileReq {
    Summary {
        app_id: String,
    },
    Usage {
        app_id: String,
    },
    Remnants {
        app_id: String,
        #[serde(default)]
        offset: usize,
    },
    Artifacts {
        app_id: String,
        #[serde(default)]
        offset: usize,
    },
}

fn default_true() -> bool {
    true
}

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn check_no_reparse(path: &Path) -> Result<fs::Metadata, PluginError> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| PluginError::new(
            if e.kind() == std::io::ErrorKind::NotFound {
                "missing"
            } else {
                "permission_denied"
            },
            "target path is unavailable",
        ))?;
    if meta.file_type().is_symlink() {
        return Err(denied("symlink targets are not permitted"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(denied("reparse-point targets are not permitted"));
        }
    }
    Ok(meta)
}

impl PluginHost {
    pub(super) fn owns_apps_caller(&self, id: &str) -> bool {
        self.apps_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_apps_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_apps_caller(id) {
            self.apps_caller = None;
        }
    }

    pub(super) fn forget_apps(&mut self) -> Result<(), PluginError> {
        if self.apps_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "apps.observe", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn apps_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_apps_call(caller, capability, payload);
        if let Err(err) = &result
            && (err.code() == "locked"
                || self.owns_apps_caller(caller)
                    && matches!(err.code(), "permission_denied" | "changed_during_inspection"))
        {
            self.forget_apps()?;
        }
        result
    }

    fn authorized_apps_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(capability, "apps.observe" | "apps.session" | "apps.profile") {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.apps",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "software lifecycle observation is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("apps payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
        let effective_roots = self.authorized_app_roots(&scope)?;

        let forwarded = match capability {
            "apps.observe" => {
                let req: ObserveReq =
                    serde_json::from_str(payload).map_err(|_| invalid("invalid apps.observe payload"))?;
                match req {
                    ObserveReq::Scan { include_os } => {
                        self.apps_caller = Some(caller.to_owned());
                        json!({
                            "op": "scan",
                            "caller": caller,
                            "roots": effective_roots,
                            "include_os": include_os
                        })
                    }
                    ObserveReq::List {
                        sample,
                        offset,
                        status,
                    } => {
                        if !self.owns_apps_caller(caller) {
                            return Err(PluginError::new("missing", "no matching apps sample"));
                        }
                        json!({
                            "op": "list",
                            "caller": caller,
                            "sample": sample,
                            "offset": offset,
                            "status": status
                        })
                    }
                    ObserveReq::History { sample, offset } => {
                        if !self.owns_apps_caller(caller) {
                            return Err(PluginError::new("missing", "no matching apps sample"));
                        }
                        json!({
                            "op": "history",
                            "caller": caller,
                            "sample": sample,
                            "offset": offset
                        })
                    }
                }
            }
            "apps.session" => {
                let req: SessionReq =
                    serde_json::from_str(payload).map_err(|_| invalid("invalid apps.session payload"))?;
                match req {
                    SessionReq::Begin {
                        name,
                        action,
                        target,
                        include_os,
                    } => {
                        if name.trim().is_empty() || name.len() > 64 {
                            return Err(invalid("session name must be 1 to 64 bytes"));
                        }
                        let canonical_target =
                            self.verify_app_target(&scope, &effective_roots, &target)?;
                        self.apps_caller = Some(caller.to_owned());
                        json!({
                            "op": "begin",
                            "name": name,
                            "action": action,
                            "target": canonical_target,
                            "roots": effective_roots,
                            "include_os": include_os
                        })
                    }
                    SessionReq::End {
                        session,
                        include_os,
                    } => {
                        if !self.owns_apps_caller(caller) {
                            return Err(PluginError::new("missing", "no matching active session"));
                        }
                        json!({
                            "op": "end",
                            "session": session,
                            "include_os": include_os
                        })
                    }
                    SessionReq::Cancel { session } => {
                        if !self.owns_apps_caller(caller) {
                            return Err(PluginError::new("missing", "no matching active session"));
                        }
                        json!({ "op": "cancel", "session": session })
                    }
                    SessionReq::Status => json!({ "op": "status" }),
                    SessionReq::Diff { session, offset } => {
                        json!({ "op": "diff", "session": session, "offset": offset })
                    }
                }
            }
            "apps.profile" => {
                let req: ProfileReq =
                    serde_json::from_str(payload).map_err(|_| invalid("invalid apps.profile payload"))?;
                match req {
                    ProfileReq::Summary { app_id } => json!({ "op": "summary", "app_id": app_id }),
                    ProfileReq::Usage { app_id } => json!({ "op": "usage", "app_id": app_id }),
                    ProfileReq::Remnants { app_id, offset } => {
                        json!({ "op": "remnants", "app_id": app_id, "offset": offset })
                    }
                    ProfileReq::Artifacts { app_id, offset } => {
                        json!({ "op": "artifacts", "app_id": app_id, "offset": offset })
                    }
                }
            }
            _ => unreachable!(),
        };

        let body = forwarded.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded apps payload exceeds 1024-byte frame limit"));
        }

        let detail = self.invoke_raw(PLUGIN, capability, &body)?;

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during observation"));
        }

        if !self.budget_paused
            && self.require_grant(PLUGIN, Permission::EventPublish).is_ok()
        {
            self.project_apps_events(capability, &detail)?;
        }

        Ok(detail)
    }

    fn authorized_app_roots(
        &self,
        scope: &crate::CollectionScope,
    ) -> Result<Vec<PathBuf>, PluginError> {
        let mut out = Vec::new();
        for root in &scope.roots {
            if self.trust_storage.host_restricted
                && !self
                    .collection_scope
                    .roots
                    .iter()
                    .any(|allowed| crate::scope::under_root(root, allowed))
            {
                continue;
            }
            let Ok(meta) = check_no_reparse(root) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let Ok(canon) = fs::canonicalize(root) else {
                continue;
            };
            let cleaned = crate::drive_path(&canon);
            if !out.contains(&cleaned) {
                out.push(cleaned);
            }
            if out.len() >= 8 {
                break;
            }
        }
        if out.is_empty() {
            return Err(denied("no authorized local directory is available for strata.apps"));
        }
        Ok(out)
    }

    fn verify_app_target(
        &self,
        scope: &crate::CollectionScope,
        effective_roots: &[PathBuf],
        target: &Path,
    ) -> Result<PathBuf, PluginError> {
        crate::storage::validate_path(target).map_err(|_| denied("target path is not valid"))?;
        let meta = check_no_reparse(target)?;
        if !meta.is_file() && !meta.is_dir() {
            return Err(denied("target must be a local file or directory"));
        }
        let canon = fs::canonicalize(target).map_err(|_| denied("target cannot be resolved"))?;
        let cleaned = crate::drive_path(&canon);
        let under_effective = effective_roots
            .iter()
            .any(|root| crate::scope::under_root(&cleaned, root));
        if !under_effective {
            return Err(denied("target is outside the authorized roots"));
        }
        if meta.is_file() {
            // 文件目标同时遵循已有 033/034 的单文件范围核验（不含强制进程过滤以支持安装包/脚本）。
            let _ = self.inspection_path("apps.session", scope, false, target)?;
        }
        Ok(cleaned)
    }

    fn project_apps_events(&mut self, capability: &str, detail: &str) -> Result<(), PluginError> {
        let Ok(value) = serde_json::from_str::<Value>(detail) else {
            return Ok(());
        };
        let mut sequence = self
            .live
            .get(PLUGIN)
            .map(|live| live.sequence)
            .unwrap_or(0);
        let mut events = Vec::new();
        match capability {
            "apps.observe" => {
                for (field, ev_type) in [
                    ("installed_delta", "app.installed"),
                    ("updated_delta", "app.updated"),
                    ("running_delta", "app.running"),
                    ("uninstalled_delta", "app.uninstalled"),
                    ("new_remnants", "app.remnant.detected"),
                ] {
                    let count = value.get(field).and_then(Value::as_u64).unwrap_or(0);
                    if count > 0 {
                        sequence = sequence.saturating_add(1);
                        events.push(apps_event(
                            &self.epoch,
                            sequence,
                            ev_type,
                            "software",
                            &format!("{field}={count}"),
                        )?);
                    }
                }
            }
            "apps.session" => {
                let status = value.get("status").and_then(Value::as_str).unwrap_or("");
                let session = value.get("session").and_then(Value::as_str).unwrap_or("");
                if status == "active" && !session.is_empty() {
                    sequence = sequence.saturating_add(1);
                    events.push(apps_event(
                        &self.epoch,
                        sequence,
                        "app.session.started",
                        "session",
                        &format!("session={session}"),
                    )?);
                } else if status == "completed" && !session.is_empty() {
                    sequence = sequence.saturating_add(1);
                    let app_id = value.get("app_id").and_then(Value::as_str).unwrap_or("app");
                    let attr = value.get("attributed").and_then(Value::as_u64).unwrap_or(0);
                    let amb = value.get("ambiguous").and_then(Value::as_u64).unwrap_or(0);
                    events.push(apps_event(
                        &self.epoch,
                        sequence,
                        "app.session.finished",
                        "session",
                        &format!("session={session} app={app_id} attr={attr} amb={amb}"),
                    )?);
                    let rems = value.get("remnants").and_then(Value::as_u64).unwrap_or(0);
                    if rems > 0 {
                        sequence = sequence.saturating_add(1);
                        events.push(apps_event(
                            &self.epoch,
                            sequence,
                            "app.remnant.detected",
                            "remnant",
                            &format!("session={session} remnants={rems}"),
                        )?);
                    }
                }
            }
            _ => {}
        }

        if let Some(live) = self.live.get_mut(PLUGIN) {
            live.sequence = sequence;
        }
        if let Some(bus) = self.bus.clone() {
            for event in events {
                bus.publish(event)
                    .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
            }
        }
        Ok(())
    }
}

fn apps_event(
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
            unix_ns: SignedNanos::new(unix_ns()),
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

fn id(text: &str) -> Result<Id, PluginError> {
    Id::new(text).map_err(|_| PluginError::new("invalid_record", "apps id is invalid"))
}
