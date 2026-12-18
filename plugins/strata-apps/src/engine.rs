//! 计划 035（`strata.apps`）核心生命周期分析、自动/手动会话、残留识别与磁盘归因引擎。
//!
//! 只读观测宿主已授权范围与操作系统软件清单，不执行被观测程序，不修改系统或用户文件，
//! 仅将插件自身基线与历史持久化在私密状态目录 `state.json` 中。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use winstrata_kernel::capture as capture_system;

use crate::model::{
    ActiveManualSession, AppProfile, ArtifactRecord, CompletedManualSession, DiskUsage,
    FileSnapshot, LifecycleEvent, MAX_APPS, MAX_ARTIFACTS, MAX_DIFF_ITEMS, MAX_FRAME_TEXT,
    MAX_HISTORY, MAX_REMNANTS, MAX_SCAN_DEPTH, MAX_SCAN_FILES, MAX_SESSIONS, PersistedState,
    RegistryAppEntry, RemnantRecord, SessionDiffItem, classify_category, sanitize, slugify,
};
use crate::platform::{
    env_path_entries, file_metrics, is_executable_file, is_system_path, normalize_cmp, now_ns,
    os_installed_apps, shell_integration_hints, source_label,
};

#[derive(Clone, Debug)]
struct DiscoveredApp {
    name: String,
    version: String,
    publisher: String,
    installer_kind: String,
    ownership: String,
    install_root: String,
    executable: String,
    exe_size: u64,
    exe_mtime_ns: u64,
    registry_key: String,
    usage: DiskUsage,
    artifacts: Vec<ArtifactRecord>,
    partial: bool,
    from_fs: bool,
    from_os: bool,
    claimed_file_ids: HashSet<(u64, u128)>,
}

pub struct AppsEngine {
    state_dir: PathBuf,
    state: PersistedState,
    active_session: Option<ActiveManualSession>,
    sample_id: String,
    sample_caller: String,
    sample_seq: u64,
}

impl AppsEngine {
    pub fn open(state_dir: PathBuf, view_only: bool) -> Self {
        let state = if view_only {
            PersistedState::default()
        } else {
            load_state(&state_dir).unwrap_or_default()
        };
        Self {
            state_dir,
            state,
            active_session: None,
            sample_id: String::new(),
            sample_caller: String::new(),
            sample_seq: 0,
        }
    }

    pub fn forget_cache(&mut self) {
        self.sample_id.clear();
        self.sample_caller.clear();
        self.active_session = None;
    }

    fn persist(&self) {
        let _ = save_state(&self.state_dir, &self.state);
    }

    fn push_event(
        &mut self,
        ts_ns: u64,
        app_id: &str,
        action: &str,
        provenance: &str,
        confidence: &str,
        session_id: &str,
        detail: &str,
    ) {
        self.state.next_seq = self.state.next_seq.saturating_add(1);
        let ev = LifecycleEvent {
            seq: self.state.next_seq,
            ts_ns,
            app_id: sanitize(app_id, 64),
            action: sanitize(action, 24),
            provenance: sanitize(provenance, 24),
            confidence: sanitize(confidence, 16),
            session_id: sanitize(session_id, 32),
            detail: sanitize(detail, 120),
        };
        self.state.history.push(ev);
        if self.state.history.len() > MAX_HISTORY {
            let drop_n = self.state.history.len() - MAX_HISTORY;
            self.state.history.drain(0..drop_n);
        }
    }

    /// 执行一次只读扫描：建立重建基线或对比增量，自动识别安装、更新、运行、卸载与残留。
    pub fn scan(
        &mut self,
        caller: &str,
        roots: &[PathBuf],
        include_os: bool,
    ) -> Result<String, &'static str> {
        let ts_ns = now_ns();
        let mut partial = false;
        let is_first = !self.state.initialized;

        // 1. 采集当前已授权目录内的应用与共享目录
        let (mut discovered, root_files, scan_partial) = discover_in_roots(roots);
        partial |= scan_partial;

        // 2. 可选读取操作系统只读软件清单（Windows 卸载注册表/MSIX；Linux XDG .desktop）
        let mut os_entries = Vec::new();
        if include_os {
            let (entries, os_partial) = os_installed_apps();
            partial |= os_partial;
            os_entries = entries;
        }
        merge_os_entries(&mut discovered, &os_entries, roots);

        // 3. 识别跨应用共享文件（跨多个应用的相同硬链接 file_id）
        mark_cross_app_shared(&mut discovered);

        // 4. 读取当前活动进程（复用 winstrata-kernel 只读快照）与 PATH/Shell 关联提示
        let live_procs = collect_live_processes();
        let env_paths = env_path_entries();
        let install_roots: Vec<String> = discovered
            .values()
            .filter(|a| !a.install_root.is_empty())
            .map(|a| a.install_root.clone())
            .take(64)
            .collect();
        let shell_hints = if include_os {
            shell_integration_hints(&install_roots)
        } else {
            Vec::new()
        };

        let mut installed_delta = 0u32;
        let mut updated_delta = 0u32;
        let mut running_delta = 0u32;
        let mut uninstalled_delta = 0u32;
        let mut new_remnants = 0u32;

        // 5. 与历史状态合并，识别 install / update / run / baseline
        for (id, item) in &discovered {
            let pids = match_running_pids(&live_procs, &item.executable, &item.install_root);
            let running = !pids.is_empty();

            let mut artifacts = item.artifacts.clone();
            // 环境变量 PATH 引用
            if !item.install_root.is_empty() {
                let root_norm = normalize_cmp(&item.install_root);
                for entry in &env_paths {
                    if normalize_cmp(entry).starts_with(&root_norm) {
                        artifacts.push(ArtifactRecord {
                            kind: "env".to_owned(),
                            location: "PATH".to_owned(),
                            ownership: item.ownership.clone(),
                            confidence: "high".to_owned(),
                            detail: sanitize(entry, 120),
                        });
                    }
                }
            }
            // Shell 关联命中
            if !item.install_root.is_empty() {
                let root_norm = normalize_cmp(&item.install_root);
                for hint in &shell_hints {
                    if normalize_cmp(&hint.detail).contains(&root_norm) {
                        artifacts.push(hint.clone());
                    }
                }
            }
            artifacts.truncate(MAX_ARTIFACTS);

            if let Some(existing) = self.state.apps.get_mut(id) {
                let was_uninstalled = existing.status == "uninstalled";
                let was_running = existing.running;
                let changed_ver = !item.version.is_empty()
                    && !existing.version.is_empty()
                    && existing.version != item.version;
                let changed_bin = item.from_fs
                    && existing.exe_size > 0
                    && item.exe_size > 0
                    && (existing.exe_size != item.exe_size
                        || existing.exe_mtime_ns != item.exe_mtime_ns);
                let old_ver = existing.version.clone();

                existing.name = item.name.clone();
                if !item.version.is_empty() {
                    existing.version = item.version.clone();
                }
                if !item.publisher.is_empty() {
                    existing.publisher = item.publisher.clone();
                }
                if item.installer_kind != "unknown" {
                    existing.installer_kind = item.installer_kind.clone();
                }
                existing.ownership = item.ownership.clone();
                if !item.install_root.is_empty() {
                    existing.install_root = item.install_root.clone();
                }
                if !item.executable.is_empty() {
                    existing.executable = item.executable.clone();
                }
                existing.last_seen_ns = ts_ns;
                existing.status = "installed".to_owned();
                existing.uninstalled_ns = None;
                existing.running = running;
                existing.running_pids = pids.clone();
                existing.exe_size = item.exe_size;
                existing.exe_mtime_ns = item.exe_mtime_ns;
                if !item.registry_key.is_empty() {
                    existing.registry_key = item.registry_key.clone();
                }
                existing.usage = item.usage.clone();
                existing.remnants.clear();
                existing.artifacts = artifacts;
                existing.partial = item.partial;

                if was_uninstalled {
                    existing.provenance = "observed".to_owned();
                    installed_delta += 1;
                    self.push_event(
                        ts_ns,
                        id,
                        "install",
                        "observed",
                        "high",
                        "auto",
                        &format!("reinstalled ver={}", item.version),
                    );
                } else if changed_ver || changed_bin {
                    existing.last_updated_ns = Some(ts_ns);
                    existing.provenance = "observed".to_owned();
                    updated_delta += 1;
                    let detail = if changed_ver {
                        format!("ver:{old_ver}->{}", item.version)
                    } else {
                        format!("bin_size:{} mtime_changed", item.exe_size)
                    };
                    self.push_event(ts_ns, id, "update", "observed", "high", "auto", &detail);
                }

                if running && !was_running {
                    running_delta += 1;
                    self.push_event(
                        ts_ns,
                        id,
                        "run",
                        "observed",
                        "high",
                        "auto",
                        &format!("pids={:?}", pids),
                    );
                }
            } else {
                if self.state.apps.len() >= MAX_APPS {
                    partial = true;
                    continue;
                }
                let prov = if is_first {
                    "reconstructed"
                } else {
                    "observed"
                };
                let conf = if item.from_fs && item.from_os {
                    "high"
                } else if item.from_fs || item.from_os {
                    "medium"
                } else {
                    "low"
                };
                let profile = AppProfile {
                    id: id.clone(),
                    name: item.name.clone(),
                    version: item.version.clone(),
                    publisher: item.publisher.clone(),
                    installer_kind: item.installer_kind.clone(),
                    status: "installed".to_owned(),
                    provenance: prov.to_owned(),
                    confidence: conf.to_owned(),
                    ownership: item.ownership.clone(),
                    install_root: item.install_root.clone(),
                    executable: item.executable.clone(),
                    first_seen_ns: ts_ns,
                    last_seen_ns: ts_ns,
                    last_updated_ns: None,
                    uninstalled_ns: None,
                    running,
                    running_pids: pids.clone(),
                    exe_size: item.exe_size,
                    exe_mtime_ns: item.exe_mtime_ns,
                    registry_key: item.registry_key.clone(),
                    usage: item.usage.clone(),
                    remnants: Vec::new(),
                    artifacts,
                    partial: item.partial,
                };
                self.state.apps.insert(id.clone(), profile);
                if is_first {
                    self.push_event(
                        ts_ns,
                        id,
                        "baseline",
                        "reconstructed",
                        conf,
                        "baseline",
                        &format!("kind={} ver={}", item.installer_kind, item.version),
                    );
                } else {
                    installed_delta += 1;
                    self.push_event(
                        ts_ns,
                        id,
                        "install",
                        "observed",
                        "high",
                        "auto",
                        &format!("kind={} ver={}", item.installer_kind, item.version),
                    );
                }
                if running {
                    running_delta += 1;
                    self.push_event(
                        ts_ns,
                        id,
                        "run",
                        "observed",
                        "high",
                        "auto",
                        &format!("pids={:?}", pids),
                    );
                }
            }
        }

        // 6. 识别消失（卸载）的软件并收集只读残留证据（不删除任何文件）
        let active_roots: Vec<String> = discovered
            .values()
            .filter(|a| !a.install_root.is_empty())
            .map(|a| normalize_cmp(&a.install_root))
            .collect();
        let active_ids: HashSet<String> = discovered.keys().cloned().collect();
        let gone_ids: Vec<String> = self
            .state
            .apps
            .iter()
            .filter(|(id, app)| {
                if active_ids.contains(*id) || app.status == "uninstalled" {
                    return false;
                }
                // 如果本次未勾选 include_os，仅判断授权目录内的文件型应用是否消失
                if !include_os && !app.registry_key.is_empty() && !under_any_root(&app.install_root, roots) {
                    return false;
                }
                true
            })
            .map(|(id, _)| id.clone())
            .collect();

        for id in gone_ids {
            let (remnants, remnant_usage) = if let Some(app) = self.state.apps.get(&id) {
                detect_remnants_for_app(app, &root_files, &active_roots, &env_paths)
            } else {
                (Vec::new(), DiskUsage::default())
            };
            let rem_count = remnants.len() as u32;
            if let Some(app) = self.state.apps.get_mut(&id) {
                app.status = "uninstalled".to_owned();
                app.uninstalled_ns = Some(ts_ns);
                app.running = false;
                app.running_pids.clear();
                app.usage = remnant_usage;
                app.remnants = remnants;
                uninstalled_delta += 1;
                new_remnants = new_remnants.saturating_add(rem_count);
            }
            self.push_event(
                ts_ns,
                &id,
                "uninstall",
                "observed",
                "high",
                "auto",
                &format!("remnants={rem_count}"),
            );
            if rem_count > 0 {
                self.push_event(
                    ts_ns,
                    &id,
                    "remnant",
                    "observed",
                    "medium",
                    "auto",
                    &format!("count={rem_count}"),
                );
            }
        }

        self.state.initialized = true;
        self.state.last_scan_ns = ts_ns;
        self.sample_seq = self.sample_seq.saturating_add(1);
        self.sample_id = format!("apps-{}", self.sample_seq);
        self.sample_caller = caller.to_owned();
        self.persist();

        let total_apps = self.state.apps.len();
        let running_count = self.state.apps.values().filter(|a| a.running).count();
        let total_remnants: usize = self.state.apps.values().map(|a| a.remnants.len()).sum();

        let resp = json!({
            "sample": self.sample_id,
            "scanned_ns": ts_ns.to_string(),
            "source": source_label(),
            "apps": total_apps,
            "running": running_count,
            "installed_delta": installed_delta,
            "updated_delta": updated_delta,
            "running_delta": running_delta,
            "uninstalled_delta": uninstalled_delta,
            "remnants": total_remnants,
            "new_remnants": new_remnants,
            "partial": partial
        })
        .to_string();
        fit_frame(resp)
    }

    /// 分页列出软件档案摘要（每页严格 <= 1,024 字节）。
    pub fn list_apps(
        &self,
        caller: &str,
        sample: &str,
        offset: usize,
        status_filter: &str,
    ) -> Result<String, &'static str> {
        if self.sample_id.is_empty() || self.sample_id != sample || self.sample_caller != caller {
            return Err("missing");
        }
        let filtered: Vec<&AppProfile> = self
            .state
            .apps
            .values()
            .filter(|a| match status_filter {
                "installed" => a.status == "installed",
                "uninstalled" => a.status == "uninstalled",
                "running" => a.running,
                _ => true,
            })
            .collect();
        let total = filtered.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, app) in filtered.iter().enumerate().skip(offset) {
            let row = json!({
                "id": sanitize(&app.id, 48),
                "name": sanitize(&app.name, 48),
                "ver": sanitize(&app.version, 24),
                "kind": app.installer_kind,
                "st": app.status,
                "prov": app.provenance,
                "own": app.ownership,
                "run": app.running,
                "log": app.usage.total_logical(),
                "act": app.usage.total_actual(),
                "rem": app.remnants.len()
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
        let resp = json!({
            "sample": sample,
            "total": total,
            "next": next,
            "rows": rows
        })
        .to_string();
        fit_frame(resp)
    }

    /// 分页列出重建与观测生命周期历史时间线。
    pub fn list_history(
        &self,
        caller: &str,
        sample: &str,
        offset: usize,
    ) -> Result<String, &'static str> {
        if self.sample_id.is_empty() || self.sample_id != sample || self.sample_caller != caller {
            return Err("missing");
        }
        let total = self.state.history.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, ev) in self.state.history.iter().enumerate().skip(offset) {
            let row = json!({
                "seq": ev.seq,
                "ts": ev.ts_ns.to_string(),
                "app": sanitize(&ev.app_id, 40),
                "act": ev.action,
                "prov": ev.provenance,
                "conf": ev.confidence,
                "sid": sanitize(&ev.session_id, 24),
                "det": sanitize(&ev.detail, 64)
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
        let resp = json!({
            "sample": sample,
            "total": total,
            "next": next,
            "rows": rows
        })
        .to_string();
        fit_frame(resp)
    }

    /// 开始一次手动生命周期会话：记录前后基线（独立于 StrataSnapshot 手动快照）。
    pub fn begin_session(
        &mut self,
        name: &str,
        action: &str,
        target: &Path,
        roots: &[PathBuf],
        include_os: bool,
    ) -> Result<String, &'static str> {
        if self.active_session.is_some() {
            return Err("busy");
        }
        if !matches!(action, "install" | "update" | "run" | "uninstall") {
            return Err("invalid_input");
        }
        let ts_ns = now_ns();
        let (files, mut partial) = snapshot_root_files(roots);
        let mut registry_apps = BTreeMap::new();
        if include_os {
            let (entries, os_partial) = os_installed_apps();
            partial |= os_partial;
            for entry in entries {
                registry_apps.insert(entry.key_id.clone(), entry);
            }
        }
        let env_path = env_path_entries();
        self.state.next_session = self.state.next_session.saturating_add(1);
        let session_id = format!("s-{}", self.state.next_session);
        let target_str = target.to_string_lossy().into_owned();
        let target_dir = if target.is_dir() {
            target_str.clone()
        } else {
            target
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| target_str.clone())
        };
        let baseline_files = files.len();
        let baseline_apps = registry_apps.len();
        self.active_session = Some(ActiveManualSession {
            id: session_id.clone(),
            name: sanitize(name, 64),
            action: action.to_owned(),
            target: sanitize(&target_str, 260),
            target_dir: sanitize(&target_dir, 260),
            started_ns: ts_ns,
            roots: roots.to_vec(),
            files,
            registry_apps,
            env_path,
            partial,
        });
        let resp = json!({
            "session": session_id,
            "status": "active",
            "action": action,
            "started_ns": ts_ns.to_string(),
            "baseline_files": baseline_files,
            "baseline_apps": baseline_apps,
            "partial": partial
        })
        .to_string();
        fit_frame(resp)
    }

    /// 结束手动会话：严格比较前后状态并按因果证据区分归属（纯时间重合记为 ambiguous）。
    pub fn end_session(
        &mut self,
        session_id: &str,
        include_os: bool,
    ) -> Result<String, &'static str> {
        let Some(active) = self.active_session.take() else {
            return Err("missing");
        };
        if active.id != session_id {
            self.active_session = Some(active);
            return Err("missing");
        }
        let finished_ns = now_ns();
        let (after_files, after_partial) = snapshot_root_files(&active.roots);
        let mut after_reg = BTreeMap::new();
        if include_os {
            let (entries, _) = os_installed_apps();
            for entry in entries {
                after_reg.insert(entry.key_id.clone(), entry);
            }
        }
        let after_env = env_path_entries();

        let target_norm = normalize_cmp(&active.target);
        let target_dir_norm = normalize_cmp(&active.target_dir);
        let target_is_root = active
            .roots
            .iter()
            .any(|r| normalize_cmp(&r.to_string_lossy()) == target_dir_norm);
        let name_slug = slugify(&active.name);
        let target_stem = Path::new(&active.target)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(slugify)
            .unwrap_or_default();
        let app_id = if !name_slug.is_empty() && name_slug != "app" {
            name_slug.clone()
        } else if !target_stem.is_empty() {
            target_stem.clone()
        } else {
            format!("session-{}", active.id)
        };

        let mut items = Vec::new();
        let mut created = 0u32;
        let mut modified = 0u32;
        let mut deleted = 0u32;
        let mut reg_changes = 0u32;
        let mut env_changes = 0u32;
        let mut attributed = 0u32;
        let mut ambiguous = 0u32;
        let mut logical_delta = 0i64;
        let mut actual_delta = 0i64;

        // 1. 文件新增与修改对比
        for (norm_path, after) in &after_files {
            let (change, d_log, d_act) = match active.files.get(norm_path) {
                None => {
                    created += 1;
                    ("created", after.logical as i64, after.actual as i64)
                }
                Some(before)
                    if before.logical != after.logical
                        || before.mtime_ns != after.mtime_ns
                        || before.file_id != after.file_id =>
                {
                    modified += 1;
                    (
                        "modified",
                        after.logical as i64 - before.logical as i64,
                        after.actual as i64 - before.actual as i64,
                    )
                }
                Some(_) => continue,
            };
            let (attr, conf, reason) = classify_attribution(
                norm_path,
                &target_norm,
                &target_dir_norm,
                target_is_root,
                &name_slug,
                &target_stem,
            );
            if attr == "ambiguous" {
                ambiguous += 1;
            } else {
                attributed += 1;
                logical_delta = logical_delta.saturating_add(d_log);
                actual_delta = actual_delta.saturating_add(d_act);
            }
            if items.len() < MAX_DIFF_ITEMS {
                items.push(SessionDiffItem {
                    path: sanitize(&after.path, 220),
                    change: change.to_owned(),
                    category: classify_category(&after.path.to_ascii_lowercase(), false).to_owned(),
                    attribution: attr.to_owned(),
                    confidence: conf.to_owned(),
                    reason: reason.to_owned(),
                    logical: after.logical,
                    actual: after.actual,
                });
            }
        }

        // 2. 文件删除对比
        for (norm_path, before) in &active.files {
            if after_files.contains_key(norm_path) {
                continue;
            }
            deleted += 1;
            let (attr, conf, reason) = classify_attribution(
                norm_path,
                &target_norm,
                &target_dir_norm,
                target_is_root,
                &name_slug,
                &target_stem,
            );
            if attr == "ambiguous" {
                ambiguous += 1;
            } else {
                attributed += 1;
                logical_delta = logical_delta.saturating_sub(before.logical as i64);
                actual_delta = actual_delta.saturating_sub(before.actual as i64);
            }
            if items.len() < MAX_DIFF_ITEMS {
                items.push(SessionDiffItem {
                    path: sanitize(&before.path, 220),
                    change: "deleted".to_owned(),
                    category: classify_category(&before.path.to_ascii_lowercase(), false)
                        .to_owned(),
                    attribution: attr.to_owned(),
                    confidence: conf.to_owned(),
                    reason: reason.to_owned(),
                    logical: before.logical,
                    actual: before.actual,
                });
            }
        }

        // 3. 注册表卸载项前后对比
        for (key, after_entry) in &after_reg {
            let change = match active.registry_apps.get(key) {
                None => Some("reg_added"),
                Some(before_entry) if before_entry != after_entry => Some("reg_changed"),
                Some(_) => None,
            };
            if let Some(ch) = change {
                reg_changes += 1;
                let matches_target = matches_registry_entry(
                    after_entry,
                    &target_dir_norm,
                    &name_slug,
                    &target_stem,
                );
                let (attr, conf, reason) = if matches_target {
                    attributed += 1;
                    ("attributed", "high", "registry_target_match")
                } else {
                    ambiguous += 1;
                    ("ambiguous", "low", "timing_overlap_only")
                };
                if items.len() < MAX_DIFF_ITEMS {
                    items.push(SessionDiffItem {
                        path: sanitize(key, 160),
                        change: ch.to_owned(),
                        category: "config".to_owned(),
                        attribution: attr.to_owned(),
                        confidence: conf.to_owned(),
                        reason: reason.to_owned(),
                        logical: 0,
                        actual: 0,
                    });
                }
            }
        }
        for (key, before_entry) in &active.registry_apps {
            if after_reg.contains_key(key) {
                continue;
            }
            reg_changes += 1;
            let matches_target =
                matches_registry_entry(before_entry, &target_dir_norm, &name_slug, &target_stem);
            let (attr, conf, reason) = if matches_target {
                attributed += 1;
                ("attributed", "high", "registry_target_match")
            } else {
                ambiguous += 1;
                ("ambiguous", "low", "timing_overlap_only")
            };
            if items.len() < MAX_DIFF_ITEMS {
                items.push(SessionDiffItem {
                    path: sanitize(key, 160),
                    change: "reg_removed".to_owned(),
                    category: "config".to_owned(),
                    attribution: attr.to_owned(),
                    confidence: conf.to_owned(),
                    reason: reason.to_owned(),
                    logical: 0,
                    actual: 0,
                });
            }
        }

        // 4. PATH 环境变量前后对比
        let before_env_set: HashSet<String> = active.env_path.iter().map(|s| normalize_cmp(s)).collect();
        let after_env_set: HashSet<String> = after_env.iter().map(|s| normalize_cmp(s)).collect();
        for entry in &after_env {
            let norm = normalize_cmp(entry);
            if !before_env_set.contains(&norm) {
                env_changes += 1;
                let (attr, conf, reason) = classify_attribution(
                    &norm,
                    &target_norm,
                    &target_dir_norm,
                    target_is_root,
                    &name_slug,
                    &target_stem,
                );
                if attr == "ambiguous" {
                    ambiguous += 1;
                } else {
                    attributed += 1;
                }
                if items.len() < MAX_DIFF_ITEMS {
                    items.push(SessionDiffItem {
                        path: sanitize(entry, 180),
                        change: "env_added".to_owned(),
                        category: "config".to_owned(),
                        attribution: attr.to_owned(),
                        confidence: conf.to_owned(),
                        reason: reason.to_owned(),
                        logical: 0,
                        actual: 0,
                    });
                }
            }
        }
        for entry in &active.env_path {
            let norm = normalize_cmp(entry);
            if !after_env_set.contains(&norm) {
                env_changes += 1;
                let (attr, conf, reason) = classify_attribution(
                    &norm,
                    &target_norm,
                    &target_dir_norm,
                    target_is_root,
                    &name_slug,
                    &target_stem,
                );
                if attr == "ambiguous" {
                    ambiguous += 1;
                } else {
                    attributed += 1;
                }
                if items.len() < MAX_DIFF_ITEMS {
                    items.push(SessionDiffItem {
                        path: sanitize(entry, 180),
                        change: "env_removed".to_owned(),
                        category: "config".to_owned(),
                        attribution: attr.to_owned(),
                        confidence: conf.to_owned(),
                        reason: reason.to_owned(),
                        logical: 0,
                        actual: 0,
                    });
                }
            }
        }

        // 5. 若为卸载会话，检测仍残留的归属文件；否则计算目标应用当前占用
        let mut remnant_list = Vec::new();
        let mut usage = DiskUsage::default();
        let mut seen_ids = HashSet::new();
        let mut exe_found = String::new();
        let mut exe_size = 0u64;
        let mut exe_mtime = 0u64;

        for (norm_path, snap) in &after_files {
            let (attr, conf, _) = classify_attribution(
                norm_path,
                &target_norm,
                &target_dir_norm,
                target_is_root,
                &name_slug,
                &target_stem,
            );
            if attr == "ambiguous" {
                continue;
            }
            let cat = classify_category(&snap.path.to_ascii_lowercase(), active.action == "uninstall");
            account_file(&mut usage, &mut seen_ids, snap, cat);
            if active.action == "uninstall" {
                if remnant_list.len() < MAX_REMNANTS {
                    let own = if cat == "shared" {
                        "shared"
                    } else if is_system_path(&snap.path) {
                        "system"
                    } else {
                        "dedicated"
                    };
                    remnant_list.push(RemnantRecord {
                        path: sanitize(&snap.path, 220),
                        category: classify_category(&snap.path.to_ascii_lowercase(), false)
                            .to_owned(),
                        ownership: own.to_owned(),
                        confidence: conf.to_owned(),
                        evidence: "present_after_manual_uninstall".to_owned(),
                        logical: snap.logical,
                        actual: snap.actual,
                    });
                }
            } else if exe_found.is_empty() && is_executable_file(Path::new(&snap.path)) {
                exe_found = snap.path.clone();
                exe_size = snap.logical;
                exe_mtime = snap.mtime_ns;
            }
        }
        let remnant_count = remnant_list.len() as u32;

        // 6. 将手动会话结果写入软件档案与生命周期时间线
        let entry = self.state.apps.entry(app_id.clone()).or_insert_with(|| AppProfile {
            id: app_id.clone(),
            name: active.name.clone(),
            version: String::new(),
            publisher: String::new(),
            installer_kind: infer_kind_from_path(&active.target).to_owned(),
            status: "installed".to_owned(),
            provenance: "observed".to_owned(),
            confidence: "high".to_owned(),
            ownership: if is_system_path(&active.target) {
                "system".to_owned()
            } else {
                "dedicated".to_owned()
            },
            install_root: active.target_dir.clone(),
            executable: active.target.clone(),
            first_seen_ns: finished_ns,
            last_seen_ns: finished_ns,
            last_updated_ns: None,
            uninstalled_ns: None,
            running: false,
            running_pids: Vec::new(),
            exe_size,
            exe_mtime_ns: exe_mtime,
            registry_key: String::new(),
            usage: DiskUsage::default(),
            remnants: Vec::new(),
            artifacts: Vec::new(),
            partial: active.partial || after_partial,
        });
        entry.last_seen_ns = finished_ns;
        entry.provenance = "observed".to_owned();
        entry.confidence = "high".to_owned();
        entry.usage = usage;
        if !exe_found.is_empty() {
            entry.executable = exe_found;
            entry.exe_size = exe_size;
            entry.exe_mtime_ns = exe_mtime;
        }
        match active.action.as_str() {
            "install" => {
                entry.status = "installed".to_owned();
                entry.uninstalled_ns = None;
                entry.remnants.clear();
            }
            "update" => {
                entry.status = "installed".to_owned();
                entry.last_updated_ns = Some(finished_ns);
            }
            "uninstall" => {
                entry.status = "uninstalled".to_owned();
                entry.uninstalled_ns = Some(finished_ns);
                entry.running = false;
                entry.running_pids.clear();
                entry.remnants = remnant_list;
            }
            _ => {}
        }

        self.push_event(
            finished_ns,
            &app_id,
            &active.action,
            "observed",
            "high",
            &active.id,
            &format!(
                "attr={attributed} amb={ambiguous} rem={remnant_count}"
            ),
        );

        let completed = CompletedManualSession {
            id: active.id.clone(),
            app_id: app_id.clone(),
            name: active.name.clone(),
            action: active.action.clone(),
            target: active.target.clone(),
            started_ns: active.started_ns,
            finished_ns,
            created,
            modified,
            deleted,
            reg_changes,
            env_changes,
            attributed,
            ambiguous,
            remnants: remnant_count,
            logical_delta,
            actual_delta,
            items,
        };
        self.state.sessions.push(completed);
        if self.state.sessions.len() > MAX_SESSIONS {
            let drop_n = self.state.sessions.len() - MAX_SESSIONS;
            self.state.sessions.drain(0..drop_n);
        }
        self.persist();

        let resp = json!({
            "session": active.id,
            "app_id": app_id,
            "action": active.action,
            "status": "completed",
            "created": created,
            "modified": modified,
            "deleted": deleted,
            "reg_changes": reg_changes,
            "env_changes": env_changes,
            "attributed": attributed,
            "ambiguous": ambiguous,
            "remnants": remnant_count,
            "logical_delta": logical_delta,
            "actual_delta": actual_delta
        })
        .to_string();
        fit_frame(resp)
    }

    pub fn cancel_session(&mut self, session_id: &str) -> Result<String, &'static str> {
        let Some(active) = &self.active_session else {
            return Err("missing");
        };
        if active.id != session_id {
            return Err("missing");
        }
        let id = active.id.clone();
        self.active_session = None;
        fit_frame(json!({"session": id, "status": "cancelled"}).to_string())
    }

    pub fn session_status(&self) -> Result<String, &'static str> {
        let active = self.active_session.as_ref().map(|s| {
            json!({
                "id": s.id,
                "name": sanitize(&s.name, 48),
                "action": s.action,
                "started_ns": s.started_ns.to_string()
            })
        });
        let last = self.state.sessions.last().map(|s| {
            json!({
                "id": s.id,
                "app_id": sanitize(&s.app_id, 48),
                "action": s.action,
                "attributed": s.attributed,
                "ambiguous": s.ambiguous,
                "remnants": s.remnants
            })
        });
        fit_frame(
            json!({
                "active": active,
                "completed_count": self.state.sessions.len(),
                "last": last
            })
            .to_string(),
        )
    }

    pub fn session_diff(&self, session_id: &str, offset: usize) -> Result<String, &'static str> {
        let Some(session) = self.state.sessions.iter().find(|s| s.id == session_id) else {
            return Err("missing");
        };
        let total = session.items.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, item) in session.items.iter().enumerate().skip(offset) {
            let row = json!({
                "path": sanitize(&item.path, 96),
                "ch": item.change,
                "cat": item.category,
                "attr": item.attribution,
                "conf": item.confidence,
                "rsn": sanitize(&item.reason, 32),
                "log": item.logical,
                "act": item.actual
            });
            rows.push(row);
            let candidate = json!({
                "session": session_id,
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
                "session": session_id,
                "total": total,
                "next": next,
                "rows": rows
            })
            .to_string(),
        )
    }

    pub fn profile_summary(&self, app_id: &str) -> Result<String, &'static str> {
        let Some(app) = self.state.apps.get(app_id) else {
            return Err("missing");
        };
        let pids: Vec<u32> = app.running_pids.iter().copied().take(8).collect();
        let resp = json!({
            "id": sanitize(&app.id, 48),
            "name": sanitize(&app.name, 64),
            "ver": sanitize(&app.version, 32),
            "pub": sanitize(&app.publisher, 48),
            "kind": app.installer_kind,
            "status": app.status,
            "prov": app.provenance,
            "conf": app.confidence,
            "own": app.ownership,
            "running": app.running,
            "pids": pids,
            "root": sanitize(&app.install_root, 128),
            "exe": sanitize(&app.executable, 128),
            "reg": sanitize(&app.registry_key, 80),
            "remnants": app.remnants.len(),
            "artifacts": app.artifacts.len(),
            "logical": app.usage.total_logical(),
            "actual": app.usage.total_actual(),
            "partial": app.partial
        })
        .to_string();
        fit_frame(resp)
    }

    pub fn profile_usage(&self, app_id: &str) -> Result<String, &'static str> {
        let Some(app) = self.state.apps.get(app_id) else {
            return Err("missing");
        };
        let u = &app.usage;
        let resp = json!({
            "id": sanitize(&app.id, 48),
            "logical": u.total_logical(),
            "actual": u.total_actual(),
            "hardlink_saved": u.hardlink_saved,
            "sparse_saved": u.sparse_saved,
            "inaccessible": u.inaccessible,
            "cats": {
                "program": [u.program.logical, u.program.actual],
                "config": [u.config.logical, u.config.actual],
                "cache": [u.cache.logical, u.cache.actual],
                "logs": [u.logs.logical, u.logs.actual],
                "user_data": [u.user_data.logical, u.user_data.actual],
                "updates": [u.updates.logical, u.updates.actual],
                "downloads": [u.downloads.logical, u.downloads.actual],
                "remnants": [u.remnants.logical, u.remnants.actual],
                "shared": [u.shared.logical, u.shared.actual]
            }
        })
        .to_string();
        fit_frame(resp)
    }

    pub fn profile_remnants(&self, app_id: &str, offset: usize) -> Result<String, &'static str> {
        let Some(app) = self.state.apps.get(app_id) else {
            return Err("missing");
        };
        let total = app.remnants.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, rem) in app.remnants.iter().enumerate().skip(offset) {
            let row = json!({
                "path": sanitize(&rem.path, 96),
                "cat": rem.category,
                "own": rem.ownership,
                "conf": rem.confidence,
                "ev": sanitize(&rem.evidence, 40),
                "log": rem.logical,
                "act": rem.actual
            });
            rows.push(row);
            let candidate = json!({
                "id": sanitize(&app.id, 48),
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
                "id": sanitize(&app.id, 48),
                "total": total,
                "next": next,
                "rows": rows
            })
            .to_string(),
        )
    }

    pub fn profile_artifacts(&self, app_id: &str, offset: usize) -> Result<String, &'static str> {
        let Some(app) = self.state.apps.get(app_id) else {
            return Err("missing");
        };
        let total = app.artifacts.len();
        if offset > total {
            return Err("invalid_input");
        }
        let mut rows = Vec::new();
        let mut next: Option<usize> = None;
        for (idx, art) in app.artifacts.iter().enumerate().skip(offset) {
            let row = json!({
                "kind": art.kind,
                "loc": sanitize(&art.location, 96),
                "own": art.ownership,
                "conf": art.confidence,
                "det": sanitize(&art.detail, 64)
            });
            rows.push(row);
            let candidate = json!({
                "id": sanitize(&app.id, 48),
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
                "id": sanitize(&app.id, 48),
                "total": total,
                "next": next,
                "rows": rows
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

fn account_file(
    usage: &mut DiskUsage,
    seen_ids: &mut HashSet<(u64, u128)>,
    snap: &FileSnapshot,
    category: &str,
) {
    let is_dup_hardlink = snap.links > 1 && snap.file_id != (0, 0) && !seen_ids.insert(snap.file_id);
    if is_dup_hardlink {
        usage.add_category(category, snap.logical, 0);
        usage.hardlink_saved = usage.hardlink_saved.saturating_add(snap.actual);
    } else {
        if snap.file_id != (0, 0) {
            seen_ids.insert(snap.file_id);
        }
        usage.add_category(category, snap.logical, snap.actual);
        if snap.logical > snap.actual {
            usage.sparse_saved = usage
                .sparse_saved
                .saturating_add(snap.logical - snap.actual);
        }
    }
}

fn snapshot_root_files(roots: &[PathBuf]) -> (BTreeMap<String, FileSnapshot>, bool) {
    let mut files = BTreeMap::new();
    let mut partial = false;
    for root in roots {
        walk_files(root, 0, &mut files, &mut partial);
    }
    (files, partial)
}

fn walk_files(
    dir: &Path,
    depth: usize,
    out: &mut BTreeMap<String, FileSnapshot>,
    partial: &mut bool,
) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_SCAN_FILES {
        *partial = true;
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        *partial = true;
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SCAN_FILES {
            *partial = true;
            return;
        }
        let path = entry.path();
        let Ok(metrics) = file_metrics(&path) else {
            *partial = true;
            continue;
        };
        if metrics.is_reparse_or_symlink {
            continue;
        }
        if metrics.is_dir {
            walk_files(&path, depth + 1, out, partial);
        } else if metrics.is_file {
            let path_str = path.to_string_lossy().into_owned();
            let key = normalize_cmp(&path_str);
            out.insert(
                key,
                FileSnapshot {
                    path: path_str,
                    logical: metrics.logical,
                    actual: metrics.actual,
                    mtime_ns: metrics.mtime_ns,
                    file_id: metrics.file_id,
                    links: metrics.links,
                },
            );
        }
    }
}

fn discover_in_roots(
    roots: &[PathBuf],
) -> (
    BTreeMap<String, DiscoveredApp>,
    BTreeMap<String, FileSnapshot>,
    bool,
) {
    let (all_files, mut partial) = snapshot_root_files(roots);
    let mut apps = BTreeMap::new();

    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            partial = true;
            continue;
        };
        for entry in entries.flatten() {
            if apps.len() >= MAX_APPS {
                partial = true;
                break;
            }
            let path = entry.path();
            let Ok(metrics) = file_metrics(&path) else {
                partial = true;
                continue;
            };
            if metrics.is_reparse_or_symlink {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower_name = name.to_ascii_lowercase();
            // 跳过明显的公共/辅助目录（如 shared/common/data/logs 等），它们由归属分析关联
            if metrics.is_dir
                && matches!(
                    lower_name.as_str(),
                    "shared" | "common" | "temp" | "tmp" | "cache" | "logs" | "downloads"
                )
            {
                continue;
            }

            if metrics.is_dir {
                let dir_str = path.to_string_lossy().into_owned();
                let dir_norm = normalize_cmp(&dir_str);
                let dir_prefix = format!("{dir_norm}{}", std::path::MAIN_SEPARATOR);
                let dir_files: Vec<&FileSnapshot> = all_files
                    .iter()
                    .filter(|(k, _)| k.starts_with(&dir_prefix))
                    .map(|(_, v)| v)
                    .collect();

                // 目录内包含可执行文件或应用元数据文件时视为软件安装目录
                let meta_info = read_app_metadata(&path);
                let exe_snap = dir_files
                    .iter()
                    .copied()
                    .find(|f| is_executable_file(Path::new(&f.path)));
                if exe_snap.is_none() && meta_info.is_none() {
                    continue;
                }

                let (meta_name, meta_ver, meta_pub, meta_kind) =
                    meta_info.unwrap_or((None, None, None, None));
                let display_name = meta_name.unwrap_or_else(|| name.clone());
                let id = slugify(&display_name);
                let mut usage = DiskUsage::default();
                let mut seen_ids = HashSet::new();
                let mut claimed_ids = HashSet::new();
                let mut artifacts = vec![ArtifactRecord {
                    kind: "path".to_owned(),
                    location: sanitize(&dir_str, 160),
                    ownership: if is_system_path(&dir_str) {
                        "system".to_owned()
                    } else {
                        "dedicated".to_owned()
                    },
                    confidence: "high".to_owned(),
                    detail: "install_root".to_owned(),
                }];

                for f in &dir_files {
                    let rel = f
                        .path
                        .strip_prefix(&dir_str)
                        .unwrap_or(&f.path)
                        .to_ascii_lowercase();
                    let cat = classify_category(&rel, false);
                    account_file(&mut usage, &mut seen_ids, f, cat);
                    if f.file_id != (0, 0) {
                        claimed_ids.insert(f.file_id);
                    }
                }

                // 同时关联同级数据/配置/缓存目录（例如 <root>/<slug>-data 或 <root>/<slug>-config）
                for (k, f) in &all_files {
                    if k.starts_with(&dir_prefix) {
                        continue;
                    }
                    if is_sibling_data_dir(root, &f.path, &id) {
                        let cat = classify_category(&f.path.to_ascii_lowercase(), false);
                        account_file(&mut usage, &mut seen_ids, f, cat);
                        if f.file_id != (0, 0) {
                            claimed_ids.insert(f.file_id);
                        }
                        if artifacts.len() < MAX_ARTIFACTS {
                            artifacts.push(ArtifactRecord {
                                kind: "path".to_owned(),
                                location: sanitize(&f.path, 160),
                                ownership: "dedicated".to_owned(),
                                confidence: "medium".to_owned(),
                                detail: format!("sibling_{cat}"),
                            });
                        }
                    }
                }

                let (executable, exe_size, exe_mtime_ns) = match exe_snap {
                    Some(e) => (e.path.clone(), e.logical, e.mtime_ns),
                    None => (String::new(), 0, 0),
                };
                let installer_kind = meta_kind
                    .unwrap_or_else(|| infer_kind_from_path(&executable).to_owned());
                let ownership = if is_system_path(&dir_str) {
                    "system".to_owned()
                } else {
                    "dedicated".to_owned()
                };

                apps.insert(
                    id,
                    DiscoveredApp {
                        name: sanitize(&display_name, 80),
                        version: sanitize(&meta_ver.unwrap_or_default(), 32),
                        publisher: sanitize(&meta_pub.unwrap_or_default(), 64),
                        installer_kind,
                        ownership,
                        install_root: sanitize(&dir_str, 220),
                        executable: sanitize(&executable, 220),
                        exe_size,
                        exe_mtime_ns,
                        registry_key: String::new(),
                        usage,
                        artifacts,
                        partial,
                        from_fs: true,
                        from_os: false,
                        claimed_file_ids: claimed_ids,
                    },
                );
            } else if metrics.is_file && is_executable_file(&path) {
                let file_str = path.to_string_lossy().into_owned();
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&name)
                    .to_owned();
                let id = slugify(&stem);
                let mut usage = DiskUsage::default();
                let mut seen_ids = HashSet::new();
                let mut claimed_ids = HashSet::new();
                let snap = FileSnapshot {
                    path: file_str.clone(),
                    logical: metrics.logical,
                    actual: metrics.actual,
                    mtime_ns: metrics.mtime_ns,
                    file_id: metrics.file_id,
                    links: metrics.links,
                };
                account_file(&mut usage, &mut seen_ids, &snap, "program");
                if snap.file_id != (0, 0) {
                    claimed_ids.insert(snap.file_id);
                }
                apps.insert(
                    id,
                    DiscoveredApp {
                        name: sanitize(&stem, 80),
                        version: String::new(),
                        publisher: String::new(),
                        installer_kind: infer_kind_from_path(&file_str).to_owned(),
                        ownership: if is_system_path(&file_str) {
                            "system".to_owned()
                        } else {
                            "dedicated".to_owned()
                        },
                        install_root: sanitize(
                            &root.to_string_lossy(),
                            220,
                        ),
                        executable: sanitize(&file_str, 220),
                        exe_size: metrics.logical,
                        exe_mtime_ns: metrics.mtime_ns,
                        registry_key: String::new(),
                        usage,
                        artifacts: vec![ArtifactRecord {
                            kind: "path".to_owned(),
                            location: sanitize(&file_str, 160),
                            ownership: "dedicated".to_owned(),
                            confidence: "high".to_owned(),
                            detail: "portable_executable".to_owned(),
                        }],
                        partial,
                        from_fs: true,
                        from_os: false,
                        claimed_file_ids: claimed_ids,
                    },
                );
            }
        }
    }

    (apps, all_files, partial)
}

fn read_app_metadata(dir: &Path) -> Option<(Option<String>, Option<String>, Option<String>, Option<String>)> {
    let manifest_path = dir.join("app.json");
    if let Ok(text) = fs::read_to_string(&manifest_path) {
        if let Ok(val) = serde_json::from_str::<Value>(&text) {
            let name = val.get("name").and_then(Value::as_str).map(str::to_owned);
            let version = val.get("version").and_then(Value::as_str).map(str::to_owned);
            let publisher = val.get("publisher").and_then(Value::as_str).map(str::to_owned);
            let kind = val
                .get("installer_kind")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if name.is_some() || version.is_some() {
                return Some((name, version, publisher, kind));
            }
        }
    }
    let version_path = dir.join("version.txt");
    if let Ok(text) = fs::read_to_string(&version_path) {
        let trimmed = text.trim();
        if !trimmed.is_empty() && trimmed.len() <= 64 {
            return Some((None, Some(trimmed.to_owned()), None, None));
        }
    }
    None
}

fn merge_os_entries(
    discovered: &mut BTreeMap<String, DiscoveredApp>,
    entries: &[RegistryAppEntry],
    roots: &[PathBuf],
) {
    for reg in entries {
        let id = slugify(&reg.name);
        let reg_loc_norm = normalize_cmp(&reg.install_location);
        let matched_key = discovered
            .iter()
            .find(|(k, app)| {
                *k == &id
                    || (!reg_loc_norm.is_empty()
                        && !app.install_root.is_empty()
                        && normalize_cmp(&app.install_root) == reg_loc_norm)
            })
            .map(|(k, _)| k.clone());

        if let Some(key) = matched_key {
            if let Some(app) = discovered.get_mut(&key) {
                if app.version.is_empty() && !reg.version.is_empty() {
                    app.version = reg.version.clone();
                }
                if app.publisher.is_empty() && !reg.publisher.is_empty() {
                    app.publisher = reg.publisher.clone();
                }
                if reg.installer_kind != "unknown" {
                    app.installer_kind = reg.installer_kind.clone();
                }
                if reg.system_component {
                    app.ownership = "system".to_owned();
                }
                app.registry_key = reg.key_id.clone();
                app.from_os = true;
                app.artifacts.push(ArtifactRecord {
                    kind: "registry".to_owned(),
                    location: sanitize(&reg.key_id, 120),
                    ownership: app.ownership.clone(),
                    confidence: "high".to_owned(),
                    detail: sanitize(&reg.uninstall_string, 100),
                });
            }
        } else if discovered.len() < MAX_APPS {
            let ownership = if reg.system_component || is_system_path(&reg.install_location) {
                "system".to_owned()
            } else {
                "dedicated".to_owned()
            };
            let mut usage = DiskUsage::default();
            // 仅当安装目录位于用户授权根目录内时扫描其文件；否则保持只读估算/0而不越权扫描磁盘。
            if !reg.install_location.is_empty() && under_any_root(&reg.install_location, roots) {
                let (files, _) = snapshot_root_files(&[PathBuf::from(&reg.install_location)]);
                let mut seen = HashSet::new();
                for f in files.values() {
                    let cat = classify_category(&f.path.to_ascii_lowercase(), false);
                    account_file(&mut usage, &mut seen, f, cat);
                }
            } else if reg.estimated_kb > 0 {
                let est = reg.estimated_kb.saturating_mul(1024);
                usage.program.add(est, est);
            }
            discovered.insert(
                id,
                DiscoveredApp {
                    name: reg.name.clone(),
                    version: reg.version.clone(),
                    publisher: reg.publisher.clone(),
                    installer_kind: reg.installer_kind.clone(),
                    ownership: ownership.clone(),
                    install_root: reg.install_location.clone(),
                    executable: reg.display_icon.clone(),
                    exe_size: 0,
                    exe_mtime_ns: 0,
                    registry_key: reg.key_id.clone(),
                    usage,
                    artifacts: vec![ArtifactRecord {
                        kind: "registry".to_owned(),
                        location: sanitize(&reg.key_id, 120),
                        ownership,
                        confidence: "high".to_owned(),
                        detail: sanitize(&reg.uninstall_string, 100),
                    }],
                    partial: false,
                    from_fs: false,
                    from_os: true,
                    claimed_file_ids: HashSet::new(),
                },
            );
        }
    }
}

fn mark_cross_app_shared(discovered: &mut BTreeMap<String, DiscoveredApp>) {
    let mut id_owners: HashMap<(u64, u128), usize> = HashMap::new();
    for app in discovered.values() {
        for &fid in &app.claimed_file_ids {
            *id_owners.entry(fid).or_insert(0) += 1;
        }
    }
    let shared_fids: HashSet<(u64, u128)> = id_owners
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(fid, _)| fid)
        .collect();
    if shared_fids.is_empty() {
        return;
    }
    for app in discovered.values_mut() {
        if app
            .claimed_file_ids
            .iter()
            .any(|fid| shared_fids.contains(fid))
        {
            if app.ownership == "dedicated" {
                app.ownership = "shared".to_owned();
            }
            app.artifacts.push(ArtifactRecord {
                kind: "path".to_owned(),
                location: sanitize(&app.install_root, 120),
                ownership: "shared".to_owned(),
                confidence: "high".to_owned(),
                detail: "shared_hardlink_component".to_owned(),
            });
        }
    }
}

fn detect_remnants_for_app(
    app: &AppProfile,
    root_files: &BTreeMap<String, FileSnapshot>,
    active_roots: &[String],
    env_paths: &[String],
) -> (Vec<RemnantRecord>, DiskUsage) {
    let mut remnants = Vec::new();
    let mut usage = DiskUsage::default();
    let mut seen_ids = HashSet::new();
    let root_norm = normalize_cmp(&app.install_root);
    let root_prefix = if root_norm.is_empty() {
        String::new()
    } else {
        format!("{root_norm}{}", std::path::MAIN_SEPARATOR)
    };
    let app_slug = slugify(&app.id);

    for (norm_path, snap) in root_files {
        let in_install_dir = !root_prefix.is_empty() && norm_path.starts_with(&root_prefix);
        let matches_slug = !app_slug.is_empty()
            && app_slug.len() >= 3
            && path_contains_slug(&snap.path, &app_slug);
        if !in_install_dir && !matches_slug {
            continue;
        }
        let shared_with_active = active_roots
            .iter()
            .any(|active| !active.is_empty() && norm_path.starts_with(active));
        let cat = classify_category(&snap.path.to_ascii_lowercase(), false);
        let own = if shared_with_active || cat == "shared" {
            "shared"
        } else if is_system_path(&snap.path) {
            "system"
        } else {
            "dedicated"
        };
        let conf = if in_install_dir && own == "dedicated" {
            "high"
        } else if matches_slug && own == "dedicated" {
            "medium"
        } else {
            "low"
        };
        let evidence = if shared_with_active {
            "shared_with_active_app"
        } else if in_install_dir {
            "left_in_install_root"
        } else {
            "matching_sibling_data"
        };
        account_file(
            &mut usage,
            &mut seen_ids,
            snap,
            if own == "shared" { "shared" } else { "remnants" },
        );
        if remnants.len() < MAX_REMNANTS {
            remnants.push(RemnantRecord {
                path: sanitize(&snap.path, 220),
                category: cat.to_owned(),
                ownership: own.to_owned(),
                confidence: conf.to_owned(),
                evidence: evidence.to_owned(),
                logical: snap.logical,
                actual: snap.actual,
            });
        }
    }

    // 检查卸载后仍残留在 PATH 中的失效路径引用
    if !root_norm.is_empty() {
        for entry in env_paths {
            if normalize_cmp(entry).starts_with(&root_norm) && remnants.len() < MAX_REMNANTS {
                remnants.push(RemnantRecord {
                    path: sanitize(entry, 220),
                    category: "config".to_owned(),
                    ownership: "dedicated".to_owned(),
                    confidence: "high".to_owned(),
                    evidence: "stale_env_path_reference".to_owned(),
                    logical: 0,
                    actual: 0,
                });
            }
        }
    }

    (remnants, usage)
}

/// 按宿主已核验的进程镜像识别当前程序，不扫描目录、不重新枚举进程、不更新安装历史。
pub fn running_image(image: &str) -> Result<String, &'static str> {
    let path = Path::new(image);
    if !path.is_absolute() || path.components().any(|c| c == std::path::Component::ParentDir) {
        return Err("permission_denied");
    }
    if !is_executable_file(path) {
        return Err("unavailable");
    }
    let (length, allocation) = crate::platform::running_file_sizes(path).map_err(|_| "unavailable")?;
    let stem = path.file_stem().and_then(|s| s.to_str()).ok_or("invalid_input")?;
    fit_frame(json!({
        "name": sanitize(stem, 80),
        "logicalBytes": length.to_string(),
        "allocatedBytes": allocation.map(|bytes| bytes.to_string())
    }).to_string())
}

fn collect_live_processes() -> Vec<(u32, String)> {
    let Ok(snap) = capture_system() else {
        return Vec::new();
    };
    snap.processes
        .into_iter()
        .filter_map(|p| {
            let img = p.image?;
            let resolved = fs::canonicalize(&img)
                .map(|c| c.to_string_lossy().into_owned())
                .unwrap_or(img);
            Some((p.pid, normalize_cmp(&resolved)))
        })
        .collect()
}

fn match_running_pids(procs: &[(u32, String)], exe: &str, install_root: &str) -> Vec<u32> {
    let exe_norm = normalize_cmp(exe);
    let root_norm = normalize_cmp(install_root);
    let root_prefix = if root_norm.is_empty() {
        String::new()
    } else {
        format!("{root_norm}{}", std::path::MAIN_SEPARATOR)
    };
    let mut pids = BTreeSet::new();
    for (pid, img_norm) in procs {
        if (!exe_norm.is_empty() && *img_norm == exe_norm)
            || (!root_prefix.is_empty() && img_norm.starts_with(&root_prefix))
        {
            pids.insert(*pid);
        }
    }
    pids.into_iter().take(16).collect()
}

fn is_sibling_data_dir(root: &Path, file_path: &str, slug: &str) -> bool {
    if slug.len() < 3 {
        return false;
    }
    let root_norm = normalize_cmp(&root.to_string_lossy());
    let file_norm = normalize_cmp(file_path);
    let Some(rest) = file_norm.strip_prefix(&root_norm) else {
        return false;
    };
    let rest = rest.trim_start_matches(['\\', '/']);
    let Some(first_seg) = rest.split(['\\', '/']).next() else {
        return false;
    };
    let seg_slug = slugify(first_seg);
    seg_slug != slug
        && (seg_slug.starts_with(&format!("{slug}-")) || seg_slug.ends_with(&format!("-{slug}")))
}

fn path_contains_slug(path: &str, slug: &str) -> bool {
    for seg in path.split(['\\', '/']) {
        let seg_slug = slugify(seg);
        if seg_slug == slug
            || seg_slug.starts_with(&format!("{slug}-"))
            || seg_slug.ends_with(&format!("-{slug}"))
        {
            return true;
        }
    }
    false
}

fn under_any_root(path: &str, roots: &[PathBuf]) -> bool {
    if path.is_empty() {
        return false;
    }
    let norm = normalize_cmp(path);
    roots.iter().any(|r| {
        let rn = normalize_cmp(&r.to_string_lossy());
        norm == rn || norm.starts_with(&format!("{rn}{}", std::path::MAIN_SEPARATOR))
    })
}

fn classify_attribution(
    norm_path: &str,
    target_norm: &str,
    target_dir_norm: &str,
    target_is_root: bool,
    name_slug: &str,
    target_stem: &str,
) -> (&'static str, &'static str, &'static str) {
    if norm_path == target_norm {
        return ("attributed", "high", "exact_target_match");
    }
    if !target_is_root && !target_dir_norm.is_empty() {
        let prefix = format!("{target_dir_norm}{}", std::path::MAIN_SEPARATOR);
        if norm_path.starts_with(&prefix) {
            return ("attributed", "high", "inside_target_dir");
        }
    }
    if (!name_slug.is_empty() && name_slug.len() >= 3 && path_contains_slug(norm_path, name_slug))
        || (!target_stem.is_empty()
            && target_stem.len() >= 3
            && path_contains_slug(norm_path, target_stem))
    {
        return ("related", "medium", "matching_app_slug");
    }
    // 仅有时间重合而无路径、目录或标识因果证据：明确标记为 ambiguous，不错误归属。
    ("ambiguous", "low", "timing_overlap_only")
}

fn matches_registry_entry(
    entry: &RegistryAppEntry,
    target_dir_norm: &str,
    name_slug: &str,
    target_stem: &str,
) -> bool {
    let entry_slug = slugify(&entry.name);
    let loc_norm = normalize_cmp(&entry.install_location);
    (!target_dir_norm.is_empty() && !loc_norm.is_empty() && loc_norm.starts_with(target_dir_norm))
        || (!name_slug.is_empty() && entry_slug.contains(name_slug))
        || (!target_stem.is_empty() && entry_slug.contains(target_stem))
}

fn infer_kind_from_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".msi") {
        "msi"
    } else if lower.ends_with(".msix") || lower.contains("windowsapps") {
        "msix"
    } else if lower.ends_with(".ps1")
        || lower.ends_with(".bat")
        || lower.ends_with(".cmd")
        || lower.ends_with(".sh")
        || lower.ends_with(".py")
    {
        "scripted"
    } else if lower.ends_with(".exe") {
        "portable"
    } else {
        "portable"
    }
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

fn load_state(dir: &Path) -> io::Result<PersistedState> {
    let raw = fs::read_to_string(state_path(dir))?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn save_state(dir: &Path, state: &PersistedState) -> io::Result<()> {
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
