//! 计划 037（`strata.security`）客观安全状态、证书、权限与非系统模块观测引擎。

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;
use winstrata_kernel::capture as capture_system;
use winstrata_protocols::persistence_view::{
    PAGE_LIMIT, PersistenceCounts, PersistencePluginPage, PersistenceRow, ServiceFact,
    ServiceSample, StartupFact, StartupSample, valid_kind_filter,
};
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

/// 服务与启动项的不可变只读持久化分页缓存。完全隔离于 037 基线与 087 实时状态。
pub struct PersistenceCache {
    sample: String,
    services_sequence: Option<String>,
    services_sampled_ns: Option<String>,
    services_coverage: Option<String>,
    startup_sequence: Option<String>,
    startup_sampled_ns: Option<String>,
    startup_coverage: Option<String>,
    checked_ns: String,
    partial: bool,
    counts: PersistenceCounts,
    rows: Vec<PersistenceRow>,
}

impl PersistenceCache {
    pub fn build(
        seq: u64,
        services: Option<ServiceSample>,
        startup: Option<StartupSample>,
    ) -> Result<Self, &'static str> {
        if seq == 0 || (services.is_none() && startup.is_none()) {
            return Err("invalid_input");
        }
        if let Some(svc) = &services
            && !svc.valid()
        {
            return Err("invalid_record");
        }
        if let Some(st) = &startup
            && !st.valid()
        {
            return Err("invalid_record");
        }
        let checked_ns = now_ns().max(1).to_string();
        let mut partial = false;
        let mut rows = Vec::new();
        let (services_sequence, services_sampled_ns, services_coverage) = if let Some(svc) = services
        {
            let svc_partial = svc.truncated
                || svc.permission_denied
                || svc.services_unreadable
                || svc.driver_permission_denied
                || svc.source_failure.is_some()
                || svc.facts.iter().any(|f| f.config_error.is_some());
            partial |= svc_partial;
            let cov = if svc_partial {
                "partial".to_owned()
            } else {
                svc.coverage.clone()
            };
            let evidence = svc.evidence.clone();
            for fact in svc.facts {
                rows.push(row_from_service(fact, &evidence));
            }
            (Some(svc.sequence), Some(svc.sampled_ns), Some(cov))
        } else {
            (None, None, None)
        };
        let (startup_sequence, startup_sampled_ns, startup_coverage) = if let Some(st) = startup {
            let st_partial = st.truncated
                || !st.unreadable_scopes.is_empty()
                || st.source_failure.is_some()
                || st.facts.iter().any(|f| f.partial.is_some());
            partial |= st_partial;
            let cov = if st_partial {
                "partial".to_owned()
            } else {
                st.coverage.clone()
            };
            for fact in st.facts {
                rows.push(row_from_startup(fact));
            }
            (Some(st.sequence), Some(st.sampled_ns), Some(cov))
        } else {
            (None, None, None)
        };
        rows.sort_by(|a, b| {
            kind_rank(&a.kind)
                .cmp(&kind_rank(&b.kind))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        });
        rows.dedup_by(|a, b| a.kind == b.kind && a.id == b.id);
        let mut counts = PersistenceCounts::default();
        for row in &rows {
            match row.kind.as_str() {
                "service" => counts.services += 1,
                "driver" => counts.drivers += 1,
                "startup" => counts.startup += 1,
                "task" => counts.tasks += 1,
                _ => {}
            }
            if !row.flags.is_empty() {
                counts.flagged += 1;
            }
        }
        Ok(Self {
            sample: format!("per-{}-{seq}", std::process::id()),
            services_sequence,
            services_sampled_ns,
            services_coverage,
            startup_sequence,
            startup_sampled_ns,
            startup_coverage,
            checked_ns,
            partial,
            counts,
            rows,
        })
    }

    pub fn sample(&self) -> &str {
        &self.sample
    }

    pub fn page(
        &self,
        kind: &str,
        flagged_only: bool,
        offset: usize,
    ) -> Result<PersistencePluginPage, &'static str> {
        if !valid_kind_filter(kind) {
            return Err("invalid_input");
        }
        if matches!(kind, "service" | "driver") && self.services_sequence.is_none() {
            return Err("invalid_input");
        }
        if matches!(kind, "startup" | "task") && self.startup_sequence.is_none() {
            return Err("invalid_input");
        }
        let filtered: Vec<&PersistenceRow> = self
            .rows
            .iter()
            .filter(|row| {
                (kind == "all" || row.kind == kind) && (!flagged_only || !row.flags.is_empty())
            })
            .collect();
        let matched = filtered.len();
        let rows = if matched == 0 {
            if offset != 0 {
                return Err("invalid_input");
            }
            Vec::new()
        } else {
            if offset >= matched {
                return Err("invalid_input");
            }
            let end = (offset + PAGE_LIMIT).min(matched);
            filtered[offset..end].iter().copied().cloned().collect()
        };
        let next_offset = (offset + rows.len() < matched).then_some(offset + rows.len());
        let page = PersistencePluginPage {
            sample: self.sample.clone(),
            services_sequence: self.services_sequence.clone(),
            services_sampled_ns: self.services_sampled_ns.clone(),
            services_coverage: self.services_coverage.clone(),
            startup_sequence: self.startup_sequence.clone(),
            startup_sampled_ns: self.startup_sampled_ns.clone(),
            startup_coverage: self.startup_coverage.clone(),
            checked_ns: self.checked_ns.clone(),
            partial: self.partial,
            counts: self.counts.clone(),
            kind: kind.to_owned(),
            flagged_only,
            total: self.rows.len(),
            matched,
            offset,
            next_offset,
            rows,
        };
        if !page.valid(
            self.services_sequence.is_some(),
            self.startup_sequence.is_some(),
        ) {
            return Err("invalid_record");
        }
        Ok(page)
    }
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "service" => 0,
        "driver" => 1,
        "startup" => 2,
        "task" => 3,
        _ => 4,
    }
}

fn is_non_system_command(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    let token = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    let lower = token.replace('/', "\\").to_ascii_lowercase();
    let windows_abs = lower.starts_with(r"\??\")
        || lower.starts_with(r"\systemroot\")
        || lower.starts_with(r"%systemroot%\")
        || lower.starts_with(r"system32\")
        || (lower.len() >= 3
            && lower.as_bytes()[0].is_ascii_alphabetic()
            && &lower.as_bytes()[1..3] == b":\\");
    if windows_abs {
        let bare = lower.strip_prefix(r"\??\").unwrap_or(&lower);
        return !(bare.starts_with(r"c:\windows\")
            || bare.starts_with(r"\systemroot\")
            || bare.starts_with(r"%systemroot%\")
            || bare.starts_with(r"system32\"));
    }
    if token.starts_with('/') {
        return !(token.starts_with("/usr/")
            || token.starts_with("/bin/")
            || token.starts_with("/sbin/")
            || token.starts_with("/lib/")
            || token.starts_with("/lib64/"));
    }
    false
}

fn has_unquoted_spaces(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || trimmed.starts_with('"') {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.len() >= 3
        && lower.as_bytes()[0].is_ascii_alphabetic()
        && &lower.as_bytes()[1..3] == b":\\")
    {
        return false;
    }
    for ext in [".exe", ".sys", ".dll", ".bat", ".cmd", ".ps1"] {
        if let Some(pos) = lower.find(ext) {
            let after = &lower[pos + ext.len()..];
            if after.is_empty() || after.starts_with(char::is_whitespace) {
                return lower[..pos].contains(' ');
            }
        }
    }
    false
}

fn is_machine_scope(scope: &str, principal: &str) -> bool {
    if scope.starts_with("hklm") || scope == "common-startup" || scope == "timer-system" {
        return true;
    }
    matches!(
        principal.trim().to_ascii_lowercase().as_str(),
        "hklm" | "public" | "system" | "root" | "local system" | "nt authority\\system" | "s-1-5-18"
    )
}

fn row_from_service(fact: ServiceFact, evidence: &str) -> PersistenceRow {
    let mut flags = Vec::new();
    if matches!(fact.start_type.as_str(), "boot" | "system" | "auto") {
        flags.push("auto_start".to_owned());
    }
    if fact.binary.as_deref().is_some_and(is_non_system_command) {
        flags.push("non_system_path".to_owned());
    }
    if fact.binary.as_deref().is_some_and(has_unquoted_spaces) {
        flags.push("unquoted_spaces".to_owned());
    }
    if fact.config_error.is_some() {
        flags.push("config_unavailable".to_owned());
    }
    if fact.win32_exit != 0 || fact.service_exit != 0 {
        flags.push("exit_nonzero".to_owned());
    }
    if evidence == "scm" && fact.binary.is_none() && fact.config_error.is_none() {
        flags.push("binary_absent".to_owned());
    }
    if fact.start_type == "disabled" {
        flags.push("disabled".to_owned());
    }
    let mut detail = format!(
        "start={};win32={};svc={}",
        fact.start_type, fact.win32_exit, fact.service_exit
    );
    if let Some(pid) = fact.pid {
        detail.push_str(&format!(";pid={pid}"));
    }
    if let Some(err) = fact.config_error {
        detail.push_str(&format!(";config_error={err}"));
    }
    let id = sanitize(&format!("{}:{}", fact.kind, fact.name), 256);
    PersistenceRow {
        kind: fact.kind,
        id,
        name: sanitize(&fact.name, 240),
        state: sanitize(&fact.state, 32),
        detail: sanitize(&detail, 512),
        path: fact.binary.map(|p| sanitize(&p, 1024)),
        origin: Some(sanitize(evidence, 32)),
        scope: None,
        principal: None,
        flags,
    }
}

fn short_startup_name(id: &str) -> String {
    let tail = id
        .rsplit_once(':')
        .map(|(_, right)| right)
        .unwrap_or(id)
        .rsplit_once('\\')
        .map(|(_, right)| right)
        .unwrap_or_else(|| id.rsplit_once(':').map(|(_, right)| right).unwrap_or(id));
    let cleaned = sanitize(if tail.is_empty() { id } else { tail }, 240);
    if cleaned.is_empty() {
        sanitize(id, 240)
    } else {
        cleaned
    }
}

fn row_from_startup(fact: StartupFact) -> PersistenceRow {
    let mut flags = Vec::new();
    if fact.enabled && fact.kind == "startup" {
        flags.push("auto_start".to_owned());
    }
    if !fact.command.is_empty() && is_non_system_command(&fact.command) {
        flags.push("non_system_path".to_owned());
    }
    if !fact.command.is_empty() && has_unquoted_spaces(&fact.command) {
        flags.push("unquoted_spaces".to_owned());
    }
    if fact.command.is_empty() {
        flags.push("binary_absent".to_owned());
    }
    if !fact.enabled {
        flags.push("disabled".to_owned());
    }
    if fact.partial.is_some() {
        flags.push("partial_read".to_owned());
    }
    if is_machine_scope(&fact.scope, &fact.principal) {
        flags.push("machine_scope".to_owned());
    }
    let detail_raw = if !fact.schedule.is_empty() && !fact.location.is_empty() {
        format!("{} · {}", fact.location, fact.schedule)
    } else if !fact.location.is_empty() {
        fact.location
    } else {
        fact.schedule
    };
    let name = short_startup_name(&fact.id);
    PersistenceRow {
        kind: fact.kind,
        id: sanitize(&fact.id, 256),
        name,
        state: if fact.enabled { "enabled" } else { "disabled" }.to_owned(),
        detail: sanitize(&detail_raw, 512),
        path: (!fact.command.is_empty()).then(|| sanitize(&fact.command, 1024)),
        origin: Some(sanitize(&fact.origin, 32)),
        scope: Some(sanitize(&fact.scope, 64)),
        principal: (!fact.principal.is_empty()).then(|| sanitize(&fact.principal, 128)),
        flags,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistence_cache_paginates_filters_and_applies_objective_flags_without_touching_engine() {
        let mut svc_facts = Vec::new();
        for i in 0..30 {
            svc_facts.push(ServiceFact {
                kind: if i % 5 == 0 { "driver" } else { "service" }.into(),
                name: format!("Item-{i:02}"),
                state: "running".into(),
                start_type: if i % 2 == 0 { "auto" } else { "demand" }.into(),
                binary: Some(if i == 1 {
                    r"C:\Program Files\Demo App\helper.exe -k run".into()
                } else {
                    r"C:\Windows\System32\svchost.exe -k netsvcs".into()
                }),
                pid: Some(100 + i),
                win32_exit: if i == 2 { 5 } else { 0 },
                service_exit: 0,
                config_error: None,
            });
        }
        let services = ServiceSample {
            sequence: "9".into(),
            sampled_ns: "1700000000000000010".into(),
            evidence: "scm".into(),
            coverage: "complete".into(),
            truncated: false,
            permission_denied: false,
            services_unreadable: false,
            driver_permission_denied: false,
            source_failure: None,
            total_services: 24,
            total_drivers: 6,
            facts: svc_facts,
        };
        let startup = StartupSample {
            sequence: "4".into(),
            sampled_ns: "1700000000000000020".into(),
            evidence: "windows".into(),
            coverage: "windows".into(),
            truncated: false,
            unreadable_scopes: Vec::new(),
            source_failure: None,
            total_startup: 1,
            total_tasks: 1,
            facts: vec![
                StartupFact {
                    id: "hklm-run:Updater".into(),
                    kind: "startup".into(),
                    origin: "run".into(),
                    scope: "hklm-run".into(),
                    location: r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run".into(),
                    command: r"C:\Apps\Updater.exe".into(),
                    schedule: String::new(),
                    enabled: true,
                    principal: "hklm".into(),
                    partial: None,
                },
                StartupFact {
                    id: "task:Cleanup".into(),
                    kind: "task".into(),
                    origin: "scheduled-task".into(),
                    scope: "tasks".into(),
                    location: r"C:\Windows\System32\Tasks\Cleanup".into(),
                    command: String::new(),
                    schedule: "Daily".into(),
                    enabled: false,
                    principal: "user".into(),
                    partial: Some("field-truncated".into()),
                },
            ],
        };
        let cache = PersistenceCache::build(1, Some(services), Some(startup)).unwrap();
        let page0 = cache.page("all", false, 0).unwrap();
        assert_eq!(page0.total, 32);
        assert_eq!(page0.matched, 32);
        assert_eq!(page0.rows.len(), PAGE_LIMIT);
        assert_eq!(page0.next_offset, Some(PAGE_LIMIT));
        assert_eq!(page0.counts.services, 24);
        assert_eq!(page0.counts.drivers, 6);
        assert_eq!(page0.counts.startup, 1);
        assert_eq!(page0.counts.tasks, 1);

        let page1 = cache.page("all", false, PAGE_LIMIT).unwrap();
        assert_eq!(page1.rows.len(), 8);
        assert_eq!(page1.next_offset, None);

        let flagged = cache.page("service", true, 0).unwrap();
        assert!(flagged.rows.iter().all(|r| r.kind == "service" && !r.flags.is_empty()));
        let unquoted = flagged
            .rows
            .iter()
            .find(|r| r.name == "Item-01")
            .expect("unquoted path service");
        assert!(unquoted.flags.contains(&"unquoted_spaces".to_owned()));
        assert!(unquoted.flags.contains(&"non_system_path".to_owned()));
        let svchost = cache
            .rows
            .iter()
            .find(|r| r.name == "Item-00")
            .expect("system driver");
        assert!(!svchost.flags.contains(&"unquoted_spaces".to_owned()));
        assert!(!svchost.flags.contains(&"non_system_path".to_owned()));

        let tasks = cache.page("task", false, 0).unwrap();
        assert_eq!(tasks.rows.len(), 1);
        assert!(tasks.rows[0].flags.contains(&"binary_absent".to_owned()));
        assert!(tasks.rows[0].flags.contains(&"disabled".to_owned()));
        assert!(tasks.rows[0].flags.contains(&"partial_read".to_owned()));
    }
}
