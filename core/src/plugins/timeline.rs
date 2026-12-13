//! 计划 041（`strata.timeline`）宿主只读历史窗口装配、导出范围核验与事件投影。

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, ObjectRef, Permission,
    Record, SignedNanos, Source, Version,
};

use crate::Hybrid;

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.timeline";
pub(super) const PROGRAM: &str = "winstrata-strata-timeline";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-timeline/manifest.json");

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

fn gap_reason_str(r: GapReason) -> &'static str {
    match r {
        GapReason::Filtered => "filtered",
        GapReason::Sampled => "sampled",
        GapReason::Paused => "paused",
        GapReason::SourceFailure => "source_failure",
        GapReason::Lost => "lost",
    }
}

fn verify_export_dest(path: &Path, allowed_roots: &[PathBuf]) -> Result<PathBuf, PluginError> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(denied("timeline export path traversal is not permitted"));
    }
    crate::storage::validate_path(path).map_err(|_| denied("timeline export path is invalid"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| denied("timeline export file name is invalid"))?;
    let parent = path
        .parent()
        .ok_or_else(|| denied("timeline export requires a parent directory"))?;
    let parent_meta =
        fs::symlink_metadata(parent).map_err(|_| denied("timeline export directory unavailable"))?;
    if parent_meta.file_type().is_symlink() || !parent_meta.is_dir() {
        return Err(denied("timeline export parent must be a local directory"));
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
        return Err(denied("timeline export path is outside authorized scope"));
    }
    Ok(cleaned_parent.join(file_name))
}

impl PluginHost {
    pub(super) fn owns_timeline_caller(&self, id: &str) -> bool {
        self.timeline_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_timeline_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_timeline_caller(id) {
            self.timeline_caller = None;
        }
    }

    pub(super) fn forget_timeline(&mut self) -> Result<(), PluginError> {
        if self.timeline_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "timeline.query", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn timeline_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_timeline_call(caller, capability, payload);
        if let Err(err) = &result
            && err.code() == "locked"
        {
            self.forget_timeline()?;
        }
        result
    }

    fn stage_timeline_window(&self, start_ns: i64, end_ns: i64) -> Result<(), PluginError> {
        let storage = &self.trust_storage;
        let store = match &storage.seal {
            Some(seal) => Hybrid::open_sealed(&storage.user, seal.clone())?,
            None => Hybrid::open(&storage.user)?,
        };
        let events = store.all_events_in_time(start_ns, end_ns, 1024)?;
        let mut entries = Vec::with_capacity(events.len());
        for ev in events {
            let track = ev.source.provider.as_str().to_owned();
            let seq = ev.sequence.get();
            let unix_ns = ev.time.unix_ns.get();
            match ev.record {
                Record::Observation {
                    event_type,
                    subject,
                    attribution,
                    completeness,
                    ..
                } => {
                    let (subject_kind, subject_id) = match subject {
                        Some(s) => (s.kind.as_str().to_owned(), s.id.as_str().to_owned()),
                        None => (String::new(), String::new()),
                    };
                    let (confidence, evidence) = match attribution {
                        Attribution::Observed { evidence } => {
                            ("observed", evidence.as_str().to_owned())
                        }
                        Attribution::Inferred { evidence } => {
                            ("inferred", evidence.as_str().to_owned())
                        }
                        Attribution::Unknown => ("unknown", "unknown".to_owned()),
                    };
                    let comp = match completeness {
                        Completeness::Complete => "complete".to_owned(),
                        Completeness::Partial { reason } => format!("partial:{}", reason.as_str()),
                    };
                    entries.push(json!({
                        "seq": seq,
                        "track": track,
                        "event_type": event_type.as_str(),
                        "unix_ns": unix_ns,
                        "subject_kind": subject_kind,
                        "subject_id": subject_id,
                        "confidence": confidence,
                        "evidence": evidence,
                        "completeness": comp,
                        "is_gap": false,
                        "gap_reason": ""
                    }));
                }
                Record::Gap { reason, .. } => {
                    let r = gap_reason_str(reason);
                    entries.push(json!({
                        "seq": seq,
                        "track": track,
                        "event_type": format!("gap.{r}"),
                        "unix_ns": unix_ns,
                        "subject_kind": "gap",
                        "subject_id": r,
                        "confidence": "observed",
                        "evidence": format!("gap-seq-{seq}"),
                        "completeness": "partial",
                        "is_gap": true,
                        "gap_reason": r
                    }));
                }
            }
        }
        let state_dir = self.tree_path("state", PLUGIN)?;
        let snap = json!({
            "start_ns": start_ns,
            "end_ns": end_ns,
            "entries": entries
        });
        let bytes = serde_json::to_vec(&snap)
            .map_err(|e| PluginError::new("invalid_record", e.to_string()))?;
        let dest = state_dir.join("window.json");
        let tmp = state_dir.join("window.json.tmp");
        fs::write(&tmp, &bytes)?;
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&tmp, &dest)?;
        Ok(())
    }

    fn authorized_timeline_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(
            capability,
            "timeline.query" | "timeline.playback" | "timeline.export"
        ) {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.timeline",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "timeline plugin is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("timeline payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
        let allowed_roots: Vec<PathBuf> = scope
            .roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok().map(|c| crate::drive_path(&c)))
            .collect();

        let mut body_val: Value =
            serde_json::from_str(payload).map_err(|_| invalid("invalid timeline JSON payload"))?;
        let op = body_val
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        if capability == "timeline.query" && op == "load" {
            let start_ns = body_val
                .get("start_ns")
                .and_then(Value::as_i64)
                .unwrap_or(i64::MIN);
            let end_ns = body_val
                .get("end_ns")
                .and_then(Value::as_i64)
                .unwrap_or(i64::MAX);
            if start_ns > end_ns {
                return Err(invalid("timeline start_ns must be <= end_ns"));
            }
            self.stage_timeline_window(start_ns, end_ns)?;
            if let Some(obj) = body_val.as_object_mut() {
                obj.remove("start_ns");
                obj.remove("end_ns");
            }
        } else if capability == "timeline.export" && op == "range" {
            let dest = body_val
                .get("dest_path")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("dest_path is required"))?;
            let verified = verify_export_dest(Path::new(dest), &allowed_roots)?;
            body_val["dest_path"] = json!(verified);
        }

        self.timeline_caller = Some(caller.to_owned());
        let body = body_val.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded timeline payload exceeds 1024-byte limit"));
        }
        let detail = self.invoke_raw(PLUGIN, capability, &body)?;

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during timeline operation"));
        }

        if !self.budget_paused && self.require_grant(PLUGIN, Permission::EventPublish).is_ok() {
            let ev_type = match (capability, op.as_str()) {
                ("timeline.query", "load") => Some("timeline.queried"),
                ("timeline.export", "range") => Some("timeline.exported"),
                _ => None,
            };
            if let Some(ev_name) = ev_type
                && let Some(bus) = self.bus.clone()
            {
                self.timeline_sequence = self.timeline_sequence.saturating_add(1);
                let ev = timeline_event(&self.epoch, self.timeline_sequence, ev_name)?;
                bus.publish(ev)
                    .map_err(|error| PluginError::new(error.error.code(), error.error.detail()))?;
            }
        }

        Ok(detail)
    }
}

fn timeline_event(epoch: &str, sequence: u64, event_type: &str) -> Result<Event, PluginError> {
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
                kind: Id::new("timeline")
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
                id: Id::new(format!("window-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("timeline-seq-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            },
            completeness: Completeness::Complete,
        },
    })
}
