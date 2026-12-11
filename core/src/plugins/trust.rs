//! 033 的宿主授权与本地证据关联。采集子进程只收到一个已授权的规范路径。
use std::fs;
use std::io;
#[cfg(windows)]
use std::path::Component;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_protocols::{Id, Permission, Record};

use super::{PluginError, PluginHost};
use crate::platform::Anchor;
use crate::{Batch, Hybrid, ObjectRecord, drive_path, vault};

pub(super) const PLUGIN: &str = "strata.trust";
pub(super) const PROGRAM: &str = "winstrata-strata-trust";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-trust/manifest.json");

pub(crate) struct TrustStorage {
    pub(crate) user: Anchor,
    pub(crate) workspace: String,
    pub(crate) seal: Option<vault::Seal>,
    pub(crate) saved_scope: Option<crate::CollectionScope>,
    pub(crate) host_restricted: bool,
}

pub(super) struct Active {
    caller: String,
    ticket: u64,
    requested: PathBuf,
    target: PathBuf,
    last_contact: Instant,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Inspect { path: PathBuf },
    Poll { path: PathBuf, job: u64 },
    Cancel { path: PathBuf, job: u64 },
}

fn denied() -> PluginError {
    PluginError::new(
        "permission_denied",
        "file is outside the authorized inspection scope",
    )
}
fn invalid() -> PluginError {
    PluginError::new("invalid_record", "invalid trust response")
}
fn file_error(e: io::Error) -> PluginError {
    let code = match e.kind() {
        io::ErrorKind::NotFound => "missing",
        io::ErrorKind::PermissionDenied | io::ErrorKind::InvalidInput => "permission_denied",
        _ => "unavailable",
    };
    PluginError::new(code, "local file is unavailable")
}

impl PluginHost {
    pub(super) fn cancel_trust_on_scope_change(
        &mut self,
        scope: &crate::CollectionScope,
    ) -> Result<(), PluginError> {
        if self.trust_job.is_some()
            && (!self.trust_storage.host_restricted || scope != &self.collection_scope)
        {
            self.invoke_raw(PLUGIN, "trust.inspect", r#"{"op":"cancel"}"#)?;
            self.trust_job = None;
        }
        Ok(())
    }

    fn trust_scope(&mut self) -> Result<crate::CollectionScope, PluginError> {
        let storage = &self.trust_storage;
        let config = crate::storage::Config::load(&storage.user, &self.user)?;
        if config.workspace_id() != storage.workspace {
            return Err(denied());
        }
        let mut saved = crate::onboarding::read_at(&storage.user)?.scope;
        saved.roots = config.settings.monitored_roots;
        saved.validate()?;
        if self
            .trust_storage
            .saved_scope
            .as_ref()
            .is_some_and(|old| old != &saved)
            && self.trust_job.is_some()
        {
            self.invoke_raw(PLUGIN, "trust.inspect", r#"{"op":"cancel"}"#)?;
            self.trust_job = None;
        }
        self.trust_storage.saved_scope = Some(saved.clone());
        Ok(saved)
    }

    fn trust_path(
        &self,
        scope: &crate::CollectionScope,
        path: &Path,
    ) -> Result<(PathBuf, Anchor), PluginError> {
        crate::storage::validate_path(path).map_err(|_| denied())?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
            let drive = match path.components().next() {
                Some(Component::Prefix(p)) => match p.kind() {
                    std::path::Prefix::Disk(d) => d,
                    _ => return Err(denied()),
                },
                _ => return Err(denied()),
            };
            let root = [u16::from(drive), 58, 92, 0];
            // 仅本地可移动盘、固定盘、光驱与 RAM 盘；先检查盘符，再解析任何子路径。
            if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 5 | 6) {
                return Err(denied());
            }
            for part in path.components() {
                if let Component::Normal(name) = part {
                    let stem = name.to_string_lossy();
                    let stem = stem
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .trim_end()
                        .to_uppercase();
                    if name.encode_wide().any(|w| w < 32 || w == 58)
                        || name.to_string_lossy().ends_with([' ', '.'])
                        || matches!(
                            stem.as_str(),
                            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
                        )
                        || ["COM", "LPT"].iter().any(|p| {
                            stem.strip_prefix(p)
                                .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
                        })
                    {
                        return Err(denied());
                    }
                }
            }
        }
        if !scope.admits_file(path)
            || self.trust_storage.host_restricted && !self.collection_scope.admits_file(path)
        {
            return Err(denied());
        }
        let parent = Anchor::open(path.parent().ok_or_else(denied)?).map_err(file_error)?;
        let meta = fs::symlink_metadata(path).map_err(file_error)?;
        if !meta.is_file() {
            return Err(denied());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(denied());
            }
        }
        let target = fs::canonicalize(path).map_err(file_error)?;
        let admits_target = |scope: &crate::CollectionScope| {
            let mut canonical_scope = scope.clone();
            canonical_scope.roots = scope
                .roots
                .iter()
                .filter(|root| crate::scope::under_root(path, root))
                .filter_map(|root| fs::canonicalize(root).ok())
                .filter(|root| target.starts_with(root))
                .map(|r| drive_path(&r))
                .collect();
            canonical_scope.admits_file(&drive_path(&target))
        };
        if !admits_target(scope)
            || self.trust_storage.host_restricted && !admits_target(&self.collection_scope)
        {
            return Err(denied());
        }
        let user = fs::canonicalize(self.trust_storage.user.io_path()).map_err(file_error)?;
        let own = target.starts_with(user.parent().ok_or_else(denied)?);
        if !self.protect_observation(&json!({"event":"trust.inspect","kind":"ordinary","seq":0,"actor":if own {"self"}else{"other"}}).to_string())? {
            return Err(denied());
        }
        Ok((target, parent))
    }

    fn trust_unlocked(&self) -> Result<(), PluginError> {
        let storage = &self.trust_storage;
        if crate::vault::exists(&storage.user)? {
            if !storage.seal.as_ref().is_some_and(|s| {
                !s.is_locked() && s.workspace() == storage.workspace && s.user() == self.user
            }) {
                return Err(PluginError::new(
                    "locked",
                    "unlock this user's workspace to inspect files",
                ));
            }
        } else if storage.seal.is_some() {
            return Err(denied());
        }
        Ok(())
    }

    pub(super) fn trust_call(
        &mut self,
        caller: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if self.live.get(PLUGIN).is_some_and(|p| p.paused) {
            return Err(PluginError::new("paused", "trust inspection is paused"));
        }
        let request: Request = serde_json::from_str(payload)
            .map_err(|_| PluginError::new("invalid_input", "expected a file inspection request"))?;
        if let Request::Cancel { ref path, job } = request {
            if !self
                .trust_job
                .as_ref()
                .is_some_and(|a| a.caller == caller && a.ticket == job && a.requested == *path)
            {
                return Err(denied());
            }
            self.invoke_raw(PLUGIN, "trust.inspect", r#"{"op":"cancel"}"#)?;
            self.trust_job = None;
            return Ok(r#"{"state":"cancelled"}"#.into());
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
        let path = match &request {
            Request::Inspect { path } | Request::Poll { path, .. } => path,
            Request::Cancel { .. } => unreachable!(),
        };
        if matches!(request, Request::Inspect { .. }) {
            let (target, _parent) = self.trust_path(&scope, path)?;
            if self.trust_job.as_ref().is_some_and(|job| {
                job.caller != caller && job.last_contact.elapsed() < Duration::from_secs(60)
            }) {
                return Err(PluginError::new("busy", "another inspection is active"));
            }
            let raw = self.invoke_raw(
                PLUGIN,
                "trust.inspect",
                &json!({"op":"inspect","path":target}).to_string(),
            )?;
            let v: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
            let ticket = v["job"].as_u64().ok_or_else(invalid)?;
            self.trust_job = Some(Active {
                caller: caller.to_owned(),
                requested: path.clone(),
                target,
                ticket,
                last_contact: Instant::now(),
            });
            return Ok(raw);
        }
        let Request::Poll { job, .. } = request else {
            unreachable!()
        };
        let active = self
            .trust_job
            .as_mut()
            .filter(|a| a.caller == caller && a.ticket == job && a.requested == *path)
            .ok_or_else(denied)?;
        active.last_contact = Instant::now();
        let target = active.target.clone();
        let raw = match self.invoke_raw(
            PLUGIN,
            "trust.inspect",
            &json!({"op":"poll","path":target,"job":job}).to_string(),
        ) {
            Ok(raw) => raw,
            Err(e) => {
                self.trust_job = None;
                return Err(e);
            }
        };
        let v: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        if v["state"] == "pending" {
            return Ok(raw);
        }
        let n = v["bytes"]
            .as_u64()
            .filter(|n| (1..=256 * 1024).contains(n))
            .ok_or_else(invalid)? as usize;
        let mut text = String::with_capacity(n);
        while text.len() < n {
            let chunk = self.invoke_raw(
                PLUGIN,
                "trust.inspect",
                &json!({"op":"part","job":job,"offset":text.len()}).to_string(),
            )?;
            if chunk.is_empty() || chunk.len() > n - text.len() {
                return Err(invalid());
            }
            text.push_str(&chunk);
        }
        let mut report: Value = serde_json::from_str(&text).map_err(|_| invalid())?;
        let canonical = drive_path(&target);
        let observed = report["observed_unix_ns"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(invalid)?;
        report["source_observation"] = self.trust_source(path, &canonical, observed);
        self.save_trust_observation(&canonical, &mut report)?;
        self.trust_job = None;
        Ok(report.to_string())
    }

    fn trust_source(&self, path: &Path, canonical: &Path, observed: i64) -> Value {
        let Some(trace) = &self.trace else {
            return Value::Null;
        };
        trace.query().into_iter().rev().find_map(|event| {
            let Record::Observation{event_type,subject:Some(subject),process,..}=event.record else {return None;};
            let subject=drive_path(Path::new(subject.id.as_str()));
            if event.time.unix_ns.get()>observed || (subject!=path && subject!=canonical) {return None;}
            if process.as_ref().is_some_and(|p|p.pid==std::process::id() || self.live.values().any(|l|l.pid()==p.pid)) {return None;}
            Some(json!({"association":"observed_at_path","source":event.source,"sequence":event.sequence,"time":event.time,"event_type":event_type,"process":process}))
        }).unwrap_or(Value::Null)
    }

    fn save_trust_observation(&self, path: &Path, report: &mut Value) -> Result<(), PluginError> {
        self.trust_unlocked()?;
        let storage = &self.trust_storage;
        let mut store = match &storage.seal {
            Some(seal) => Hybrid::open_sealed(&storage.user, seal.clone())?,
            None => Hybrid::open(&storage.user)?,
        };
        let path = path.to_str().ok_or_else(invalid)?;
        let digest = crate::sha256_reader(path.as_bytes())?;
        let key = digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let id = Id::new(format!("trust.{key}")).map_err(|_| invalid())?;
        let previous = store
            .get_object(&id)?
            .and_then(|o| o.body.get("current").cloned());
        let evidence = json!({"identity":report["identity"],"sha256":report["sha256"],"signature":report["signature"],
            "zone":report["zone"],"source_observation":report["source_observation"],"observed_unix_ns":report["observed_unix_ns"]});
        let kind = match &previous {
            None => "baseline_missing",
            Some(p)
                if p["identity"]["volume"] != evidence["identity"]["volume"]
                    || p["identity"]["file_id"] != evidence["identity"]["file_id"] =>
            {
                "replaced"
            }
            Some(p) if p["sha256"] != evidence["sha256"] => "content_changed",
            Some(p) if p["signature"] != evidence["signature"] || p["zone"] != evidence["zone"] => {
                "evidence_changed"
            }
            _ => "unchanged",
        };
        if kind != "unchanged"
            || previous.as_ref().is_some_and(|p| {
                p["source_observation"] != evidence["source_observation"]
                    || p["identity"] != evidence["identity"]
            })
        {
            let mut batch = Batch::new();
            let body =
                json!({"path":path,"current":evidence,"previous":previous,"difference":kind});
            batch.put_object(ObjectRecord {
                id,
                kind: Id::new("trust.file").map_err(|_| invalid())?,
                body: body.as_object().unwrap().clone(),
            })?;
            store.commit(batch)?;
        }
        report["difference"] = json!({"kind":kind,"before":previous});
        Ok(())
    }
}
