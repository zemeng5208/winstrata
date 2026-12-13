//! 计划 036（`strata.update`）宿主只读边界、范围核验与更新总线事件投影。

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.update";
pub(super) const PROGRAM: &str = "winstrata-strata-update";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-update/manifest.json");

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ObserveReq {
    Scan {
        #[serde(default = "default_true")]
        include_os: bool,
        #[serde(default)]
        cache_dirs: Vec<PathBuf>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ItemsReq {
    List {
        sample: String,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        offset: usize,
    },
    Changes {
        sample: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum CacheReq {
    Summary,
}

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn check_no_reparse_dir(path: &Path) -> Result<PathBuf, PluginError> {
    crate::storage::validate_path(path).map_err(|_| denied("cache path is not valid"))?;
    let meta = fs::symlink_metadata(path).map_err(|e| {
        PluginError::new(
            if e.kind() == std::io::ErrorKind::NotFound {
                "missing"
            } else {
                "permission_denied"
            },
            "cache directory is unavailable",
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(denied("cache target must be a local directory without symlinks"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(denied("reparse-point directories are not permitted"));
        }
    }
    let canon = fs::canonicalize(path).map_err(|_| denied("cannot resolve cache directory"))?;
    Ok(crate::drive_path(&canon))
}

impl PluginHost {
    pub(super) fn owns_update_caller(&self, id: &str) -> bool {
        self.update_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_update_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_update_caller(id) {
            self.update_caller = None;
        }
    }

    pub(super) fn forget_updates(&mut self) -> Result<(), PluginError> {
        if self.update_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "update.observe", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn update_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_update_call(caller, capability, payload);
        if let Err(err) = &result
            && (err.code() == "locked"
                || self.owns_update_caller(caller)
                    && matches!(err.code(), "permission_denied" | "changed_during_inspection"))
        {
            self.forget_updates()?;
        }
        result
    }

    fn authorized_update_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(capability, "update.observe" | "update.items" | "update.cache") {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.update",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "update observation is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("update payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;

        let forwarded = match capability {
            "update.observe" => {
                let req: ObserveReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid update.observe payload"))?;
                match req {
                    ObserveReq::Scan {
                        include_os,
                        cache_dirs,
                    } => {
                        if cache_dirs.len() > 4 {
                            return Err(invalid("at most 4 authorized cache directories allowed"));
                        }
                        let mut verified_dirs = Vec::new();
                        let allowed_roots: Vec<PathBuf> = scope
                            .roots
                            .iter()
                            .filter_map(|r| fs::canonicalize(r).ok().map(|c| crate::drive_path(&c)))
                            .collect();
                        for dir in cache_dirs {
                            let cleaned = check_no_reparse_dir(&dir)?;
                            let in_scope = allowed_roots
                                .iter()
                                .any(|root| crate::scope::under_root(&cleaned, root));
                            if !in_scope {
                                return Err(denied("cache directory is outside authorized scope"));
                            }
                            verified_dirs.push(cleaned);
                        }
                        self.update_caller = Some(caller.to_owned());
                        json!({
                            "op": "scan",
                            "caller": caller,
                            "include_os": include_os,
                            "cache_dirs": verified_dirs
                        })
                    }
                }
            }
            "update.items" => {
                let req: ItemsReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid update.items payload"))?;
                if !self.owns_update_caller(caller) {
                    return Err(PluginError::new("missing", "no matching update sample"));
                }
                match req {
                    ItemsReq::List {
                        sample,
                        kind,
                        offset,
                    } => json!({
                        "op": "list",
                        "caller": caller,
                        "sample": sample,
                        "kind": kind,
                        "offset": offset
                    }),
                    ItemsReq::Changes { sample, offset } => json!({
                        "op": "changes",
                        "caller": caller,
                        "sample": sample,
                        "offset": offset
                    }),
                }
            }
            "update.cache" => {
                let _req: CacheReq = serde_json::from_str(payload)
                    .map_err(|_| invalid("invalid update.cache payload"))?;
                json!({ "op": "summary" })
            }
            _ => unreachable!(),
        };

        let body = forwarded.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded update payload exceeds 1024-byte limit"));
        }
        let detail = self.invoke_raw(PLUGIN, capability, &body)?;

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during update observation"));
        }

        if capability == "update.observe"
            && !self.budget_paused
            && self.require_grant(PLUGIN, Permission::EventPublish).is_ok()
        {
            self.project_update_events(&detail)?;
        }

        Ok(detail)
    }

    fn project_update_events(&mut self, detail: &str) -> Result<(), PluginError> {
        let Ok(value) = serde_json::from_str::<Value>(detail) else {
            return Ok(());
        };
        let mut sequence = self
            .live
            .get(PLUGIN)
            .map(|live| live.sequence)
            .unwrap_or(0);
        let mut events = Vec::new();
        for (field, ev_type, kind) in [
            ("new_kbs", "update.kb.detected", "kb"),
            ("changed_drivers", "update.driver.detected", "driver"),
            ("changed_features", "update.feature.changed", "feature"),
            ("new_errors", "update.error.detected", "error"),
        ] {
            let count = value.get(field).and_then(Value::as_u64).unwrap_or(0);
            if count > 0 {
                sequence = sequence.saturating_add(1);
                events.push(update_event(
                    &self.epoch,
                    sequence,
                    ev_type,
                    kind,
                    &format!("{field}={count}"),
                )?);
            }
        }
        if value
            .get("reboot_changed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            sequence = sequence.saturating_add(1);
            events.push(update_event(
                &self.epoch,
                sequence,
                "update.reboot.pending",
                "reboot",
                "reboot_pending=true",
            )?);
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

fn update_event(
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
    Id::new(text).map_err(|_| PluginError::new("invalid_record", "update id is invalid"))
}
