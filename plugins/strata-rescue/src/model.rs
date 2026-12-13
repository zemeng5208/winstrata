//! `strata.rescue`（计划 047）受限临时救援通道的数据模型与边界校验。

use serde::{Deserialize, Serialize};

pub const ALLOWED_ACTIONS: &[&str] = &[
    "quarantine_file",
    "restore_file",
    "terminate_process",
    "cleanup_remnant",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RescueSession {
    pub session_id: String,
    pub agent_id: String,
    pub peer: String,
    pub opened_unix_sec: u64,
    pub expires_unix_sec: u64,
    pub allowed_actions: Vec<String>,
    pub revoked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub quarantine_id: String,
    pub original_path: String,
    pub stored_name: String,
    pub size_bytes: u64,
    pub quarantined_unix_sec: u64,
    pub restored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RescueAuditEntry {
    pub seq: u64,
    pub unix_sec: u64,
    pub agent_id: String,
    pub action: String,
    pub target: String,
    pub outcome: String,
    pub code: String,
}

pub fn clean_text(raw: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        let safe = if ch.is_control() { ' ' } else { ch };
        if out.len() + safe.len_utf8() > max_bytes {
            break;
        }
        out.push(safe);
    }
    out
}

pub fn is_local_peer(peer: &str) -> bool {
    let trimmed = peer.trim().to_ascii_lowercase();
    matches!(trimmed.as_str(), "stdio" | "127.0.0.1" | "::1" | "localhost")
}

pub fn is_allowed_action(action: &str) -> bool {
    ALLOWED_ACTIONS.contains(&action)
}

pub fn is_protected_path(path: &str) -> bool {
    let norm = path.replace('\\', "/").to_ascii_lowercase();
    let windows_protected = [
        "c:/windows",
        "c:/program files",
        "c:/program files (x86)",
        "c:/programdata",
        "c:/system volume information",
        "c:/$recycle.bin",
    ];
    for prefix in windows_protected {
        if norm == prefix || norm.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    let unix_protected = [
        "/usr", "/etc", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/sys", "/proc", "/dev",
    ];
    for prefix in unix_protected {
        if norm == prefix || norm.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    false
}
