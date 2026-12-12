//! 序号和关系仅在本次采样内有效。只有完整路径相同才归并。
//! 可见的加载关系不能证明安装归属，也不能授权删除。
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use winstrata_kernel::SystemSnapshot;
#[cfg(windows)]
use winstrata_strata_services::{Coverage, Kind};

use super::Selection;

const MAX_ROWS: usize = 512;
const MAX_PROCESSES: usize = 64;
const MAX_LIBRARIES: usize = 256;
const MAX_NAME: usize = 160;
const MAX_PATH: usize = 1024;

pub(super) struct Graph {
    pub sample: String,
    rows: Vec<String>,
    // 只保留同目录、已加载的直接子文件，以便下一次对比。绝不记录其他程序的目录。
    local: BTreeMap<(usize, String), PathBuf>,
    limited: bool,
    service_coverage: &'static str,
    source: &'static str,
    time: i64,
}

struct Library {
    id: usize,
    users: BTreeSet<usize>,
    processes: Vec<usize>,
    local: Option<PathBuf>,
}

fn key(path: &Path) -> Option<String> {
    let s = path.to_str()?;
    if !path.is_absolute() || s.len() >= MAX_PATH || s.chars().any(char::is_control) {
        return None;
    }
    #[cfg(windows)]
    {
        // 不访问服务配置或模块报告的远程地址，不展开任意环境变量。
        let s = s.strip_prefix(r"\\?\").unwrap_or(s).replace('/', "\\");
        if !s.as_bytes().get(1..3).is_some_and(|x| x == b":\\") {
            return None;
        }
        Some(s.to_ascii_lowercase())
    }
    #[cfg(not(windows))]
    Some(s.to_owned())
}

// 主程序和 DLL 可能分别报告原始短路径及展开后的长路径。只合并宿主核验过的
// 完整程序路径和它的直接同目录项。绝不为分辨别名而访问其他进程报告的路径。
impl Selection {
    fn observed_key(&self, path: &Path) -> Option<String> {
        let observed = key(path)?;
        #[cfg(windows)]
        for (index, alias) in &self.aliases {
            let target = self.paths.get(*index)?;
            let original = key(alias)?;
            if observed == original {
                return key(target);
            }
            let record = Path::new(&observed);
            if record.parent() == Path::new(&original).parent() {
                return key(&target.parent()?.join(record.file_name()?));
            }
        }
        Some(observed)
    }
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
        let targets: Vec<_> = select
            .paths
            .iter()
            .map(|p| key(p).ok_or("invalid_input"))
            .collect::<Result<_, _>>()?;
        if targets.iter().collect::<BTreeSet<_>>().len() != targets.len() {
            return Err("invalid_input");
        }
        let snapshot = winstrata_kernel::capture().map_err(|_| "unavailable")?;
        let time = snapshot.sampled_unix_ns;
        let mut graph = Self {
            sample: format!("{time:x}-{:x}-{seq:x}", std::process::id()),
            rows: Vec::new(),
            local: BTreeMap::new(),
            limited: snapshot.processes_truncated,
            service_coverage: "unavailable",
            source: snapshot.evidence,
            time,
        };
        graph.observe(&targets, select, &snapshot, old);
        // 释放全局进程、线程与模块快照后再采集配置，避免同时保留两份系统清单。
        drop(snapshot);
        #[cfg(windows)]
        graph.services(&targets, select);
        Ok(graph)
    }

    fn observe(
        &mut self,
        targets: &[String],
        select: &Selection,
        snapshot: &SystemSnapshot,
        old: Option<&Self>,
    ) {
        let mut counts = vec![0usize; targets.len()];
        let mut libraries: BTreeMap<String, Library> = BTreeMap::new();
        let mut names = BTreeMap::<String, usize>::new();
        let mut seen = BTreeMap::new();
        for p in &snapshot.processes {
            let Some(image) = p
                .image
                .as_deref()
                .and_then(|s| select.observed_key(Path::new(s)))
            else {
                continue;
            };
            let Some(app) = targets.iter().position(|t| t == &image) else {
                continue;
            };
            if seen.len() == MAX_PROCESSES {
                self.limited = true;
                break;
            }
            let process = seen.len();
            seen.insert(p.pid, process);
            counts[app] += 1;
            let partial = p.limited || p.modules_truncated || p.start_unix_ns.is_none();
            self.limited |= partial;
            self.push(json!({"kind":"process","id":process,"app":app,"pid":p.pid,
                "startedNs":p.start_unix_ns.map(|v|v.to_string()),"partial":partial}));
            for m in &p.modules {
                let path = Path::new(&m.name);
                let Some(module) = select.observed_key(path) else {
                    self.limited = true;
                    continue;
                };
                if module == image {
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
        for service in &snapshot.services {
            if let Some(process) = seen.get(&service.pid) {
                self.push(
                    json!({"kind":"service","via":"pid","name":service.name,"process":process}),
                );
            }
        }
    }

    #[cfg(windows)]
    fn services(&mut self, targets: &[String], select: &Selection) {
        let Ok(services) = winstrata_strata_services::capture() else {
            return;
        };
        self.service_coverage = if services.permission_denied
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
                .and_then(|p| select.observed_key(Path::new(&p)))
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
            self.push(json!({"kind":kind,"name":fact.name,"via":"configured_path","app":app,
                "sampledNs":services.sampled_unix_ns.to_string(),"state":format!("{:?}",fact.state)}));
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
        let header = json!({"sample":self.sample,"sampledNs":self.time.to_string(),
            "source":self.source,"services":self.service_coverage,"partial":self.limited,
            "total":self.rows.len(),"next":(end<self.rows.len()).then_some(end)});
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
    }
}
