//! 计划 037（`strata.security`）客观安全状态、证书、权限与非系统模块观测引擎。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;
use winstrata_kernel::capture as capture_system;
use winstrata_protocols::security_view::{Inspection, MODULE_LIMIT, Observation};

use crate::model::{
    MAX_CHANGES, MAX_FRAME_TEXT, MAX_ITEMS, PersistedSecurityState, SecurityChange, SecurityItem,
    sanitize,
};
use crate::platform::{capture_security, now_ns};

#[derive(Deserialize)]
struct ScopedSecurityManifest {
    #[serde(default)]
    items: Vec<SecurityItem>,
}

fn is_user_module(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !name.is_empty() && !lower.starts_with(r"c:\windows\")
        && !lower.starts_with("/usr/") && !lower.starts_with("/lib")
}

// 实时页只读取系统与用户明确选择的文件属性。模块由 Process 提供。
// 不导入目录里的 security.json，不读写持久基线或原生调用的游标。
pub fn live(input: &str) -> Result<String, &'static str> {
    let request: Inspection = serde_json::from_str(input).map_err(|_| "invalid_input")?;
    if request.audit_paths.len() > 4 { return Err("invalid_input"); }
    let mut snap = capture_security(true, &request.audit_paths);
    let observed_ns = now_ns().to_string();
    for (item, path) in snap.items.iter_mut().filter(|i| i.kind == "acl").zip(&request.audit_paths) {
        // 相同文件名和截断的显示名称都不能用作两个不同目标的标识。
        item.title = path.to_str().ok_or("invalid_input")?.to_owned();
        snap.partial |= matches!(item.state.as_str(), "inaccessible" | "restricted");
    }
    if let Some(modules) = request.modules {
        if modules.rows.len() > MODULE_LIMIT { return Err("resource_limit"); }
        snap.partial |= modules.partial;
        for row in modules.rows {
            if !is_user_module(&row.path) { continue; }
            snap.items.push(SecurityItem {
                kind: "module".into(),
                id: format!("{}@{}", row.pid, row.started_ns),
                title: format!("{} · PID {}", row.process, row.pid),
                state: "observed".into(),
                detail: row.path,
            });
        }
    }
    serde_json::to_string(&Observation {
        source: snap.source.to_owned(),
        observed_ns,
        elevated: snap.elevated,
        partial: snap.partial,
        items: snap.items,
    }).map_err(|_| "invalid_record")
}

pub struct SecurityEngine {
    state_dir: PathBuf,
    state: PersistedSecurityState,
    sample_id: String,
    sample_caller: String,
    sample_seq: u64,
}

impl SecurityEngine {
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
        self.state.changes.push(SecurityChange {
            seq: self.state.next_seq,
            ts_ns,
            kind: sanitize(kind, 24),
            id: sanitize(id, 48),
            before: sanitize(before, 32),
            after: sanitize(after, 32),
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
        include_modules: bool,
        audit_paths: &[PathBuf],
    ) -> Result<String, &'static str> {
        let ts_ns = now_ns();
        let mut snap = capture_security(include_os, audit_paths);

        // 支持读取授权目录内只读安全基线清单（security.json），用于双平台测试证书/策略变更观测
        for path in audit_paths {
            if path.is_dir() {
                if let Ok(raw) = fs::read_to_string(path.join("security.json")) {
                    if let Ok(scoped) = serde_json::from_str::<ScopedSecurityManifest>(&raw) {
                        for mut item in scoped.items {
                            if snap.items.len() >= MAX_ITEMS {
                                snap.partial = true;
                                break;
                            }
                            item.kind = sanitize(&item.kind, 16);
                            item.id = sanitize(&item.id, 48);
                            item.title = sanitize(&item.title, 64);
                            item.state = sanitize(&item.state, 24);
                            item.detail = sanitize(&item.detail, 96);
                            snap.items.push(item);
                        }
                    }
                }
            }
        }

        // 可选复用 winstrata-kernel 只读进程模块快照，客观观测非系统目录加载的 DLL/共享库
        if include_modules {
            if let Ok(sys) = capture_system() {
                let mut observed_mods = 0usize;
                for proc in sys.processes {
                    if observed_mods >= 32 || snap.items.len() >= MAX_ITEMS {
                        break;
                    }
                    for m in proc.modules {
                        if observed_mods >= 32 || snap.items.len() >= MAX_ITEMS {
                            break;
                        }
                        if is_user_module(&m.name) {
                            observed_mods += 1;
                            snap.items.push(SecurityItem {
                                kind: "module".to_owned(),
                                id: sanitize(&format!("mod-{}-{}", proc.pid, observed_mods), 48),
                                title: sanitize(&proc.name, 48),
                                state: "observed".to_owned(),
                                detail: sanitize(&m.name, 96),
                            });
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
        let mut posture_changes = 0u32;
        let mut cert_changes = 0u32;
        let mut policy_changes = 0u32;
        let mut acl_changes = 0u32;
        let mut module_changes = 0u32;

        if !is_first {
            for (key, item) in &next_items {
                let prev_state = self
                    .state
                    .items
                    .get(key)
                    .map(|p| (p.state.clone(), p.detail.clone()));
                match prev_state {
                    None => {
                        match item.kind.as_str() {
                            "posture" => posture_changes += 1,
                            "cert" => cert_changes += 1,
                            "policy" => policy_changes += 1,
                            "acl" => acl_changes += 1,
                            "module" => module_changes += 1,
                            _ => {}
                        }
                        self.push_change(ts_ns, &item.kind, &item.id, "absent", &item.state, &item.detail);
                    }
                    Some((prev_st, prev_det)) if prev_st != item.state || prev_det != item.detail => {
                        match item.kind.as_str() {
                            "posture" => posture_changes += 1,
                            "cert" => cert_changes += 1,
                            "policy" => policy_changes += 1,
                            "acl" => acl_changes += 1,
                            "module" => module_changes += 1,
                            _ => {}
                        }
                        self.push_change(ts_ns, &item.kind, &item.id, &prev_st, &item.state, &item.detail);
                    }
                    Some(_) => {}
                }
            }
        }

        self.state.initialized = true;
        self.state.last_scan_ns = ts_ns;
        self.state.elevated = snap.elevated;
        self.state.items = next_items;
        self.sample_seq = self.sample_seq.saturating_add(1);
        self.sample_id = format!("sec-{}", self.sample_seq);
        self.sample_caller = caller.to_owned();
        self.persist();

        let resp = json!({
            "sample": self.sample_id,
            "scanned_ns": ts_ns.to_string(),
            "source": snap.source,
            "elevated": self.state.elevated,
            "posture": self.count_kind("posture"),
            "certs": self.count_kind("cert"),
            "policies": self.count_kind("policy"),
            "acls": self.count_kind("acl"),
            "modules": self.count_kind("module"),
            "posture_changes": posture_changes,
            "cert_changes": cert_changes,
            "policy_changes": policy_changes,
            "acl_changes": acl_changes,
            "module_changes": module_changes,
            "partial": snap.partial
        })
        .to_string();
        fit_frame(resp)
    }

    fn count_kind(&self, kind: &str) -> usize {
        self.state.items.values().filter(|i| i.kind == kind).count()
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
        let filtered: Vec<&SecurityItem> = self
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
                "id": sanitize(&item.id, 40),
                "title": sanitize(&item.title, 48),
                "st": item.state,
                "det": sanitize(&item.detail, 64)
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
                "bef": ch.before,
                "aft": ch.after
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

    pub fn audit_summary(&self) -> Result<String, &'static str> {
        let mut by_state: BTreeMap<&str, u32> = BTreeMap::new();
        for item in self.state.items.values() {
            *by_state.entry(item.state.as_str()).or_insert(0) += 1;
        }
        fit_frame(
            json!({
                "elevated": self.state.elevated,
                "total": self.state.items.len(),
                "changes": self.state.changes.len(),
                "states": by_state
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

fn load_state(dir: &Path) -> io::Result<PersistedSecurityState> {
    let raw = fs::read_to_string(state_path(dir))?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn save_state(dir: &Path, state: &PersistedSecurityState) -> io::Result<()> {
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
