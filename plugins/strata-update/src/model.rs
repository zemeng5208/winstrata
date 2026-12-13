//! 计划 036（`strata.update`）只读更新观测模型：KB、驱动、可选功能、错误、待重启与缓存占用。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MAX_FRAME_TEXT: usize = 1024;
pub const MAX_ITEMS: usize = 512;
pub const MAX_CHANGES: usize = 256;
pub const MAX_CACHE_FILES: usize = 2048;
pub const MAX_CACHE_DEPTH: usize = 5;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateItem {
    /// kb | driver | feature | error
    pub kind: String,
    pub id: String,
    pub title: String,
    pub state: String,
    pub version: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CacheLocation {
    pub label: String,
    pub path: String,
    /// ok | missing | inaccessible | unsupported
    pub status: String,
    pub logical: u64,
    pub actual: u64,
    pub files: u32,
    pub inaccessible: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateChange {
    pub seq: u64,
    pub ts_ns: u64,
    /// kb | driver | feature | error | reboot | cache
    pub kind: String,
    pub id: String,
    pub before: String,
    pub after: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedUpdateState {
    pub initialized: bool,
    pub next_seq: u64,
    pub last_scan_ns: u64,
    pub reboot_pending: bool,
    pub reboot_reasons: Vec<String>,
    pub items: BTreeMap<String, UpdateItem>,
    pub caches: Vec<CacheLocation>,
    pub changes: Vec<UpdateChange>,
}

pub fn sanitize(text: &str, max_bytes: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max_bytes));
    for ch in text.chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if out.len() + mapped.len_utf8() > max_bytes {
            break;
        }
        out.push(mapped);
    }
    out
}
