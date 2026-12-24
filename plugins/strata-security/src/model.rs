//! 计划 037（`strata.security`）客观只读安全姿态、证书、权限与可观测模块模型。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MAX_FRAME_TEXT: usize = 1024;
pub const MAX_ITEMS: usize = 512;
pub const MAX_CHANGES: usize = 256;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecurityItem {
    /// posture | cert | policy | acl | module
    pub kind: String,
    pub id: String,
    pub title: String,
    /// enabled | disabled | present | absent | restricted | unsupported | inaccessible | observed
    pub state: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecurityChange {
    pub seq: u64,
    pub ts_ns: u64,
    pub kind: String,
    pub id: String,
    pub before: String,
    pub after: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedSecurityState {
    pub initialized: bool,
    pub next_seq: u64,
    pub last_scan_ns: u64,
    pub elevated: bool,
    pub items: BTreeMap<String, SecurityItem>,
    pub changes: Vec<SecurityChange>,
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
