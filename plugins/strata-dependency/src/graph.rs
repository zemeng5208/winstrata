//! 序号和关系仅在本次采样内有效。只有完整路径相同才归并。
//! 可见的加载关系不能证明安装归属，也不能授权删除。
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::Selection;
use super::module_sample::{key, observed_key, project, targets};
use serde_json::{Value, json};
use winstrata_protocols::persistence_view::{ServiceSample, StartupSample};
use winstrata_protocols::process_modules::Sample;
#[cfg(windows)]
use winstrata_strata_services::{Coverage, Kind};

const MAX_ROWS: usize = 512;
const MAX_LIBRARIES: usize = 256;
const MAX_NAME: usize = 160;

pub(super) struct Graph {
    pub sample: String,
    rows: Vec<String>,
    // 只保留同目录、已加载的直接子文件，以便下一次对比。绝不记录其他程序的目录。
    local: BTreeMap<(usize, String), PathBuf>,
    limited: bool,
    service_coverage: &'static str,
    services_sequence: Option<String>,
    startup_coverage: Option<&'static str>,
    startup_sequence: Option<String>,
    source: String,
    process_sequence: Option<String>,
    time: i64,
}

struct Library {
    id: usize,
    users: BTreeSet<usize>,
    processes: Vec<usize>,
    local: Option<PathBuf>,
}

fn leaf(path: &Path) -> Option<&str> {
    path.file_name()?.to_str().filter(|name| {
        !name.is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control)
    })
}

fn runtime_hint(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    if name.starts_with("libpython") || name.starts_with("python") && name.ends_with(".dll") {
        Some("python")
    } else if matches!(
        name.as_str(),
        "clr.dll" | "coreclr.dll" | "libcoreclr.so" | "mscoree.dll"
    ) {
        Some("dotnet")
    } else if matches!(name.as_str(), "jvm.dll" | "libjvm.so") {
        Some("jvm")
    } else if name.starts_with("libnode.so") || name == "node.dll" {
        Some("node")
    } else if name.starts_with("libc.so")
        || name.starts_with("ld-linux")
        || name.starts_with("libstdc++.")
        || name.starts_with("vcruntime")
        || name.starts_with("msvcp")
        || matches!(name.as_str(), "ucrtbase.dll" | "msvcrt.dll")
    {
        Some("c/c++")
    } else if matches!(name.as_str(), "ntdll.dll" | "kernel32.dll") {
        Some("windows")
    } else {
        None
    }
}

// 带空格且未加引号的命令没有唯一解释，不猜测参数边界。
#[cfg(not(windows))]
fn configured_path(command: &str) -> Option<String> {
    let command = command.trim();
    let path = if let Some(quoted) = command.strip_prefix('"') {
        let (file, tail) = quoted.split_once('"')?;
        if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
            return None;
        }
        file
    } else if let Some(quoted) = command.strip_prefix('\'') {
        let (file, tail) = quoted.split_once('\'')?;
        if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
            return None;
        }
        file
    } else {
        command.split_whitespace().next()?
    };
    key(Path::new(path))
}

#[cfg(windows)]
fn configured_path(command: &str) -> Option<String> {
    let command = command.trim();
    let path = if let Some(quoted) = command.strip_prefix('"') {
        let (file, tail) = quoted.split_once('"')?;
        if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
            return None;
        }
        file
    } else {
        command.split_whitespace().next().filter(|p| {
            let lower = p.to_ascii_lowercase();
            lower.ends_with(".exe") || lower.ends_with(".sys")
        })?
    };
    {
        let lower = path.to_ascii_lowercase();
        for prefix in [r"\systemroot\", r"%systemroot%\", r"system32\"] {
            if lower.starts_with(prefix) {
                let root = PathBuf::from(std::env::var_os("SystemRoot")?);
                let rest = if prefix == r"system32\" {
                    path
                } else {
                    &path[prefix.len()..]
                };
                return key(&root.join(rest));
            }
        }
        key(Path::new(path.strip_prefix(r"\??\").unwrap_or(path)))
    }
}

fn sibling(image: &Path, module: &Path) -> Option<PathBuf> {
    let dir = image.parent()?;
    if key(dir)? != key(module.parent()?)? {
        return None;
    }
    let name = leaf(module)?;
    #[cfg(windows)]
    if name.contains(':') || name.ends_with([' ', '.']) {
        return None;
    }
    Some(dir.join(name))
}

fn presence(path: &Path) -> &'static str {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && !m.is_symlink() => "present",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
        _ => "unknown",
    }
}

// 只保留这次选择匹配的配置行。SCM 原清单在读取函数返回时释放。
#[cfg(windows)]
#[derive(Default)]
pub(super) struct Configuration {
    coverage: Option<&'static str>,
    rows: Vec<Value>,
    truncated: bool,
}

#[cfg(windows)]
impl Configuration {
    pub(super) fn read(targets: &[String], select: &Selection) -> Self {
        let Ok(services) = winstrata_strata_services::capture() else {
            return Self::default();
        };
        let mut result = Self::default();
        let coverage = if services.permission_denied
            || services.driver_permission_denied
            || services.services_unreadable
            || services.truncated
            || services.source_failure.is_some()
            || services.facts.iter().any(|f| f.config_error.is_some())
        {
            "partial"
        } else if services.coverage == Coverage::ActiveOnly {
            "active_only"
        } else {
            "complete"
        };
        // SCM 先提供服务后提供驱动，逆序让被大量服务共用的宿主不会挤掉选定驱动。
        for fact in services.facts.into_iter().rev() {
            let Some(binary) = fact
                .binary
                .as_deref()
                .and_then(configured_path)
                .and_then(|p| observed_key(select, Path::new(&p)))
            else {
                continue;
            };
            let Some(app) = targets.iter().position(|p| p == &binary) else {
                continue;
            };
            let kind = match fact.kind {
                Kind::Service => "service",
                Kind::Driver => "driver",
            };
            if result.rows.len() == MAX_ROWS {
                result.truncated = true;
                break;
            }
            result.rows.push(json!({"kind":kind,"name":fact.name,"via":"configured_path","app":app,
                "sampledNs":services.sampled_unix_ns.to_string(),"state":format!("{:?}",fact.state)}));
        }
        result.coverage = Some(coverage);
        result
    }
}

impl Graph {
    pub fn release_pages(&mut self) {
        self.rows = Vec::new();
    }

    fn push(&mut self, value: Value) {
        let text = value.to_string();
        if self.rows.len() >= MAX_ROWS || text.len() > 640 {
            self.limited = true;
        } else {
            self.rows.push(text);
        }
    }

    pub fn capture(select: &Selection, old: Option<&Self>, seq: u64) -> Result<Self, &'static str> {
        let paths = targets(select)?;
        let snapshot = winstrata_kernel::capture().map_err(|_| "unavailable")?;
        let sample = project(snapshot, seq, select, &paths, &[]);
        Self::build(
            select,
            old,
            seq,
            paths,
            sample,
            false,
            None,
            None,
            #[cfg(windows)]
            None,
        )
    }

    pub fn shared(
        select: &Selection,
        old: Option<&Self>,
        seq: u64,
        sample: Sample,
        shared_services: Option<ServiceSample>,
        shared_startup: Option<StartupSample>,
        #[cfg(windows)] config: Option<Configuration>,
    ) -> Result<Self, &'static str> {
        let paths = targets(select)?;
        if !sample.valid_for(paths.len()) {
            return Err("invalid_record");
        }
        Self::build(
            select,
            old,
            seq,
            paths,
            sample,
            true,
            shared_services,
            shared_startup,
            #[cfg(windows)]
            config,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        select: &Selection,
        old: Option<&Self>,
        seq: u64,
        targets: Vec<String>,
        snapshot: Sample,
        shared: bool,
        shared_services: Option<ServiceSample>,
        shared_startup: Option<StartupSample>,
        #[cfg(windows)] config: Option<Configuration>,
    ) -> Result<Self, &'static str> {
        let time = snapshot.sampled_unix_ns;
        let mut graph = Self {
            sample: format!("{time:x}-{:x}-{seq:x}", std::process::id()),
            rows: Vec::new(),
            local: BTreeMap::new(),
            limited: snapshot.processes_truncated,
            service_coverage: "unavailable",
            services_sequence: None,
            startup_coverage: None,
            startup_sequence: None,
            source: snapshot.evidence.clone(),
            process_sequence: shared.then(|| snapshot.sequence.to_string()),
            time,
        };
        graph.observe(&targets, select, &snapshot, old);
        // 独立查询仍先释放进程快照。共享查询只合入本次已筛选的配置行。
        drop(snapshot);
        if let Some(services) = shared_services {
            graph.apply_shared_services(&targets, select, services);
        } else {
            #[cfg(windows)]
            {
                let links = config.unwrap_or_else(|| Configuration::read(&targets, select));
                if let Some(coverage) = links.coverage {
                    graph.service_coverage = coverage;
                }
                graph.limited |= links.truncated;
                for row in links.rows {
                    graph.push(row);
                }
            }
        }
        if let Some(startup) = shared_startup {
            graph.apply_shared_startup(&targets, select, startup);
        }
        Ok(graph)
    }

    fn apply_shared_services(
        &mut self,
        targets: &[String],
        select: &Selection,
        services: ServiceSample,
    ) {
        self.services_sequence = Some(services.sequence);
        let partial = services.permission_denied
            || services.driver_permission_denied
            || services.services_unreadable
            || services.truncated
            || services.source_failure.is_some()
            || services.facts.iter().any(|f| f.config_error.is_some());
        self.service_coverage = if partial {
            "partial"
        } else if services.coverage == "active_only" {
            "active_only"
        } else {
            "complete"
        };
        self.limited |= partial;
        // 逆序优先保留选定驱动，与既有 SCM 关联策略一致。
        for fact in services.facts.into_iter().rev() {
            let Some(binary) = fact
                .binary
                .as_deref()
                .and_then(configured_path)
                .and_then(|p| observed_key(select, Path::new(&p)))
            else {
                continue;
            };
            let Some(app) = targets.iter().position(|p| p == &binary) else {
                continue;
            };
            self.push(json!({
                "kind": fact.kind,
                "name": fact.name,
                "via": "configured_path",
                "app": app,
                "sampledNs": services.sampled_ns,
                "state": fact.state
            }));
        }
    }

    fn apply_shared_startup(
        &mut self,
        targets: &[String],
        select: &Selection,
        startup: StartupSample,
    ) {
        self.startup_sequence = Some(startup.sequence);
        let partial = startup.truncated
            || !startup.unreadable_scopes.is_empty()
            || startup.source_failure.is_some()
            || startup.facts.iter().any(|f| f.partial.is_some());
        self.startup_coverage = Some(if partial {
            "partial"
        } else if startup.coverage == "host_files" {
            "host_files"
        } else {
            "windows"
        });
        self.limited |= partial;
        for fact in startup.facts {
            let Some(binary) = configured_path(&fact.command)
                .and_then(|p| observed_key(select, Path::new(&p)))
            else {
                continue;
            };
            let Some(app) = targets.iter().position(|p| p == &binary) else {
                continue;
            };
            self.push(json!({
                "kind": fact.kind,
                "name": fact.id,
                "via": "configured_path",
                "origin": fact.origin,
                "scope": fact.scope,
                "enabled": fact.enabled,
                "app": app,
                "sampledNs": startup.sampled_ns
            }));
        }
    }

    fn observe(
        &mut self,
        targets: &[String],
        select: &Selection,
        snapshot: &Sample,
        old: Option<&Self>,
    ) {
        let mut counts = vec![0usize; targets.len()];
        let mut libraries: BTreeMap<String, Library> = BTreeMap::new();
        let mut names = BTreeMap::<String, usize>::new();
        let mut seen = BTreeMap::new();
        for p in &snapshot.processes {
            let app = p.app;
            let image = &targets[app];
            let process = seen.len();
            seen.insert(p.pid, process);
            counts[app] += 1;
            let partial = p.partial;
            self.limited |= partial;
            self.push(json!({"kind":"process","id":process,"app":app,"pid":p.pid,
                "startedNs":p.start_unix_ns.map(|v|v.to_string()),"partial":partial}));
            for &index in &p.modules {
                let path = Path::new(&snapshot.modules[index]);
                let Some(module) = observed_key(select, path) else {
                    self.limited = true;
                    continue;
                };
                if &module == image {
                    continue;
                }
                if leaf(Path::new(&module)).is_none() {
                    self.limited = true;
                    continue;
                };
                let id = libraries.len();
                let local = select
                    .siblings
                    .then(|| sibling(&select.paths[app], Path::new(&module)))
                    .flatten();
                if let Some(file) = &local {
                    if self.local.len() < MAX_LIBRARIES {
                        self.local.insert((app, module.clone()), file.clone());
                    } else {
                        self.limited = true;
                    }
                }
                use std::collections::btree_map::Entry;
                let lib = match libraries.entry(module) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) if id < MAX_LIBRARIES => {
                        let name = leaf(Path::new(entry.key())).expect("validated module name");
                        *names.entry(name.to_owned()).or_default() += 1;
                        entry.insert(Library {
                            id,
                            users: BTreeSet::new(),
                            processes: Vec::new(),
                            local: None,
                        })
                    }
                    Entry::Vacant(_) => {
                        self.limited = true;
                        continue;
                    }
                };
                if local.is_some() {
                    lib.local = local;
                }
                lib.users.insert(app);
                if lib.processes.last() != Some(&process) {
                    lib.processes.push(process);
                }
            }
        }
        for (app, image) in targets.iter().enumerate() {
            let name = Path::new(image).file_name();
            let collision = targets
                .iter()
                .enumerate()
                .any(|(i, p)| i != app && Path::new(p).file_name() == name);
            self.push(
                json!({"kind":"image","app":app,"observed":counts[app],"nameCollision":collision}),
            );
        }
        if let Some(old) = old {
            self.compare(old, &libraries);
        }
        for (path, lib) in libraries {
            let Some(name) = leaf(Path::new(&path)) else {
                self.limited = true;
                continue;
            };
            let status = lib.local.as_deref().map(presence);
            self.push(
                json!({"kind":"module","id":lib.id,"name":name,"users":lib.users,
                "shared":lib.users.len()>1,"nameCollision":names[name]>1,
                "runtimeHint":runtime_hint(name),"localFile":status,"processes":lib.processes}),
            );
        }
        self.limited |= snapshot.services_truncated || snapshot.services_unavailable;
        #[cfg(target_os = "linux")]
        if !snapshot.services_unavailable {
            // 内核已读取同一时刻的 cgroup，不再次遍历 /proc。
            self.service_coverage = if snapshot.services_truncated {
                "partial"
            } else {
                "active_only"
            };
        }
        for (pid, name) in &snapshot.services {
            if let Some(process) = seen.get(pid) {
                self.push(
                    json!({"kind":"service","via":"pid","name":name,"process":process}),
                );
            }
        }
    }

    fn compare(&mut self, old: &Self, libraries: &BTreeMap<String, Library>) {
        // 只有直接同目录的旧映射允许再次检查属性。缺席不能证明卸载或没有其他使用者。
        for (entry @ (app, identity), path) in &old.local {
            if self.local.contains_key(entry) {
                continue;
            }
            let status = presence(path);
            let still_used = libraries.contains_key(identity);
            self.push(json!({"kind":"prior_mapping","app":app,"name":leaf(path),
                "previous":old.sample,"localFile":status,"stillObserved":still_used,
                "remnantCandidate":status=="present" && !still_used && !self.limited && !old.limited}));
        }
    }

    pub fn page(&self, offset: usize) -> Result<String, &'static str> {
        if offset >= self.rows.len() {
            return Err("invalid_input");
        }
        let mut end = offset;
        let mut len = 0;
        while let Some(row) = self.rows.get(end) {
            if len + row.len() + 1 > 680 {
                break;
            }
            end += 1;
            len += row.len() + 1;
        }
        let mut header = json!({"sample":self.sample,"sampledNs":self.time.to_string(),
            "source":self.source,"services":self.service_coverage,"partial":self.limited,
            "total":self.rows.len(),"next":(end<self.rows.len()).then_some(end)});
        if let Some(sequence) = &self.process_sequence {
            header["processSequence"] = json!(sequence);
        }
        if let Some(sequence) = &self.services_sequence {
            header["servicesSequence"] = json!(sequence);
        }
        if let Some(sequence) = &self.startup_sequence {
            header["startupSequence"] = json!(sequence);
        }
        if let Some(coverage) = self.startup_coverage {
            header["startup"] = json!(coverage);
        }
        let mut text = header.to_string();
        text.pop();
        text.reserve(len + 12);
        text.push_str(",\"rows\":[");
        for (i, row) in self.rows[offset..end].iter().enumerate() {
            if i != 0 {
                text.push(',');
            }
            text.push_str(row);
        }
        text.push_str("]}");
        if text.len() > 1024 {
            return Err("invalid_record");
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_names_and_exact_direct_siblings_are_distinct_from_paths_in_subdirectories() {
        let image = std::env::current_exe().unwrap();
        assert_eq!(key(&image), key(&std::fs::canonicalize(&image).unwrap()));
        assert!(key(Path::new("relative")).is_none());
        let dir = image.parent().unwrap();
        assert!(sibling(&image, &dir.join("private module")).is_some());
        assert!(sibling(&image, &dir.join("other").join("private module")).is_none());
        assert!(sibling(&image, &dir.join("other/../private module")).is_none());
        assert!(leaf(Path::new(&"库".repeat(MAX_NAME))).is_none());
        assert_eq!(runtime_hint("not-runtime.txt"), None);
        assert_eq!(runtime_hint("VCRUNTIME140.dll"), Some("c/c++"));
    }

    #[test]
    fn shared_services_and_startup_correlate_without_prepare_and_stay_under_page_limit() {
        use winstrata_protocols::persistence_view::{ServiceFact, StartupFact};

        let image = std::env::current_exe().unwrap();
        let selection = Selection {
            caller: "strata.dependency".into(),
            paths: vec![image.clone()],
            siblings: false,
            #[cfg(windows)]
            aliases: Vec::new(),
        };
        let frame = Sample {
            sequence: u64::MAX,
            sampled_unix_ns: i64::MAX,
            evidence: if cfg!(windows) { "toolhelp" } else { "procfs" }.into(),
            processes: Vec::new(),
            modules: Vec::new(),
            services: Vec::new(),
            processes_truncated: false,
            services_truncated: false,
            services_unavailable: false,
        };
        let services = ServiceSample {
            sequence: u64::MAX.to_string(),
            sampled_ns: i64::MAX.to_string(),
            evidence: if cfg!(windows) { "scm" } else { "procfs" }.into(),
            coverage: if cfg!(windows) { "complete" } else { "active_only" }.into(),
            truncated: false,
            permission_denied: false,
            services_unreadable: false,
            driver_permission_denied: false,
            source_failure: None,
            total_services: 1,
            total_drivers: 0,
            facts: vec![ServiceFact {
                kind: "service".into(),
                name: "DemoSvc".into(),
                state: "running".into(),
                start_type: "auto".into(),
                binary: Some(format!("\"{}\" --run", image.display())),
                pid: Some(42),
                win32_exit: 0,
                service_exit: 0,
                config_error: None,
            }],
        };
        let startup = StartupSample {
            sequence: u64::MAX.to_string(),
            sampled_ns: i64::MAX.to_string(),
            evidence: if cfg!(windows) { "windows" } else { "host-files" }.into(),
            coverage: if cfg!(windows) { "windows" } else { "host_files" }.into(),
            truncated: false,
            unreadable_scopes: Vec::new(),
            source_failure: None,
            total_startup: 1,
            total_tasks: 1,
            facts: vec![
                StartupFact {
                    id: "run:DemoApp".into(),
                    kind: "startup".into(),
                    origin: "run".into(),
                    scope: "hkcu-run".into(),
                    location: "loc".into(),
                    command: format!("\"{}\" --autostart", image.display()),
                    schedule: String::new(),
                    enabled: true,
                    principal: "user".into(),
                    partial: None,
                },
                StartupFact {
                    id: "task:DemoTask".into(),
                    kind: "task".into(),
                    origin: "scheduled-task".into(),
                    scope: "tasks".into(),
                    location: "loc".into(),
                    command: format!("\"{}\" --scheduled", image.display()),
                    schedule: "Daily".into(),
                    enabled: true,
                    principal: "system".into(),
                    partial: None,
                },
            ],
        };
        let mut session = crate::Session::default();
        let send_chunks = |session: &mut crate::Session, prefix: &str, body: &str| {
            let mut rest = body;
            while !rest.is_empty() {
                let end = rest.floor_char_boundary(1024 - prefix.len());
                let (part, tail) = rest.split_at(end);
                assert_eq!(session.dispatch(&format!("{prefix}{part}")).unwrap(), "accepted");
                rest = tail;
            }
        };
        // 不调用 prepare，直接投递 modules-v1/ + services-v1/ + startup-v1/。
        send_chunks(&mut session, "modules-v1/", &serde_json::to_string(&frame).unwrap());
        send_chunks(&mut session, "services-v1/", &serde_json::to_string(&services).unwrap());
        send_chunks(&mut session, "startup-v1/", &serde_json::to_string(&startup).unwrap());
        let shared = json!({"op":"shared","selection":selection,"compare":false}).to_string();
        let first = session.dispatch(&shared).unwrap();
        assert!(first.len() <= 1024, "page len {}", first.len());
        let parsed: Value = serde_json::from_str(&first).unwrap();
        assert_eq!(parsed["servicesSequence"], u64::MAX.to_string());
        assert_eq!(parsed["startupSequence"], u64::MAX.to_string());
        assert!(parsed["startup"].is_string());

        let mut graph = session.cache.take().unwrap().1;
        let all_rows: Vec<Value> = graph
            .rows
            .iter()
            .map(|r| serde_json::from_str(r).unwrap())
            .collect();
        assert!(all_rows.iter().any(|r| r["kind"] == "service" && r["name"] == "DemoSvc"));
        assert!(all_rows.iter().any(|r| r["kind"] == "startup" && r["name"] == "run:DemoApp"));
        assert!(all_rows.iter().any(|r| r["kind"] == "task" && r["name"] == "task:DemoTask"));

        // 保留原 580 B 边界检查，再覆盖升级前的整行及满页。
        let worst_row = format!("{{\"k\":\"{}\"}}", "x".repeat(572));
        assert_eq!(worst_row.len(), 580);
        graph.rows = vec![worst_row.clone(), worst_row];
        graph.sample = format!("{:x}-{:x}-{:x}", i64::MAX, u32::MAX, u64::MAX);
        let page = graph.page(0).unwrap();
        assert!(page.len() <= 1024, "worst page len {}", page.len());

        // 让末页带上最长的三种序号、时间、覆盖说明和 next:null。
        graph.time = i64::MAX;
        graph.source = "toolhelp".into();
        graph.process_sequence = Some(u64::MAX.to_string());
        graph.services_sequence = Some(u64::MAX.to_string());
        graph.startup_sequence = Some(u64::MAX.to_string());
        graph.service_coverage = "active_only";
        graph.startup_coverage = Some("host_files");
        graph.limited = false;
        graph.rows = vec!["{}".to_owned(); MAX_ROWS - 2];
        graph.push(json!({"k": "x".repeat(632)}));
        graph.push(json!({"k": "x".repeat(30)}));
        assert!(!graph.limited);
        assert_eq!(graph.rows.len(), MAX_ROWS);
        assert_eq!(graph.rows[MAX_ROWS - 2].len(), 640);
        assert_eq!(graph.rows[MAX_ROWS - 1].len(), 38);
        let full = graph.page(MAX_ROWS - 2).unwrap();
        assert!(full.len() <= 1024, "fully populated page length {}", full.len());
        let data: Value = serde_json::from_str(&full).unwrap();
        assert_eq!(data["rows"].as_array().unwrap().len(), 2);
        assert!(data["next"].is_null());
    }

    #[cfg(windows)]
    #[test]
    fn exact_program_aliases_take_priority_over_a_sibling_in_either_order() {
        let base = std::env::temp_dir();
        let dir = base.join("Selected programs");
        let short = base.join("SELECT~1");
        let mut selection = Selection {
            caller: "strata.dependency".into(),
            paths: vec![dir.join("Observed first.exe"), dir.join("Observed second.exe")],
            siblings: true,
            aliases: vec![(0, short.join("OBSERV~1.EXE")), (1, short.join("OBSERV~2.EXE"))],
        };
        for _ in 0..2 {
            for (index, alias) in &selection.aliases {
                assert_eq!(observed_key(&selection, alias), key(&selection.paths[*index]));
            }
            assert_eq!(observed_key(&selection, &short.join("helper.dll")), key(&dir.join("helper.dll")));
            selection.aliases.reverse();
        }
    }

    #[cfg(windows)]
    #[test]
    fn local_scm_configuration_correlates_service_and_driver_binaries() {
        let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let service = root.join(r"System32\svchost.exe");
        let key_service = key(&service).unwrap();
        assert_eq!(
            configured_path(&format!(r#""{}" -k local"#, service.display())),
            Some(key_service.clone())
        );
        assert_eq!(
            configured_path(r"%SystemRoot%\System32\svchost.exe -k local"),
            Some(key_service.clone())
        );
        assert!(configured_path(r"\\server\share\one.exe").is_none());
        assert!(configured_path(r#""C:\path\app.exe"extra"#).is_none());
        assert!(configured_path(r"C:\program files\app.exe -k").is_none());
        let drivers = key(&root.join(r"System32\drivers")).unwrap();
        let catalog = winstrata_strata_services::capture().unwrap();
        let (name, path) = catalog
            .facts
            .iter()
            .filter(|f| f.kind == Kind::Driver)
            .find_map(|f| {
                let file = configured_path(f.binary.as_deref()?)?;
                let p = Path::new(&file);
                (p.parent() == Some(Path::new(&drivers)) && file.ends_with(".sys") && p.is_file())
                    .then_some((f.name.clone(), file))
            })
            .expect("readable local driver configuration");
        let selection = Selection {
            caller: "strata.dependency".to_owned(),
            paths: vec![service, path.into()],
            siblings: false,
            aliases: Vec::new(),
        };
        let graph = Graph::capture(&selection, None, 1).unwrap();
        let rows: Vec<Value> = graph
            .rows
            .iter()
            .map(|r| serde_json::from_str(r).unwrap())
            .collect();
        assert!(
            rows.iter()
                .any(|r| r["kind"] == "service" && r["via"] == "configured_path" && r["app"] == 0)
        );
        assert!(rows.iter().any(|r| r["kind"] == "driver"
            && r["via"] == "configured_path"
            && r["app"] == 1
            && r["name"] == name));

        // 同一真实 SCM、服务与驱动也必须通过共享路径，保留准备时的配置时间。
        let mut session = crate::Session::default();
        let prepare = json!({"op":"prepare","selection":selection}).to_string();
        let shared = json!({"op":"shared","selection":selection,"compare":false}).to_string();
        assert_eq!(session.dispatch(&prepare).unwrap(), "accepted");
        session.collect_services();
        let configured = session.services.as_ref().unwrap().result.as_ref().unwrap();
        let driver = configured.rows.iter().find(|r| r["kind"] == "driver" && r["name"] == name)
            .expect("selected driver in SCM projection").clone();
        let snapshot = winstrata_kernel::capture().unwrap();
        let keys = targets(&selection).unwrap();
        let frame = project(snapshot, 7, &selection, &keys, &[]);
        let body = serde_json::to_string(&frame).unwrap();
        let send = |session: &mut crate::Session| {
            let mut rest = body.as_str();
            while !rest.is_empty() {
                let (part, tail) = rest.split_at(rest.floor_char_boundary(1024 - "modules-v1/".len()));
                assert_eq!(session.dispatch(&format!("modules-v1/{part}")).unwrap(), "accepted");
                session.collect_services();
                rest = tail;
            }
        };
        send(&mut session);
        session.dispatch(&shared).unwrap();
        assert!(session.services.is_none());
        let graph = &session.cache.as_ref().unwrap().1;
        assert!(graph.rows.contains(&driver.to_string()));
        assert!(graph.rows.iter().any(|r| {
            let row: Value = serde_json::from_str(r).unwrap();
            row["kind"] == "service" && row["app"] == 0 && row["via"] == "configured_path"
        }));
        assert_eq!(graph.process_sequence.as_deref(), Some("7"));
        assert_eq!(session.dispatch(&prepare).unwrap(), "accepted");
        session.collect_services();
        session.cancel();
        assert!(session.services.is_none() && session.cache.is_none());
        send(&mut session);
        assert_eq!(session.dispatch(&shared), Err("invalid_record"));
        assert_eq!(session.dispatch(&prepare).unwrap(), "accepted");
        session.collect_services();
        send(&mut session);
        let mut other = selection;
        other.paths.reverse();
        let mismatch = json!({"op":"shared","selection":other,"compare":false});
        assert_eq!(session.dispatch(&mismatch.to_string()), Err("invalid_record"));
        assert!(session.services.is_none() && session.cache.is_none());
    }
}
