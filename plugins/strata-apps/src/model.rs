//! 计划 035（`strata.apps`）软件生命周期、归因、残留与分布式磁盘占用模型。
//!
//! 所有对外帧响应都通过有界分页保证不超过 1,024 UTF-8 字节，且不包含控制字符。

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MAX_FRAME_TEXT: usize = 1024;
pub const MAX_HISTORY: usize = 512;
pub const MAX_APPS: usize = 256;
pub const MAX_SESSIONS: usize = 32;
pub const MAX_DIFF_ITEMS: usize = 256;
pub const MAX_REMNANTS: usize = 128;
pub const MAX_ARTIFACTS: usize = 128;
pub const MAX_SCAN_DEPTH: usize = 6;
pub const MAX_SCAN_FILES: usize = 4096;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SizePair {
    pub logical: u64,
    pub actual: u64,
}

impl SizePair {
    pub fn add(&mut self, logical: u64, actual: u64) {
        self.logical = self.logical.saturating_add(logical);
        self.actual = self.actual.saturating_add(actual);
    }
}

/// 分布式磁盘占用分类（覆盖 PRODUCT.md 要求的全部 9 类）。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiskUsage {
    pub program: SizePair,
    pub config: SizePair,
    pub cache: SizePair,
    pub logs: SizePair,
    pub user_data: SizePair,
    pub updates: SizePair,
    pub downloads: SizePair,
    pub remnants: SizePair,
    pub shared: SizePair,
    /// 硬链接去重后避免重复计入的物理字节数。
    pub hardlink_saved: u64,
    /// 稀疏或压缩文件减少的物理字节数（logical > actual 部分）。
    pub sparse_saved: u64,
    /// 因权限或重解析点限制无法统计的条目数。
    pub inaccessible: u32,
}

impl DiskUsage {
    pub fn total_logical(&self) -> u64 {
        self.program
            .logical
            .saturating_add(self.config.logical)
            .saturating_add(self.cache.logical)
            .saturating_add(self.logs.logical)
            .saturating_add(self.user_data.logical)
            .saturating_add(self.updates.logical)
            .saturating_add(self.downloads.logical)
            .saturating_add(self.remnants.logical)
            .saturating_add(self.shared.logical)
    }

    pub fn total_actual(&self) -> u64 {
        self.program
            .actual
            .saturating_add(self.config.actual)
            .saturating_add(self.cache.actual)
            .saturating_add(self.logs.actual)
            .saturating_add(self.user_data.actual)
            .saturating_add(self.updates.actual)
            .saturating_add(self.downloads.actual)
            .saturating_add(self.remnants.actual)
            .saturating_add(self.shared.actual)
    }

    pub fn add_category(&mut self, category: &str, logical: u64, actual: u64) {
        match category {
            "program" => self.program.add(logical, actual),
            "config" => self.config.add(logical, actual),
            "cache" => self.cache.add(logical, actual),
            "logs" => self.logs.add(logical, actual),
            "user_data" => self.user_data.add(logical, actual),
            "updates" => self.updates.add(logical, actual),
            "downloads" => self.downloads.add(logical, actual),
            "remnants" => self.remnants.add(logical, actual),
            "shared" => self.shared.add(logical, actual),
            _ => self.program.add(logical, actual),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemnantRecord {
    pub path: String,
    pub category: String,
    pub ownership: String,
    pub confidence: String,
    pub evidence: String,
    pub logical: u64,
    pub actual: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtifactRecord {
    /// path | registry | env | service | startup | shell
    pub kind: String,
    pub location: String,
    pub ownership: String,
    pub confidence: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// msi | msix | exe | portable | scripted | unknown
    pub installer_kind: String,
    /// installed | uninstalled
    pub status: String,
    /// observed | reconstructed
    pub provenance: String,
    /// high | medium | low | ambiguous
    pub confidence: String,
    /// dedicated | shared | system | ambiguous
    pub ownership: String,
    pub install_root: String,
    pub executable: String,
    pub first_seen_ns: u64,
    pub last_seen_ns: u64,
    pub last_updated_ns: Option<u64>,
    pub uninstalled_ns: Option<u64>,
    pub running: bool,
    pub running_pids: Vec<u32>,
    /// 主程序文件指纹（大小与最后修改纳秒），用于自动检测更新。
    pub exe_size: u64,
    pub exe_mtime_ns: u64,
    /// 注册表卸载键标识（Windows 只读）。
    pub registry_key: String,
    pub usage: DiskUsage,
    pub remnants: Vec<RemnantRecord>,
    pub artifacts: Vec<ArtifactRecord>,
    pub partial: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LifecycleEvent {
    pub seq: u64,
    pub ts_ns: u64,
    pub app_id: String,
    /// baseline | install | update | run | uninstall | remnant
    pub action: String,
    /// observed | reconstructed | inferred
    pub provenance: String,
    pub confidence: String,
    pub session_id: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileSnapshot {
    pub path: String,
    pub logical: u64,
    pub actual: u64,
    pub mtime_ns: u64,
    pub file_id: (u64, u128),
    pub links: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistryAppEntry {
    pub key_id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub display_icon: String,
    pub installer_kind: String,
    pub install_date: String,
    pub system_component: bool,
    pub estimated_kb: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionDiffItem {
    pub path: String,
    /// created | modified | deleted | reg_added | reg_changed | reg_removed | env_added | env_removed
    pub change: String,
    pub category: String,
    /// attributed | related | ambiguous
    pub attribution: String,
    pub confidence: String,
    pub reason: String,
    pub logical: u64,
    pub actual: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveManualSession {
    pub id: String,
    pub name: String,
    pub action: String,
    pub target: String,
    pub target_dir: String,
    pub started_ns: u64,
    pub roots: Vec<PathBuf>,
    pub files: BTreeMap<String, FileSnapshot>,
    pub registry_apps: BTreeMap<String, RegistryAppEntry>,
    pub env_path: Vec<String>,
    pub partial: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompletedManualSession {
    pub id: String,
    pub app_id: String,
    pub name: String,
    pub action: String,
    pub target: String,
    pub started_ns: u64,
    pub finished_ns: u64,
    pub created: u32,
    pub modified: u32,
    pub deleted: u32,
    pub reg_changes: u32,
    pub env_changes: u32,
    pub attributed: u32,
    pub ambiguous: u32,
    pub remnants: u32,
    pub logical_delta: i64,
    pub actual_delta: i64,
    pub items: Vec<SessionDiffItem>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedState {
    pub initialized: bool,
    pub next_seq: u64,
    pub next_session: u64,
    pub last_scan_ns: u64,
    pub apps: BTreeMap<String, AppProfile>,
    pub history: Vec<LifecycleEvent>,
    pub sessions: Vec<CompletedManualSession>,
}

/// 把任意文本清洗为不含控制字符、长度受限的 UTF-8 字符串，防止触发帧协议拒绝。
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

/// 构造稳定、可比较的应用 ID（仅含小写 ASCII 字母、数字、`-` 和 `.`）。
pub fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "app".to_owned()
    } else {
        out
    }
}

/// 按目录/文件名特征归类分布式磁盘占用目录。
pub fn classify_category(rel_lower: &str, uninstalled: bool) -> &'static str {
    if uninstalled {
        return "remnants";
    }
    if rel_lower.contains("/cache")
        || rel_lower.contains("\\cache")
        || rel_lower.contains("caches")
        || rel_lower.ends_with(".tmp")
        || rel_lower.contains("temp")
    {
        "cache"
    } else if rel_lower.contains("/log")
        || rel_lower.contains("\\log")
        || rel_lower.ends_with(".log")
    {
        "logs"
    } else if rel_lower.contains("config")
        || rel_lower.contains("settings")
        || rel_lower.contains("prefs")
        || rel_lower.ends_with(".ini")
        || rel_lower.ends_with(".cfg")
        || rel_lower.ends_with(".toml")
        || rel_lower.ends_with(".json")
    {
        "config"
    } else if rel_lower.contains("update") || rel_lower.contains("patch") {
        "updates"
    } else if rel_lower.contains("download") {
        "downloads"
    } else if rel_lower.contains("userdata")
        || rel_lower.contains("user_data")
        || rel_lower.contains("user-data")
        || rel_lower.contains("profile")
        || rel_lower.contains("data")
    {
        "user_data"
    } else if rel_lower.contains("shared") || rel_lower.contains("common") {
        "shared"
    } else {
        "program"
    }
}
