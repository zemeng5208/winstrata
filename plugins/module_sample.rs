//! 本机进程快照的最小投影。两条读取路径共用选择与容量规则。
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use winstrata_kernel::SystemSnapshot;
use winstrata_protocols::process_modules::{Image, MAX_SELECTED, Sample, Selection};

const MAX_PATH: usize = 1024;

pub(crate) fn key(path: &Path) -> Option<String> {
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
pub(crate) fn observed_key(_select: &Selection, path: &Path) -> Option<String> {
    let observed = key(path)?;
    #[cfg(windows)]
    {
        let record = Path::new(&observed);
        let mut sibling_dir = None;
        for (index, alias) in &_select.aliases {
            let target = _select.paths.get(*index)?;
            let original = key(alias)?;
            if observed == original {
                return key(target);
            }
            // 同目录可有多个短文件名。先找完精确别名，再按 DLL 所在目录回退。
            if sibling_dir.is_none() && record.parent() == Path::new(&original).parent() {
                sibling_dir = target.parent();
            }
        }
        if let Some(parent) = sibling_dir {
            return key(&parent.join(record.file_name()?));
        }
    }
    Some(observed)
}

pub(crate) fn targets(select: &Selection) -> Result<Vec<String>, &'static str> {
    if !(1..=8).contains(&select.paths.len()) {
        return Err("invalid_input");
    }
    let paths: Vec<_> = select.paths.iter().map(|p| key(p).ok_or("invalid_input"))
        .collect::<Result<_, _>>()?;
    if paths.iter().collect::<BTreeSet<_>>().len() != paths.len() {
        return Err("invalid_input");
    }
    Ok(paths)
}

pub(crate) fn project(
    snapshot: SystemSnapshot,
    sequence: u64,
    select: &Selection,
    targets: &[String],
    processes_allowed: &[String],
) -> Sample {
    let mut limited = snapshot.processes_truncated;
    let mut processes = Vec::new();
    let mut names = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for row in snapshot.processes {
        let Some(image) = row.image.as_deref().and_then(|s| observed_key(select, Path::new(s))) else {
            continue;
        };
        let Some(app) = targets.iter().position(|t| t == &image) else { continue };
        if !processes_allowed.is_empty()
            && !processes_allowed.iter().any(|name| name.eq_ignore_ascii_case(&row.name))
        {
            // 实际进程名称也须通过当前范围。不能只据同名程序的路径放行。
            limited = true;
            continue;
        }
        if processes.len() == MAX_SELECTED {
            limited = true;
            break;
        }
        seen.insert(row.pid);
        let mut modules = Vec::with_capacity(row.modules.len());
        for m in row.modules {
            let id = names.len();
            modules.push(*names.entry(m.name).or_insert(id));
        }
        processes.push(Image {
            app,
            pid: row.pid,
            start_unix_ns: row.start_unix_ns,
            partial: row.limited || row.modules_truncated || row.start_unix_ns.is_none(),
            modules,
        });
    }
    let mut modules = vec![String::new(); names.len()];
    for (name, index) in names {
        modules[index] = name;
    }
    let services = snapshot.services.into_iter()
        .filter(|s| seen.contains(&s.pid))
        .map(|s| (s.pid, s.name))
        .collect();
    Sample {
        sequence,
        sampled_unix_ns: snapshot.sampled_unix_ns,
        evidence: snapshot.evidence.to_owned(),
        processes,
        modules,
        services,
        processes_truncated: limited,
        services_truncated: snapshot.services_truncated,
        services_unavailable: snapshot.services_unavailable,
    }
}
