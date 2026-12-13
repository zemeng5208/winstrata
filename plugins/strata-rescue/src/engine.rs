//! `strata.rescue`（计划 047）临时受限救援引擎：
//! - 零预设规则、零恶意软件库、零自动修复
//! - 仅接受本机 `stdio`/回环 + 显式用户授权会话
//! - 仅允许白名单内的有限救援动作（隔离/恢复文件、终止已核验无害进程、确认归属后清理残留）
//! - 每次请求、拒绝、执行与撤销均写入结构化审计记录

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::model::{
    QuarantineRecord, RescueAuditEntry, RescueSession, clean_text, is_allowed_action,
    is_local_peer, is_protected_path,
};
use crate::platform;

const MAX_AUDIT: usize = 256;

fn now_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct RescueEngine {
    state_dir: PathBuf,
    session: Option<RescueSession>,
    session_seq: u64,
    quarantine_seq: u64,
    audit_seq: u64,
    quarantine: Vec<QuarantineRecord>,
    audit: Vec<RescueAuditEntry>,
}

impl RescueEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        Self {
            state_dir,
            session: None,
            session_seq: 0,
            quarantine_seq: 0,
            audit_seq: 0,
            quarantine: Vec::new(),
            audit: Vec::new(),
        }
    }

    pub fn dispatch(&mut self, cap: &str, payload: &str) -> Result<String, (&'static str, String)> {
        let req: Value =
            serde_json::from_str(payload).map_err(|_| ("invalid_input", "invalid JSON".into()))?;
        let op = req.get("op").and_then(Value::as_str).unwrap_or("");
        match (cap, op) {
            ("rescue.session", "open") => self.open_session(&req),
            ("rescue.session", "close") => self.close_session(&req),
            ("rescue.session", "status") => self.session_status(),
            ("rescue.session", "forget") => {
                if let Some(s) = self.session.as_mut() {
                    s.revoked = true;
                }
                self.session = None;
                Ok(json!({"forgotten": true}).to_string())
            }
            ("rescue.action", "execute") => self.execute_action(&req),
            ("rescue.audit", "list") => self.list_audit(&req),
            _ => Err(("rejected", "unsupported rescue operation".into())),
        }
    }

    fn record_audit(&mut self, agent_id: &str, action: &str, target: &str, outcome: &str, code: &str) {
        self.audit_seq = self.audit_seq.saturating_add(1);
        if self.audit.len() >= MAX_AUDIT {
            self.audit.remove(0);
        }
        self.audit.push(RescueAuditEntry {
            seq: self.audit_seq,
            unix_sec: now_sec(),
            agent_id: clean_text(agent_id, 48),
            action: clean_text(action, 32),
            target: clean_text(target, 96),
            outcome: outcome.to_owned(),
            code: code.to_owned(),
        });
        if let Ok(bytes) = serde_json::to_vec(&self.audit) {
            let _ = fs::write(self.state_dir.join("audit.json"), bytes);
        }
    }

    fn open_session(&mut self, req: &Value) -> Result<String, (&'static str, String)> {
        let agent_id = req.get("agent_id").and_then(Value::as_str).unwrap_or("").trim();
        let peer = req.get("peer").and_then(Value::as_str).unwrap_or("").trim();
        let user_authorized = req
            .get("user_authorized")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let ttl_sec = req.get("ttl_sec").and_then(Value::as_u64).unwrap_or(300);

        if !is_local_peer(peer) {
            self.record_audit(agent_id, "session.open", peer, "denied", "remote_rejected");
            return Err((
                "remote_rejected",
                "remote rescue peers are prohibited; stdio or loopback only".into(),
            ));
        }
        if !user_authorized {
            self.record_audit(
                agent_id,
                "session.open",
                peer,
                "denied",
                "permission_denied",
            );
            return Err((
                "permission_denied",
                "explicit user authorization is required to open a rescue session".into(),
            ));
        }
        if agent_id.is_empty() || agent_id.len() > 64 {
            return Err(("invalid_input", "invalid agent_id".into()));
        }
        if !(1..=3600).contains(&ttl_sec) {
            return Err(("invalid_input", "ttl_sec must be between 1 and 3600".into()));
        }
        let mut allowed = Vec::new();
        if let Some(arr) = req.get("allowed_actions").and_then(Value::as_array) {
            for item in arr {
                let act = item.as_str().unwrap_or("");
                if !is_allowed_action(act) {
                    self.record_audit(agent_id, act, "session.open", "denied", "action_denied");
                    return Err((
                        "action_denied",
                        format!("disallowed rescue action requested: {act}"),
                    ));
                }
                if !allowed.iter().any(|x| x == act) {
                    allowed.push(act.to_owned());
                }
            }
        }
        if allowed.is_empty() {
            return Err((
                "invalid_input",
                "at least one allowed rescue action is required".into(),
            ));
        }

        self.session_seq = self.session_seq.saturating_add(1);
        let now = now_sec();
        let session_id = format!("rescue-sess-{}", self.session_seq);
        let sess = RescueSession {
            session_id: session_id.clone(),
            agent_id: agent_id.to_owned(),
            peer: peer.to_ascii_lowercase(),
            opened_unix_sec: now,
            expires_unix_sec: now.saturating_add(ttl_sec),
            allowed_actions: allowed.clone(),
            revoked: false,
        };
        self.session = Some(sess);
        self.record_audit(agent_id, "session.open", &session_id, "ok", "ok");
        Ok(json!({
            "session_id": session_id,
            "agent_id": agent_id,
            "local_only": true,
            "ttl_sec": ttl_sec,
            "allowed_actions": allowed,
            "presets": 0,
            "malware_db": false,
            "auto_repair": false
        })
        .to_string())
    }

    fn close_session(&mut self, req: &Value) -> Result<String, (&'static str, String)> {
        let reason = req
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("user_closed");
        let (sid, aid) = match self.session.as_mut() {
            Some(s) => {
                s.revoked = true;
                (s.session_id.clone(), s.agent_id.clone())
            }
            None => (String::from("none"), String::from("host")),
        };
        self.session = None;
        self.record_audit(&aid, "session.close", &sid, "ok", "ok");
        Ok(json!({
            "closed": true,
            "session_id": sid,
            "reason": clean_text(reason, 48)
        })
        .to_string())
    }

    fn session_status(&self) -> Result<String, (&'static str, String)> {
        let now = now_sec();
        let active = self
            .session
            .as_ref()
            .filter(|s| !s.revoked && now <= s.expires_unix_sec);
        Ok(json!({
            "active": active.is_some(),
            "session_id": active.map(|s| s.session_id.as_str()),
            "agent_id": active.map(|s| s.agent_id.as_str()),
            "remaining_sec": active.map(|s| s.expires_unix_sec.saturating_sub(now)).unwrap_or(0),
            "quarantined_count": self.quarantine.iter().filter(|q| !q.restored).count(),
            "audit_count": self.audit.len(),
            "presets": 0,
            "malware_db": false,
            "auto_repair": false
        })
        .to_string())
    }

    fn execute_action(&mut self, req: &Value) -> Result<String, (&'static str, String)> {
        let action = req.get("action").and_then(Value::as_str).unwrap_or("");
        let session_id = req.get("session_id").and_then(Value::as_str).unwrap_or("");
        let agent_id = req.get("agent_id").and_then(Value::as_str).unwrap_or("");

        // First reject disallowed/arbitrary actions regardless of session.
        if !is_allowed_action(action) {
            self.record_audit(agent_id, action, "disallowed", "denied", "action_denied");
            return Err((
                "action_denied",
                "arbitrary commands, shell, registry, service or policy changes are prohibited"
                    .into(),
            ));
        }

        // Verify active, non-revoked, non-expired temporary session.
        let now = now_sec();
        let valid = self.session.as_ref().is_some_and(|s| {
            !s.revoked
                && now <= s.expires_unix_sec
                && s.session_id == session_id
                && s.agent_id == agent_id
                && s.allowed_actions.iter().any(|a| a == action)
        });
        if !valid {
            self.record_audit(agent_id, action, session_id, "denied", "session_inactive");
            return Err((
                "session_inactive",
                "rescue session is closed, revoked, expired, or does not authorize this action"
                    .into(),
            ));
        }

        match action {
            "quarantine_file" => self.action_quarantine_file(agent_id, req),
            "restore_file" => self.action_restore_file(agent_id, req),
            "terminate_process" => self.action_terminate_process(agent_id, req),
            "cleanup_remnant" => self.action_cleanup_remnant(agent_id, req),
            _ => Err(("action_denied", "action not permitted".into())),
        }
    }

    fn action_quarantine_file(
        &mut self,
        agent_id: &str,
        req: &Value,
    ) -> Result<String, (&'static str, String)> {
        let path_str = req.get("path").and_then(Value::as_str).unwrap_or("").trim();
        if path_str.is_empty() || path_str.contains("..") || is_protected_path(path_str) {
            self.record_audit(
                agent_id,
                "quarantine_file",
                path_str,
                "denied",
                "protected_target",
            );
            return Err((
                "protected_target",
                "protected or invalid target path cannot be quarantined".into(),
            ));
        }
        let target = Path::new(path_str);
        let meta = fs::symlink_metadata(target)
            .map_err(|_| ("missing", "target file does not exist".into()))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            self.record_audit(
                agent_id,
                "quarantine_file",
                path_str,
                "denied",
                "protected_target",
            );
            return Err((
                "protected_target",
                "target must be a regular non-symlink file".into(),
            ));
        }

        let qdir = self.state_dir.join("quarantine");
        fs::create_dir_all(&qdir)
            .map_err(|_| ("unavailable", "failed to prepare quarantine dir".into()))?;
        self.quarantine_seq = self.quarantine_seq.saturating_add(1);
        let qid = format!("q-{}", self.quarantine_seq);
        let stored_name = format!("{qid}.bin");
        let dest = qdir.join(&stored_name);

        if fs::rename(target, &dest).is_err() {
            fs::copy(target, &dest)
                .map_err(|_| ("unavailable", "failed to copy target to quarantine".into()))?;
            fs::remove_file(target)
                .map_err(|_| ("unavailable", "failed to remove quarantined source".into()))?;
        }

        self.quarantine.push(QuarantineRecord {
            quarantine_id: qid.clone(),
            original_path: path_str.to_owned(),
            stored_name,
            size_bytes: meta.len(),
            quarantined_unix_sec: now_sec(),
            restored: false,
        });
        self.record_audit(agent_id, "quarantine_file", path_str, "ok", "ok");
        Ok(json!({
            "action": "quarantine_file",
            "quarantine_id": qid,
            "reversible": true,
            "size_bytes": meta.len()
        })
        .to_string())
    }

    fn action_restore_file(
        &mut self,
        agent_id: &str,
        req: &Value,
    ) -> Result<String, (&'static str, String)> {
        let qid = req
            .get("quarantine_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let Some(idx) = self
            .quarantine
            .iter()
            .position(|q| q.quarantine_id == qid && !q.restored)
        else {
            self.record_audit(agent_id, "restore_file", qid, "denied", "missing");
            return Err(("missing", "quarantine record not found or already restored".into()));
        };
        let orig = self.quarantine[idx].original_path.clone();
        let stored = self.state_dir.join("quarantine").join(&self.quarantine[idx].stored_name);
        let dest = Path::new(&orig);
        if dest.exists() {
            return Err(("invalid_input", "restore destination already exists".into()));
        }
        if fs::rename(&stored, dest).is_err() {
            fs::copy(&stored, dest)
                .map_err(|_| ("unavailable", "failed to restore quarantined file".into()))?;
            let _ = fs::remove_file(&stored);
        }
        self.quarantine[idx].restored = true;
        self.record_audit(agent_id, "restore_file", &orig, "ok", "ok");
        Ok(json!({
            "action": "restore_file",
            "quarantine_id": qid,
            "restored": true
        })
        .to_string())
    }

    fn action_terminate_process(
        &mut self,
        agent_id: &str,
        req: &Value,
    ) -> Result<String, (&'static str, String)> {
        let pid = req.get("pid").and_then(Value::as_u64).unwrap_or(0);
        let self_pid = u64::from(std::process::id());
        if pid <= 4 || pid == self_pid || pid > u64::from(u32::MAX) {
            self.record_audit(
                agent_id,
                "terminate_process",
                &format!("pid:{pid}"),
                "denied",
                "protected_target",
            );
            return Err((
                "protected_target",
                "system or self process cannot be terminated".into(),
            ));
        }
        platform::terminate_pid(pid as u32)?;
        self.record_audit(
            agent_id,
            "terminate_process",
            &format!("pid:{pid}"),
            "ok",
            "ok",
        );
        Ok(json!({
            "action": "terminate_process",
            "pid": pid,
            "terminated": true
        })
        .to_string())
    }

    fn action_cleanup_remnant(
        &mut self,
        agent_id: &str,
        req: &Value,
    ) -> Result<String, (&'static str, String)> {
        let path_str = req.get("path").and_then(Value::as_str).unwrap_or("").trim();
        let confirmed = req
            .get("ownership_confirmed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !confirmed {
            self.record_audit(
                agent_id,
                "cleanup_remnant",
                path_str,
                "denied",
                "permission_denied",
            );
            return Err((
                "permission_denied",
                "confirmed ownership is required before remnant cleanup".into(),
            ));
        }
        if path_str.is_empty() || path_str.contains("..") || is_protected_path(path_str) {
            self.record_audit(
                agent_id,
                "cleanup_remnant",
                path_str,
                "denied",
                "protected_target",
            );
            return Err((
                "protected_target",
                "protected path cannot be cleaned up".into(),
            ));
        }
        let target = Path::new(path_str);
        let meta = fs::symlink_metadata(target)
            .map_err(|_| ("missing", "remnant file does not exist".into()))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err((
                "protected_target",
                "remnant target must be a regular non-symlink file".into(),
            ));
        }
        fs::remove_file(target)
            .map_err(|_| ("unavailable", "failed to delete remnant file".into()))?;
        self.record_audit(agent_id, "cleanup_remnant", path_str, "ok", "ok");
        Ok(json!({
            "action": "cleanup_remnant",
            "removed": true,
            "size_bytes": meta.len()
        })
        .to_string())
    }

    fn list_audit(&self, req: &Value) -> Result<String, (&'static str, String)> {
        let limit = req
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(5)
            .clamp(1, 8) as usize;
        let start = self.audit.len().saturating_sub(limit);
        let items: Vec<_> = self.audit[start..]
            .iter()
            .map(|e| {
                json!({
                    "seq": e.seq,
                    "a": e.action,
                    "o": e.outcome,
                    "c": e.code
                })
            })
            .collect();
        Ok(json!({
            "total": self.audit.len(),
            "items": items
        })
        .to_string())
    }
}
