use std::net::IpAddr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentIdentity {
    pub agent_id: String,
    pub pid: u32,
    pub token: String,
    pub allowed_tools: Vec<String>,
    pub max_calls: u32,
    pub calls_used: u32,
    pub revoked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub read_only: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpAuditRow {
    pub seq: u64,
    pub agent_id: String,
    pub peer: String,
    pub tool: String,
    pub ok: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct McpStore {
    pub next_audit: u64,
    pub agents: Vec<AgentIdentity>,
    pub tools: Vec<McpTool>,
    pub audits: Vec<McpAuditRow>,
}

pub fn is_local_peer(peer: &str) -> bool {
    let trimmed = peer.trim();
    if trimmed == "stdio" {
        return true;
    }
    let host = trimmed
        .strip_prefix('[')
        .and_then(|s| s.split(']').next())
        .unwrap_or_else(|| trimmed.split(':').next().unwrap_or(trimmed));
    match host.parse::<IpAddr>() {
        Ok(ip) => ip.is_loopback(),
        Err(_) => false,
    }
}

pub fn is_forbidden_admin_tool(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "shell" | "powershell" | "cmd" | "bash" | "sh" | "exec" | "exec_admin" | "admin_run" | "sudo"
    ) || lower.contains("shell")
        || lower.contains("admin")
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
