use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::model::{
    CompareOp, Condition, Correlation, HitRecord, PersistedRules, ReadOnlyAction, RuleDef,
    clean_text,
};

const MAX_RULES: usize = 64;
const MAX_HITS: usize = 256;
const MAX_CONDITIONS: usize = 6;
const STORE_FILE: &str = "rules.json";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum ManageOp {
    Create {
        name: String,
        #[serde(default)]
        event_prefix: String,
        #[serde(default)]
        conditions: Vec<Condition>,
        #[serde(default)]
        correlation: Option<Correlation>,
        action: String,
        #[serde(default)]
        cooldown_sec: u64,
        #[serde(default = "default_true")]
        enabled: bool,
    },
    List {
        #[serde(default)]
        offset: usize,
    },
    Get {
        id: String,
    },
    Toggle {
        id: String,
        enabled: bool,
    },
    Delete {
        id: String,
    },
    Export {
        dest_path: PathBuf,
    },
    Import {
        src_path: PathBuf,
    },
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum EvalOp {
    Ingest {
        event_type: String,
        source: String,
        #[serde(default)]
        subject: String,
        #[serde(default)]
        metric: String,
        #[serde(default)]
        value: String,
        unix_sec: u64,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum NotifyOp {
    List {
        #[serde(default)]
        only_unacked: bool,
        #[serde(default)]
        offset: usize,
    },
    Ack {
        id: String,
    },
    Summary,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug)]
struct WindowSample {
    unix_sec: u64,
    source: String,
}

pub struct RulesEngine {
    state_dir: PathBuf,
    store: PersistedRules,
    windows: HashMap<String, Vec<WindowSample>>,
}

impl RulesEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        let store = load_store(&state_dir).unwrap_or_default();
        Self {
            state_dir,
            store,
            windows: HashMap::new(),
        }
    }

    pub fn dispatch(&mut self, capability: &str, payload: &str) -> Result<String, (&'static str, String)> {
        let val = match capability {
            "rules.manage" => self.handle_manage(payload)?,
            "rules.eval" => self.handle_eval(payload)?,
            "rules.notify" => self.handle_notify(payload)?,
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
        let tmp = self.state_dir.join("rules.json.tmp");
        let bytes = serde_json::to_vec(&self.store)
            .map_err(|e| ("invalid_record", format!("serialize failed: {e}")))?;
        fs::write(&tmp, &bytes).map_err(|e| ("unavailable", format!("write failed: {e}")))?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path).map_err(|e| ("unavailable", format!("commit failed: {e}")))?;
        Ok(())
    }

    fn handle_manage(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: ManageOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid rules.manage payload".into()))?;
        match req {
            ManageOp::Create {
                name,
                event_prefix,
                conditions,
                correlation,
                action,
                cooldown_sec,
                enabled,
            } => {
                if self.store.rules.len() >= MAX_RULES {
                    return Err(("invalid_input", "rule limit reached".into()));
                }
                let parsed_action = ReadOnlyAction::parse(&action).map_err(|_| {
                    (
                        "read_only_violation",
                        "strata.rules only permits read-only actions: record, analyze, notify"
                            .into(),
                    )
                })?;
                let clean_name = clean_text(name.trim(), 48);
                if clean_name.is_empty() {
                    return Err(("invalid_input", "rule name is required".into()));
                }
                if conditions.len() > MAX_CONDITIONS {
                    return Err(("invalid_input", "too many conditions".into()));
                }
                if let Some(corr) = &correlation
                    && (corr.min_hits == 0 || corr.min_hits > 64 || corr.window_sec == 0 || corr.window_sec > 86_400)
                {
                    return Err(("invalid_input", "invalid correlation window or min_hits".into()));
                }
                if cooldown_sec > 86_400 {
                    return Err(("invalid_input", "cooldown_sec exceeds maximum".into()));
                }
                let clean_conds: Vec<Condition> = conditions
                    .into_iter()
                    .map(|c| Condition {
                        field: clean_text(c.field.trim(), 32),
                        op: c.op,
                        value: clean_text(c.value.trim(), 64),
                    })
                    .collect();
                self.store.next_rule = self.store.next_rule.saturating_add(1);
                let id = format!("r-{}", self.store.next_rule);
                self.store.rules.push(RuleDef {
                    id: id.clone(),
                    name: clean_name.clone(),
                    enabled,
                    event_prefix: clean_text(event_prefix.trim(), 48),
                    conditions: clean_conds,
                    correlation,
                    action: parsed_action,
                    cooldown_sec,
                    hit_count: 0,
                    last_fired_sec: None,
                });
                self.save()?;
                Ok(json!({
                    "id": id,
                    "name": clean_name,
                    "action": parsed_action.as_str(),
                    "read_only": true,
                    "presets": 0,
                    "total": self.store.rules.len()
                }))
            }
            ManageOp::List { offset } => {
                let total = self.store.rules.len();
                let mut items = Vec::new();
                for r in self.store.rules.iter().skip(offset) {
                    let row = json!({
                        "id": r.id,
                        "n": clean_text(&r.name, 28),
                        "en": r.enabled,
                        "a": r.action.as_str(),
                        "h": r.hit_count
                    });
                    let est = json!({
                        "presets": 0,
                        "read_only": true,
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
                    if items.len() >= 8 {
                        break;
                    }
                }
                let has_more = offset.saturating_add(items.len()) < total;
                Ok(json!({
                    "presets": 0,
                    "read_only": true,
                    "total": total,
                    "offset": offset,
                    "has_more": has_more,
                    "items": items
                }))
            }
            ManageOp::Get { id } => {
                let r = self
                    .store
                    .rules
                    .iter()
                    .find(|r| r.id == id)
                    .ok_or_else(|| ("missing", "rule not found".into()))?;
                Ok(json!({
                    "id": r.id,
                    "name": r.name,
                    "enabled": r.enabled,
                    "event_prefix": r.event_prefix,
                    "conditions": r.conditions.len(),
                    "correlated": r.correlation.is_some(),
                    "action": r.action.as_str(),
                    "read_only": true,
                    "hits": r.hit_count
                }))
            }
            ManageOp::Toggle { id, enabled } => {
                let r = self
                    .store
                    .rules
                    .iter_mut()
                    .find(|r| r.id == id)
                    .ok_or_else(|| ("missing", "rule not found".into()))?;
                r.enabled = enabled;
                self.save()?;
                Ok(json!({ "id": id, "enabled": enabled }))
            }
            ManageOp::Delete { id } => {
                let before = self.store.rules.len();
                self.store.rules.retain(|r| r.id != id);
                if self.store.rules.len() == before {
                    return Err(("missing", "rule not found".into()));
                }
                self.windows.remove(&id);
                self.save()?;
                Ok(json!({ "deleted": true, "id": id, "remaining": self.store.rules.len() }))
            }
            ManageOp::Export { dest_path } => {
                let bundle = json!({
                    "format_version": 1,
                    "read_only": true,
                    "rules": self.store.rules
                });
                let bytes = serde_json::to_vec_pretty(&bundle)
                    .map_err(|e| ("invalid_record", format!("export failed: {e}")))?;
                let tmp = dest_path.with_extension("wrules.tmp");
                fs::write(&tmp, &bytes).map_err(|e| ("unavailable", format!("write failed: {e}")))?;
                if dest_path.exists() {
                    let _ = fs::remove_file(&dest_path);
                }
                fs::rename(&tmp, &dest_path)
                    .map_err(|e| ("unavailable", format!("commit failed: {e}")))?;
                Ok(json!({
                    "exported": true,
                    "count": self.store.rules.len(),
                    "bytes": bytes.len()
                }))
            }
            ManageOp::Import { src_path } => {
                let raw = fs::read(&src_path)
                    .map_err(|_| ("missing", "unable to read rules import file".into()))?;
                let val: Value = serde_json::from_slice(&raw)
                    .map_err(|_| ("invalid_record", "malformed rules JSON".into()))?;
                if val.get("format_version").and_then(Value::as_u64) != Some(1) {
                    return Err(("invalid_record", "unsupported rules format version".into()));
                }
                let arr = val
                    .get("rules")
                    .and_then(Value::as_array)
                    .ok_or_else(|| ("invalid_record", "missing rules array".into()))?;
                let mut imported = 0usize;
                for item in arr {
                    if self.store.rules.len() >= MAX_RULES {
                        break;
                    }
                    let act_str = item
                        .get("action")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let action = ReadOnlyAction::parse(act_str).map_err(|_| {
                        (
                            "read_only_violation",
                            "imported rule contains non-read-only action".into(),
                        )
                    })?;
                    let name = clean_text(
                        item.get("name").and_then(Value::as_str).unwrap_or("").trim(),
                        48,
                    );
                    if name.is_empty() {
                        return Err(("invalid_record", "imported rule missing name".into()));
                    }
                    let event_prefix = clean_text(
                        item.get("event_prefix")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                        48,
                    );
                    let conditions: Vec<Condition> = item
                        .get("conditions")
                        .cloned()
                        .map(serde_json::from_value)
                        .transpose()
                        .map_err(|_| ("invalid_record", "invalid imported conditions".into()))?
                        .unwrap_or_default();
                    let correlation: Option<Correlation> = item
                        .get("correlation")
                        .cloned()
                        .map(serde_json::from_value)
                        .transpose()
                        .map_err(|_| ("invalid_record", "invalid imported correlation".into()))?
                        .flatten();
                    let cooldown_sec = item
                        .get("cooldown_sec")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        .min(86_400);
                    self.store.next_rule = self.store.next_rule.saturating_add(1);
                    let id = format!("r-{}", self.store.next_rule);
                    self.store.rules.push(RuleDef {
                        id,
                        name,
                        enabled: true,
                        event_prefix,
                        conditions,
                        correlation,
                        action,
                        cooldown_sec,
                        hit_count: 0,
                        last_fired_sec: None,
                    });
                    imported += 1;
                }
                self.save()?;
                Ok(json!({
                    "imported": imported,
                    "total": self.store.rules.len(),
                    "read_only": true
                }))
            }
            ManageOp::Forget => {
                self.windows.clear();
                Ok(json!({ "forgotten": true }))
            }
        }
    }

    fn handle_eval(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: EvalOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid rules.eval payload".into()))?;
        let EvalOp::Ingest {
            event_type,
            source,
            subject,
            metric,
            value,
            unix_sec,
        } = req;

        let mut triggered_ids: Vec<String> = Vec::new();
        let mut notified_count = 0usize;
        let mut new_hits: Vec<HitRecord> = Vec::new();

        for rule in &mut self.store.rules {
            if !rule.enabled {
                continue;
            }
            if !rule.event_prefix.is_empty() && !event_type.starts_with(&rule.event_prefix) {
                continue;
            }
            let matched = rule.conditions.iter().all(|c| {
                let actual = match c.field.as_str() {
                    "event_type" => event_type.as_str(),
                    "source" => source.as_str(),
                    "subject" => subject.as_str(),
                    "metric" => metric.as_str(),
                    "value" => value.as_str(),
                    _ => "",
                };
                eval_condition(actual, c.op, &c.value)
            });
            if !matched {
                continue;
            }

            if let Some(last) = rule.last_fired_sec
                && rule.cooldown_sec > 0
                && unix_sec.saturating_sub(last) < rule.cooldown_sec
            {
                continue;
            }

            let mut sources = vec![clean_text(&source, 32)];
            let fire = if let Some(corr) = &rule.correlation {
                let win = self.windows.entry(rule.id.clone()).or_default();
                let cutoff = unix_sec.saturating_sub(corr.window_sec);
                win.retain(|s| s.unix_sec >= cutoff);
                win.push(WindowSample {
                    unix_sec,
                    source: clean_text(&source, 32),
                });
                if win.len() > 128 {
                    let drop_n = win.len() - 128;
                    win.drain(0..drop_n);
                }
                let unique: BTreeSet<String> = win.iter().map(|s| s.source.clone()).collect();
                let count_ok = if corr.distinct_sources {
                    unique.len() >= corr.min_hits as usize
                } else {
                    win.len() >= corr.min_hits as usize
                };
                if count_ok {
                    sources = unique.into_iter().take(4).collect();
                    win.clear();
                    true
                } else {
                    false
                }
            } else {
                true
            };

            if fire {
                rule.hit_count = rule.hit_count.saturating_add(1);
                rule.last_fired_sec = Some(unix_sec);
                triggered_ids.push(rule.id.clone());
                if rule.action == ReadOnlyAction::Notify {
                    notified_count += 1;
                }
                self.store.next_hit = self.store.next_hit.saturating_add(1);
                new_hits.push(HitRecord {
                    id: format!("h-{}", self.store.next_hit),
                    rule_id: rule.id.clone(),
                    rule_name: clean_text(&rule.name, 32),
                    action: rule.action,
                    unix_sec,
                    sources,
                    summary: clean_text(&format!("{event_type}:{subject}={value}"), 64),
                    acked: rule.action != ReadOnlyAction::Notify,
                });
            }
        }

        let fired = !new_hits.is_empty();
        if fired {
            self.store.hits.extend(new_hits);
            if self.store.hits.len() > MAX_HITS {
                let drop_n = self.store.hits.len() - MAX_HITS;
                self.store.hits.drain(0..drop_n);
            }
            self.save()?;
        }

        let preview: Vec<String> = triggered_ids.iter().take(6).cloned().collect();
        Ok(json!({
            "evaluated": self.store.rules.len(),
            "triggered": triggered_ids.len(),
            "notified": notified_count,
            "rule_ids": preview,
            "read_only": true,
            "system_writes": 0
        }))
    }

    fn handle_notify(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: NotifyOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid rules.notify payload".into()))?;
        match req {
            NotifyOp::List {
                only_unacked,
                offset,
            } => {
                let filtered: Vec<&HitRecord> = self
                    .store
                    .hits
                    .iter()
                    .filter(|h| !only_unacked || (!h.acked && h.action == ReadOnlyAction::Notify))
                    .collect();
                let total = filtered.len();
                let mut items = Vec::new();
                for h in filtered.into_iter().skip(offset) {
                    let row = json!({
                        "id": h.id,
                        "r": h.rule_id,
                        "a": h.action.as_str(),
                        "ack": h.acked,
                        "s": clean_text(&h.summary, 40)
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
            NotifyOp::Ack { id } => {
                let h = self
                    .store
                    .hits
                    .iter_mut()
                    .find(|h| h.id == id)
                    .ok_or_else(|| ("missing", "notification not found".into()))?;
                h.acked = true;
                self.save()?;
                Ok(json!({ "acked": true, "id": id }))
            }
            NotifyOp::Summary => {
                let unacked = self
                    .store
                    .hits
                    .iter()
                    .filter(|h| !h.acked && h.action == ReadOnlyAction::Notify)
                    .count();
                Ok(json!({
                    "rules": self.store.rules.len(),
                    "presets": 0,
                    "hits": self.store.hits.len(),
                    "unacked_notifications": unacked,
                    "read_only": true
                }))
            }
        }
    }
}

fn eval_condition(actual: &str, op: CompareOp, expected: &str) -> bool {
    match op {
        CompareOp::Eq => actual == expected,
        CompareOp::Neq => actual != expected,
        CompareOp::Contains => actual.contains(expected),
        CompareOp::Gt | CompareOp::Gte | CompareOp::Lt | CompareOp::Lte => {
            let (Ok(a), Ok(b)) = (actual.parse::<f64>(), expected.parse::<f64>()) else {
                return false;
            };
            if !a.is_finite() || !b.is_finite() {
                return false;
            }
            match op {
                CompareOp::Gt => a > b,
                CompareOp::Gte => a >= b,
                CompareOp::Lt => a < b,
                CompareOp::Lte => a <= b,
                _ => unreachable!(),
            }
        }
    }
}

fn load_store(state_dir: &Path) -> Option<PersistedRules> {
    let raw = fs::read(state_dir.join(STORE_FILE)).ok()?;
    serde_json::from_slice(&raw).ok()
}
