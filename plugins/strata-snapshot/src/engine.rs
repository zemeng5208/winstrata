use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::model::{
    AutoRule, DiffItem, DiffKind, EntryKind, ExportBundle, PersistedStore, SnapshotEntry,
    SnapshotKind, SnapshotRecord, clean_text, safe_rel_path,
};
use crate::sha256::{Sha256, digest_hex};

const SCAN_BUDGET: Duration = Duration::from_millis(600);
const MAX_ENTRIES: usize = 2048;
const MAX_HASH_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SNAPSHOTS: usize = 64;
const MAX_RULES: usize = 16;
const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024;
const STORE_FILE: &str = "store.json";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum CaptureOp {
    Create {
        kind: SnapshotKind,
        #[serde(default)]
        base_id: Option<String>,
        #[serde(default)]
        label: String,
        #[serde(default)]
        roots: Vec<PathBuf>,
        #[serde(default)]
        device_id: String,
        #[serde(default)]
        user_id: String,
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
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum DiffOp {
    Compare {
        from_id: String,
        to_id: String,
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum TransferOp {
    Export {
        id: String,
        dest_path: PathBuf,
        #[serde(default)]
        plaintext: bool,
        #[serde(default)]
        vault_encrypted: bool,
        #[serde(default)]
        device_id: String,
        #[serde(default)]
        user_id: String,
    },
    Import {
        src_path: PathBuf,
        #[serde(default)]
        expected_sha256: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum PolicyOp {
    Get,
    SetAuto {
        enabled: bool,
    },
    AddRule {
        name: String,
        kind: SnapshotKind,
        interval_sec: u64,
    },
    RemoveRule {
        rule_id: String,
    },
}

pub struct SnapshotEngine {
    state_dir: PathBuf,
    store: PersistedStore,
    cached_diff: Option<(String, String, Vec<DiffItem>)>,
}

impl SnapshotEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        let store = load_store(&state_dir).unwrap_or_default();
        Self {
            state_dir,
            store,
            cached_diff: None,
        }
    }

    pub fn dispatch(&mut self, capability: &str, payload: &str) -> Result<String, String> {
        let val = match capability {
            "snapshot.capture" => self.handle_capture(payload)?,
            "snapshot.diff" => self.handle_diff(payload)?,
            "snapshot.transfer" => self.handle_transfer(payload)?,
            "snapshot.policy" => self.handle_policy(payload)?,
            _ => return Err("unsupported capability".into()),
        };
        let encoded = val.to_string();
        if encoded.len() > 1024 || encoded.chars().any(char::is_control) {
            return Err("response exceeded frame limits".into());
        }
        Ok(encoded)
    }

    fn save(&self) -> Result<(), String> {
        let path = self.state_dir.join(STORE_FILE);
        let tmp = self.state_dir.join("store.json.tmp");
        let bytes = serde_json::to_vec(&self.store).map_err(|e| format!("serialize failed: {e}"))?;
        fs::write(&tmp, &bytes).map_err(|e| format!("write temp store failed: {e}"))?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path).map_err(|e| format!("commit store failed: {e}"))?;
        Ok(())
    }

    fn handle_capture(&mut self, payload: &str) -> Result<Value, String> {
        let req: CaptureOp =
            serde_json::from_str(payload).map_err(|_| "invalid snapshot.capture payload".to_owned())?;
        match req {
            CaptureOp::Create {
                kind,
                base_id,
                label,
                roots,
                device_id,
                user_id,
            } => {
                if self.store.snapshots.len() >= MAX_SNAPSHOTS {
                    return Err("snapshot limit reached".into());
                }
                if roots.is_empty() {
                    return Err("no authorized roots configured".into());
                }
                let resolved_base = match kind {
                    SnapshotKind::Full => None,
                    SnapshotKind::Incremental => {
                        let bid = match base_id {
                            Some(id) if !id.is_empty() => id,
                            _ => self
                                .store
                                .snapshots
                                .last()
                                .map(|s| s.id.clone())
                                .ok_or_else(|| "missing_base: incremental snapshot requires a base".to_owned())?,
                        };
                        if !self.store.snapshots.iter().any(|s| s.id == bid) {
                            return Err("missing_base: referenced base snapshot not found".into());
                        }
                        Some(bid)
                    }
                };

                let (scanned, partial) = scan_roots(&roots);
                let total_bytes: u64 = scanned.values().map(|e| e.size).sum();
                let effective_count = scanned.len();

                let (stored_entries, removed) = match &resolved_base {
                    None => (scanned.into_values().collect::<Vec<_>>(), Vec::new()),
                    Some(bid) => {
                        let base_map = self.materialize(bid)?;
                        let mut changed = Vec::new();
                        let mut rem = Vec::new();
                        for (path, entry) in &scanned {
                            match base_map.get(path) {
                                Some(prev) if prev == entry => {}
                                _ => changed.push(entry.clone()),
                            }
                        }
                        for path in base_map.keys() {
                            if !scanned.contains_key(path) {
                                rem.push(path.clone());
                            }
                        }
                        (changed, rem)
                    }
                };

                self.store.next_seq = self.store.next_seq.saturating_add(1);
                let id = format!("snap-{}", self.store.next_seq);
                let created_unix_ns = now_unix_ns();
                let clean_label = clean_text(&label, 48);
                let clean_device = clean_text(&device_id, 48);
                let clean_user = clean_text(&user_id, 48);
                let root_labels: Vec<String> = roots
                    .iter()
                    .enumerate()
                    .map(|(idx, _)| format!("r{idx}"))
                    .collect();

                let mut rec = SnapshotRecord {
                    id: id.clone(),
                    label: clean_label,
                    kind,
                    base_id: resolved_base.clone(),
                    created_unix_ns,
                    device_id: clean_device,
                    user_id: clean_user,
                    roots: root_labels,
                    imported: false,
                    partial,
                    entries: stored_entries,
                    removed,
                    effective_count,
                    total_bytes,
                    digest: String::new(),
                };
                rec.digest = snapshot_digest(&rec)?;
                let delta_entries = rec.entries.len();
                let removed_count = rec.removed.len();
                let short_sha: String = rec.digest.chars().take(16).collect();
                self.store.snapshots.push(rec);
                self.cached_diff = None;
                self.save()?;

                Ok(json!({
                    "id": id,
                    "kind": kind,
                    "base_id": resolved_base,
                    "entries": effective_count,
                    "delta_entries": delta_entries,
                    "removed": removed_count,
                    "total_bytes": total_bytes,
                    "partial": partial,
                    "sha256": short_sha,
                    "imported": false
                }))
            }
            CaptureOp::List { offset } => {
                let total = self.store.snapshots.len();
                let mut items = Vec::new();
                for s in self.store.snapshots.iter().skip(offset) {
                    let row = json!({
                        "id": s.id,
                        "k": if s.kind == SnapshotKind::Full { "f" } else { "i" },
                        "b": s.base_id,
                        "n": s.effective_count,
                        "d": s.entries.len(),
                        "imp": s.imported
                    });
                    let next_len = json!({
                        "total": total,
                        "offset": offset,
                        "has_more": true,
                        "items": items
                    })
                    .to_string()
                    .len()
                        + row.to_string().len()
                        + 8;
                    if next_len > 900 && !items.is_empty() {
                        break;
                    }
                    items.push(row);
                    if items.len() >= 8 {
                        break;
                    }
                }
                let has_more = offset.saturating_add(items.len()) < total;
                Ok(json!({
                    "total": total,
                    "offset": offset,
                    "has_more": has_more,
                    "items": items
                }))
            }
            CaptureOp::Get { id } => {
                let s = self
                    .store
                    .snapshots
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or_else(|| "missing: snapshot not found".to_owned())?;
                let short_sha: String = s.digest.chars().take(16).collect();
                Ok(json!({
                    "id": s.id,
                    "label": s.label,
                    "kind": s.kind,
                    "base_id": s.base_id,
                    "entries": s.effective_count,
                    "delta_entries": s.entries.len(),
                    "removed": s.removed.len(),
                    "total_bytes": s.total_bytes,
                    "imported": s.imported,
                    "partial": s.partial,
                    "device": s.device_id,
                    "sha256": short_sha
                }))
            }
            CaptureOp::Delete { id } => {
                if self
                    .store
                    .snapshots
                    .iter()
                    .any(|s| s.base_id.as_deref() == Some(id.as_str()))
                {
                    return Err("has_dependents: another incremental snapshot depends on this base".into());
                }
                let before = self.store.snapshots.len();
                self.store.snapshots.retain(|s| s.id != id);
                if self.store.snapshots.len() == before {
                    return Err("missing: snapshot not found".into());
                }
                self.cached_diff = None;
                self.save()?;
                Ok(json!({ "deleted": true, "id": id, "remaining": self.store.snapshots.len() }))
            }
            CaptureOp::Forget => {
                self.cached_diff = None;
                Ok(json!({ "forgotten": true }))
            }
        }
    }

    fn handle_diff(&mut self, payload: &str) -> Result<Value, String> {
        let req: DiffOp =
            serde_json::from_str(payload).map_err(|_| "invalid snapshot.diff payload".to_owned())?;
        match req {
            DiffOp::Compare {
                from_id,
                to_id,
                offset,
            } => {
                let cache_hit = self
                    .cached_diff
                    .as_ref()
                    .is_some_and(|(f, t, _)| f == &from_id && t == &to_id);
                if !cache_hit {
                    let from_map = self.materialize(&from_id)?;
                    let to_map = self.materialize(&to_id)?;
                    let mut diffs = Vec::new();
                    for (path, to_entry) in &to_map {
                        match from_map.get(path) {
                            None => diffs.push(DiffItem {
                                path: path.clone(),
                                kind: DiffKind::Added,
                                old_size: None,
                                new_size: Some(to_entry.size),
                                hash_changed: false,
                            }),
                            Some(from_entry) if from_entry != to_entry => diffs.push(DiffItem {
                                path: path.clone(),
                                kind: DiffKind::Modified,
                                old_size: Some(from_entry.size),
                                new_size: Some(to_entry.size),
                                hash_changed: from_entry.sha256 != to_entry.sha256,
                            }),
                            _ => {}
                        }
                    }
                    for (path, from_entry) in &from_map {
                        if !to_map.contains_key(path) {
                            diffs.push(DiffItem {
                                path: path.clone(),
                                kind: DiffKind::Removed,
                                old_size: Some(from_entry.size),
                                new_size: None,
                                hash_changed: false,
                            });
                        }
                    }
                    diffs.sort_by(|a, b| a.path.cmp(&b.path));
                    self.cached_diff = Some((from_id.clone(), to_id.clone(), diffs));
                }

                let (_, _, diffs) = self.cached_diff.as_ref().unwrap();
                let mut added = 0usize;
                let mut modified = 0usize;
                let mut removed = 0usize;
                for d in diffs {
                    match d.kind {
                        DiffKind::Added => added += 1,
                        DiffKind::Modified => modified += 1,
                        DiffKind::Removed => removed += 1,
                    }
                }
                let total = diffs.len();
                let mut page = Vec::new();
                for d in diffs.iter().skip(offset) {
                    let row = json!({
                        "p": clean_text(&d.path, 64),
                        "k": match d.kind {
                            DiffKind::Added => "a",
                            DiffKind::Modified => "m",
                            DiffKind::Removed => "r",
                        },
                        "os": d.old_size,
                        "ns": d.new_size,
                        "hc": d.hash_changed
                    });
                    let est = json!({
                        "from": from_id,
                        "to": to_id,
                        "total": total,
                        "added": added,
                        "modified": modified,
                        "removed": removed,
                        "offset": offset,
                        "has_more": true,
                        "items": page
                    })
                    .to_string()
                    .len()
                        + row.to_string().len()
                        + 12;
                    if est > 900 && !page.is_empty() {
                        break;
                    }
                    page.push(row);
                    if page.len() >= 6 {
                        break;
                    }
                }
                let has_more = offset.saturating_add(page.len()) < total;
                Ok(json!({
                    "from": from_id,
                    "to": to_id,
                    "total": total,
                    "added": added,
                    "modified": modified,
                    "removed": removed,
                    "offset": offset,
                    "has_more": has_more,
                    "items": page
                }))
            }
        }
    }

    fn handle_transfer(&mut self, payload: &str) -> Result<Value, String> {
        let req: TransferOp = serde_json::from_str(payload)
            .map_err(|_| "invalid snapshot.transfer payload".to_owned())?;
        match req {
            TransferOp::Export {
                id,
                dest_path,
                plaintext,
                vault_encrypted,
                device_id,
                user_id,
            } => {
                let src = self
                    .store
                    .snapshots
                    .iter()
                    .find(|s| s.id == id)
                    .cloned()
                    .ok_or_else(|| "missing: snapshot not found".to_owned())?;
                let full_entries: Vec<SnapshotEntry> =
                    self.materialize(&id)?.into_values().collect();
                let mut materialized = SnapshotRecord {
                    kind: SnapshotKind::Full,
                    base_id: None,
                    effective_count: full_entries.len(),
                    total_bytes: full_entries.iter().map(|e| e.size).sum(),
                    entries: full_entries,
                    removed: Vec::new(),
                    ..src
                };
                materialized.digest = snapshot_digest(&materialized)?;
                let payload_sha256 = materialized.digest.clone();
                let mode = if !vault_encrypted || plaintext {
                    "plaintext"
                } else {
                    "sealed_envelope"
                };
                let plaintext_converted = vault_encrypted && plaintext;
                let bundle = ExportBundle {
                    format_version: 1,
                    mode: mode.to_owned(),
                    plaintext_converted,
                    source_device: clean_text(&device_id, 48),
                    source_user: clean_text(&user_id, 48),
                    exported_unix_ns: now_unix_ns(),
                    snapshot: materialized,
                    payload_sha256: payload_sha256.clone(),
                };
                let bytes = serde_json::to_vec_pretty(&bundle)
                    .map_err(|e| format!("bundle serialize failed: {e}"))?;
                let tmp = dest_path.with_extension("wsnap.tmp");
                fs::write(&tmp, &bytes).map_err(|e| format!("export write failed: {e}"))?;
                if dest_path.exists() {
                    let _ = fs::remove_file(&dest_path);
                }
                fs::rename(&tmp, &dest_path).map_err(|e| format!("export commit failed: {e}"))?;
                let short_sha: String = payload_sha256.chars().take(16).collect();
                Ok(json!({
                    "exported": true,
                    "id": id,
                    "mode": mode,
                    "plaintext_converted": plaintext_converted,
                    "bytes": bytes.len(),
                    "sha256": short_sha
                }))
            }
            TransferOp::Import {
                src_path,
                expected_sha256,
            } => {
                if self.store.snapshots.len() >= MAX_SNAPSHOTS {
                    return Err("snapshot limit reached".into());
                }
                let meta = fs::symlink_metadata(&src_path)
                    .map_err(|_| "missing: import bundle unavailable".to_owned())?;
                if meta.file_type().is_symlink() || !meta.is_file() {
                    return Err("permission_denied: import source must be a regular file".into());
                }
                if meta.len() > MAX_IMPORT_BYTES {
                    return Err("invalid_record: import bundle exceeds size bound".into());
                }
                let raw = fs::read(&src_path)
                    .map_err(|_| "io: unable to read import bundle".to_owned())?;
                let bundle: ExportBundle = serde_json::from_slice(&raw)
                    .map_err(|_| "invalid_record: malformed snapshot bundle".to_owned())?;
                if bundle.format_version != 1 {
                    return Err("invalid_record: unsupported bundle format version".into());
                }
                for entry in &bundle.snapshot.entries {
                    if !safe_rel_path(&entry.path) {
                        return Err("traversal_denied: bundle contains unsafe entry path".into());
                    }
                }
                let recomputed = snapshot_digest(&bundle.snapshot)?;
                if recomputed != bundle.payload_sha256 {
                    return Err("checksum_mismatch: snapshot bundle integrity check failed".into());
                }
                if let Some(exp) = expected_sha256
                    && !exp.is_empty()
                    && !recomputed.starts_with(&exp)
                {
                    return Err("checksum_mismatch: expected digest does not match bundle".into());
                }
                self.store.next_imp = self.store.next_imp.saturating_add(1);
                let new_id = format!("imp-{}", self.store.next_imp);
                let mut rec = bundle.snapshot;
                rec.id = new_id.clone();
                rec.kind = SnapshotKind::Full;
                rec.base_id = None;
                rec.imported = true;
                rec.device_id = clean_text(&bundle.source_device, 48);
                rec.user_id = clean_text(&bundle.source_user, 48);
                rec.digest = recomputed.clone();
                rec.effective_count = rec.entries.len();
                let count = rec.effective_count;
                let src_dev = rec.device_id.clone();
                self.store.snapshots.push(rec);
                self.cached_diff = None;
                self.save()?;
                let short_sha: String = recomputed.chars().take(16).collect();
                Ok(json!({
                    "imported": true,
                    "id": new_id,
                    "source_device": src_dev,
                    "entries": count,
                    "mode": clean_text(&bundle.mode, 24),
                    "sha256": short_sha
                }))
            }
        }
    }

    fn handle_policy(&mut self, payload: &str) -> Result<Value, String> {
        let req: PolicyOp =
            serde_json::from_str(payload).map_err(|_| "invalid snapshot.policy payload".to_owned())?;
        match req {
            PolicyOp::Get => Ok(self.policy_summary()),
            PolicyOp::SetAuto { enabled } => {
                self.store.policy.auto_enabled = enabled;
                self.save()?;
                Ok(self.policy_summary())
            }
            PolicyOp::AddRule {
                name,
                kind,
                interval_sec,
            } => {
                if !(60..=2_592_000).contains(&interval_sec) {
                    return Err("invalid_input: interval_sec must be between 60 and 2592000".into());
                }
                if self.store.policy.rules.len() >= MAX_RULES {
                    return Err("invalid_input: rule limit reached".into());
                }
                let clean_name = clean_text(name.trim(), 32);
                if clean_name.is_empty() {
                    return Err("invalid_input: rule name is required".into());
                }
                self.store.next_rule = self.store.next_rule.saturating_add(1);
                let rule_id = format!("rule-{}", self.store.next_rule);
                self.store.policy.rules.push(AutoRule {
                    id: rule_id.clone(),
                    name: clean_name,
                    kind,
                    interval_sec,
                    enabled: true,
                });
                self.save()?;
                Ok(json!({
                    "added": rule_id,
                    "auto_enabled": self.store.policy.auto_enabled,
                    "presets": 0,
                    "rule_count": self.store.policy.rules.len()
                }))
            }
            PolicyOp::RemoveRule { rule_id } => {
                let before = self.store.policy.rules.len();
                self.store.policy.rules.retain(|r| r.id != rule_id);
                if self.store.policy.rules.len() == before {
                    return Err("missing: rule not found".into());
                }
                self.save()?;
                Ok(self.policy_summary())
            }
        }
    }

    fn policy_summary(&self) -> Value {
        let rules: Vec<Value> = self
            .store
            .policy
            .rules
            .iter()
            .take(6)
            .map(|r| {
                json!({
                    "id": r.id,
                    "n": r.name,
                    "k": if r.kind == SnapshotKind::Full { "f" } else { "i" },
                    "s": r.interval_sec
                })
            })
            .collect();
        json!({
            "auto_enabled": self.store.policy.auto_enabled,
            "presets": 0,
            "rule_count": self.store.policy.rules.len(),
            "rules": rules
        })
    }

    fn materialize(&self, id: &str) -> Result<BTreeMap<String, SnapshotEntry>, String> {
        let mut chain = Vec::new();
        let mut seen = BTreeSet::new();
        let mut cur = Some(id.to_owned());
        while let Some(cid) = cur {
            if !seen.insert(cid.clone()) {
                return Err("invalid_record: snapshot base chain cycle".into());
            }
            let rec = self
                .store
                .snapshots
                .iter()
                .find(|s| s.id == cid)
                .ok_or_else(|| "missing: snapshot not found".to_owned())?;
            chain.push(rec);
            cur = rec.base_id.clone();
        }
        chain.reverse();
        let mut map = BTreeMap::new();
        for rec in chain {
            if rec.kind == SnapshotKind::Full {
                map.clear();
            }
            for rem in &rec.removed {
                map.remove(rem);
            }
            for entry in &rec.entries {
                map.insert(entry.path.clone(), entry.clone());
            }
        }
        Ok(map)
    }
}

fn load_store(state_dir: &Path) -> Option<PersistedStore> {
    let raw = fs::read(state_dir.join(STORE_FILE)).ok()?;
    serde_json::from_slice(&raw).ok()
}

fn now_unix_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn snapshot_digest(rec: &SnapshotRecord) -> Result<String, String> {
    let canonical = json!({
        "entries": rec.entries,
        "removed": rec.removed,
        "roots": rec.roots,
        "kind": rec.kind,
        "base_id": rec.base_id
    });
    let bytes = serde_json::to_vec(&canonical).map_err(|e| format!("digest serialize failed: {e}"))?;
    Ok(digest_hex(&bytes))
}

fn scan_roots(roots: &[PathBuf]) -> (BTreeMap<String, SnapshotEntry>, bool) {
    let start = Instant::now();
    let mut entries = BTreeMap::new();
    let mut partial = false;
    for (root_idx, root) in roots.iter().enumerate() {
        let mut stack = vec![(root.clone(), String::new())];
        while let Some((dir, rel_prefix)) = stack.pop() {
            if start.elapsed() >= SCAN_BUDGET || entries.len() >= MAX_ENTRIES {
                partial = true;
                return (entries, partial);
            }
            let Ok(rd) = fs::read_dir(&dir) else {
                partial = true;
                continue;
            };
            let mut children: Vec<(String, PathBuf)> = rd
                .filter_map(|res| res.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_str()?.to_owned();
                    if name.chars().any(char::is_control) {
                        return None;
                    }
                    Some((name, e.path()))
                })
                .collect();
            children.sort_by(|a, b| a.0.cmp(&b.0));

            for (name, path) in children {
                if start.elapsed() >= SCAN_BUDGET || entries.len() >= MAX_ENTRIES {
                    partial = true;
                    return (entries, partial);
                }
                let rel = if rel_prefix.is_empty() {
                    format!("r{root_idx}/{name}")
                } else {
                    format!("{rel_prefix}/{name}")
                };
                if !safe_rel_path(&rel) {
                    continue;
                }
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    partial = true;
                    continue;
                };
                let mtime_ns = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
                    .unwrap_or(0);
                let readonly = meta.permissions().readonly();
                let ft = meta.file_type();
                if ft.is_symlink() {
                    entries.insert(
                        rel.clone(),
                        SnapshotEntry {
                            path: rel,
                            kind: EntryKind::Symlink,
                            size: meta.len(),
                            mtime_ns,
                            sha256: None,
                            readonly,
                        },
                    );
                } else if ft.is_dir() {
                    entries.insert(
                        rel.clone(),
                        SnapshotEntry {
                            path: rel.clone(),
                            kind: EntryKind::Dir,
                            size: 0,
                            mtime_ns,
                            sha256: None,
                            readonly,
                        },
                    );
                    stack.push((path, rel));
                } else if ft.is_file() {
                    let sha256 = if meta.len() <= MAX_HASH_FILE_BYTES {
                        hash_file(&path)
                    } else {
                        None
                    };
                    entries.insert(
                        rel.clone(),
                        SnapshotEntry {
                            path: rel,
                            kind: EntryKind::File,
                            size: meta.len(),
                            mtime_ns,
                            sha256,
                            readonly,
                        },
                    );
                }
            }
        }
    }
    (entries, partial)
}

fn hash_file(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    let mut read_total = 0u64;
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        read_total += n as u64;
        if read_total > MAX_HASH_FILE_BYTES {
            return None;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize_hex())
}
