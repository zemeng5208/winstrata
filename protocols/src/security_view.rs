//! 内置只读安全页使用的短期投影。宿主独立核验可见目录、进程、插件和访问权限。
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MODULE_LIMIT: usize = 32;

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

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub pid: u32,
    pub started_ns: String,
    pub image: String,
    pub process: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modules {
    pub sequence: String,
    pub sampled_ns: String,
    pub partial: bool,
    pub rows: Vec<Library>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inspection {
    pub audit_paths: Vec<PathBuf>,
    pub modules: Option<Modules>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observation {
    pub source: String,
    pub observed_ns: String,
    pub elevated: bool,
    pub partial: bool,
    pub items: Vec<SecurityItem>,
}
