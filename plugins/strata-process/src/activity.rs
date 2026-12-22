//! 只按宿主请求投影下一次采样。活动视图不传模块，依赖视图只传指定程序和关联服务。
use std::mem;
use std::path::Path;

use serde_json::json;
use winstrata_core::CollectionScope;
use winstrata_kernel::SystemSnapshot;
use winstrata_protocols::process_modules::{MAX_TRANSFER, Selection};

use super::session::Session;

const MAX_SCOPE: usize = 64 * 1024;
const MAX_ROWS: usize = 128;

#[derive(Default)]
pub struct Transfer {
    scope: String,
    result: String,
    offset: usize,
}

impl Transfer {
    pub fn respond(&mut self, session: &Session, command: &str) -> Result<String, &'static str> {
        if command == "clear" {
            *self = Self::default();
            return Ok("cleared".to_owned());
        }
        if let Some(chunk) = command.strip_prefix("scope/") {
            if chunk.is_empty() || self.scope.len() + chunk.len() > MAX_SCOPE || !self.result.is_empty() {
                *self = Self::default();
                return Err("invalid_input");
            }
            self.scope.push_str(chunk);
            return Ok("accepted".to_owned());
        }
        if command == "modules" {
            if !self.result.is_empty() {
                return Err("invalid_input");
            }
            let (selection, allowed): (Selection, Vec<String>) =
                serde_json::from_str(&mem::take(&mut self.scope))
                .map_err(|_| "invalid_input")?;
            let paths = super::module_sample::targets(&selection)?;
            let (sequence, snapshot) = session.module_sample()?;
            let view = super::module_sample::project(snapshot, sequence, &selection, &paths, &allowed);
            if !view.valid_for(paths.len()) {
                return Err("invalid_record");
            }
            self.result = serde_json::to_string(&view).map_err(|_| "invalid_record")?;
            if self.result.len() > MAX_TRANSFER {
                return Err("resource_limit");
            }
        } else if command == "take" {
            let scope: CollectionScope = serde_json::from_str(&mem::take(&mut self.scope))
                .map_err(|_| "invalid_input")?;
            if !self.result.is_empty() || !scope.watches_processes() || scope.roots.is_empty()
                || scope.validate().is_err()
            {
                return Err("permission_denied");
            }
            let (sequence, snapshot) = session.next_sample()?;
            self.result = project(sequence, snapshot, &scope);
        } else if command != "next" || self.result.is_empty() {
            return Err("missing");
        }

        // 每帧保留一个字节区分续页与末页。末页发出后不留历史游标。
        let end = self.result.floor_char_boundary(self.offset + 1023);
        let more = end < self.result.len();
        let mut part = String::from(if more { "+" } else { "=" });
        part.push_str(&self.result[self.offset..end]);
        if more {
            self.offset = end;
        } else {
            *self = Self::default();
        }
        Ok(part)
    }
}

fn project(sequence: u64, snapshot: SystemSnapshot, scope: &CollectionScope) -> String {
    let mut rows = Vec::new();
    let mut partial = snapshot.processes_truncated;
    for process in snapshot.processes {
        let Some(image) = process.image else { continue };
        if !scope.admits_process(&process.name, Some(&image)) {
            continue;
        }
        let path = Path::new(&image);
        if !scope.admits_file(path) {
            continue;
        }
        if !scope.software.is_empty()
            && !path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| scope.admits_software(s))
        {
            continue;
        }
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
