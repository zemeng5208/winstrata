use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::model::{TimelineEntry, WindowSnapshot, clean_text, csv_escape};

const WINDOW_FILE: &str = "window.json";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum QueryOp {
    Load {
        #[serde(default)]
        tracks: Vec<String>,
        #[serde(default)]
        bucket_ns: i64,
    },
    Page {
        #[serde(default)]
        track: String,
        #[serde(default)]
        offset: usize,
    },
    Jump {
        index: usize,
    },
    Forget,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum PlaybackOp {
    Start {
        #[serde(default)]
        cursor_ns: Option<i64>,
    },
    Step {
        #[serde(default = "default_one")]
        count: usize,
    },
    Seek {
        cursor_ns: i64,
    },
    Status,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum ExportOp {
    Range {
        format: String,
        dest_path: PathBuf,
        #[serde(default)]
        track: String,
    },
}

fn default_one() -> usize {
    1
}

pub struct TimelineEngine {
    state_dir: PathBuf,
    entries: Vec<TimelineEntry>,
    start_ns: i64,
    end_ns: i64,
    cursor_idx: usize,
    playing: bool,
}

impl TimelineEngine {
    pub fn open(state_dir: PathBuf) -> Self {
        Self {
            state_dir,
            entries: Vec::new(),
            start_ns: 0,
            end_ns: 0,
            cursor_idx: 0,
            playing: false,
        }
    }

    pub fn dispatch(&mut self, cap: &str, payload: &str) -> Result<String, (&'static str, String)> {
        let val = match cap {
            "timeline.query" => self.handle_query(payload)?,
            "timeline.playback" => self.handle_playback(payload)?,
            "timeline.export" => self.handle_export(payload)?,
            _ => return Err(("rejected", "unsupported capability".into())),
        };
        let encoded = val.to_string();
        if encoded.len() > 1024 || encoded.chars().any(char::is_control) {
            return Err(("invalid_record", "response exceeded 1024-byte frame limit".into()));
        }
        Ok(encoded)
    }

    fn reload_window(&mut self, filter_tracks: &[String]) -> Result<(), (&'static str, String)> {
        let path = self.state_dir.join(WINDOW_FILE);
        let raw = fs::read(&path)
            .map_err(|_| ("missing", "timeline window has not been prepared by host".into()))?;
        let snap: WindowSnapshot = serde_json::from_slice(&raw)
            .map_err(|_| ("invalid_record", "corrupted timeline window".into()))?;
        self.start_ns = snap.start_ns;
        self.end_ns = snap.end_ns;
        self.entries = if filter_tracks.is_empty() {
            snap.entries
        } else {
            snap.entries
                .into_iter()
                .filter(|e| filter_tracks.iter().any(|t| t == &e.track))
                .collect()
        };
        self.cursor_idx = 0;
        self.playing = false;
        Ok(())
    }

    fn handle_query(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: QueryOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid timeline.query payload".into()))?;
        match req {
            QueryOp::Load { tracks, bucket_ns } => {
                self.reload_window(&tracks)?;
                let mut track_counts: BTreeMap<String, usize> = BTreeMap::new();
                let mut gaps = 0usize;
                let mut observed = 0usize;
                let mut inferred = 0usize;
                let mut unknown = 0usize;
                for e in &self.entries {
                    *track_counts.entry(e.track.clone()).or_insert(0) += 1;
                    if e.is_gap {
                        gaps += 1;
                    }
                    match e.confidence.as_str() {
                        "observed" => observed += 1,
                        "inferred" => inferred += 1,
                        _ => unknown += 1,
                    }
                }
                let zoom_buckets = if bucket_ns > 0 && !self.entries.is_empty() {
                    let mut bmap: BTreeMap<i64, usize> = BTreeMap::new();
                    for e in &self.entries {
                        let b = e.unix_ns.div_euclid(bucket_ns);
                        *bmap.entry(b).or_insert(0) += 1;
                    }
                    bmap.len()
                } else {
                    0
                };
                let track_list: Vec<Value> = track_counts
                    .into_iter()
                    .take(8)
                    .map(|(k, v)| json!({ "t": clean_text(&k, 24), "n": v }))
                    .collect();
                Ok(json!({
                    "total": self.entries.len(),
                    "gaps": gaps,
                    "observed": observed,
                    "inferred": inferred,
                    "unknown": unknown,
                    "zoom_buckets": zoom_buckets,
                    "tracks": track_list
                }))
            }
            QueryOp::Page { track, offset } => {
                let filtered: Vec<(usize, &TimelineEntry)> = self
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| track.is_empty() || e.track == track)
                    .collect();
                let total = filtered.len();
                let mut items = Vec::new();
                for (idx, e) in filtered.into_iter().skip(offset) {
                    let row = json!({
                        "i": idx,
                        "t": clean_text(&e.track, 20),
                        "ev": clean_text(&e.event_type, 24),
                        "ns": e.unix_ns,
                        "c": clean_text(&e.confidence, 10),
                        "g": e.is_gap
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
            QueryOp::Jump { index } => {
                let e = self
                    .entries
                    .get(index)
                    .ok_or_else(|| ("missing", "timeline index out of range".into()))?;
                Ok(json!({
                    "index": index,
                    "provider": clean_text(&e.track, 32),
                    "seq": e.seq,
                    "event_type": clean_text(&e.event_type, 40),
                    "subject_kind": clean_text(&e.subject_kind, 24),
                    "subject_id": clean_text(&e.subject_id, 48),
                    "confidence": clean_text(&e.confidence, 16),
                    "evidence": clean_text(&e.evidence, 48),
                    "is_gap": e.is_gap,
                    "gap_reason": clean_text(&e.gap_reason, 24),
                    "unix_ns": e.unix_ns
                }))
            }
            QueryOp::Forget => {
                self.entries.clear();
                self.cursor_idx = 0;
                self.playing = false;
                let _ = fs::remove_file(self.state_dir.join(WINDOW_FILE));
                Ok(json!({ "forgotten": true }))
            }
        }
    }

    fn handle_playback(&mut self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: PlaybackOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid timeline.playback payload".into()))?;
        match req {
            PlaybackOp::Start { cursor_ns } => {
                self.playing = true;
                self.cursor_idx = match cursor_ns {
                    Some(ts) => self
                        .entries
                        .iter()
                        .position(|e| e.unix_ns >= ts)
                        .unwrap_or(self.entries.len()),
                    None => 0,
                };
                Ok(self.playback_frame())
            }
            PlaybackOp::Step { count } => {
                if !self.playing {
                    self.playing = true;
                }
                let step = count.clamp(1, 64);
                self.cursor_idx = self.cursor_idx.saturating_add(step).min(self.entries.len());
                Ok(self.playback_frame())
            }
            PlaybackOp::Seek { cursor_ns } => {
                self.cursor_idx = self
                    .entries
                    .iter()
                    .position(|e| e.unix_ns >= cursor_ns)
                    .unwrap_or(self.entries.len());
                Ok(self.playback_frame())
            }
            PlaybackOp::Status => Ok(self.playback_frame()),
        }
    }

    fn playback_frame(&self) -> Value {
        let current = self.entries.get(self.cursor_idx);
        let at_end = self.cursor_idx >= self.entries.len();
        json!({
            "analysis_only": true,
            "system_side_effects": 0,
            "playing": self.playing,
            "cursor": self.cursor_idx,
            "total": self.entries.len(),
            "at_end": at_end,
            "unix_ns": current.map(|e| e.unix_ns),
            "track": current.map(|e| clean_text(&e.track, 24)),
            "event_type": current.map(|e| clean_text(&e.event_type, 32)),
            "is_gap": current.is_some_and(|e| e.is_gap)
        })
    }

    fn handle_export(&self, payload: &str) -> Result<Value, (&'static str, String)> {
        let req: ExportOp = serde_json::from_str(payload)
            .map_err(|_| ("invalid_input", "invalid timeline.export payload".into()))?;
        let ExportOp::Range {
            format,
            dest_path,
            track,
        } = req;
        let rows: Vec<&TimelineEntry> = self
            .entries
            .iter()
            .filter(|e| track.is_empty() || e.track == track)
            .collect();
        let bytes = match format.as_str() {
            "json" => serde_json::to_vec_pretty(&json!({
                "format_version": 1,
                "analysis_only": true,
                "start_ns": self.start_ns,
                "end_ns": self.end_ns,
                "count": rows.len(),
                "entries": rows
            }))
            .map_err(|e| ("invalid_record", format!("json export failed: {e}")))?,
            "csv" => {
                let mut buf = String::from(
                    "seq,track,event_type,unix_ns,subject_kind,subject_id,confidence,evidence,completeness,is_gap,gap_reason\n",
                );
                for r in &rows {
                    use std::fmt::Write;
                    let _ = writeln!(
                        buf,
                        "{},{},{},{},{},{},{},{},{},{},{}",
                        r.seq,
                        csv_escape(&r.track),
                        csv_escape(&r.event_type),
                        r.unix_ns,
                        csv_escape(&r.subject_kind),
                        csv_escape(&r.subject_id),
                        csv_escape(&r.confidence),
                        csv_escape(&r.evidence),
                        csv_escape(&r.completeness),
                        r.is_gap,
                        csv_escape(&r.gap_reason),
                    );
                }
                buf.into_bytes()
            }
            _ => {
                return Err((
                    "invalid_input",
                    "timeline export format must be json or csv".into(),
                ));
            }
        };
        let tmp = dest_path.with_extension("wtl.tmp");
        fs::write(&tmp, &bytes).map_err(|e| ("unavailable", format!("export write failed: {e}")))?;
        if dest_path.exists() {
            let _ = fs::remove_file(&dest_path);
        }
        fs::rename(&tmp, &dest_path)
            .map_err(|e| ("unavailable", format!("export commit failed: {e}")))?;
        Ok(json!({
            "exported": true,
            "format": format,
            "count": rows.len(),
            "bytes": bytes.len(),
            "analysis_only": true
        }))
    }
}
