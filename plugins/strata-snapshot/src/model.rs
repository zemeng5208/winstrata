use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotKind {
    Full,
    Incremental,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub path: String,
    pub kind: EntryKind,
    pub size: u64,
    pub mtime_ns: i64,
    pub sha256: Option<String>,
    pub readonly: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub id: String,
    pub label: String,
    pub kind: SnapshotKind,
    pub base_id: Option<String>,
    pub created_unix_ns: i64,
    pub device_id: String,
    pub user_id: String,
    pub roots: Vec<String>,
    pub imported: bool,
    pub partial: bool,
    pub entries: Vec<SnapshotEntry>,
    pub removed: Vec<String>,
    pub effective_count: usize,
    pub total_bytes: u64,
    pub digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Added,
    Modified,
    Removed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiffItem {
    pub path: String,
    pub kind: DiffKind,
    pub old_size: Option<u64>,
    pub new_size: Option<u64>,
    pub hash_changed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AutoRule {
    pub id: String,
    pub name: String,
    pub kind: SnapshotKind,
    pub interval_sec: u64,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AutoPolicy {
    pub auto_enabled: bool,
    pub rules: Vec<AutoRule>,
}

impl Default for AutoPolicy {
    fn default() -> Self {
        Self {
            auto_enabled: false,
            rules: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportBundle {
    pub format_version: u32,
    pub mode: String,
    pub plaintext_converted: bool,
    pub source_device: String,
    pub source_user: String,
    pub exported_unix_ns: i64,
    pub snapshot: SnapshotRecord,
    pub payload_sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedStore {
    pub next_seq: u64,
    pub next_imp: u64,
    pub next_rule: u64,
    pub snapshots: Vec<SnapshotRecord>,
    pub policy: AutoPolicy,
}

pub fn clean_text(raw: &str, max_len: usize) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if out.len() + ch.len_utf8() > max_len {
            break;
        }
        out.push(ch);
    }
    out
}

pub fn safe_rel_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 260 || path.chars().any(char::is_control) {
        return false;
    }
    if path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return false;
    }
    for seg in path.split(['/', '\\']) {
        if seg == ".." || seg == "." || seg.is_empty() {
            return false;
        }
    }
    true
}
