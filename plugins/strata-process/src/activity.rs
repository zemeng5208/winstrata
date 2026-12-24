//! 活动、依赖和安全视图只投影一次实际采样中已授权的字段。
use std::path::Path;

use serde_json::json;
use winstrata_core::CollectionScope;
use winstrata_kernel::SystemSnapshot;
use winstrata_protocols::process_modules::Selection;
use winstrata_protocols::security_view::{Library, MODULE_LIMIT, Modules};

use super::session::Session;

#[path = "../../activity_transfer.rs"]
mod wire;

const MAX_ROWS: usize = 128;

#[derive(Default)]
pub struct Transfer(wire::Transfer);

impl Transfer {
    pub fn respond(&mut self, session: &Session, command: &str) -> Result<String, &'static str> {
        self.0.respond(command, |op, input| {
            if op == "modules" {
                let (selection, allowed): (Selection, Vec<String>) =
                    serde_json::from_str(&input).map_err(|_| "invalid_input")?;
                let paths = super::module_sample::targets(&selection)?;
                let (sequence, snapshot) = session.module_sample()?;
                let view = super::module_sample::project(snapshot, sequence, &selection, &paths, &allowed);
                if !view.valid_for(paths.len()) { return Err("invalid_record"); }
                return serde_json::to_string(&view).map_err(|_| "invalid_record");
            }
            if !matches!(op, "take" | "security") { return Err("missing"); }
            let scope: CollectionScope = serde_json::from_str(&input).map_err(|_| "invalid_input")?;
            if !scope.watches_processes() || scope.roots.is_empty() || scope.validate().is_err() {
                return Err("permission_denied");
            }
            if op == "security" {
                let (sequence, snapshot) = session.module_sample()?;
                let sample = security_modules(sequence, snapshot, &scope);
                serde_json::to_string(&sample).map_err(|_| "invalid_record")
            } else {
                let (sequence, snapshot) = session.next_sample()?;
                Ok(project(sequence, snapshot, &scope))
            }
        })
    }
}

fn in_scope(scope: &CollectionScope, name: &str, image: &str) -> bool {
    let path = Path::new(image);
    scope.admits_process(name, Some(image)) && scope.admits_file(path)
        && (scope.software.is_empty()
            || path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| scope.admits_software(s)))
}

// 只交付范围内进程实际映射的本地文件。宿主会再核验一次镜像和模块的真实路径。
fn security_modules(sequence: u64, snapshot: SystemSnapshot, scope: &CollectionScope) -> Modules {
    let mut partial = snapshot.processes_truncated;
    let mut rows = Vec::new();
    'process: for process in snapshot.processes {
        let Some(image) = process.image else { continue };
        if !in_scope(scope, &process.name, &image) { continue; }
        let Some(start) = process.start_unix_ns.filter(|t| *t > 0) else {
            partial = true;
            continue;
        };
        if image.len() >= 1021 || super::module_sample::key(Path::new(&image)).is_none() {
            partial = true;
            continue;
        }
        partial |= process.limited || process.modules_truncated;
        for module in process.modules {
            let path = Path::new(&module.name);
            if !scope.admits_file(path) { continue; }
            if module.name.len() >= 1021 || super::module_sample::key(path).is_none() {
                partial = true;
                continue;
            }
            if rows.len() == MODULE_LIMIT {
                partial = true;
                break 'process;
            }
            rows.push(Library {
                pid: process.pid,
                started_ns: start.to_string(),
                image: image.clone(),
                process: process.name.clone(),
                path: module.name,
            });
        }
    }
    Modules {
        sequence: sequence.to_string(),
        sampled_ns: snapshot.sampled_unix_ns.to_string(),
        partial,
        rows,
    }
}

fn project(sequence: u64, snapshot: SystemSnapshot, scope: &CollectionScope) -> String {
    let mut rows = Vec::new();
    let mut partial = snapshot.processes_truncated;
    for process in snapshot.processes {
        let Some(image) = process.image else { continue };
        if !in_scope(scope, &process.name, &image) { continue; }
        let Some(start) = process.start_unix_ns.filter(|t| *t > 0) else {
            partial = true;
            continue;
        };
        if rows.len() == MAX_ROWS {
            partial = true;
            break;
        }
        // 不把达到内核路径截断边界的前缀当成完整的镜像路径。
        if image.len() >= 1021 || image.chars().any(char::is_control) {
            partial = true;
            continue;
        }
        rows.push(json!({
            "pid": process.pid, "startedNs": start.to_string(), "name": process.name,
            "image": image
        }));
    }
    json!({
        "sequence": sequence.to_string(),
        "sampledNs": snapshot.sampled_unix_ns.to_string(),
        "precisionNs": snapshot.precision_ns.map(|p| p.to_string()),
        "partial": partial,
        "rows": rows
    }).to_string()
}
