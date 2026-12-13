use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::model::{
    AgentIdentity, McpAuditRow, McpStore, McpTool, clean_text, is_forbidden_admin_tool,
    is_local_peer,
};

const STORE_FILE: &str = "mcp.json";
const MAX_AGENTS: usize = 32;
const MAX_TOOLS: usize = 64;
const MAX_AUDITS: usize = 256;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum AuthOp {
    Register {
        agent_id: String,
        pid: u32,
        token: String,
        peer: String,
        #[serde(default)]
        allowed_tools: Vec<String>,
        #[serde(default = "default_budget")]
        max_calls: u32,
    },
    Revoke {
        agent_id: String,
    },
    List,
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum ToolOp {
    Register {
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default = "default_true")]
        read_only: bool,
    },
    Unregister {
        name: String,
    },
    List,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum CallOp {
    Invoke {
        agent_id: String,
        pid: u32,
        token: String,
        peer: String,
        tool: String,
        #[serde(default)]
        history_summary: Option<Value>,
    },
    Audit {
        #[serde(default)]
        offset: usize,
    },
}

fn default_budget() -> u32 {
    100
}

fn default_true() -> bool {
    true
}

pub struct McpEngine {
    state_dir: PathBuf,
    store: McpStore,
}

impl McpEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        let store = load_store(&state_dir).unwrap_or_default();
        Self { state_dir, store }
    }

    pub fn dispatch(&mut self, cap: &str, payload: &str) -> Result<String, (&'static str, String)> {
        let val = match cap {
            "mcp.auth" => self.handle_auth(payload)?,
            "mcp.tools" => self.handle_tools(payload)?,
            "mcp.call" => self.handle_call(payload)?,
            _ => return Err(("rejected", "unsupported capability".into())),
        };
        let encoded = val.to_string();
        if encoded.len() > 1024 || encoded.chars().any(char::is_control) {
            return Err(("invalid_record", "response exceeded 1024-byte frame limit".into()));
        }
        Ok(encoded)
    }

    fn save(&self) -> Result<(), (&'static str, String)> {
        let path = self.state_dir.join(STORE_FILE);
        let tmp = self.state_dir.join("mcp.json.tmp");
        let bytes = serde_json::to_vec(&self.store)
            .map_err(|e| ("invalid_record", format!("serialize failed: {e}")))?;
        fs::write(&tmp, &bytes).map_err(|e| ("unavailable", format!("write failed: {e}")))?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path).map_err(|e| ("unavailable", format!("commit failed: {e}")))?;
        Ok(())
    }

    fn record_audit(&mut self, agent_id: &str, peer: &str, tool: &str, ok: bool, reason: &str) {
        self.store.next_audit = self.store.next_audit.saturating_add(1);
        self.store.audits.push(McpAuditRow {
            seq: self.store.next_audit,
            agent_id: clean_text(agent_id, 32),
            peer: clean_text(peer, 32),
            tool: clean_text(tool, 32),
            ok,
            reason: clean_text(reason, 48),
        });
        if self.store.audits.len() > MAX_AUDITS {
            let drop_n = self.store.audits.len() - MAX_AUDITS;
            self.store.audits.drain(0..drop_n);
        }
    }

    fn handle_auth(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: AuthOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid mcp.auth payload".into()))?;
        match req {
            AuthOp::Register {
                agent_id,
                pid,
                token,
                peer,
                allowed_tools,
                max_calls,
            } => {
                if !is_local_peer(&peer) {
                    self.record_audit(&agent_id, &peer, "auth.register", false, "remote_rejected");
                    let _ = self.save();
                    return Err((
                        "remote_rejected",
                        "MCP rejects non-loopback LAN/WAN peers".into(),
                    ));
                }
                let cid = clean_text(agent_id.trim(), 32);
                if cid.is_empty() || pid == 0 || token.len() < 12 {
                    return Err((
                        "invalid_input",
                        "valid agent_id, non-zero pid, and >=12-char local token required".into(),
                    ));
                }
                if self.store.agents.len() >= MAX_AGENTS
                    && !self.store.agents.iter().any(|a| a.agent_id == cid)
                {
                    return Err(("invalid_input", "agent limit reached".into()));
                }
                self.store.agents.retain(|a| a.agent_id != cid);
                self.store.agents.push(AgentIdentity {
                    agent_id: cid.clone(),
                    pid,
                    token,
                    allowed_tools: allowed_tools
                        .into_iter()
                        .map(|t| clean_text(&t, 32))
                        .collect(),
                    max_calls: max_calls.clamp(1, 10_000),
                    calls_used: 0,
                    revoked: false,
                });
                self.record_audit(&cid, &peer, "auth.register", true, "local_authenticated");
                self.save()?;
                Ok(json!({
                    "registered": true,
                    "agent_id": cid,
                    "pid": pid,
                    "local_only": true
                }))
            }
            AuthOp::Revoke { agent_id } => {
                let agent = self
                    .store
                    .agents
                    .iter_mut()
                    .find(|a| a.agent_id == agent_id)
                    .ok_or_else(|| ("missing", "agent not found".into()))?;
                agent.revoked = true;
                self.record_audit(&agent_id, "local", "auth.revoke", true, "revoked");
                self.save()?;
                Ok(json!({ "revoked": true, "agent_id": agent_id }))
            }
            AuthOp::List => {
                let items: Vec<Value> = self
                    .store
                    .agents
                    .iter()
                    .take(8)
                    .map(|a| {
                        json!({
                            "id": a.agent_id,
                            "pid": a.pid,
                            "rev": a.revoked,
                            "used": a.calls_used,
                            "max": a.max_calls
                        })
                    })
                    .collect();
                Ok(json!({
                    "total": self.store.agents.len(),
                    "local_only": true,
                    "agents": items
                }))
            }
            AuthOp::Forget => Ok(json!({ "forgotten": true })),
        }
    }

    fn handle_tools(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: ToolOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid mcp.tools payload".into()))?;
        match req {
            ToolOp::Register {
                name,
                description,
                read_only,
            } => {
                let cname = clean_text(name.trim(), 32);
                if cname.is_empty() {
                    return Err(("invalid_input", "tool name is required".into()));
                }
                if is_forbidden_admin_tool(&cname) {
                    return Err((
                        "policy_rejected",
                        "general admin or shell tools are prohibited in StrataMCP".into(),
                    ));
                }
                if self.store.tools.len() >= MAX_TOOLS
                    && !self.store.tools.iter().any(|t| t.name == cname)
                {
                    return Err(("invalid_input", "tool limit reached".into()));
                }
                self.store.tools.retain(|t| t.name != cname);
                self.store.tools.push(McpTool {
                    name: cname.clone(),
                    description: clean_text(&description, 64),
                    read_only,
                    enabled: true,
                });
                self.save()?;
                Ok(json!({
                    "registered": true,
                    "tool": cname,
                    "total": self.store.tools.len()
                }))
            }
            ToolOp::Unregister { name } => {
                let before = self.store.tools.len();
                self.store.tools.retain(|t| t.name != name);
                if self.store.tools.len() == before {
                    return Err(("missing", "tool not found".into()));
                }
                self.save()?;
                Ok(json!({
                    "unregistered": true,
                    "tool": name,
                    "remaining": self.store.tools.len()
                }))
            }
            ToolOp::List => {
                let items: Vec<Value> = self
                    .store
                    .tools
                    .iter()
                    .filter(|t| t.enabled)
                    .take(10)
                    .map(|t| json!({ "n": t.name, "ro": t.read_only }))
                    .collect();
                Ok(json!({
                    "total": items.len(),
                    "tools": items
                }))
            }
        }
    }

    fn handle_call(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: CallOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid mcp.call payload".into()))?;
        match req {
            CallOp::Invoke {
                agent_id,
                pid,
                token,
                peer,
                tool,
                history_summary,
            } => {
                if !is_local_peer(&peer) {
                    self.record_audit(&agent_id, &peer, &tool, false, "remote_rejected");
                    let _ = self.save();
                    return Err((
                        "remote_rejected",
                        "remote LAN/WAN MCP call rejected".into(),
                    ));
                }
                let Some(idx) = self.store.agents.iter().position(|a| a.agent_id == agent_id) else {
                    self.record_audit(&agent_id, &peer, &tool, false, "unauthorized");
                    let _ = self.save();
                    return Err(("permission_denied", "unknown local agent".into()));
                };
                if self.store.agents[idx].revoked
                    || self.store.agents[idx].pid != pid
                    || self.store.agents[idx].token != token
                {
                    self.record_audit(&agent_id, &peer, &tool, false, "revoked_or_bad_identity");
                    let _ = self.save();
                    return Err((
                        "permission_denied",
                        "agent identity revoked or credential/PID mismatch".into(),
                    ));
                }
                if !self
                    .store
                    .tools
                    .iter()
                    .any(|t| t.name == tool && t.enabled)
                {
                    self.record_audit(&agent_id, &peer, &tool, false, "tool_unavailable");
                    let _ = self.save();
                    return Err(("missing", "requested MCP tool is not registered".into()));
                }
                if !self.store.agents[idx].allowed_tools.is_empty()
                    && !self.store.agents[idx]
                        .allowed_tools
                        .iter()
                        .any(|t| t == &tool)
                {
                    self.record_audit(&agent_id, &peer, &tool, false, "tool_not_authorized");
                    let _ = self.save();
                    return Err((
                        "permission_denied",
                        "agent is not authorized for this tool".into(),
                    ));
                }
                if self.store.agents[idx].calls_used >= self.store.agents[idx].max_calls {
                    self.record_audit(&agent_id, &peer, &tool, false, "budget_exceeded");
                    let _ = self.save();
                    return Err(("budget_exceeded", "agent MCP call budget exhausted".into()));
                }

                self.store.agents[idx].calls_used += 1;
                let used = self.store.agents[idx].calls_used;
                let max = self.store.agents[idx].max_calls;
                self.record_audit(&agent_id, &peer, &tool, true, "ok");
                self.save()?;

                Ok(json!({
                    "ok": true,
                    "agent_id": clean_text(&agent_id, 32),
                    "tool": clean_text(&tool, 32),
                    "calls_used": used,
                    "max_calls": max,
                    "local_only": true,
                    "data": history_summary.unwrap_or_else(|| json!({}))
                }))
            }
            CallOp::Audit { offset } => {
                let total = self.store.audits.len();
                let mut items = Vec::new();
                for a in self.store.audits.iter().skip(offset) {
                    let row = json!({
                        "seq": a.seq,
                        "ag": a.agent_id,
                        "t": a.tool,
                        "ok": a.ok,
                        "r": a.reason
                    });
                    let est = json!({
                        "total": total,
                        "offset": offset,
                        "has_more": true,
                        "items": items
                    })
                    .to_string()
                    .len()
                        + row.to_string().len()
                        + 12;
                    if est > 900 && !items.is_empty() {
                        break;
                    }
                    items.push(row);
                    if items.len() >= 6 {
                        break;
                    }
                }
                let has_more = offset.saturating_add(items.len()) < total;
                Ok(json!({
                    "total": total,
                    "offset": offset,
                    "has_more": has_more,
                    "items": items
                }))
            }
        }
    }
}

fn load_store(state_dir: &Path) -> Option<McpStore> {
    let raw = fs::read(state_dir.join(STORE_FILE)).ok()?;
    serde_json::from_slice(&raw).ok()
}
