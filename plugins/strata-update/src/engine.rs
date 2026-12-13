//! 计划 036（`strata.update`）只读更新观测与差异追踪引擎。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;

use crate::model::{
    MAX_CHANGES, MAX_FRAME_TEXT, MAX_ITEMS, PersistedUpdateState, UpdateChange, UpdateItem,
    sanitize,
};
use crate::platform::{capture_os_updates, now_ns};

#[derive(Deserialize)]
struct ScopedUpdateManifest {
    #[serde(default)]
    items: Vec<UpdateItem>,
    #[serde(default)]
    reboot_pending: bool,
    #[serde(default)]
    reboot_reasons: Vec<String>,
}

pub struct UpdateEngine {
    state_dir: PathBuf,
    state: PersistedUpdateState,
    sample_id: String,
    sample_caller: String,
    sample_seq: u64,
}

impl UpdateEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        let state = load_state(&state_dir).unwrap_or_default();
        Self {
            state_dir,
            state,
            sample_id: String::new(),
            sample_caller: String::new(),
            sample_seq: 0,
        }
    }

    pub fn forget_cache(&mut self) {
        self.sample_id.clear();
        self.sample_caller.clear();
    }

    fn persist(&self) {
        let _ = save_state(&self.state_dir, &self.state);
    }

    fn push_change(
        &mut self,
        ts_ns: u64,
        kind: &str,
        id: &str,
        before: &str,
        after: &str,
        detail: &str,
    ) {
        self.state.next_seq = self.state.next_seq.saturating_add(1);
        self.state.changes.push(UpdateChange {
            seq: self.state.next_seq,
            ts_ns,
            kind: sanitize(kind, 24),
            id: sanitize(id, 64),
            before: sanitize(before, 48),
            after: sanitize(after, 48),
            detail: sanitize(detail, 80),
        });
        if self.state.changes.len() > MAX_CHANGES {
            let drop_n = self.state.changes.len() - MAX_CHANGES;
            self.state.changes.drain(0..drop_n);
        }
    }

    pub fn scan(
        &mut self,
        caller: &str,
        include_os: bool,
        cache_dirs: &[PathBuf],
    ) -> Result<String, &'static str> {
        let ts_ns = now_ns();
        let mut snap = capture_os_updates(include_os, cache_dirs);
        // 支持读取宿主已授权目录内只读更新状态清单（updates.json），便于跨平台复现更新/驱动/功能/错误变化
        for dir in cache_dirs {
            let manifest_file = dir.join("updates.json");
            if let Ok(raw) = fs::read_to_string(&manifest_file) {
                if let Ok(scoped) = serde_json::from_str::<ScopedUpdateManifest>(&raw) {
                    for mut item in scoped.items {
                        if snap.items.len() >= MAX_ITEMS {
                            snap.partial = true;
                            break;
                        }
                        item.kind = sanitize(&item.kind, 16);
                        item.id = sanitize(&item.id, 64);
                        item.title = sanitize(&item.title, 64);
                        item.state = sanitize(&item.state, 32);
                        item.version = sanitize(&item.version, 32);
                        item.detail = sanitize(&item.detail, 80);
                        snap.items.push(item);
                    }
                    if scoped.reboot_pending {
                        snap.reboot_pending = true;
                        for r in scoped.reboot_reasons {
                            let clean = sanitize(&r, 48);
                            if !clean.is_empty() && !snap.reboot_reasons.contains(&clean) {
                                snap.reboot_reasons.push(clean);
                            }
                        }
                    }
                }
            }
        }

        let mut next_items = BTreeMap::new();
        for item in snap.items {
            let key = format!("{}:{}", item.kind, item.id);
            next_items.insert(key, item);
        }

        let is_first = !self.state.initialized;
        let mut new_kbs = 0u32;
        let mut changed_drivers = 0u32;
        let mut changed_features = 0u32;
        let mut new_errors = 0u32;
        let mut reboot_changed = false;

        if !is_first {
            for (key, item) in &next_items {
                match self.state.items.get(key) {
                    None => {
                        match item.kind.as_str() {
                            "kb" => new_kbs += 1,
                            "driver" => changed_drivers += 1,
                            "feature" => changed_features += 1,
                            "error" => new_errors += 1,
                            _ => {}
                        }
                        self.push_change(
                            ts_ns,
                            &item.kind,
                            &item.id,
                            "absent",
                            &format!("{}:{}", item.state, item.version),
                            &item.title,
                        );
                    }
                    Some(prev) if prev.state != item.state || prev.version != item.version => {
                        match item.kind.as_str() {
                            "kb" => new_kbs += 1,
                            "driver" => changed_drivers += 1,
                            "feature" => changed_features += 1,
                            "error" => new_errors += 1,
                            _ => {}
                        }
                        self.push_change(
                            ts_ns,
                            &item.kind,
                            &item.id,
                            &format!("{}:{}", prev.state, prev.version),
                            &format!("{}:{}", item.state, item.version),
                            &item.title,
                        );
                    }
                    Some(_) => {}
                }
            }
            if snap.reboot_pending && !self.state.reboot_pending {
                reboot_changed = true;
                self.push_change(
                    ts_ns,
                    "reboot",
                    "pending_restart",
                    "clear",
                    "pending",
                    &snap.reboot_reasons.join(","),
                );
            }
        }

        self.state.initialized = true;
        self.state.last_scan_ns = ts_ns;
        self.state.items = next_items;
        self.state.reboot_pending = snap.reboot_pending;
        self.state.reboot_reasons = snap.reboot_reasons;
        self.state.caches = snap.caches;

        self.sample_seq = self.sample_seq.saturating_add(1);
        self.sample_id = format!("upd-{}", self.sample_seq);
        self.sample_caller = caller.to_owned();
        self.persist();

        let kbs = self.count_kind("kb");
        let drivers = self.count_kind("driver");
        let features = self.count_kind("feature");
        let errors = self.count_kind("error");
        let cache_logical: u64 = self.state.caches.iter().map(|c| c.logical).sum();
        let cache_actual: u64 = self.state.caches.iter().map(|c| c.actual).sum();
        let reasons: Vec<String> = self
            .state
            .reboot_reasons
            .iter()
            .take(4)
            .map(|r| sanitize(r, 32))
            .collect();

        let resp = json!({
            "sample": self.sample_id,
            "scanned_ns": ts_ns.to_string(),
            "source": snap.source,
            "kbs": kbs,
            "drivers": drivers,
            "features": features,
            "errors": errors,
            "reboot_pending": self.state.reboot_pending,
            "reboot_reasons": reasons,
            "reboot_changed": reboot_changed,
            "cache_logical": cache_logical,
            "cache_actual": cache_actual,
            "new_kbs": new_kbs,
            "changed_drivers": changed_drivers,
            "changed_features": changed_features,
            "new_errors": new_errors,
            "partial": snap.partial
        })
        .to_string();
        fit_frame(resp)
    }

    fn count_kind(&self, kind: &str) -> usize {
        self.state
            .items
            .values()
            .filter(|item| item.kind == kind)
            .count()
    }

    pub fn list_items(
        &self,
        caller: &str,
        sample: &str,
        kind: &str,
        offset: usize,
    ) -> Result<String, &'static str> {
        if self.sample_id.is_empty() || self.sample_id != sample || self.sample_caller != caller {
            return Err("missing");
        }
        let filtered: Vec<&UpdateItem> = self
            .state
            .items
            .values()
            .filter(|i| kind.is_empty() || kind == "all" || i.kind == kind)
            .collect();
        let total = filtered.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, item) in filtered.iter().enumerate().skip(offset) {
            let row = json!({
                "kind": item.kind,
                "id": sanitize(&item.id, 48),
                "title": sanitize(&item.title, 48),
                "st": sanitize(&item.state, 24),
                "ver": sanitize(&item.version, 24)
            });
            rows.push(row);
            let candidate = json!({
                "sample": sample,
                "total": total,
                "next": if idx + 1 < total { Some(idx + 1) } else { None },
                "rows": rows
            })
            .to_string();
            if candidate.len() > MAX_FRAME_TEXT {
                rows.pop();
                next = Some(idx);
                break;
            }
            next = if idx + 1 < total { Some(idx + 1) } else { None };
        }
        fit_frame(
            json!({
                "sample": sample,
                "total": total,
                "next": next,
                "rows": rows
            })
            .to_string(),
        )
    }

    pub fn list_changes(
        &self,
        caller: &str,
        sample: &str,
        offset: usize,
    ) -> Result<String, &'static str> {
        if self.sample_id.is_empty() || self.sample_id != sample || self.sample_caller != caller {
            return Err("missing");
        }
        let total = self.state.changes.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, ch) in self.state.changes.iter().enumerate().skip(offset) {
            let row = json!({
                "seq": ch.seq,
                "ts": ch.ts_ns.to_string(),
                "kind": ch.kind,
                "id": sanitize(&ch.id, 40),
                "bef": sanitize(&ch.before, 32),
                "aft": sanitize(&ch.after, 32)
            });
            rows.push(row);
            let candidate = json!({
                "sample": sample,
                "total": total,
                "next": if idx + 1 < total { Some(idx + 1) } else { None },
                "rows": rows
            })
            .to_string();
            if candidate.len() > MAX_FRAME_TEXT {
                rows.pop();
                next = Some(idx);
                break;
            }
            next = if idx + 1 < total { Some(idx + 1) } else { None };
        }
        fit_frame(
            json!({
                "sample": sample,
                "total": total,
                "next": next,
                "rows": rows
            })
            .to_string(),
        )
    }

    pub fn cache_summary(&self) -> Result<String, &'static str> {
        let mut rows = Vec::new();
        for c in &self.state.caches {
            let row = json!({
                "lbl": sanitize(&c.label, 32),
                "st": c.status,
                "log": c.logical,
                "act": c.actual,
                "files": c.files,
                "inacc": c.inaccessible
            });
            rows.push(row);
            let candidate = json!({
                "reboot_pending": self.state.reboot_pending,
                "locations": rows
            })
            .to_string();
            if candidate.len() > MAX_FRAME_TEXT {
                rows.pop();
                break;
            }
        }
        fit_frame(
            json!({
                "reboot_pending": self.state.reboot_pending,
                "locations": rows
            })
            .to_string(),
        )
    }
}

fn fit_frame(text: String) -> Result<String, &'static str> {
    if text.len() <= MAX_FRAME_TEXT && !text.chars().any(char::is_control) {
        Ok(text)
    } else {
        Err("invalid_record")
    }
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

fn load_state(dir: &Path) -> io::Result<PersistedUpdateState> {
    let raw = fs::read_to_string(state_path(dir))?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn save_state(dir: &Path, state: &PersistedUpdateState) -> io::Result<()> {
    let target = state_path(dir);
    let tmp = dir.join("state.json.tmp");
    let body = serde_json::to_string(state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, body)?;
    if let Err(err) = fs::rename(&tmp, &target) {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target).map_err(|_| err)?;
        }
        #[cfg(not(windows))]
        {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
    }
    Ok(())
}
