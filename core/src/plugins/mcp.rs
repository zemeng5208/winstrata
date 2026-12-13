//! 计划 045（`strata.mcp`）宿主仅本机 MCP 边界、加密历史只读摘要注入与审计事件投影。

use serde_json::{Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Permission, Record,
    SignedNanos, Source, Version,
};

use crate::Hybrid;

use super::{PluginError, PluginHost, unix_ns};

pub(super) const PLUGIN: &str = "strata.mcp";
pub(super) const PROGRAM: &str = "winstrata-strata-mcp";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-mcp/manifest.json");

fn invalid(detail: &'static str) -> PluginError {
    PluginError::new("invalid_input", detail)
}

fn denied(detail: &'static str) -> PluginError {
    PluginError::new("permission_denied", detail)
}

impl PluginHost {
    pub(super) fn owns_mcp_caller(&self, id: &str) -> bool {
        self.mcp_caller.as_deref() == Some(id)
    }

    pub(super) fn detach_mcp_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_mcp_caller(id) {
            self.mcp_caller = None;
        }
    }

    pub(super) fn forget_mcp(&mut self) -> Result<(), PluginError> {
        if self.mcp_caller.take().is_some() && self.live.contains_key(PLUGIN) {
            let _ = self.invoke_raw(PLUGIN, "mcp.auth", r#"{"op":"forget"}"#);
        }
        Ok(())
    }

    pub(super) fn mcp_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_mcp_call(caller, capability, payload);
        if let Err(err) = &result
            && err.code() == "locked"
        {
            self.forget_mcp()?;
        }
        result
    }

    fn build_history_summary(&self) -> Result<Value, PluginError> {
        let storage = &self.trust_storage;
        let store = match &storage.seal {
            Some(seal) => Hybrid::open_sealed(&storage.user, seal.clone())?,
            None => Hybrid::open(&storage.user)?,
        };
        let objects = store.list_objects(64)?;
        let events = store.all_events_in_time(i64::MIN, i64::MAX, 64)?;
        Ok(json!({
            "objects": objects.len(),
            "events": events.len(),
            "local_only": true
        }))
    }

    fn authorized_mcp_call(
        &mut self,
        caller: &str,
        capability: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        if !matches!(capability, "mcp.auth" | "mcp.tools" | "mcp.call") {
            return Err(PluginError::new(
                "rejected",
                "capability is not provided by strata.mcp",
            ));
        }
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::StoragePrivate)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new("paused", "mcp plugin is paused"));
        }
        if payload.len() > 1024 || payload.chars().any(char::is_control) {
            return Err(invalid("mcp payload exceeds frame bounds"));
        }
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;

        let mut body_val: Value =
            serde_json::from_str(payload).map_err(|_| invalid("invalid mcp JSON payload"))?;
        let op = body_val
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        if capability == "mcp.call" && op == "invoke" {
            let tool = body_val
                .get("tool")
                .and_then(Value::as_str)
                .unwrap_or("");
            if tool == "query.history" || tool == "query.search" {
                let summary = self.build_history_summary()?;
                body_val["history_summary"] = summary;
            }
        }

        self.mcp_caller = Some(caller.to_owned());
        let body = body_val.to_string();
        if body.len() > 1024 || body.chars().any(char::is_control) {
            return Err(invalid("forwarded mcp payload exceeds 1024-byte limit"));
        }
        let detail = self.invoke_raw(PLUGIN, capability, &body);

        self.trust_unlocked()?;
        if self.trust_scope()? != scope {
            return Err(denied("scope changed during mcp call"));
        }

        let ev_name = match (capability, op.as_str(), detail.is_ok()) {
            ("mcp.auth", "register", true) => Some("mcp.connected"),
            ("mcp.auth", "revoke", true) => Some("mcp.revoked"),
            ("mcp.tools", "register" | "unregister", true) => Some("mcp.tools-updated"),
            ("mcp.call", "invoke", true) => Some("mcp.called"),
            ("mcp.call" | "mcp.auth", _, false) => Some("mcp.denied"),
            _ => None,
        };
        if let Some(ev_type) = ev_name
            && !self.budget_paused
            && self.require_grant(PLUGIN, Permission::EventPublish).is_ok()
            && let Some(bus) = self.bus.clone()
        {
            self.mcp_sequence = self.mcp_sequence.saturating_add(1);
            let ev = mcp_event(&self.epoch, self.mcp_sequence, ev_type)?;
            let _ = bus.publish(ev);
        }

        detail
    }
}

fn mcp_event(epoch: &str, sequence: u64, event_type: &str) -> Result<Event, PluginError> {
    Ok(Event {
        version: Version { major: 1, minor: 0 },
        source: Source {
            device: Id::new("local-plugin-host")
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            provider: Id::new(PLUGIN)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            epoch: Id::new(epoch)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        },
        sequence: Counter::new(sequence)
            .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns() as i64),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(event_type)
                .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            subject: Some(ObjectRef {
                kind: Id::new("mcp")
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
                id: Id::new(format!("call-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("mcp-seq-{sequence}"))
                    .map_err(|e| PluginError::new("invalid_record", e.to_string()))?,
            },
            completeness: Completeness::Complete,
        },
    })
}
