use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub seq: u64,
    pub track: String,
    pub event_type: String,
    pub unix_ns: i64,
    pub subject_kind: String,
    pub subject_id: String,
    pub confidence: String,
    pub evidence: String,
    pub completeness: String,
    pub is_gap: bool,
    pub gap_reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub start_ns: i64,
    pub end_ns: i64,
    pub entries: Vec<TimelineEntry>,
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

pub fn csv_escape(raw: &str) -> String {
    let cleaned = raw.replace(['\r', '\n'], " ");
    if cleaned.contains([',', '"']) {
        format!("\"{}\"", cleaned.replace('"', "\"\""))
    } else {
        cleaned
    }
}
