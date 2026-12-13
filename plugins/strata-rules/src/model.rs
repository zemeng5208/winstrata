use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareOp {
    Eq,
    Neq,
    Contains,
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadOnlyAction {
    Record,
    Analyze,
    Notify,
}

impl ReadOnlyAction {
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "record" => Ok(Self::Record),
            "analyze" => Ok(Self::Analyze),
            "notify" => Ok(Self::Notify),
            _ => Err("read_only_violation"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Analyze => "analyze",
            Self::Notify => "notify",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Condition {
    pub field: String,
    pub op: CompareOp,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Correlation {
    pub min_hits: u32,
    pub window_sec: u64,
    #[serde(default)]
    pub distinct_sources: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuleDef {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub event_prefix: String,
    pub conditions: Vec<Condition>,
    pub correlation: Option<Correlation>,
    pub action: ReadOnlyAction,
    pub cooldown_sec: u64,
    pub hit_count: u64,
    pub last_fired_sec: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HitRecord {
    pub id: String,
    pub rule_id: String,
    pub rule_name: String,
    pub action: ReadOnlyAction,
    pub unix_sec: u64,
    pub sources: Vec<String>,
    pub summary: String,
    pub acked: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedRules {
    pub next_rule: u64,
    pub next_hit: u64,
    pub rules: Vec<RuleDef>,
    pub hits: Vec<HitRecord>,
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
