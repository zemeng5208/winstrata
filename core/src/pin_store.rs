//! U05-C：固定保护（Pin）两步只读预览、64 KiB 控制文件预算与状态持久化。
//!
//! 严守 `OI-024` / `OI-025`：
//! - 仅持久化受保护 `pins.json` 状态，`pin_release` 与到期仅更新状态（`deleted_history_records: 0`）；
//! - 绝不执行 24h 有损精简或自动过期删除；
//! - 不恢复已丢弃或 `live_only` 数据，不授予删除或抓包权限；
//! - 锁库一律拒读/拒预览/拒写；空工作区零写盘；未知 `schema_version` 一律返 `unsupported_version` 且零覆写。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::ErrorKind;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use winstrata_protocols::Record;

use crate::app_archive::{
    ArchiveError, ArchiveScope, ArchiveTailView, KIND_APP_SEGMENT, MAX_SAFE_INTEGER, MergedStore,
    RecordStatus, event_key_string, fnv1a_hex, object_label, require_ready_unlocked, safe_add,
    safe_u64, valid_id, valid_text,
};
use crate::platform::Anchor;
use crate::{Core, files};

pub const PINS_FILE: &str = "pins.json";
pub const PINS_SCHEMA_VERSION: u32 = 1;
pub const MAX_PINS: usize = 32;
pub const MAX_PIN_DEPTH: u8 = 3;
pub const MAX_RELATION_KINDS: usize = 8;
pub const MAX_RELATION_KIND_BYTES: usize = 32;
pub const MAX_ROOT_LABEL_BYTES: usize = 96;
pub const MAX_NOTE_BYTES: usize = 120;
pub const MAX_PINNED_OBJECT_IDS: usize = 32;
pub const MAX_PINNED_OBJECT_ID_BYTES: usize = 128;
pub const MAX_PINNED_EVENT_KEYS: usize = 16;
pub const MAX_PINNED_EVENT_KEY_BYTES: usize = 96;
/// `files::MAX_JSON_BYTES` 为 64 KiB；写前预检 60 KiB 预留 4 KiB 余量，保障 `pin_release` 永不因满容失败。
pub const MAX_PINS_WRITE_BYTES: usize = 60 * 1024;

const MAX_BFS_OBJECTS: usize = 256;
const MAX_BFS_RELATIONS: usize = 512;
const MAX_BFS_EVENTS: usize = 256;
const MAX_SAMPLE_ITEMS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PinStoredState {
    Active,
    Released,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PinRecordStored {
    pub(crate) pin_id: String,
    pub(crate) root_id: String,
    pub(crate) root_kind: String,
    pub(crate) root_label: String,
    pub(crate) depth: u8,
    pub(crate) relation_kinds: Vec<String>,
    pub(crate) min_unix_ns: Option<i64>,
    pub(crate) max_unix_ns: Option<i64>,
    pub(crate) created_at_ns: i64,
    pub(crate) expires_at_ns: Option<i64>,
    pub(crate) released_at_ns: Option<i64>,
    pub(crate) state: PinStoredState,
    pub(crate) note: String,
    pub(crate) preview_hash: String,
    pub(crate) locked_objects: u64,
    pub(crate) locked_relations: u64,
    pub(crate) locked_events: u64,
    pub(crate) locked_segments: u64,
    pub(crate) estimated_bytes: u64,
    pub(crate) pinned_object_ids: Vec<String>,
    pub(crate) pinned_event_keys: Vec<String>,
    pub(crate) anchor_list_truncated: bool,
}

impl PinRecordStored {
    pub(crate) fn effective_state(&self, now_ns: i64) -> &'static str {
        match self.state {
            PinStoredState::Released => "released",
            PinStoredState::Active => {
                if self.expires_at_ns.is_some_and(|exp| now_ns >= exp) {
                    "expired"
                } else {
                    "active"
                }
            }
        }
    }

    pub(crate) fn is_active(&self, now_ns: i64) -> bool {
        self.effective_state(now_ns) == "active"
    }

    fn to_view(&self, now_ns: i64) -> PinRecordView {
        PinRecordView {
            pin_id: self.pin_id.clone(),
            root_id: self.root_id.clone(),
            root_kind: self.root_kind.clone(),
            root_label: self.root_label.clone(),
            depth: self.depth,
            relation_kinds: self.relation_kinds.clone(),
            min_unix_ns: self.min_unix_ns.map(|v| v.to_string()),
            max_unix_ns: self.max_unix_ns.map(|v| v.to_string()),
            created_at_ns: self.created_at_ns.to_string(),
            expires_at_ns: self.expires_at_ns.map(|v| v.to_string()),
            released_at_ns: self.released_at_ns.map(|v| v.to_string()),
            state: self.effective_state(now_ns).to_owned(),
            note: self.note.clone(),
            locked_objects: safe_u64(self.locked_objects),
            locked_relations: safe_u64(self.locked_relations),
            locked_events: safe_u64(self.locked_events),
            locked_segments: safe_u64(self.locked_segments),
            estimated_bytes: safe_u64(self.estimated_bytes),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PinStoreFile {
    pub(crate) schema_version: u32,
    pub(crate) revision: u64,
    pub(crate) pins: Vec<PinRecordStored>,
}

impl PinStoreFile {
    pub(crate) fn empty() -> Self {
        Self {
            schema_version: PINS_SCHEMA_VERSION,
            revision: 0,
            pins: Vec::new(),
        }
    }

    fn to_view(&self, persisted: bool, now_ns: i64) -> PinStoreView {
        let mut active_count = 0u64;
        let mut expired_count = 0u64;
        let mut released_count = 0u64;
        let mut pins = Vec::with_capacity(self.pins.len());
        for pin in &self.pins {
            match pin.effective_state(now_ns) {
                "active" => active_count = safe_add(active_count, 1),
                "expired" => expired_count = safe_add(expired_count, 1),
                _ => released_count = safe_add(released_count, 1),
            }
            pins.push(pin.to_view(now_ns));
        }
        PinStoreView {
            schema_version: self.schema_version,
            revision: safe_u64(self.revision),
            persisted,
            active_count,
            expired_count,
            released_count,
            pins,
        }
    }
}

// ---------------------------------------------------------------------------
// 公开 Pin 请求与响应契约（逐键对齐 U05-C 冻结蓝图 v2）
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinRecordView {
    pub pin_id: String,
    pub root_id: String,
    pub root_kind: String,
    pub root_label: String,
    pub depth: u8,
    pub relation_kinds: Vec<String>,
    pub min_unix_ns: Option<String>,
    pub max_unix_ns: Option<String>,
    pub created_at_ns: String,
    pub expires_at_ns: Option<String>,
    pub released_at_ns: Option<String>,
    pub state: String,
    pub note: String,
    pub locked_objects: u64,
    pub locked_relations: u64,
    pub locked_events: u64,
    pub locked_segments: u64,
    pub estimated_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinStoreView {
    pub schema_version: u32,
    pub revision: u64,
    pub persisted: bool,
    pub active_count: u64,
    pub expired_count: u64,
    pub released_count: u64,
    pub pins: Vec<PinRecordView>,
}

#[derive(Clone, Debug)]
pub struct PinPreviewRequest {
    pub root_id: String,
    pub depth: u8,
    pub relation_kinds: Vec<String>,
    pub min_unix_ns: Option<i64>,
    pub max_unix_ns: Option<i64>,
    pub expires_at_ns: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinSampleItem {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub status: RecordStatus,
    pub estimated_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinPreviewResult {
    pub preview_hash: String,
    pub root_id: String,
    pub root_kind: String,
    pub root_label: String,
    pub depth: u8,
    pub matched_objects: u64,
    pub matched_relations: u64,
    pub matched_events: u64,
    pub matched_segments: u64,
    pub total_records: u64,
    pub saved_bytes: u64,
    pub pending_bytes: u64,
    pub estimated_bytes: u64,
    pub already_pinned_overlap: u64,
    pub truncated: bool,
    pub unauthorized_excluded: u64,
    pub cannot_recover_dropped: bool,
    pub does_not_grant_delete_or_capture: bool,
    pub sample_items: Vec<PinSampleItem>,
}

#[derive(Clone, Debug)]
pub struct PinCreateRequest {
    pub expected_revision: u64,
    pub preview_hash: String,
    pub root_id: String,
    pub depth: u8,
    pub relation_kinds: Vec<String>,
    pub min_unix_ns: Option<i64>,
    pub max_unix_ns: Option<i64>,
    pub expires_at_ns: Option<i64>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinCreateResult {
    pub created_pin_id: String,
    pub store: PinStoreView,
}

#[derive(Clone, Debug)]
pub struct PinReleaseRequest {
    pub expected_revision: u64,
    pub pin_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinReleaseResult {
    pub released_pin_id: String,
    pub deleted_history_records: u64,
    pub store: PinStoreView,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinInspectResult {
    pub record_id: String,
    pub pinned: bool,
    pub active_pin_ids: Vec<String>,
    pub nearest_expiry_ns: Option<String>,
}

// ---------------------------------------------------------------------------
// 持久化读写（零覆盖未知高版本，60 KiB 预检，4 KiB 解除余量）
// ---------------------------------------------------------------------------

pub(crate) fn read_pin_store_readonly(dir: &Anchor) -> Result<(PinStoreFile, bool), ArchiveError> {
    let read = || files::read_json::<Value>(dir, PINS_FILE);
    #[cfg(windows)]
    let read = || files::retry_control(dir, read);
    let raw = match read() {
        Ok(value) => value,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok((PinStoreFile::empty(), false)),
        Err(err) => return Err(ArchiveError::from_io(err)),
    };
    let Some(version) = raw.get("schema_version").and_then(Value::as_u64) else {
        return Err(ArchiveError::UnsupportedVersion(0));
    };
    if version != u64::from(PINS_SCHEMA_VERSION) {
        return Err(ArchiveError::UnsupportedVersion(
            u32::try_from(version).unwrap_or(u32::MAX),
        ));
    }
    let parsed: PinStoreFile = serde_json::from_value(raw)
        .map_err(|_| ArchiveError::Unavailable("pins.json is malformed".into()))?;
    if parsed.pins.len() > MAX_PINS {
        return Err(ArchiveError::ResourceLimit(
            "pins.json exceeds MAX_PINS".into(),
        ));
    }
    Ok((parsed, true))
}

pub(crate) fn active_pins_index(
    store: &PinStoreFile,
    now_ns: i64,
) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for pin in &store.pins {
        if !pin.is_active(now_ns) {
            continue;
        }
        let mut push = |key: &str| {
            let entry = map.entry(key.to_owned()).or_default();
            if !entry.iter().any(|existing| existing == &pin.pin_id) {
                entry.push(pin.pin_id.clone());
            }
        };
        push(&pin.root_id);
        for id in &pin.pinned_object_ids {
            push(id);
        }
        for ev_key in &pin.pinned_event_keys {
            push(ev_key);
        }
    }
    for ids in map.values_mut() {
        ids.sort();
    }
    map
}

fn active_pinned_set(store: &PinStoreFile, now_ns: i64) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for pin in &store.pins {
        if !pin.is_active(now_ns) {
            continue;
        }
        set.insert(pin.root_id.clone());
        for id in &pin.pinned_object_ids {
            set.insert(id.clone());
        }
        for ev_key in &pin.pinned_event_keys {
            set.insert(ev_key.clone());
        }
    }
    set
}

fn validate_preview_selector(
    root_id: &str,
    depth: u8,
    relation_kinds: &[String],
    min_unix_ns: Option<i64>,
    max_unix_ns: Option<i64>,
) -> Result<Vec<String>, ArchiveError> {
    if !valid_id(root_id) {
        return Err(ArchiveError::InvalidInput("invalid root_id".into()));
    }
    if depth > MAX_PIN_DEPTH {
        return Err(ArchiveError::InvalidInput("depth must be 0..=3".into()));
    }
    if relation_kinds.len() > MAX_RELATION_KINDS {
        return Err(ArchiveError::InvalidInput(
            "relation_kinds exceeds maximum of 8".into(),
        ));
    }
    let mut normalized = Vec::with_capacity(relation_kinds.len());
    for kind in relation_kinds {
        if kind.is_empty()
            || kind.trim() != kind
            || !valid_text(kind, MAX_RELATION_KIND_BYTES)
        {
            return Err(ArchiveError::InvalidInput("invalid relation kind".into()));
        }
        if !normalized.iter().any(|k| k == kind) {
            normalized.push(kind.clone());
        }
    }
    normalized.sort();
    if let (Some(a), Some(b)) = (min_unix_ns, max_unix_ns)
        && a > b
    {
        return Err(ArchiveError::InvalidInput("time range is reversed".into()));
    }
    Ok(normalized)
}

fn valid_hex16(raw: &str) -> bool {
    raw.len() == 16
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_owned()
}

struct ComputedPreview {
    result: PinPreviewResult,
    matched_object_ids: Vec<String>,
    matched_event_keys: Vec<String>,
}

fn compute_preview(
    core: &mut Core,
    dir: &Anchor,
    workspace: String,
    pin_file: &PinStoreFile,
    req: &PinPreviewRequest,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<ComputedPreview, ArchiveError> {
    let norm_kinds = validate_preview_selector(
        &req.root_id,
        req.depth,
        &req.relation_kinds,
        req.min_unix_ns,
        req.max_unix_ns,
    )?;

    let scope = ArchiveScope::load(core, dir, workspace, false)?;
    let merged = MergedStore::load_for_pin(core, dir, tail)?;

    let Some(root_obj) = merged.objects.get(&req.root_id) else {
        return Err(ArchiveError::NotFound("pin root object not found".into()));
    };
    if !scope.allows_object(root_obj, &merged.objects) {
        return Err(ArchiveError::PermissionDenied(
            "pin root object is outside authorized collection scope".into(),
        ));
    }

    let root_kind = root_obj.kind.as_str().to_owned();
    let root_label = truncate_utf8(&object_label(root_obj), MAX_ROOT_LABEL_BYTES);

    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut matched_relations: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut queue: VecDeque<(String, u8)> = VecDeque::new();
    let mut truncated = false;
    let mut unauthorized_excluded = 0u64;

    visited.insert(req.root_id.clone());
    queue.push_back((req.root_id.clone(), 0));

    while let Some((cur_id, depth)) = queue.pop_front() {
        if depth >= req.depth {
            continue;
        }
        for (from, kind, to) in &merged.relations {
            if from != &cur_id && to != &cur_id {
                continue;
            }
            if !norm_kinds.is_empty() && !norm_kinds.iter().any(|k| k == kind) {
                continue;
            }
            let peer_id = if from == &cur_id { to } else { from };
            if let Some(peer_obj) = merged.objects.get(peer_id) {
                if !scope.allows_object(peer_obj, &merged.objects) {
                    unauthorized_excluded = safe_add(unauthorized_excluded, 1);
                    continue;
                }
                if !visited.contains(peer_id) {
                    if visited.len() >= MAX_BFS_OBJECTS {
                        truncated = true;
                        continue;
                    }
                    visited.insert(peer_id.clone());
                    queue.push_back((peer_id.clone(), depth + 1));
                }
            } else {
                // 不展开未解析或缺失端点的关系，避免泄露已丢弃或越权目标。
                continue;
            }
            let edge_key = (from.clone(), kind.clone(), to.clone());
            if !matched_relations.contains(&edge_key) {
                if matched_relations.len() >= MAX_BFS_RELATIONS {
                    truncated = true;
                } else {
                    matched_relations.insert(edge_key);
                }
            }
        }
    }

    let min_ns = req.min_unix_ns.unwrap_or(i64::MIN);
    let max_ns = req.max_unix_ns.unwrap_or(i64::MAX);

    let mut matched_event_keys: Vec<String> = Vec::new();
    let mut saved_bytes = 0u64;
    let mut pending_bytes = 0u64;
    let mut matched_segments = 0u64;
    let mut sample_items: Vec<PinSampleItem> = Vec::new();

    // 为确定性 preview_hash 收集规范哈希输入
    let mut hash_input = String::new();
    hash_input.push_str(&format!(
        "v1|root={}|depth={}|kinds={}|min={:?}|max={:?}|exp={:?}|",
        req.root_id,
        req.depth,
        norm_kinds.join(","),
        req.min_unix_ns,
        req.max_unix_ns,
        req.expires_at_ns
    ));

    let matched_object_ids: Vec<String> = visited.iter().cloned().collect();
    for id in &matched_object_ids {
        let Some(obj) = merged.objects.get(id) else {
            continue;
        };
        if obj.kind.as_str() == KIND_APP_SEGMENT {
            matched_segments = safe_add(matched_segments, 1);
        }
        let encoded_body = serde_json::to_vec(&obj.body).unwrap_or_default();
        let est = safe_u64(
            (obj.id.as_str().len() + obj.kind.as_str().len() + encoded_body.len()) as u64,
        );
        let status = merged
            .object_status
            .get(id)
            .copied()
            .unwrap_or(RecordStatus::Saved);
        if status == RecordStatus::Pending {
            pending_bytes = safe_add(pending_bytes, est);
        } else {
            saved_bytes = safe_add(saved_bytes, est);
        }
        hash_input.push_str(&format!(
            "obj:{}:{}:{}:{};",
            id,
            obj.kind.as_str(),
            fnv1a_hex(&encoded_body),
            match status {
                RecordStatus::Saved => "s",
                RecordStatus::Pending => "p",
                RecordStatus::Gap => "g",
            }
        ));
        if sample_items.len() < MAX_SAMPLE_ITEMS {
            sample_items.push(PinSampleItem {
                id: id.clone(),
                kind: obj.kind.as_str().to_owned(),
                label: truncate_utf8(&object_label(obj), MAX_ROOT_LABEL_BYTES),
                status,
                estimated_bytes: est,
            });
        }
    }

    for rel in &matched_relations {
        let est = safe_u64((rel.0.len() + rel.1.len() + rel.2.len() + 16) as u64);
        let status = merged
            .relation_status
            .get(rel)
            .copied()
            .unwrap_or(RecordStatus::Saved);
        if status == RecordStatus::Pending {
            pending_bytes = safe_add(pending_bytes, est);
        } else {
            saved_bytes = safe_add(saved_bytes, est);
        }
        hash_input.push_str(&format!("rel:{}:{}:{};", rel.0, rel.1, rel.2));
    }

    for (ev_dedup, ev) in &merged.events {
        let subj_id = match &ev.record {
            Record::Observation {
                subject: Some(r), ..
            } => r.id.as_str(),
            _ => continue,
        };
        if !visited.contains(subj_id) {
            continue;
        }
        let t = ev.time.unix_ns.get();
        if !(min_ns..=max_ns).contains(&t) {
            continue;
        }
        if matched_event_keys.len() >= MAX_BFS_EVENTS {
            truncated = true;
            break;
        }
        let ev_key = event_key_string(ev);
        let est = safe_u64(ev.to_json().map(|s| s.len() as u64).unwrap_or(128));
        let status = merged
            .event_status
            .get(ev_dedup)
            .copied()
            .unwrap_or(RecordStatus::Saved);
        if status == RecordStatus::Pending {
            pending_bytes = safe_add(pending_bytes, est);
        } else {
            saved_bytes = safe_add(saved_bytes, est);
        }
        hash_input.push_str(&format!("ev:{ev_key}:{t};"));
        matched_event_keys.push(ev_key);
    }
    matched_event_keys.sort();

    let active_set = active_pinned_set(pin_file, now_ns);
    let mut overlap = 0u64;
    for id in &matched_object_ids {
        if active_set.contains(id) {
            overlap = safe_add(overlap, 1);
        }
    }
    for key in &matched_event_keys {
        if active_set.contains(key) {
            overlap = safe_add(overlap, 1);
        }
    }

    let matched_objects = safe_u64(matched_object_ids.len() as u64);
    let matched_rel_count = safe_u64(matched_relations.len() as u64);
    let matched_events = safe_u64(matched_event_keys.len() as u64);
    let total_records = safe_add(safe_add(matched_objects, matched_rel_count), matched_events);
    let estimated_bytes = safe_add(saved_bytes, pending_bytes);

    hash_input.push_str(&format!(
        "|saved={saved_bytes}|pending={pending_bytes}|trunc={truncated}|unauth={unauthorized_excluded}"
    ));
    let preview_hash = fnv1a_hex(hash_input.as_bytes());

    Ok(ComputedPreview {
        result: PinPreviewResult {
            preview_hash,
            root_id: req.root_id.clone(),
            root_kind,
            root_label,
            depth: req.depth,
            matched_objects,
            matched_relations: matched_rel_count,
            matched_events,
            matched_segments,
            total_records,
            saved_bytes,
            pending_bytes,
            estimated_bytes,
            already_pinned_overlap: overlap,
            truncated,
            unauthorized_excluded,
            cannot_recover_dropped: true,
            does_not_grant_delete_or_capture: true,
            sample_items,
        },
        matched_object_ids,
        matched_event_keys,
    })
}

// ---------------------------------------------------------------------------
// 5 项 Pin 核心动作 + U06 只读活跃集合查询
// ---------------------------------------------------------------------------

pub(crate) fn pin_list(core: &mut Core, now_ns: i64) -> Result<PinStoreView, ArchiveError> {
    let (dir, _) = require_ready_unlocked(core)?;
    let (file, persisted) = read_pin_store_readonly(&dir)?;
    Ok(file.to_view(persisted, now_ns))
}

pub(crate) fn pin_preview(
    core: &mut Core,
    req: &PinPreviewRequest,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<PinPreviewResult, ArchiveError> {
    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = read_pin_store_readonly(&dir)?;
    let computed = compute_preview(core, &dir, workspace, &pin_file, req, tail, now_ns)?;
    Ok(computed.result)
}

pub(crate) fn pin_create(
    core: &mut Core,
    req: &PinCreateRequest,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<PinCreateResult, ArchiveError> {
    if req.expected_revision > MAX_SAFE_INTEGER {
        return Err(ArchiveError::InvalidInput(
            "expected_revision exceeds safe integer limit".into(),
        ));
    }
    if !valid_hex16(&req.preview_hash) {
        return Err(ArchiveError::InvalidInput(
            "preview_hash must be 16 lowercase hex characters".into(),
        ));
    }
    let note = req.note.as_deref().unwrap_or("");
    if !valid_text(note, MAX_NOTE_BYTES) {
        return Err(ArchiveError::InvalidInput(
            "note exceeds 120 bytes or contains control characters".into(),
        ));
    }
    let norm_kinds = validate_preview_selector(
        &req.root_id,
        req.depth,
        &req.relation_kinds,
        req.min_unix_ns,
        req.max_unix_ns,
    )?;

    let (dir, workspace) = require_ready_unlocked(core)?;
    let (mut pin_file, _) = read_pin_store_readonly(&dir)?;
    if pin_file.revision != req.expected_revision {
        return Err(ArchiveError::RevisionConflict {
            current_revision: safe_u64(pin_file.revision),
        });
    }

    let preview_req = PinPreviewRequest {
        root_id: req.root_id.clone(),
        depth: req.depth,
        relation_kinds: norm_kinds.clone(),
        min_unix_ns: req.min_unix_ns,
        max_unix_ns: req.max_unix_ns,
        expires_at_ns: req.expires_at_ns,
    };
    let computed = compute_preview(core, &dir, workspace, &pin_file, &preview_req, tail, now_ns)?;
    if computed.result.preview_hash != req.preview_hash {
        return Err(ArchiveError::StalePreview);
    }

    if pin_file.pins.len() >= MAX_PINS {
        return Err(ArchiveError::ResourceLimit(
            "maximum of 32 pin records reached".into(),
        ));
    }

    // 锚点列表硬裁剪：pinned_object_ids <= 32（每项 <= 128 B），pinned_event_keys <= 16（每项 <= 96 B）。
    let mut anchor_list_truncated = computed.result.truncated;
    let mut pinned_object_ids = Vec::new();
    for id in &computed.matched_object_ids {
        if id.len() > MAX_PINNED_OBJECT_ID_BYTES || pinned_object_ids.len() >= MAX_PINNED_OBJECT_IDS
        {
            anchor_list_truncated = true;
            continue;
        }
        pinned_object_ids.push(id.clone());
    }
    let mut pinned_event_keys = Vec::new();
    for key in &computed.matched_event_keys {
        if key.len() > MAX_PINNED_EVENT_KEY_BYTES || pinned_event_keys.len() >= MAX_PINNED_EVENT_KEYS
        {
            anchor_list_truncated = true;
            continue;
        }
        pinned_event_keys.push(key.clone());
    }

    let next_revision = pin_file.revision.saturating_add(1);
    if next_revision > MAX_SAFE_INTEGER {
        return Err(ArchiveError::ResourceLimit("revision limit reached".into()));
    }
    let pin_id = format!(
        "pin-{}",
        fnv1a_hex(
            format!(
                "{next_revision}|{}|{}|{now_ns}",
                req.root_id, computed.result.preview_hash
            )
            .as_bytes()
        )
    );

    pin_file.revision = next_revision;
    pin_file.pins.push(PinRecordStored {
        pin_id: pin_id.clone(),
        root_id: computed.result.root_id,
        root_kind: computed.result.root_kind,
        root_label: computed.result.root_label,
        depth: req.depth,
        relation_kinds: norm_kinds,
        min_unix_ns: req.min_unix_ns,
        max_unix_ns: req.max_unix_ns,
        created_at_ns: now_ns,
        expires_at_ns: req.expires_at_ns,
        released_at_ns: None,
        state: PinStoredState::Active,
        note: note.to_owned(),
        preview_hash: computed.result.preview_hash,
        locked_objects: computed.result.matched_objects,
        locked_relations: computed.result.matched_relations,
        locked_events: computed.result.matched_events,
        locked_segments: computed.result.matched_segments,
        estimated_bytes: computed.result.estimated_bytes,
        pinned_object_ids,
        pinned_event_keys,
        anchor_list_truncated,
    });

    // 写前 60 KiB 预算硬预检：超限返回 resource_limit，零半写、零破坏既有 pins.json。
    let encoded = files::encode_json(&pin_file)
        .map_err(|_| ArchiveError::ResourceLimit("pins.json exceeds 60 KiB write budget".into()))?;
    if encoded.len() > MAX_PINS_WRITE_BYTES {
        return Err(ArchiveError::ResourceLimit(
            "pins.json exceeds 60 KiB write budget".into(),
        ));
    }
    files::write_encoded(&dir, PINS_FILE, &encoded).map_err(ArchiveError::from_io)?;

    Ok(PinCreateResult {
        created_pin_id: pin_id,
        store: pin_file.to_view(true, now_ns),
    })
}

/// 解除固定保护：仅更新 `pins.json` 内状态为 `released`，严守 `OI-024`，零删库（`deleted_history_records: 0`）。
pub(crate) fn pin_release(
    core: &mut Core,
    req: &PinReleaseRequest,
    now_ns: i64,
) -> Result<PinReleaseResult, ArchiveError> {
    if req.expected_revision > MAX_SAFE_INTEGER {
        return Err(ArchiveError::InvalidInput(
            "expected_revision exceeds safe integer limit".into(),
        ));
    }
    if req.pin_id.is_empty() || req.pin_id.trim() != req.pin_id || !valid_text(&req.pin_id, 64) {
        return Err(ArchiveError::InvalidInput("invalid pin_id".into()));
    }

    let (dir, _) = require_ready_unlocked(core)?;
    let (mut pin_file, persisted) = read_pin_store_readonly(&dir)?;
    if pin_file.revision != req.expected_revision {
        return Err(ArchiveError::RevisionConflict {
            current_revision: safe_u64(pin_file.revision),
        });
    }
    if !persisted {
        return Err(ArchiveError::NotFound("pin record not found".into()));
    }
    let Some(entry) = pin_file.pins.iter_mut().find(|p| p.pin_id == req.pin_id) else {
        return Err(ArchiveError::NotFound("pin record not found".into()));
    };
    entry.state = PinStoredState::Released;
    if entry.released_at_ns.is_none() {
        entry.released_at_ns = Some(now_ns);
    }

    let next_revision = pin_file.revision.saturating_add(1);
    if next_revision > MAX_SAFE_INTEGER {
        return Err(ArchiveError::ResourceLimit("revision limit reached".into()));
    }
    pin_file.revision = next_revision;

    let encoded = files::encode_json(&pin_file)
        .map_err(|_| ArchiveError::ResourceLimit("pins.json exceeds control file limit".into()))?;
    files::write_encoded(&dir, PINS_FILE, &encoded).map_err(ArchiveError::from_io)?;

    Ok(PinReleaseResult {
        released_pin_id: req.pin_id.clone(),
        deleted_history_records: 0,
        store: pin_file.to_view(true, now_ns),
    })
}

pub(crate) fn pin_inspect(
    core: &mut Core,
    record_id: &str,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<PinInspectResult, ArchiveError> {
    if !valid_id(record_id) {
        return Err(ArchiveError::InvalidInput("invalid record_id".into()));
    }
    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = read_pin_store_readonly(&dir)?;
    let scope = ArchiveScope::load(core, &dir, workspace, false)?;
    let merged = MergedStore::load_for_pin(core, &dir, tail)?;

    // 若目标对象在库中存在但已被撤权，拒绝暴露其固定保护状态。
    if let Some(obj) = merged.objects.get(record_id)
        && !scope.allows_object(obj, &merged.objects)
    {
        return Err(ArchiveError::PermissionDenied(
            "record is outside authorized collection scope".into(),
        ));
    }

    let mut active_pin_ids = Vec::new();
    let mut nearest_expiry: Option<i64> = None;
    for pin in &pin_file.pins {
        if !pin.is_active(now_ns) {
            continue;
        }
        let covers = pin.root_id == record_id
            || pin.pinned_object_ids.iter().any(|id| id == record_id)
            || pin.pinned_event_keys.iter().any(|k| k == record_id);
        if covers {
            active_pin_ids.push(pin.pin_id.clone());
            if let Some(exp) = pin.expires_at_ns {
                nearest_expiry = Some(match nearest_expiry {
                    Some(prev) => prev.min(exp),
                    None => exp,
                });
            }
        }
    }
    active_pin_ids.sort();
    active_pin_ids.dedup();

    Ok(PinInspectResult {
        record_id: record_id.to_owned(),
        pinned: !active_pin_ids.is_empty(),
        active_pin_ids,
        nearest_expiry_ns: nearest_expiry.map(|v| v.to_string()),
    })
}

/// 供 U06 分层整理只读查询当前活跃固定保护覆盖的对象与事件标识集合。
pub(crate) fn active_pinned_ids(
    core: &mut Core,
    now_ns: i64,
) -> Result<BTreeSet<String>, ArchiveError> {
    let (dir, _) = require_ready_unlocked(core)?;
    let (pin_file, _) = read_pin_store_readonly(&dir)?;
    Ok(active_pinned_set(&pin_file, now_ns))
}
