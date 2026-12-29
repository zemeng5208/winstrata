//! U05-C：按应用归档档案、多会话时间窗分段与共享文件双向关系。
//!
//! 全部归档对象直接复用 `Hybrid` 既有 `ObjectRecord`、`Relation` 与 `Event`（零改二进制格式），
//! 复用跨平台 `crate::file_identity` 读取已授权文件的真实 `(volume_serial, file_id_128, nlink)`，
//! 严守 `(device, user, workspace)` 与 `CollectionScope` 双重门禁及双端关系复核。

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use winstrata_protocols::{Attribution, Completeness, Event, Id, Record};

use crate::pin_store;
use crate::platform::Anchor;
use crate::{
    Batch, CollectionScope, Core, ObjectRecord, Relation, StorageState, drive_path, file_identity,
    files, vault,
};

pub const KIND_APP_ARCHIVE: &str = "app-archive";
pub const KIND_APP_SESSION: &str = "app-session";
pub const KIND_APP_SEGMENT: &str = "app-segment";
pub const KIND_SHARED_FILE: &str = "shared-file";
pub const KIND_RELATION_FACT: &str = "relation-fact";

pub const REL_HAS_SESSION: &str = "has_session";
pub const REL_HAS_SEGMENT: &str = "has_segment";
pub const REL_SPAWNED_CHILD: &str = "spawned_child";
pub const REL_CREATES_FILE: &str = "creates_file";
pub const REL_USES_SHARED_FILE: &str = "uses_shared_file";
pub const REL_MODIFIES_FILE: &str = "modifies_file";
pub const REL_DELETES_FILE: &str = "deletes_file";
pub const REL_EVIDENCE: &str = "rel_evidence";
pub const REL_TARGET: &str = "rel_target";

pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
const MAX_PATH_ALIASES: usize = 16;
const MAX_KEY_FACT_REFS: usize = 32;
const MAX_PAGE_LIMIT: usize = 50;

/// 与 U05-B `RecordStatus` 同名同线缆值的记录状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    Saved,
    Pending,
    Gap,
}

/// 与 U05-B `PendingTailSnapshot` 对接的同代未提交尾部视图。
#[derive(Clone, Debug, Default)]
pub struct ArchiveTailView {
    pub base_commit: u64,
    pub objects: Vec<ObjectRecord>,
    pub relations: Vec<Relation>,
    pub events: Vec<Event>,
}

/// 统一归档与固定保护错误类型，一一映射 `archive-v1` 线缆错误码。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveError {
    Unavailable(String),
    Locked,
    PermissionDenied(String),
    InvalidInput(String),
    NotFound(String),
    RevisionConflict { current_revision: u64 },
    StalePreview,
    UnsupportedVersion(u32),
    ResourceLimit(String),
    Busy(String),
}

impl ArchiveError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable(_) => "unavailable",
            Self::Locked => "locked",
            Self::PermissionDenied(_) => "permission_denied",
            Self::InvalidInput(_) => "invalid_input",
            Self::NotFound(_) => "not_found",
            Self::RevisionConflict { .. } => "revision_conflict",
            Self::StalePreview => "stale_preview",
            Self::UnsupportedVersion(_) => "unsupported_version",
            Self::ResourceLimit(_) => "resource_limit",
            Self::Busy(_) => "busy",
        }
    }

    pub fn current_revision(&self) -> Option<u64> {
        match self {
            Self::RevisionConflict { current_revision } => Some(*current_revision),
            _ => None,
        }
    }

    pub(crate) fn from_io(err: io::Error) -> Self {
        if vault::is_locked(&err) {
            return Self::Locked;
        }
        match err.kind() {
            ErrorKind::PermissionDenied => Self::PermissionDenied("access denied".into()),
            ErrorKind::InvalidInput => Self::InvalidInput(err.to_string()),
            ErrorKind::NotFound => Self::NotFound(err.to_string()),
            ErrorKind::WouldBlock | ErrorKind::ResourceBusy => Self::Busy(err.to_string()),
            _ => Self::Unavailable(err.to_string()),
        }
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(msg)
            | Self::PermissionDenied(msg)
            | Self::InvalidInput(msg)
            | Self::NotFound(msg)
            | Self::ResourceLimit(msg)
            | Self::Busy(msg) => write!(f, "{}: {msg}", self.code()),
            Self::Locked => write!(f, "locked"),
            Self::RevisionConflict { current_revision } => {
                write!(f, "revision_conflict (current_revision={current_revision})")
            }
            Self::StalePreview => write!(f, "stale_preview"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported_version ({v})"),
        }
    }
}

impl std::error::Error for ArchiveError {}

// ---------------------------------------------------------------------------
// 公开输入与查询/响应契约（逐键对齐 U05-C 冻结蓝图 v2）
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppVersionRecord {
    pub version: String,
    pub first_seen_ns: String,
    pub last_seen_ns: String,
    pub evidence: String,
}

#[derive(Clone, Debug)]
pub struct AppArchiveInput {
    pub name: String,
    pub install_root: PathBuf,
    pub exe_path: Option<PathBuf>,
    pub package_id: Option<String>,
    pub install_instance_id: Option<String>,
    pub version: Option<String>,
    pub exclusive_bytes: u64,
    pub observed_at_ns: i64,
    pub source: String,
    pub evidence: String,
    pub disambiguator: Option<String>,
    pub identity_confidence_override: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentProcessEvidence {
    pub boot_id: String,
    pub pid: u32,
    pub started_unix_ns: i64,
}

#[derive(Clone, Debug)]
pub struct AppSessionInput {
    pub app_id: String,
    pub boot_id: String,
    pub pid: u32,
    pub started_unix_ns: i64,
    pub ended_unix_ns: Option<i64>,
    pub monotonic_duration_ms: u64,
    pub sealed: bool,
    pub parent: Option<ParentProcessEvidence>,
    pub attribution_confidence: Option<String>,
    pub source: String,
    pub evidence: String,
}

#[derive(Clone, Debug)]
pub struct AppSegmentInput {
    pub app_id: String,
    pub session_id: String,
    pub window_start_ns: i64,
    pub window_end_ns: i64,
    pub seq: u64,
    pub monotonic_duration_ms: u64,
    pub action_category: String,
    pub count: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub outcome: String,
    pub peak_or_delta: Option<String>,
    pub key_fact_refs: Vec<String>,
    pub overflow_ref_count: u64,
    pub is_amendment: bool,
    pub amendment_of: Option<String>,
    pub policy_version: String,
    pub precision_ns: Option<i64>,
    pub gap_reason: Option<String>,
    pub source: String,
    pub confidence: String,
    pub evidence: String,
}

#[derive(Clone, Debug)]
pub struct SharedFileRelationInput {
    pub app_id: String,
    pub file_path: PathBuf,
    pub verb: String,
    pub actual_bytes: Option<u64>,
    pub runtime_hint: Option<String>,
    pub observed_at_ns: i64,
    pub action_count: u64,
    pub source: String,
    pub confidence: String,
    pub evidence: String,
    /// 可选显式物理身份覆盖（仅在测试同 `(volume_serial, file_id_128)` 复用场景下使用；仍须通过路径授权）。
    pub override_identity: Option<(u64, u128)>,
}

#[derive(Clone, Debug, Default)]
pub struct AppsListQuery {
    pub text: Option<String>,
    pub confidence: Option<String>,
    pub status: Option<RecordStatus>,
    pub min_unix_ns: Option<i64>,
    pub max_unix_ns: Option<i64>,
    pub cursor: Option<String>,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSummaryFacts {
    pub primary_category: String,
    pub primary_count: u64,
    pub primary_bytes: u64,
    pub highlight_change: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppArchiveItem {
    pub app_id: String,
    pub name: String,
    pub package_id: Option<String>,
    pub install_instance_id: Option<String>,
    pub latest_version: Option<String>,
    pub identity_confidence: String,
    pub session_count: u64,
    pub active_sessions: u64,
    pub segment_count: u64,
    pub amendment_count: u64,
    pub total_actions: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub key_change_count: u64,
    pub exclusive_bytes: u64,
    pub shared_file_count: u64,
    pub shared_referenced_bytes: u64,
    pub first_seen_ns: String,
    pub last_seen_ns: String,
    pub status: RecordStatus,
    pub pinned: bool,
    pub summary_facts: AppSummaryFacts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppsListResult {
    pub commit: String,
    pub pending_included: bool,
    pub pending_count: u64,
    pub global_shared_file_count: u64,
    pub global_shared_logical_bytes: u64,
    pub global_shared_actual_bytes: Option<u64>,
    pub unauthorized_excluded: u64,
    pub next_cursor: Option<String>,
    pub apps: Vec<AppArchiveItem>,
}

#[derive(Clone, Debug)]
pub struct AppDetailQuery {
    pub app_id: String,
    pub sessions_cursor: Option<String>,
    pub sessions_limit: usize,
    pub facts_limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfileView {
    pub app_id: String,
    pub name: String,
    pub package_id: Option<String>,
    pub install_instance_id: Option<String>,
    pub volume_serial: Option<String>,
    pub file_id_128: Option<String>,
    pub identity_confidence: String,
    pub evidence: String,
    pub source: String,
    pub versions: Vec<AppVersionRecord>,
    pub exclusive_bytes: u64,
    pub shared_referenced_bytes: u64,
    pub amendment_count: u64,
    pub status: RecordStatus,
    pub pinned: bool,
    pub active_pin_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSegmentView {
    pub segment_id: String,
    pub window_start_ns: String,
    pub window_end_ns: String,
    pub monotonic_duration_ms: u64,
    pub action_category: String,
    pub count: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub outcome: String,
    pub peak_or_delta: Option<String>,
    pub is_amendment: bool,
    pub amendment_of: Option<String>,
    pub policy_version: String,
    pub precision_ns: Option<String>,
    pub gap_reason: Option<String>,
    pub overflow_ref_count: u64,
    pub status: RecordStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSessionView {
    pub session_id: String,
    pub boot_id: String,
    pub pid: u32,
    pub started_unix_ns: String,
    pub ended_unix_ns: Option<String>,
    pub monotonic_duration_ms: u64,
    pub sealed: bool,
    pub parent_session_id: Option<String>,
    pub child_session_ids: Vec<String>,
    pub attribution_confidence: String,
    pub evidence: String,
    pub status: RecordStatus,
    pub segments: Vec<AppSegmentView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFactView {
    pub fact_id: String,
    pub event_type: String,
    pub unix_ns: String,
    pub source: String,
    pub confidence: String,
    pub evidence: String,
    pub summary: String,
    pub status: RecordStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppFileRelationView {
    pub file_obj_id: String,
    pub path: String,
    pub verb: String,
    pub direction: String,
    pub file_state: String,
    pub relation_state: String,
    pub logical_bytes: u64,
    pub actual_bytes: Option<u64>,
    pub shared: bool,
    pub shared_app_count: u64,
    pub first_seen_ns: String,
    pub last_seen_ns: String,
    pub action_count: u64,
    pub source: String,
    pub confidence: String,
    pub evidence: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDetailResult {
    pub commit: String,
    pub pending_included: bool,
    pub profile: AppProfileView,
    pub sessions_next_cursor: Option<String>,
    pub sessions: Vec<AppSessionView>,
    pub key_facts: Vec<KeyFactView>,
    pub files: Vec<AppFileRelationView>,
}

#[derive(Clone, Debug)]
pub struct SharedFilesQuery {
    pub text: Option<String>,
    pub shared_only: bool,
    pub include_deleted: bool,
    pub cursor: Option<String>,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileSummary {
    pub file_obj_id: String,
    pub path: String,
    pub path_aliases: Vec<String>,
    pub volume_serial: String,
    pub file_id_128: String,
    pub lifecycle_gen: u32,
    pub logical_bytes: u64,
    pub actual_bytes: Option<u64>,
    pub file_state: String,
    pub deleted_at_ns: Option<String>,
    pub runtime_hint: Option<String>,
    pub app_count: u64,
    pub shared: bool,
    pub active_ref_count: u64,
    pub stale_ref_count: u64,
    pub status: RecordStatus,
    pub pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFilesResult {
    pub commit: String,
    pub pending_included: bool,
    pub global_shared_file_count: u64,
    pub global_shared_logical_bytes: u64,
    pub global_shared_actual_bytes: Option<u64>,
    pub unauthorized_excluded: u64,
    pub next_cursor: Option<String>,
    pub files: Vec<SharedFileSummary>,
}

#[derive(Clone, Debug)]
pub struct FileRelationsQuery {
    pub file_obj_id: String,
    pub direction: Option<String>,
    pub verb: Option<String>,
    pub include_stale: bool,
    pub cursor: Option<String>,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileDetail {
    pub file_obj_id: String,
    pub path: String,
    pub path_aliases: Vec<String>,
    pub volume_serial: String,
    pub file_id_128: String,
    pub lifecycle_gen: u32,
    pub logical_bytes: u64,
    pub actual_bytes: Option<u64>,
    pub file_state: String,
    pub deleted_at_ns: Option<String>,
    pub runtime_hint: Option<String>,
    pub source: String,
    pub confidence: String,
    pub evidence: String,
    pub pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRelationItem {
    pub rel_fact_id: String,
    pub app_id: String,
    pub app_name: String,
    pub verb: String,
    pub direction: String,
    pub source: String,
    pub first_seen_ns: String,
    pub last_seen_ns: String,
    pub action_count: u64,
    pub state: String,
    pub confidence: String,
    pub evidence: String,
    pub status: RecordStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRelationsResult {
    pub commit: String,
    pub pending_included: bool,
    pub file: SharedFileDetail,
    pub next_cursor: Option<String>,
    pub relations: Vec<FileRelationItem>,
}

// ---------------------------------------------------------------------------
// 共享校验、哈希、边界门禁与同代尾部合并辅助（供 app_archive 与 pin_store 复用）
// ---------------------------------------------------------------------------

pub(crate) fn now_unix_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

pub(crate) fn safe_u64(v: u64) -> u64 {
    v.min(MAX_SAFE_INTEGER)
}

pub(crate) fn safe_add(a: u64, b: u64) -> u64 {
    a.saturating_add(b).min(MAX_SAFE_INTEGER)
}

pub(crate) fn valid_text(text: &str, max_bytes: usize) -> bool {
    text.len() <= max_bytes && !text.chars().any(char::is_control)
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.trim() == id && valid_text(id, 256)
}

pub(crate) fn valid_confidence(c: &str) -> bool {
    matches!(c, "observed" | "inferred" | "unknown")
}

pub(crate) fn valid_file_verb(v: &str) -> bool {
    matches!(
        v,
        REL_CREATES_FILE | REL_USES_SHARED_FILE | REL_MODIFIES_FILE | REL_DELETES_FILE
    )
}

pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub(crate) fn fnv1a_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(bytes))
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn vol_hex(v: u64) -> String {
    format!("{v:016x}")
}

fn fid_hex(f: u128) -> String {
    format!("{f:032x}")
}

pub(crate) fn require_ready_unlocked(core: &mut Core) -> Result<(Anchor, String), ArchiveError> {
    if !matches!(core.storage_state(), StorageState::Ready) {
        return Err(ArchiveError::Unavailable(
            "select a storage directory".into(),
        ));
    }
    match core.protection() {
        Ok(p) if p.locked => return Err(ArchiveError::Locked),
        Err(err) => return Err(ArchiveError::from_io(err)),
        Ok(_) => {}
    }
    let (dir, config) = core.ready_dir().map_err(ArchiveError::from_io)?;
    Ok((dir, config.workspace_id().to_owned()))
}

/// 纯只读读取设备标识；若尚未生成 `device.wsd` 则返回 `Ok(None)`，绝不写盘。
pub(crate) fn peek_device_hex(
    dir: &Anchor,
    user: &str,
    workspace: &str,
) -> Result<Option<String>, ArchiveError> {
    if let Some(header) = vault::peek(dir).map_err(ArchiveError::from_io)? {
        if header.user != user || header.workspace != workspace {
            return Err(ArchiveError::Unavailable(
                "vault identity does not match this workspace".into(),
            ));
        }
        return Ok(Some(hex_bytes(&header.device_id)));
    }
    let path = dir.io_path().join("device.wsd");
    match files::open_existing(&path, false) {
        Ok(mut file) => {
            let mut bytes = [0u8; 16];
            file.read_exact(&mut bytes).map_err(ArchiveError::from_io)?;
            let mut extra = [0u8; 1];
            if file.read(&mut extra).map_err(ArchiveError::from_io)? != 0 {
                return Err(ArchiveError::Unavailable(
                    "device identity has unexpected length".into(),
                ));
            }
            Ok(Some(hex_bytes(&bytes)))
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(ArchiveError::from_io(err)),
    }
}

pub(crate) fn hybrid_exists(dir: &Anchor) -> bool {
    dir.io_path()
        .join("data")
        .join("indexes")
        .join("journal.wsj")
        .exists()
}

#[derive(PartialEq, Eq)]
pub(crate) struct ArchiveScope {
    pub(crate) device: Option<String>,
    pub(crate) user: String,
    pub(crate) workspace: String,
    pub(crate) selected: CollectionScope,
    pub(crate) resolved: CollectionScope,
}

impl ArchiveScope {
    pub(crate) fn load(
        core: &mut Core,
        dir: &Anchor,
        workspace: String,
        ensure_device: bool,
    ) -> Result<Self, ArchiveError> {
        let user = core.current_user().to_owned();
        let device = if ensure_device {
            Some(hex_bytes(&core.device_id().map_err(ArchiveError::from_io)?))
        } else {
            peek_device_hex(dir, &user, &workspace)?
        };
        let selected = core.onboarding().map_err(ArchiveError::from_io)?.scope;
        selected.validate().map_err(ArchiveError::from_io)?;
        let mut resolved = selected.clone();
        resolved.roots = selected
            .roots
            .iter()
            .filter_map(|root| fs::canonicalize(root).ok().map(|p| drive_path(&p)))
            .collect();
        Ok(Self {
            device,
            user,
            workspace,
            selected,
            resolved,
        })
    }

    pub(crate) fn matches_boundary(&self, obj: &ObjectRecord) -> bool {
        let body = &obj.body;
        let user_ok = body
            .get("user")
            .and_then(Value::as_str)
            .is_some_and(|u| u == self.user);
        let ws_ok = body
            .get("workspace")
            .and_then(Value::as_str)
            .is_some_and(|w| w == self.workspace);
        let dev_ok = match (&self.device, body.get("device").and_then(Value::as_str)) {
            (Some(expected), Some(actual)) => expected == actual,
            (None, _) => false,
            (Some(_), None) => false,
        };
        user_ok && ws_ok && dev_ok
    }

    /// 先校验 `selected` 再访问文件系统规范化，绝不越权探测未授权路径。
    pub(crate) fn allows_path(&self, path: &Path, check_extension: bool) -> bool {
        self.recheck_path(&self.selected, path, check_extension)
    }

    // Archive anchors are saved in canonical form after selected-path
    // validation. Rebuild the allowed canonical roots on each scope load
    // (including Windows short-name expansion), then re-resolve the file.
    fn allows_archive_anchor(&self, path: &Path, check_extension: bool) -> bool {
        self.recheck_path(&self.resolved, path, check_extension)
    }

    fn recheck_path(&self, roots: &CollectionScope, path: &Path, check_extension: bool) -> bool {
        let admits = |scope: &CollectionScope, candidate: &Path| {
            if check_extension {
                scope.admits_file(candidate)
            } else {
                scope.admits_directory(candidate)
            }
        };
        if !admits(roots, path) {
            return false;
        }
        match fs::canonicalize(path) {
            Ok(canonical) => admits(&self.resolved, &drive_path(&canonical)),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                for parent in path.ancestors().skip(1) {
                    match fs::canonicalize(parent) {
                        Ok(dir) => return self.resolved.admits_directory(&drive_path(&dir)),
                        Err(error) if error.kind() == ErrorKind::NotFound => continue,
                        Err(_) => return false,
                    }
                }
                false
            }
            Err(_) => false,
        }
    }

    /// 仅在路径通过授权检查后才返回规范路径，用于安全只读打开。
    pub(crate) fn canonical_authorized_path(
        &self,
        path: &Path,
        check_extension: bool,
    ) -> Result<PathBuf, ArchiveError> {
        let admits = |scope: &CollectionScope, candidate: &Path| {
            if check_extension {
                scope.admits_file(candidate)
            } else {
                scope.admits_directory(candidate)
            }
        };
        if !admits(&self.selected, path) {
            return Err(ArchiveError::PermissionDenied(
                "path is outside authorized collection scope".into(),
            ));
        }
        let canonical = match fs::canonicalize(path) {
            Ok(resolved) => drive_path(&resolved),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                // 允许记录尚未落地或已删除的目录前先校验最近存在父目录；但打开真实文件时由调用方区分。
                let mut parent_ok = false;
                for parent in path.ancestors().skip(1) {
                    match fs::canonicalize(parent) {
                        Ok(dir) => {
                            parent_ok = self.resolved.admits_directory(&drive_path(&dir));
                            break;
                        }
                        Err(e) if e.kind() == ErrorKind::NotFound => continue,
                        Err(_) => break,
                    }
                }
                if !parent_ok {
                    return Err(ArchiveError::PermissionDenied(
                        "path parent is outside authorized collection scope".into(),
                    ));
                }
                return Err(ArchiveError::NotFound("authorized path does not exist".into()));
            }
            Err(err) => return Err(ArchiveError::from_io(err)),
        };
        if !admits(&self.resolved, &canonical) {
            return Err(ArchiveError::PermissionDenied(
                "canonical path escapes authorized collection scope".into(),
            ));
        }
        Ok(canonical)
    }

    pub(crate) fn allows_app_archive(&self, obj: &ObjectRecord) -> bool {
        if obj.kind.as_str() != KIND_APP_ARCHIVE || !self.matches_boundary(obj) {
            return false;
        }
        let Some(name) = obj.body.get("name").and_then(Value::as_str) else {
            return false;
        };
        if !self.selected.software.is_empty() && !self.selected.admits_software(name) {
            return false;
        }
        let Some(install_root) = obj.body.get("install_root").and_then(Value::as_str) else {
            return false;
        };
        if !self.allows_archive_anchor(Path::new(install_root), false) {
            return false;
        }
        if let Some(exe) = obj.body.get("exe_path").and_then(Value::as_str)
            && !self.allows_archive_anchor(Path::new(exe), false)
        {
            return false;
        }
        let Some(anchor_path) = obj.body.get("path").and_then(Value::as_str) else {
            return false;
        };
        self.allows_archive_anchor(Path::new(anchor_path), false)
    }

    pub(crate) fn allows_shared_file(&self, obj: &ObjectRecord) -> bool {
        if obj.kind.as_str() != KIND_SHARED_FILE || !self.matches_boundary(obj) {
            return false;
        }
        let Some(path) = obj.body.get("path").and_then(Value::as_str) else {
            return false;
        };
        self.allows_archive_anchor(Path::new(path), true)
    }

    /// 供 `app_archive` 与 `pin_store` 共用的统一对象授权复核；含 `relation-fact` 双端复核与既有对象兼容规则。
    pub(crate) fn allows_object(
        &self,
        obj: &ObjectRecord,
        all_objects: &BTreeMap<String, ObjectRecord>,
    ) -> bool {
        let kind = obj.kind.as_str();
        match kind {
            KIND_APP_ARCHIVE => self.allows_app_archive(obj),
            KIND_APP_SESSION | KIND_APP_SEGMENT => {
                if !self.matches_boundary(obj) {
                    return false;
                }
                let Some(path) = obj.body.get("path").and_then(Value::as_str) else {
                    return false;
                };
                if !self.allows_archive_anchor(Path::new(path), false) {
                    return false;
                }
                let Some(app_id) = obj.body.get("app_id").and_then(Value::as_str) else {
                    return false;
                };
                all_objects
                    .get(app_id)
                    .is_some_and(|app| self.allows_app_archive(app))
            }
            KIND_SHARED_FILE => self.allows_shared_file(obj),
            KIND_RELATION_FACT => {
                if !self.matches_boundary(obj) {
                    return false;
                }
                let Some(path) = obj.body.get("path").and_then(Value::as_str) else {
                    return false;
                };
                if !self.allows_archive_anchor(Path::new(path), true) {
                    return false;
                }
                let (Some(from_id), Some(to_id)) = (
                    obj.body.get("from_id").and_then(Value::as_str),
                    obj.body.get("to_id").and_then(Value::as_str),
                ) else {
                    return false;
                };
                let (Some(from_obj), Some(to_obj)) =
                    (all_objects.get(from_id), all_objects.get(to_id))
                else {
                    return false;
                };
                if from_obj.kind.as_str() == KIND_RELATION_FACT
                    || to_obj.kind.as_str() == KIND_RELATION_FACT
                {
                    return false;
                }
                self.allows_object(from_obj, all_objects) && self.allows_object(to_obj, all_objects)
            }
            _ => self.allows_legacy_object(obj),
        }
    }

    fn allows_legacy_object(&self, obj: &ObjectRecord) -> bool {
        let kind = obj.kind.as_str();
        let text = |key| obj.body.get(key).and_then(Value::as_str);
        if kind == "process" {
            let name = text("name").unwrap_or("");
            let image = text("image").or_else(|| text("path"));
            if !self.selected.admits_process(name, image)
                || !image.is_some_and(|s| self.allows_path(Path::new(s), false))
            {
                return false;
            }
        }
        if matches!(kind, "application" | "software")
            && !self.selected.software.is_empty()
            && !self.selected.admits_software(&object_label(obj))
        {
            return false;
        }
        if matches!(kind, "registry" | "registry-key")
            && !text("subkey")
                .or_else(|| text("key"))
                .is_some_and(|key| self.selected.admits_registry(key, Some(&self.user)))
        {
            return false;
        }
        if matches!(kind, "network" | "network-flow")
            && obj.body.contains_key("interface")
            && !text("interface").is_some_and(|name| self.selected.admits_interface(name))
        {
            return false;
        }
        let Some(value) = obj.body.get("path") else {
            return true;
        };
        let Some(path) = value.as_str().map(Path::new) else {
            return false;
        };
        self.allows_path(path, true)
    }
}

pub(crate) fn object_label(obj: &ObjectRecord) -> String {
    for key in ["name", "display_name", "title", "path"] {
        if let Some(s) = obj.body.get(key).and_then(Value::as_str)
            && !s.is_empty()
        {
            return s.to_owned();
        }
    }
    obj.id.as_str().to_owned()
}

/// 合并 `Hybrid` 已提交对象/关系/事件与 U05-B 同代未提交尾部，按主键严格去重。
pub(crate) struct MergedStore {
    pub(crate) commit: u64,
    pub(crate) pending_included: bool,
    pub(crate) pending_count: u64,
    pub(crate) objects: BTreeMap<String, ObjectRecord>,
    pub(crate) object_status: BTreeMap<String, RecordStatus>,
    pub(crate) relations: BTreeSet<(String, String, String)>,
    pub(crate) relation_status: BTreeMap<(String, String, String), RecordStatus>,
    pub(crate) events: BTreeMap<(String, String, String, u64), Event>,
    pub(crate) event_status: BTreeMap<(String, String, String, u64), RecordStatus>,
}

impl MergedStore {
    /// 加载全部归档相关前缀对象、关系与事件，并与可选 `ArchiveTailView` 合并去重。
    pub(crate) fn load_archive(
        core: &mut Core,
        dir: &Anchor,
        tail: Option<&ArchiveTailView>,
    ) -> Result<Self, ArchiveError> {
        let mut merged = Self::empty();
        if hybrid_exists(dir) {
            let hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
            merged.commit = hybrid.commits();
            let mut reader = hybrid.query_reader();
            for prefix in ["app:", "appsess:", "appseg:", "file:", "relfact:"] {
                let keys: Vec<String> = hybrid
                    .object_keys(prefix)
                    .map_err(ArchiveError::from_io)?
                    .map(str::to_owned)
                    .collect();
                for key in keys {
                    if let Some(obj) = reader.object(&key).map_err(ArchiveError::from_io)? {
                        let status = if obj.kind.as_str() == KIND_APP_SEGMENT
                            && obj.body.get("gap_reason").and_then(Value::as_str).is_some()
                        {
                            RecordStatus::Gap
                        } else {
                            RecordStatus::Saved
                        };
                        merged.objects.insert(key.clone(), obj);
                        merged.object_status.insert(key, status);
                    }
                }
            }
            for id_str in merged.objects.keys() {
                if let Ok(id) = Id::new(id_str.as_str()) {
                    for rel in hybrid
                        .relations_involving(&id)
                        .map_err(ArchiveError::from_io)?
                    {
                        let key = (
                            rel.from.as_str().to_owned(),
                            rel.kind.as_str().to_owned(),
                            rel.to.as_str().to_owned(),
                        );
                        merged.relations.insert(key.clone());
                        merged.relation_status.insert(key, RecordStatus::Saved);
                    }
                }
            }
            let events = hybrid
                .all_events_in_time(i64::MIN, i64::MAX, 4096)
                .map_err(ArchiveError::from_io)?;
            for ev in events {
                let key = event_dedup_key(&ev);
                let status = event_saved_status(&ev);
                merged.events.insert(key.clone(), ev);
                merged.event_status.insert(key, status);
            }
        }
        if let Some(tail) = tail {
            merged.merge_tail(tail);
        }
        Ok(merged)
    }

    /// 加载从任意根对象出发所需的全部对象（含既有 `Hybrid` 对象与归档对象），供 `pin_preview` / `pin_inspect` 使用。
    pub(crate) fn load_for_pin(
        core: &mut Core,
        dir: &Anchor,
        tail: Option<&ArchiveTailView>,
    ) -> Result<Self, ArchiveError> {
        let mut merged = Self::empty();
        if hybrid_exists(dir) {
            let hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
            merged.commit = hybrid.commits();
            let mut reader = hybrid.query_reader();
            let mut bound: Option<String> = None;
            loop {
                let ids: Vec<String> = hybrid
                    .object_ids(bound.as_deref(), false, 1024)
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                if ids.is_empty() {
                    break;
                }
                bound = ids.last().cloned();
                for id_str in &ids {
                    if let Some(obj) = reader.object(id_str).map_err(ArchiveError::from_io)? {
                        let status = if obj.kind.as_str() == KIND_APP_SEGMENT
                            && obj.body.get("gap_reason").and_then(Value::as_str).is_some()
                        {
                            RecordStatus::Gap
                        } else {
                            RecordStatus::Saved
                        };
                        merged.objects.insert(id_str.clone(), obj);
                        merged.object_status.insert(id_str.clone(), status);
                    }
                }
                if ids.len() < 1024 {
                    break;
                }
            }
            for id_str in merged.objects.keys() {
                if let Ok(id) = Id::new(id_str.as_str()) {
                    for rel in hybrid
                        .relations_involving(&id)
                        .map_err(ArchiveError::from_io)?
                    {
                        let key = (
                            rel.from.as_str().to_owned(),
                            rel.kind.as_str().to_owned(),
                            rel.to.as_str().to_owned(),
                        );
                        merged.relations.insert(key.clone());
                        merged.relation_status.insert(key, RecordStatus::Saved);
                    }
                }
            }
            let events = hybrid
                .all_events_in_time(i64::MIN, i64::MAX, 4096)
                .map_err(ArchiveError::from_io)?;
            for ev in events {
                let key = event_dedup_key(&ev);
                let status = event_saved_status(&ev);
                merged.events.insert(key.clone(), ev);
                merged.event_status.insert(key, status);
            }
        }
        if let Some(tail) = tail {
            merged.merge_tail(tail);
        }
        Ok(merged)
    }

    fn empty() -> Self {
        Self {
            commit: 0,
            pending_included: false,
            pending_count: 0,
            objects: BTreeMap::new(),
            object_status: BTreeMap::new(),
            relations: BTreeSet::new(),
            relation_status: BTreeMap::new(),
            events: BTreeMap::new(),
            event_status: BTreeMap::new(),
        }
    }

    fn merge_tail(&mut self, tail: &ArchiveTailView) {
        let same_gen = tail.base_commit == self.commit;
        for obj in &tail.objects {
            let id = obj.id.as_str().to_owned();
            if let Some(existing) = self.objects.get(&id) {
                // 已提交且内容一致，跨提交去重不重算。
                if existing == obj || !same_gen {
                    continue;
                }
            } else if !same_gen {
                // 非同代尾部若已提交则跳过，仅在同代合并未提交尾部。
                continue;
            }
            self.objects.insert(id.clone(), obj.clone());
            self.object_status.insert(id, RecordStatus::Pending);
            self.pending_included = true;
            self.pending_count = safe_add(self.pending_count, 1);
        }
        for rel in &tail.relations {
            let key = (
                rel.from.as_str().to_owned(),
                rel.kind.as_str().to_owned(),
                rel.to.as_str().to_owned(),
            );
            if self.relations.contains(&key) || !same_gen {
                continue;
            }
            self.relations.insert(key.clone());
            self.relation_status.insert(key, RecordStatus::Pending);
            self.pending_included = true;
            self.pending_count = safe_add(self.pending_count, 1);
        }
        for ev in &tail.events {
            let key = event_dedup_key(ev);
            if self.events.contains_key(&key) || !same_gen {
                continue;
            }
            self.events.insert(key.clone(), ev.clone());
            self.event_status.insert(key, RecordStatus::Pending);
            self.pending_included = true;
            self.pending_count = safe_add(self.pending_count, 1);
        }
    }
}

pub(crate) fn event_dedup_key(ev: &Event) -> (String, String, String, u64) {
    (
        ev.source.device.as_str().to_owned(),
        ev.source.provider.as_str().to_owned(),
        ev.source.epoch.as_str().to_owned(),
        ev.sequence.get(),
    )
}

pub(crate) fn event_key_string(ev: &Event) -> String {
    format!(
        "{}:{}:{}:{}",
        ev.source.device.as_str(),
        ev.source.provider.as_str(),
        ev.source.epoch.as_str(),
        ev.sequence.get()
    )
}

fn event_saved_status(ev: &Event) -> RecordStatus {
    match &ev.record {
        Record::Gap { .. } => RecordStatus::Gap,
        Record::Observation {
            completeness: Completeness::Partial { .. },
            ..
        } => RecordStatus::Gap,
        Record::Observation { .. } => RecordStatus::Saved,
    }
}

fn event_subject_id(ev: &Event) -> Option<&str> {
    match &ev.record {
        Record::Observation {
            subject: Some(reference),
            ..
        } => Some(reference.id.as_str()),
        _ => None,
    }
}

fn body_str<'a>(obj: &'a ObjectRecord, key: &str) -> Option<&'a str> {
    obj.body.get(key).and_then(Value::as_str)
}

fn body_u64(obj: &ObjectRecord, key: &str) -> u64 {
    obj.body.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn body_i64(obj: &ObjectRecord, key: &str) -> Option<i64> {
    obj.body
        .get(key)
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<i64>().ok())
}

fn body_bool(obj: &ObjectRecord, key: &str) -> bool {
    obj.body.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn body_string_vec(obj: &ObjectRecord, key: &str) -> Vec<String> {
    obj.body
        .get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_versions(obj: &ObjectRecord) -> Vec<AppVersionRecord> {
    obj.body
        .get("versions")
        .and_then(|v| serde_json::from_value::<Vec<AppVersionRecord>>(v.clone()).ok())
        .unwrap_or_default()
}

struct AuthorizedFileProbe {
    canonical_path: PathBuf,
    volume_serial: u64,
    file_id_128: u128,
    nlink: u64,
    logical_bytes: u64,
}

/// 严格先校验 `ArchiveScope`，通过后才以只读模式打开文件并调用 `crate::file_identity(&file)`。
fn probe_authorized_file(
    scope: &ArchiveScope,
    path: &Path,
    check_extension: bool,
    override_identity: Option<(u64, u128)>,
) -> Result<AuthorizedFileProbe, ArchiveError> {
    let canonical = scope.canonical_authorized_path(path, check_extension)?;
    let file = File::open(&canonical).map_err(ArchiveError::from_io)?;
    let meta = file.metadata().map_err(ArchiveError::from_io)?;
    if !meta.is_file() {
        return Err(ArchiveError::InvalidInput(
            "expected a regular file within authorized scope".into(),
        ));
    }
    let ((real_vol, real_fid), nlink) = file_identity(&file).map_err(ArchiveError::from_io)?;
    let (volume_serial, file_id_128) = override_identity.unwrap_or((real_vol, real_fid));
    Ok(AuthorizedFileProbe {
        canonical_path: canonical,
        volume_serial,
        file_id_128,
        nlink,
        logical_bytes: safe_u64(meta.len()),
    })
}

fn combine_status(current: RecordStatus, next: RecordStatus) -> RecordStatus {
    match (current, next) {
        (RecordStatus::Pending, _) | (_, RecordStatus::Pending) => RecordStatus::Pending,
        (RecordStatus::Gap, _) | (_, RecordStatus::Gap) => RecordStatus::Gap,
        _ => RecordStatus::Saved,
    }
}

// ---------------------------------------------------------------------------
// 写入归档事实（复用既有 Hybrid，零改格式，防误合并）
// ---------------------------------------------------------------------------

pub(crate) fn record_app_archive(
    core: &mut Core,
    input: &AppArchiveInput,
) -> Result<String, ArchiveError> {
    if !valid_text(&input.name, 128) || input.name.trim().is_empty() {
        return Err(ArchiveError::InvalidInput("invalid application name".into()));
    }
    if !valid_text(&input.source, 64) || input.source.trim().is_empty() {
        return Err(ArchiveError::InvalidInput("invalid source".into()));
    }
    if !valid_text(&input.evidence, 256) {
        return Err(ArchiveError::InvalidInput("invalid evidence".into()));
    }
    if input.exclusive_bytes > MAX_SAFE_INTEGER {
        return Err(ArchiveError::InvalidInput(
            "exclusive_bytes exceeds safe integer limit".into(),
        ));
    }
    if let Some(pkg) = &input.package_id
        && (!valid_text(pkg, 160) || pkg.trim().is_empty())
    {
        return Err(ArchiveError::InvalidInput("invalid package_id".into()));
    }
    if let Some(ver) = &input.version
        && (!valid_text(ver, 64) || ver.trim().is_empty())
    {
        return Err(ArchiveError::InvalidInput("invalid version".into()));
    }
    if let Some(ov) = &input.identity_confidence_override
        && !valid_confidence(ov)
    {
        return Err(ArchiveError::InvalidInput(
            "invalid identity_confidence".into(),
        ));
    }

    let (dir, workspace) = require_ready_unlocked(core)?;
    let scope = ArchiveScope::load(core, &dir, workspace, true)?;
    let device = scope
        .device
        .as_deref()
        .ok_or_else(|| ArchiveError::Unavailable("device identity unavailable".into()))?;

    if !scope.selected.software.is_empty() && !scope.selected.admits_software(&input.name) {
        return Err(ArchiveError::PermissionDenied(
            "application name is outside authorized software scope".into(),
        ));
    }

    let canonical_root = match scope.canonical_authorized_path(&input.install_root, false) {
        Ok(p) => p,
        Err(ArchiveError::NotFound(_)) => input.install_root.clone(),
        Err(e) => return Err(e),
    };
    let root_str = canonical_root.to_string_lossy().into_owned();

    let mut exe_str: Option<String> = None;
    let mut vol_str: Option<String> = None;
    let mut fid_str: Option<String> = None;

    if let Some(exe) = &input.exe_path {
        match probe_authorized_file(&scope, exe, false, None) {
            Ok(probe) => {
                exe_str = Some(probe.canonical_path.to_string_lossy().into_owned());
                vol_str = Some(vol_hex(probe.volume_serial));
                fid_str = Some(fid_hex(probe.file_id_128));
            }
            Err(ArchiveError::NotFound(_)) => {
                exe_str = Some(exe.to_string_lossy().into_owned());
            }
            Err(e) => return Err(e),
        }
    }

    let computed_install_instance = input.install_instance_id.clone().or_else(|| {
        match (&vol_str, &fid_str) {
            (Some(v), Some(f)) => Some(format!("{root_str}|{v}:{f}")),
            _ => None,
        }
    });

    // 严格按优先级构造身份主键：package_id > install_instance_id > inferred/unknown，绝不误合并。
    let (key_material, default_confidence) = if let Some(pkg) = &input.package_id {
        (
            format!("pkg|{device}|{}|{}|{pkg}", scope.user, scope.workspace),
            "observed",
        )
    } else if let Some(inst) = &computed_install_instance {
        (
            format!("inst|{device}|{}|{}|{inst}", scope.user, scope.workspace),
            "observed",
        )
    } else {
        let disambig = input.disambiguator.as_deref().unwrap_or("");
        let path_part = exe_str.as_deref().unwrap_or(&root_str);
        let conf = if input.evidence.trim().is_empty() {
            "unknown"
        } else {
            "inferred"
        };
        (
            format!(
                "weak|{device}|{}|{}|{}|{path_part}|{disambig}",
                scope.user, scope.workspace, input.name
            ),
            conf,
        )
    };

    let identity_confidence = input
        .identity_confidence_override
        .as_deref()
        .unwrap_or(default_confidence);
    let app_id = format!("app:{}", fnv1a_hex(key_material.as_bytes()));
    let obj_id = Id::new(&app_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let kind_id = Id::new(KIND_APP_ARCHIVE).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;

    let mut hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
    let existing = hybrid.get_object(&obj_id).map_err(ArchiveError::from_io)?;

    let mut versions = existing.as_ref().map(parse_versions).unwrap_or_default();
    let mut first_seen = existing
        .as_ref()
        .and_then(|o| body_i64(o, "first_seen_ns"))
        .unwrap_or(input.observed_at_ns);
    let mut last_seen = existing
        .as_ref()
        .and_then(|o| body_i64(o, "last_seen_ns"))
        .unwrap_or(input.observed_at_ns);
    if input.observed_at_ns < first_seen {
        first_seen = input.observed_at_ns;
    }
    if input.observed_at_ns > last_seen {
        last_seen = input.observed_at_ns;
    }

    if let Some(ver) = &input.version {
        if let Some(entry) = versions.iter_mut().find(|item| item.version == *ver) {
            let prev_first = entry
                .first_seen_ns
                .parse::<i64>()
                .unwrap_or(input.observed_at_ns);
            let prev_last = entry
                .last_seen_ns
                .parse::<i64>()
                .unwrap_or(input.observed_at_ns);
            if input.observed_at_ns < prev_first {
                entry.first_seen_ns = input.observed_at_ns.to_string();
            }
            if input.observed_at_ns > prev_last {
                entry.last_seen_ns = input.observed_at_ns.to_string();
            }
        } else {
            versions.push(AppVersionRecord {
                version: ver.clone(),
                first_seen_ns: input.observed_at_ns.to_string(),
                last_seen_ns: input.observed_at_ns.to_string(),
                evidence: input.evidence.clone(),
            });
        }
    }

    let anchor_path = exe_str.as_deref().unwrap_or(&root_str);
    let mut body = Map::new();
    body.insert("device".into(), json!(device));
    body.insert("user".into(), json!(scope.user));
    body.insert("workspace".into(), json!(scope.workspace));
    body.insert("name".into(), json!(input.name));
    body.insert("install_root".into(), json!(root_str));
    body.insert("path".into(), json!(anchor_path));
    if let Some(exe) = &exe_str {
        body.insert("exe_path".into(), json!(exe));
    }
    if let Some(pkg) = &input.package_id {
        body.insert("package_id".into(), json!(pkg));
    }
    if let Some(inst) = &computed_install_instance {
        body.insert("install_instance_id".into(), json!(inst));
    }
    if let Some(v) = &vol_str {
        body.insert("volume_serial".into(), json!(v));
    }
    if let Some(f) = &fid_str {
        body.insert("file_id_128".into(), json!(f));
    }
    body.insert("identity_confidence".into(), json!(identity_confidence));
    body.insert("confidence".into(), json!(identity_confidence));
    body.insert("source".into(), json!(input.source));
    body.insert("evidence".into(), json!(input.evidence));
    body.insert(
        "versions".into(),
        serde_json::to_value(&versions).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
    );
    body.insert("exclusive_bytes".into(), json!(safe_u64(input.exclusive_bytes)));
    body.insert("first_seen_ns".into(), json!(first_seen.to_string()));
    body.insert("last_seen_ns".into(), json!(last_seen.to_string()));

    let mut batch = Batch::new();
    batch
        .put_object(ObjectRecord {
            id: obj_id,
            kind: kind_id,
            body,
        })
        .map_err(ArchiveError::from_io)?;
    core.commit_hybrid(&mut hybrid, batch)
        .map_err(ArchiveError::from_io)?;
    Ok(app_id)
}

pub(crate) fn record_app_session(
    core: &mut Core,
    input: &AppSessionInput,
) -> Result<String, ArchiveError> {
    if !valid_id(&input.app_id) || !valid_text(&input.boot_id, 128) || input.boot_id.trim().is_empty()
    {
        return Err(ArchiveError::InvalidInput("invalid app_id or boot_id".into()));
    }
    if !valid_text(&input.source, 64) || !valid_text(&input.evidence, 256) {
        return Err(ArchiveError::InvalidInput("invalid source or evidence".into()));
    }
    if let Some(end) = input.ended_unix_ns
        && end < input.started_unix_ns
    {
        return Err(ArchiveError::InvalidInput(
            "ended_unix_ns cannot precede started_unix_ns".into(),
        ));
    }
    if input.monotonic_duration_ms > MAX_SAFE_INTEGER {
        return Err(ArchiveError::InvalidInput(
            "monotonic_duration_ms exceeds safe integer limit".into(),
        ));
    }
    if let Some(c) = &input.attribution_confidence
        && !valid_confidence(c)
    {
        return Err(ArchiveError::InvalidInput(
            "invalid attribution_confidence".into(),
        ));
    }

    let (dir, workspace) = require_ready_unlocked(core)?;
    let scope = ArchiveScope::load(core, &dir, workspace, true)?;
    let device = scope
        .device
        .as_deref()
        .ok_or_else(|| ArchiveError::Unavailable("device identity unavailable".into()))?;

    let mut hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
    let app_obj_id = Id::new(&input.app_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let app_obj = hybrid
        .get_object(&app_obj_id)
        .map_err(ArchiveError::from_io)?
        .ok_or_else(|| ArchiveError::NotFound("app archive not found".into()))?;
    if !scope.allows_app_archive(&app_obj) {
        return Err(ArchiveError::PermissionDenied(
            "app archive is outside authorized scope".into(),
        ));
    }
    let anchor_path = body_str(&app_obj, "path")
        .ok_or_else(|| ArchiveError::InvalidInput("app archive missing path anchor".into()))?
        .to_owned();

    // 强制以 (boot_id, pid, started_unix_ns) 为唯一进程实例键，PID 复用必开新会话。
    let sess_key = format!(
        "sess|{device}|{}|{}|{}|{}|{}|{}",
        scope.user, scope.workspace, input.app_id, input.boot_id, input.pid, input.started_unix_ns
    );
    let session_id = format!("appsess:{}", fnv1a_hex(sess_key.as_bytes()));
    let sess_obj_id = Id::new(&session_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;

    // 子进程归属仅在父会话 (boot_id, pid, started_unix_ns) 实证匹配时建立 spawned_child。
    let mut matched_parent_id: Option<String> = None;
    let mut computed_confidence = if input.evidence.trim().is_empty() {
        "unknown"
    } else {
        "observed"
    };
    if let Some(parent) = &input.parent {
        let keys: Vec<String> = hybrid
            .object_keys("appsess:")
            .map_err(ArchiveError::from_io)?
            .map(str::to_owned)
            .collect();
        let mut reader = hybrid.query_reader();
        for key in keys {
            if let Some(candidate) = reader.object(&key).map_err(ArchiveError::from_io)?
                && scope.matches_boundary(&candidate)
                && body_str(&candidate, "boot_id") == Some(parent.boot_id.as_str())
                && candidate.body.get("pid").and_then(Value::as_u64) == Some(u64::from(parent.pid))
                && body_i64(&candidate, "started_unix_ns") == Some(parent.started_unix_ns)
            {
                matched_parent_id = Some(key);
                break;
            }
        }
        if matched_parent_id.is_some() {
            computed_confidence = "observed";
        } else {
            computed_confidence = if input.evidence.trim().is_empty() {
                "unknown"
            } else {
                "inferred"
            };
        }
    }
    let attribution_confidence = input
        .attribution_confidence
        .as_deref()
        .unwrap_or(computed_confidence);

    let mut body = Map::new();
    body.insert("device".into(), json!(device));
    body.insert("user".into(), json!(scope.user));
    body.insert("workspace".into(), json!(scope.workspace));
    body.insert("app_id".into(), json!(input.app_id));
    body.insert("path".into(), json!(anchor_path));
    body.insert("boot_id".into(), json!(input.boot_id));
    body.insert("pid".into(), json!(input.pid));
    body.insert("started_unix_ns".into(), json!(input.started_unix_ns.to_string()));
    if let Some(end) = input.ended_unix_ns {
        body.insert("ended_unix_ns".into(), json!(end.to_string()));
    }
    body.insert(
        "monotonic_duration_ms".into(),
        json!(safe_u64(input.monotonic_duration_ms)),
    );
    body.insert("sealed".into(), json!(input.sealed));
    if let Some(parent_id) = &matched_parent_id {
        body.insert("parent_session_id".into(), json!(parent_id));
    }
    body.insert("attribution_confidence".into(), json!(attribution_confidence));
    body.insert("confidence".into(), json!(attribution_confidence));
    body.insert("source".into(), json!(input.source));
    body.insert("evidence".into(), json!(input.evidence));

    let mut batch = Batch::new();
    batch
        .put_object(ObjectRecord {
            id: sess_obj_id.clone(),
            kind: Id::new(KIND_APP_SESSION).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            body,
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_relation(Relation {
            from: app_obj_id,
            kind: Id::new(REL_HAS_SESSION).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            to: sess_obj_id.clone(),
        })
        .map_err(ArchiveError::from_io)?;
    if let Some(parent_id) = &matched_parent_id {
        batch
            .put_relation(Relation {
                from: Id::new(parent_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
                kind: Id::new(REL_SPAWNED_CHILD)
                    .map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
                to: sess_obj_id,
            })
            .map_err(ArchiveError::from_io)?;
    }
    core.commit_hybrid(&mut hybrid, batch)
        .map_err(ArchiveError::from_io)?;
    Ok(session_id)
}

pub(crate) fn append_app_segment(
    core: &mut Core,
    input: &AppSegmentInput,
) -> Result<String, ArchiveError> {
    if !valid_id(&input.app_id) || !valid_id(&input.session_id) {
        return Err(ArchiveError::InvalidInput(
            "invalid app_id or session_id".into(),
        ));
    }
    if input.window_start_ns > input.window_end_ns {
        return Err(ArchiveError::InvalidInput(
            "segment window_start_ns exceeds window_end_ns".into(),
        ));
    }
    if !matches!(input.outcome.as_str(), "normal" | "error") {
        return Err(ArchiveError::InvalidInput(
            "segment outcome must be normal or error".into(),
        ));
    }
    if !valid_text(&input.action_category, 64)
        || input.action_category.trim().is_empty()
        || !valid_text(&input.policy_version, 32)
        || !valid_text(&input.source, 64)
        || !valid_text(&input.evidence, 256)
        || !valid_confidence(&input.confidence)
    {
        return Err(ArchiveError::InvalidInput("invalid segment metadata".into()));
    }
    if input.monotonic_duration_ms > MAX_SAFE_INTEGER
        || input.count > MAX_SAFE_INTEGER
        || input.read_bytes > MAX_SAFE_INTEGER
        || input.write_bytes > MAX_SAFE_INTEGER
        || input.overflow_ref_count > MAX_SAFE_INTEGER
    {
        return Err(ArchiveError::InvalidInput(
            "segment counter exceeds safe integer limit".into(),
        ));
    }
    if input.is_amendment && input.amendment_of.as_deref().is_none_or(|s| !valid_id(s)) {
        return Err(ArchiveError::InvalidInput(
            "amendment segment must specify valid amendment_of".into(),
        ));
    }

    let (dir, workspace) = require_ready_unlocked(core)?;
    let scope = ArchiveScope::load(core, &dir, workspace, true)?;
    let device = scope
        .device
        .as_deref()
        .ok_or_else(|| ArchiveError::Unavailable("device identity unavailable".into()))?;

    let mut hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
    let app_obj_id = Id::new(&input.app_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let sess_obj_id =
        Id::new(&input.session_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let app_obj = hybrid
        .get_object(&app_obj_id)
        .map_err(ArchiveError::from_io)?
        .ok_or_else(|| ArchiveError::NotFound("app archive not found".into()))?;
    if !scope.allows_app_archive(&app_obj) {
        return Err(ArchiveError::PermissionDenied(
            "app archive is outside authorized scope".into(),
        ));
    }
    let sess_obj = hybrid
        .get_object(&sess_obj_id)
        .map_err(ArchiveError::from_io)?
        .ok_or_else(|| ArchiveError::NotFound("app session not found".into()))?;
    if !scope.matches_boundary(&sess_obj)
        || body_str(&sess_obj, "app_id") != Some(input.app_id.as_str())
    {
        return Err(ArchiveError::PermissionDenied(
            "session does not belong to app archive".into(),
        ));
    }
    if let Some(prior_id) = &input.amendment_of {
        let prior_obj_id =
            Id::new(prior_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
        let prior_obj = hybrid
            .get_object(&prior_obj_id)
            .map_err(ArchiveError::from_io)?
            .ok_or_else(|| ArchiveError::NotFound("amended segment not found".into()))?;
        if prior_obj.kind.as_str() != KIND_APP_SEGMENT
            || !scope.matches_boundary(&prior_obj)
            || body_str(&prior_obj, "session_id") != Some(input.session_id.as_str())
        {
            return Err(ArchiveError::InvalidInput(
                "amendment_of does not reference a segment of this session".into(),
            ));
        }
    }

    let sess_suffix = input
        .session_id
        .strip_prefix("appsess:")
        .unwrap_or(&input.session_id);
    let seg_id = format!("appseg:{sess_suffix}:{}:{}", input.window_start_ns, input.seq);
    let seg_obj_id = Id::new(&seg_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;

    // 禁止覆写已存在的旧段；迟到修正必须以新 seq 追加 is_amendment = true 段。
    if hybrid
        .get_object(&seg_obj_id)
        .map_err(ArchiveError::from_io)?
        .is_some()
    {
        return Err(ArchiveError::InvalidInput(
            "segment already exists; append a new amendment segment instead".into(),
        ));
    }

    let anchor_path = body_str(&app_obj, "path")
        .ok_or_else(|| ArchiveError::InvalidInput("app archive missing path anchor".into()))?
        .to_owned();

    let kept_refs: Vec<String> = input
        .key_fact_refs
        .iter()
        .take(MAX_KEY_FACT_REFS)
        .cloned()
        .collect();
    let extra_refs = input.key_fact_refs.len().saturating_sub(MAX_KEY_FACT_REFS) as u64;
    let total_overflow = safe_add(input.overflow_ref_count, extra_refs);

    let mut body = Map::new();
    body.insert("device".into(), json!(device));
    body.insert("user".into(), json!(scope.user));
    body.insert("workspace".into(), json!(scope.workspace));
    body.insert("app_id".into(), json!(input.app_id));
    body.insert("session_id".into(), json!(input.session_id));
    body.insert("path".into(), json!(anchor_path));
    body.insert("window_start_ns".into(), json!(input.window_start_ns.to_string()));
    body.insert("window_end_ns".into(), json!(input.window_end_ns.to_string()));
    body.insert(
        "monotonic_duration_ms".into(),
        json!(safe_u64(input.monotonic_duration_ms)),
    );
    body.insert("action_category".into(), json!(input.action_category));
    body.insert("count".into(), json!(safe_u64(input.count)));
    body.insert("read_bytes".into(), json!(safe_u64(input.read_bytes)));
    body.insert("write_bytes".into(), json!(safe_u64(input.write_bytes)));
    body.insert("outcome".into(), json!(input.outcome));
    if let Some(peak) = &input.peak_or_delta
        && !peak.is_empty()
    {
        body.insert("peak_or_delta".into(), json!(peak));
    }
    if !kept_refs.is_empty() {
        body.insert("key_fact_refs".into(), json!(kept_refs));
    }
    body.insert("overflow_ref_count".into(), json!(total_overflow));
    body.insert("is_amendment".into(), json!(input.is_amendment));
    if let Some(prior) = &input.amendment_of {
        body.insert("amendment_of".into(), json!(prior));
    }
    body.insert("policy_version".into(), json!(input.policy_version));
    if let Some(prec) = input.precision_ns {
        body.insert("precision_ns".into(), json!(prec.to_string()));
    }
    if let Some(gap) = &input.gap_reason
        && !gap.is_empty()
    {
        body.insert("gap_reason".into(), json!(gap));
    }
    body.insert("source".into(), json!(input.source));
    body.insert("confidence".into(), json!(input.confidence));
    body.insert("evidence".into(), json!(input.evidence));

    let mut batch = Batch::new();
    batch
        .put_object(ObjectRecord {
            id: seg_obj_id.clone(),
            kind: Id::new(KIND_APP_SEGMENT).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            body,
        })
        .map_err(ArchiveError::from_io)?;
    let has_seg = Id::new(REL_HAS_SEGMENT).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    batch
        .put_relation(Relation {
            from: app_obj_id,
            kind: has_seg.clone(),
            to: seg_obj_id.clone(),
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_relation(Relation {
            from: sess_obj_id,
            kind: has_seg,
            to: seg_obj_id,
        })
        .map_err(ArchiveError::from_io)?;

    // 更新所属应用的 last_seen_ns / first_seen_ns 时间窗范围，保持原对象其他属性不变。
    let mut updated_app = app_obj;
    let cur_first = body_i64(&updated_app, "first_seen_ns").unwrap_or(input.window_start_ns);
    let cur_last = body_i64(&updated_app, "last_seen_ns").unwrap_or(input.window_end_ns);
    if input.window_start_ns < cur_first {
        updated_app
            .body
            .insert("first_seen_ns".into(), json!(input.window_start_ns.to_string()));
    }
    if input.window_end_ns > cur_last {
        updated_app
            .body
            .insert("last_seen_ns".into(), json!(input.window_end_ns.to_string()));
    }
    batch.put_object(updated_app).map_err(ArchiveError::from_io)?;

    core.commit_hybrid(&mut hybrid, batch)
        .map_err(ArchiveError::from_io)?;
    Ok(seg_id)
}

/// 记录应用与共享文件（如共享 DLL）之间的有向带元关系：
/// - 同一物理文件 `(volume_serial, file_id_128, lifecycle_gen)` 只存 1 份 `shared-file` 对象版本；
/// - 每次同路径重建或同 `file_id` 复用且旧版本已 `deleted` 时自动递增 `lifecycle_gen`；
/// - 为不同应用和不同动作动词分别写入独立拓扑 `Relation` 与 `relation-fact`。
pub(crate) fn record_shared_file_relation(
    core: &mut Core,
    input: &SharedFileRelationInput,
) -> Result<(String, String), ArchiveError> {
    if !valid_id(&input.app_id)
        || !valid_file_verb(&input.verb)
        || !valid_text(&input.source, 64)
        || !valid_text(&input.evidence, 256)
        || !valid_confidence(&input.confidence)
    {
        return Err(ArchiveError::InvalidInput(
            "invalid shared file relation input".into(),
        ));
    }
    if input.action_count == 0 || input.action_count > MAX_SAFE_INTEGER {
        return Err(ArchiveError::InvalidInput(
            "action_count must be between 1 and MAX_SAFE_INTEGER".into(),
        ));
    }
    if let Some(actual) = input.actual_bytes
        && actual > MAX_SAFE_INTEGER
    {
        return Err(ArchiveError::InvalidInput(
            "actual_bytes exceeds safe integer limit".into(),
        ));
    }

    let (dir, workspace) = require_ready_unlocked(core)?;
    let scope = ArchiveScope::load(core, &dir, workspace, true)?;
    let device = scope
        .device
        .as_deref()
        .ok_or_else(|| ArchiveError::Unavailable("device identity unavailable".into()))?;

    // 先校验目标文件授权，再以只读句柄读取真实 `(volume_serial, file_id_128, nlink)`。
    let probe = probe_authorized_file(&scope, &input.file_path, true, input.override_identity)?;

    let mut hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
    let app_obj_id = Id::new(&input.app_id).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let app_obj = hybrid
        .get_object(&app_obj_id)
        .map_err(ArchiveError::from_io)?
        .ok_or_else(|| ArchiveError::NotFound("app archive not found".into()))?;
    if !scope.allows_app_archive(&app_obj) {
        return Err(ArchiveError::PermissionDenied(
            "app archive is outside authorized scope".into(),
        ));
    }

    let v_hex = vol_hex(probe.volume_serial);
    let f_hex = fid_hex(probe.file_id_128);
    let id_prefix = format!("file:{v_hex}:{f_hex}:");

    // 检查同一 `(volume_serial, file_id_128)` 已有代次，防止与已删除旧版本误合并。
    let existing_keys: Vec<String> = hybrid
        .object_keys(&id_prefix)
        .map_err(ArchiveError::from_io)?
        .map(str::to_owned)
        .collect();
    let mut reader = hybrid.query_reader();
    let mut latest_existing: Option<(u32, ObjectRecord)> = None;
    for key in existing_keys {
        if let Some(obj) = reader.object(&key).map_err(ArchiveError::from_io)?
            && scope.matches_boundary(&obj)
        {
            let gen_num = obj
                .body
                .get("lifecycle_gen")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0);
            if latest_existing
                .as_ref()
                .is_none_or(|(best_gen, _)| gen_num >= *best_gen)
            {
                latest_existing = Some((gen_num, obj));
            }
        }
    }
    drop(reader);

    let (lifecycle_gen, existing_file_obj) = match latest_existing {
        Some((gen_num, obj)) if body_str(&obj, "file_state") == Some("deleted") => {
            (gen_num.saturating_add(1), None)
        }
        Some((gen_num, obj)) => (gen_num, Some(obj)),
        None => (0, None),
    };

    let file_obj_id_str = format!("file:{v_hex}:{f_hex}:{lifecycle_gen}");
    let file_obj_id =
        Id::new(&file_obj_id_str).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;

    let incoming_path = probe.canonical_path.to_string_lossy().into_owned();
    let (primary_path, mut aliases, prev_actual, prev_hint) = if let Some(prev) = existing_file_obj
    {
        let p = body_str(&prev, "path")
            .map(str::to_owned)
            .unwrap_or_else(|| incoming_path.clone());
        let mut a = body_string_vec(&prev, "path_aliases");
        if incoming_path != p && !a.iter().any(|x| x == &incoming_path) && a.len() < MAX_PATH_ALIASES
        {
            a.push(incoming_path.clone());
        }
        let act = prev.body.get("actual_bytes").and_then(Value::as_u64);
        let hint = body_str(&prev, "runtime_hint").map(str::to_owned);
        (p, a, act, hint)
    } else {
        (incoming_path.clone(), Vec::new(), None, None)
    };
    aliases.sort();
    aliases.dedup();

    let mut file_body = Map::new();
    file_body.insert("device".into(), json!(device));
    file_body.insert("user".into(), json!(scope.user));
    file_body.insert("workspace".into(), json!(scope.workspace));
    file_body.insert("path".into(), json!(primary_path));
    file_body.insert("path_aliases".into(), json!(aliases));
    file_body.insert("volume_serial".into(), json!(v_hex));
    file_body.insert("file_id_128".into(), json!(f_hex));
    file_body.insert("lifecycle_gen".into(), json!(lifecycle_gen));
    file_body.insert("logical_bytes".into(), json!(probe.logical_bytes));
    if let Some(actual) = input.actual_bytes.or(prev_actual) {
        file_body.insert("actual_bytes".into(), json!(safe_u64(actual)));
    }
    file_body.insert("file_state".into(), json!("present"));
    if let Some(hint) = input.runtime_hint.as_ref().or(prev_hint.as_ref()) {
        file_body.insert("runtime_hint".into(), json!(hint));
    }
    file_body.insert("nlink".into(), json!(safe_u64(probe.nlink)));
    file_body.insert("source".into(), json!(input.source));
    file_body.insert("confidence".into(), json!(input.confidence));
    file_body.insert("evidence".into(), json!(input.evidence));

    // 为 (from_id, verb, to_id) 生成独立 relation-fact，同端点不同动词绝不混淆。
    let rf_key = format!(
        "relfact|{device}|{}|{}|{}|{}|{file_obj_id_str}",
        scope.user, scope.workspace, input.app_id, input.verb
    );
    let rel_fact_id_str = format!("relfact:{}", fnv1a_hex(rf_key.as_bytes()));
    let rel_fact_id =
        Id::new(&rel_fact_id_str).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;

    let existing_rf = hybrid
        .get_object(&rel_fact_id)
        .map_err(ArchiveError::from_io)?;
    let first_seen = existing_rf
        .as_ref()
        .and_then(|o| body_i64(o, "first_seen_ns"))
        .map(|prev| prev.min(input.observed_at_ns))
        .unwrap_or(input.observed_at_ns);
    let last_seen = existing_rf
        .as_ref()
        .and_then(|o| body_i64(o, "last_seen_ns"))
        .map(|prev| prev.max(input.observed_at_ns))
        .unwrap_or(input.observed_at_ns);
    let total_count = existing_rf
        .as_ref()
        .map(|o| safe_add(body_u64(o, "action_count"), input.action_count))
        .unwrap_or_else(|| safe_u64(input.action_count));

    let mut rf_body = Map::new();
    rf_body.insert("device".into(), json!(device));
    rf_body.insert("user".into(), json!(scope.user));
    rf_body.insert("workspace".into(), json!(scope.workspace));
    rf_body.insert("from_id".into(), json!(input.app_id));
    rf_body.insert("to_id".into(), json!(file_obj_id_str));
    rf_body.insert("path".into(), json!(primary_path));
    rf_body.insert("verb".into(), json!(input.verb));
    rf_body.insert("source".into(), json!(input.source));
    rf_body.insert("first_seen_ns".into(), json!(first_seen.to_string()));
    rf_body.insert("last_seen_ns".into(), json!(last_seen.to_string()));
    rf_body.insert("action_count".into(), json!(total_count));
    rf_body.insert("state".into(), json!("active"));
    rf_body.insert("confidence".into(), json!(input.confidence));
    rf_body.insert("evidence".into(), json!(input.evidence));

    let mut batch = Batch::new();
    batch
        .put_object(ObjectRecord {
            id: file_obj_id.clone(),
            kind: Id::new(KIND_SHARED_FILE).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            body: file_body,
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_object(ObjectRecord {
            id: rel_fact_id.clone(),
            kind: Id::new(KIND_RELATION_FACT)
                .map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            body: rf_body,
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_relation(Relation {
            from: app_obj_id.clone(),
            kind: Id::new(&input.verb).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            to: file_obj_id.clone(),
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_relation(Relation {
            from: app_obj_id,
            kind: Id::new(REL_EVIDENCE).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            to: rel_fact_id.clone(),
        })
        .map_err(ArchiveError::from_io)?;
    batch
        .put_relation(Relation {
            from: rel_fact_id,
            kind: Id::new(REL_TARGET).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?,
            to: file_obj_id,
        })
        .map_err(ArchiveError::from_io)?;

    core.commit_hybrid(&mut hybrid, batch)
        .map_err(ArchiveError::from_io)?;
    Ok((file_obj_id_str, rel_fact_id_str))
}

/// 标记共享文件已删除：仅更新 `shared-file.file_state = "deleted"` 与全部关联 `relation-fact.state = "stale_deleted"`，
/// 绝不删除任何历史对象或关系，保留正反查失效历史引用。
pub(crate) fn mark_shared_file_deleted(
    core: &mut Core,
    file_obj_id_str: &str,
    deleted_at_ns: i64,
) -> Result<(), ArchiveError> {
    if !valid_id(file_obj_id_str) {
        return Err(ArchiveError::InvalidInput("invalid file_obj_id".into()));
    }
    let (dir, workspace) = require_ready_unlocked(core)?;
    let scope = ArchiveScope::load(core, &dir, workspace, true)?;
    let mut hybrid = core.open_hybrid().map_err(ArchiveError::from_io)?;
    let file_id = Id::new(file_obj_id_str).map_err(|e| ArchiveError::InvalidInput(e.to_string()))?;
    let mut file_obj = hybrid
        .get_object(&file_id)
        .map_err(ArchiveError::from_io)?
        .ok_or_else(|| ArchiveError::NotFound("shared file not found".into()))?;
    if !scope.allows_shared_file(&file_obj) {
        return Err(ArchiveError::PermissionDenied(
            "shared file is outside authorized scope".into(),
        ));
    }

    file_obj.body.insert("file_state".into(), json!("deleted"));
    file_obj
        .body
        .insert("deleted_at_ns".into(), json!(deleted_at_ns.to_string()));

    let mut batch = Batch::new();
    batch.put_object(file_obj).map_err(ArchiveError::from_io)?;

    let rf_keys: Vec<String> = hybrid
        .object_keys("relfact:")
        .map_err(ArchiveError::from_io)?
        .map(str::to_owned)
        .collect();
    let mut reader = hybrid.query_reader();
    let mut updated_facts = Vec::new();
    for key in rf_keys {
        if let Some(mut rf) = reader.object(&key).map_err(ArchiveError::from_io)?
            && scope.matches_boundary(&rf)
            && body_str(&rf, "to_id") == Some(file_obj_id_str)
        {
            rf.body.insert("state".into(), json!("stale_deleted"));
            updated_facts.push(rf);
        }
    }
    drop(reader);
    for rf in updated_facts {
        batch.put_object(rf).map_err(ArchiveError::from_io)?;
    }

    core.commit_hybrid(&mut hybrid, batch)
        .map_err(ArchiveError::from_io)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 内部索引投影与全局共享占用单次计费核算
// ---------------------------------------------------------------------------

struct AuthorizedIndex<'a> {
    apps: BTreeMap<String, &'a ObjectRecord>,
    sessions_by_app: BTreeMap<String, Vec<&'a ObjectRecord>>,
    segments_by_session: BTreeMap<String, Vec<&'a ObjectRecord>>,
    shared_files: BTreeMap<String, &'a ObjectRecord>,
    relation_facts: Vec<&'a ObjectRecord>,
    facts_by_app: BTreeMap<String, Vec<&'a ObjectRecord>>,
    facts_by_file: BTreeMap<String, Vec<&'a ObjectRecord>>,
    /// 每个共享文件关联的已授权去重应用集合。
    file_apps: BTreeMap<String, BTreeSet<String>>,
    unauthorized_excluded: u64,
    global_shared_file_count: u64,
    global_shared_logical_bytes: u64,
    global_shared_actual_bytes: Option<u64>,
}

impl<'a> AuthorizedIndex<'a> {
    fn build(merged: &'a MergedStore, scope: &ArchiveScope) -> Self {
        let mut apps = BTreeMap::new();
        let mut sessions_by_app: BTreeMap<String, Vec<&'a ObjectRecord>> = BTreeMap::new();
        let mut segments_by_session: BTreeMap<String, Vec<&'a ObjectRecord>> = BTreeMap::new();
        let mut shared_files = BTreeMap::new();
        let mut relation_facts = Vec::new();
        let mut facts_by_app: BTreeMap<String, Vec<&'a ObjectRecord>> = BTreeMap::new();
        let mut facts_by_file: BTreeMap<String, Vec<&'a ObjectRecord>> = BTreeMap::new();
        let mut file_apps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut unauthorized_excluded = 0u64;

        for (id, obj) in &merged.objects {
            let kind = obj.kind.as_str();
            if !matches!(
                kind,
                KIND_APP_ARCHIVE
                    | KIND_APP_SESSION
                    | KIND_APP_SEGMENT
                    | KIND_SHARED_FILE
                    | KIND_RELATION_FACT
            ) {
                continue;
            }
            if !scope.allows_object(obj, &merged.objects) {
                unauthorized_excluded = safe_add(unauthorized_excluded, 1);
                continue;
            }
            match kind {
                KIND_APP_ARCHIVE => {
                    apps.insert(id.clone(), obj);
                }
                KIND_APP_SESSION => {
                    if let Some(app_id) = body_str(obj, "app_id") {
                        sessions_by_app.entry(app_id.to_owned()).or_default().push(obj);
                    }
                }
                KIND_APP_SEGMENT => {
                    if let Some(sess_id) = body_str(obj, "session_id") {
                        segments_by_session
                            .entry(sess_id.to_owned())
                            .or_default()
                            .push(obj);
                    }
                }
                KIND_SHARED_FILE => {
                    shared_files.insert(id.clone(), obj);
                }
                KIND_RELATION_FACT => {
                    relation_facts.push(obj);
                    if let (Some(from_id), Some(to_id)) =
                        (body_str(obj, "from_id"), body_str(obj, "to_id"))
                    {
                        facts_by_app.entry(from_id.to_owned()).or_default().push(obj);
                        facts_by_file.entry(to_id.to_owned()).or_default().push(obj);
                        file_apps
                            .entry(to_id.to_owned())
                            .or_default()
                            .insert(from_id.to_owned());
                    }
                }
                _ => {}
            }
        }

        // 全局共享占用按 (volume_serial, file_id_128, lifecycle_gen) 去重，严格只计 1 次。
        let mut unique_shared: BTreeMap<(String, String, u32), (u64, Option<u64>)> =
            BTreeMap::new();
        for (file_id, obj) in &shared_files {
            let app_cnt = file_apps.get(file_id).map_or(0, BTreeSet::len);
            if app_cnt < 2 {
                continue;
            }
            if body_str(obj, "file_state") == Some("deleted") {
                continue;
            }
            let vol = body_str(obj, "volume_serial").unwrap_or("").to_owned();
            let fid = body_str(obj, "file_id_128").unwrap_or("").to_owned();
            let gen_num = obj
                .body
                .get("lifecycle_gen")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0);
            let logical = safe_u64(body_u64(obj, "logical_bytes"));
            let actual = obj
                .body
                .get("actual_bytes")
                .and_then(Value::as_u64)
                .map(safe_u64);
            unique_shared.entry((vol, fid, gen_num)).or_insert((logical, actual));
        }

        let global_shared_file_count = safe_u64(unique_shared.len() as u64);
        let mut global_shared_logical_bytes = 0u64;
        let mut all_have_actual = !unique_shared.is_empty();
        let mut actual_sum = 0u64;
        for (logical, actual) in unique_shared.values() {
            global_shared_logical_bytes = safe_add(global_shared_logical_bytes, *logical);
            match actual {
                Some(a) => actual_sum = safe_add(actual_sum, *a),
                None => all_have_actual = false,
            }
        }
        let global_shared_actual_bytes = if unique_shared.is_empty() {
            Some(0)
        } else if all_have_actual {
            Some(actual_sum)
        } else {
            None
        };

        Self {
            apps,
            sessions_by_app,
            segments_by_session,
            shared_files,
            relation_facts,
            facts_by_app,
            facts_by_file,
            file_apps,
            unauthorized_excluded,
            global_shared_file_count,
            global_shared_logical_bytes,
            global_shared_actual_bytes,
        }
    }

    fn app_shared_metrics(&self, app_id: &str) -> (u64, u64) {
        let mut seen_phys: BTreeMap<(String, String, u32), u64> = BTreeMap::new();
        if let Some(facts) = self.facts_by_app.get(app_id) {
            for rf in facts {
                let Some(file_id) = body_str(rf, "to_id") else {
                    continue;
                };
                let Some(file_obj) = self.shared_files.get(file_id) else {
                    continue;
                };
                let app_cnt = self.file_apps.get(file_id).map_or(0, BTreeSet::len);
                if app_cnt < 2 {
                    continue;
                }
                if body_str(file_obj, "file_state") == Some("deleted") {
                    continue;
                }
                let vol = body_str(file_obj, "volume_serial").unwrap_or("").to_owned();
                let fid = body_str(file_obj, "file_id_128").unwrap_or("").to_owned();
                let gen_num = file_obj
                    .body
                    .get("lifecycle_gen")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0);
                seen_phys
                    .entry((vol, fid, gen_num))
                    .or_insert_with(|| safe_u64(body_u64(file_obj, "logical_bytes")));
            }
        }
        let count = safe_u64(seen_phys.len() as u64);
        let bytes = seen_phys.values().fold(0u64, |acc, &v| safe_add(acc, v));
        (count, bytes)
    }
}

// ---------------------------------------------------------------------------
// 4 项只读查询接口（apps_list / app_detail / shared_files / file_relations）
// ---------------------------------------------------------------------------

pub(crate) fn query_apps_list(
    core: &mut Core,
    query: &AppsListQuery,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<AppsListResult, ArchiveError> {
    if !(1..=MAX_PAGE_LIMIT).contains(&query.limit) {
        return Err(ArchiveError::InvalidInput("limit must be 1..=50".into()));
    }
    if let Some(t) = &query.text
        && !valid_text(t, 128)
    {
        return Err(ArchiveError::InvalidInput("invalid text filter".into()));
    }
    if let Some(c) = &query.confidence
        && !valid_confidence(c)
    {
        return Err(ArchiveError::InvalidInput("invalid confidence filter".into()));
    }
    if let (Some(a), Some(b)) = (query.min_unix_ns, query.max_unix_ns)
        && a > b
    {
        return Err(ArchiveError::InvalidInput("time range is reversed".into()));
    }
    let cursor_key = match &query.cursor {
        Some(raw) => Some(parse_i64_id_cursor(raw)?),
        None => None,
    };

    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = pin_store::read_pin_store_readonly(&dir)?;
    let active_pins = pin_store::active_pins_index(&pin_file, now_ns);
    let scope = ArchiveScope::load(core, &dir, workspace, false)?;
    let merged = MergedStore::load_archive(core, &dir, tail)?;
    let idx = AuthorizedIndex::build(&merged, &scope);

    let needle = query
        .text
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut rows: Vec<(i64, AppArchiveItem)> = Vec::new();
    for (app_id, app_obj) in &idx.apps {
        let name = body_str(app_obj, "name").unwrap_or("").to_owned();
        let package_id = body_str(app_obj, "package_id").map(str::to_owned);
        let install_instance_id = body_str(app_obj, "install_instance_id").map(str::to_owned);
        let identity_confidence = body_str(app_obj, "identity_confidence")
            .unwrap_or("unknown")
            .to_owned();
        if let Some(conf) = &query.confidence
            && identity_confidence != *conf
        {
            continue;
        }
        let versions = parse_versions(app_obj);
        let latest_version = versions.last().map(|v| v.version.clone());

        let mut first_seen = body_i64(app_obj, "first_seen_ns").unwrap_or(0);
        let mut last_seen = body_i64(app_obj, "last_seen_ns").unwrap_or(first_seen);
        let mut status = merged
            .object_status
            .get(app_id)
            .copied()
            .unwrap_or(RecordStatus::Saved);

        let sessions = idx
            .sessions_by_app
            .get(app_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let session_count = safe_u64(sessions.len() as u64);
        let mut active_sessions = 0u64;
        let mut segment_count = 0u64;
        let mut amendment_count = 0u64;
        let mut total_actions = 0u64;
        let mut read_bytes = 0u64;
        let mut write_bytes = 0u64;
        let mut key_refs: BTreeSet<String> = BTreeSet::new();
        let mut overflow_refs = 0u64;
        let mut category_stats: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut highlight_change: Option<String> = None;

        for sess in sessions {
            let s_id = sess.id.as_str();
            status = combine_status(
                status,
                merged
                    .object_status
                    .get(s_id)
                    .copied()
                    .unwrap_or(RecordStatus::Saved),
            );
            if !body_bool(sess, "sealed") {
                active_sessions = safe_add(active_sessions, 1);
            }
            if let Some(st) = body_i64(sess, "started_unix_ns") {
                if st < first_seen {
                    first_seen = st;
                }
                if st > last_seen {
                    last_seen = st;
                }
            }
            if let Some(ed) = body_i64(sess, "ended_unix_ns")
                && ed > last_seen
            {
                last_seen = ed;
            }
            if let Some(segs) = idx.segments_by_session.get(s_id) {
                for seg in segs {
                    let seg_id = seg.id.as_str();
                    status = combine_status(
                        status,
                        merged
                            .object_status
                            .get(seg_id)
                            .copied()
                            .unwrap_or(RecordStatus::Saved),
                    );
                    segment_count = safe_add(segment_count, 1);
                    if body_bool(seg, "is_amendment") {
                        amendment_count = safe_add(amendment_count, 1);
                    }
                    let cnt = safe_u64(body_u64(seg, "count"));
                    let rb = safe_u64(body_u64(seg, "read_bytes"));
                    let wb = safe_u64(body_u64(seg, "write_bytes"));
                    total_actions = safe_add(total_actions, cnt);
                    read_bytes = safe_add(read_bytes, rb);
                    write_bytes = safe_add(write_bytes, wb);
                    for r in body_string_vec(seg, "key_fact_refs") {
                        key_refs.insert(r);
                    }
                    overflow_refs = safe_add(overflow_refs, safe_u64(body_u64(seg, "overflow_ref_count")));
                    let cat = body_str(seg, "action_category").unwrap_or("general").to_owned();
                    let entry = category_stats.entry(cat.clone()).or_insert((0, 0));
                    entry.0 = safe_add(entry.0, cnt);
                    entry.1 = safe_add(entry.1, safe_add(rb, wb));
                    if body_str(seg, "outcome") == Some("error") {
                        highlight_change = Some(format!("error:{cat}"));
                    }
                    if let Some(ws) = body_i64(seg, "window_start_ns")
                        && ws < first_seen
                    {
                        first_seen = ws;
                    }
                    if let Some(we) = body_i64(seg, "window_end_ns")
                        && we > last_seen
                    {
                        last_seen = we;
                    }
                }
            }
        }

        if let Some(min_ns) = query.min_unix_ns
            && last_seen < min_ns
        {
            continue;
        }
        if let Some(max_ns) = query.max_unix_ns
            && first_seen > max_ns
        {
            continue;
        }
        if let Some(want_status) = query.status
            && status != want_status
        {
            continue;
        }
        if !needle.is_empty() {
            let hit = name.to_ascii_lowercase().contains(&needle)
                || app_id.to_ascii_lowercase().contains(&needle)
                || package_id
                    .as_deref()
                    .is_some_and(|p| p.to_ascii_lowercase().contains(&needle))
                || body_str(app_obj, "install_root")
                    .is_some_and(|r| r.to_ascii_lowercase().contains(&needle));
            if !hit {
                continue;
            }
        }

        let (shared_file_count, shared_referenced_bytes) = idx.app_shared_metrics(app_id);
        let (primary_category, primary_count, primary_bytes) = category_stats
            .into_iter()
            .max_by_key(|(_, (c, b))| (*c, *b))
            .map(|(cat, (c, b))| (cat, c, b))
            .unwrap_or_else(|| ("general".to_owned(), 0, 0));
        if highlight_change.is_none()
            && let Some(ver) = &latest_version
        {
            highlight_change = Some(format!("version:{ver}"));
        }

        let app_event_count = merged
            .events
            .values()
            .filter(|ev| event_subject_id(ev) == Some(app_id.as_str()))
            .count() as u64;
        let key_change_count = safe_add(
            safe_add(key_refs.len() as u64, overflow_refs),
            app_event_count,
        );
        let pinned = active_pins.contains_key(app_id);

        rows.push((
            last_seen,
            AppArchiveItem {
                app_id: app_id.clone(),
                name,
                package_id,
                install_instance_id,
                latest_version,
                identity_confidence,
                session_count,
                active_sessions,
                segment_count,
                amendment_count,
                total_actions,
                read_bytes,
                write_bytes,
                key_change_count,
                exclusive_bytes: safe_u64(body_u64(app_obj, "exclusive_bytes")),
                shared_file_count,
                shared_referenced_bytes,
                first_seen_ns: first_seen.to_string(),
                last_seen_ns: last_seen.to_string(),
                status,
                pinned,
                summary_facts: AppSummaryFacts {
                    primary_category,
                    primary_count,
                    primary_bytes,
                    highlight_change,
                },
            },
        ));
    }

    rows.sort_by(|a, b| Reverse(a.0).cmp(&Reverse(b.0)).then_with(|| a.1.app_id.cmp(&b.1.app_id)));
    if let Some((cur_ns, cur_id)) = cursor_key {
        rows.retain(|(ns, item)| {
            (Reverse(*ns), item.app_id.as_str()) > (Reverse(cur_ns), cur_id.as_str())
        });
    }
    let has_more = rows.len() > query.limit;
    rows.truncate(query.limit);
    let next_cursor = if has_more {
        rows.last().map(|(ns, item)| format!("{ns}:{}", item.app_id))
    } else {
        None
    };

    Ok(AppsListResult {
        commit: merged.commit.to_string(),
        pending_included: merged.pending_included,
        pending_count: merged.pending_count,
        global_shared_file_count: idx.global_shared_file_count,
        global_shared_logical_bytes: idx.global_shared_logical_bytes,
        global_shared_actual_bytes: idx.global_shared_actual_bytes,
        unauthorized_excluded: idx.unauthorized_excluded,
        next_cursor,
        apps: rows.into_iter().map(|(_, item)| item).collect(),
    })
}

pub(crate) fn query_app_detail(
    core: &mut Core,
    query: &AppDetailQuery,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<AppDetailResult, ArchiveError> {
    if !valid_id(&query.app_id)
        || !(1..=MAX_PAGE_LIMIT).contains(&query.sessions_limit)
        || !(1..=MAX_PAGE_LIMIT).contains(&query.facts_limit)
    {
        return Err(ArchiveError::InvalidInput(
            "invalid app_detail query parameters".into(),
        ));
    }
    let cursor_key = match &query.sessions_cursor {
        Some(raw) => Some(parse_i64_id_cursor(raw)?),
        None => None,
    };

    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = pin_store::read_pin_store_readonly(&dir)?;
    let active_pins = pin_store::active_pins_index(&pin_file, now_ns);
    let scope = ArchiveScope::load(core, &dir, workspace, false)?;
    let merged = MergedStore::load_archive(core, &dir, tail)?;

    let Some(app_obj) = merged.objects.get(&query.app_id) else {
        return Err(ArchiveError::NotFound("app archive not found".into()));
    };
    if app_obj.kind.as_str() != KIND_APP_ARCHIVE {
        return Err(ArchiveError::NotFound("app archive not found".into()));
    }
    if !scope.allows_app_archive(app_obj) {
        return Err(ArchiveError::PermissionDenied(
            "app archive is outside authorized scope".into(),
        ));
    }

    let idx = AuthorizedIndex::build(&merged, &scope);

    // 汇总子会话映射（仅含同授权范围内的 spawned_child）。
    let mut children_by_parent: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (from, kind, to) in &merged.relations {
        if kind == REL_SPAWNED_CHILD
            && merged
                .objects
                .get(from)
                .is_some_and(|o| scope.allows_object(o, &merged.objects))
            && merged
                .objects
                .get(to)
                .is_some_and(|o| scope.allows_object(o, &merged.objects))
        {
            children_by_parent
                .entry(from.clone())
                .or_default()
                .push(to.clone());
        }
    }

    let mut app_status = merged
        .object_status
        .get(&query.app_id)
        .copied()
        .unwrap_or(RecordStatus::Saved);
    let mut amendment_count = 0u64;

    let mut session_rows: Vec<(i64, AppSessionView)> = Vec::new();
    if let Some(sessions) = idx.sessions_by_app.get(&query.app_id) {
        for sess in sessions {
            let s_id = sess.id.as_str().to_owned();
            let started = body_i64(sess, "started_unix_ns").unwrap_or(0);
            let mut s_status = merged
                .object_status
                .get(&s_id)
                .copied()
                .unwrap_or(RecordStatus::Saved);

            let mut seg_views: Vec<(i64, String, AppSegmentView)> = Vec::new();
            if let Some(segs) = idx.segments_by_session.get(&s_id) {
                for seg in segs {
                    let seg_id = seg.id.as_str().to_owned();
                    let seg_status = merged
                        .object_status
                        .get(&seg_id)
                        .copied()
                        .unwrap_or(RecordStatus::Saved);
                    s_status = combine_status(s_status, seg_status);
                    let is_amend = body_bool(seg, "is_amendment");
                    if is_amend {
                        amendment_count = safe_add(amendment_count, 1);
                    }
                    let ws = body_i64(seg, "window_start_ns").unwrap_or(0);
                    let we = body_i64(seg, "window_end_ns").unwrap_or(ws);
                    seg_views.push((
                        ws,
                        seg_id.clone(),
                        AppSegmentView {
                            segment_id: seg_id,
                            window_start_ns: ws.to_string(),
                            window_end_ns: we.to_string(),
                            monotonic_duration_ms: safe_u64(body_u64(seg, "monotonic_duration_ms")),
                            action_category: body_str(seg, "action_category")
                                .unwrap_or("general")
                                .to_owned(),
                            count: safe_u64(body_u64(seg, "count")),
                            read_bytes: safe_u64(body_u64(seg, "read_bytes")),
                            write_bytes: safe_u64(body_u64(seg, "write_bytes")),
                            outcome: body_str(seg, "outcome").unwrap_or("normal").to_owned(),
                            peak_or_delta: body_str(seg, "peak_or_delta").map(str::to_owned),
                            is_amendment: is_amend,
                            amendment_of: body_str(seg, "amendment_of").map(str::to_owned),
                            policy_version: body_str(seg, "policy_version")
                                .unwrap_or("v1")
                                .to_owned(),
                            precision_ns: body_str(seg, "precision_ns").map(str::to_owned),
                            gap_reason: body_str(seg, "gap_reason").map(str::to_owned),
                            overflow_ref_count: safe_u64(body_u64(seg, "overflow_ref_count")),
                            status: seg_status,
                        },
                    ));
                }
            }
            seg_views.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            app_status = combine_status(app_status, s_status);

            let mut children = children_by_parent.remove(&s_id).unwrap_or_default();
            children.sort();
            children.dedup();
            session_rows.push((
                started,
                AppSessionView {
                    session_id: s_id,
                    boot_id: body_str(sess, "boot_id").unwrap_or("").to_owned(),
                    pid: sess
                        .body
                        .get("pid")
                        .and_then(Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(0),
                    started_unix_ns: started.to_string(),
                    ended_unix_ns: body_str(sess, "ended_unix_ns").map(str::to_owned),
                    monotonic_duration_ms: safe_u64(body_u64(sess, "monotonic_duration_ms")),
                    sealed: body_bool(sess, "sealed"),
                    parent_session_id: body_str(sess, "parent_session_id").map(str::to_owned),
                    child_session_ids: children,
                    attribution_confidence: body_str(sess, "attribution_confidence")
                        .unwrap_or("unknown")
                        .to_owned(),
                    evidence: body_str(sess, "evidence").unwrap_or("").to_owned(),
                    status: s_status,
                    segments: seg_views.into_iter().map(|(_, _, v)| v).collect(),
                },
            ));
        }
    }

    session_rows.sort_by(|a, b| {
        Reverse(a.0)
            .cmp(&Reverse(b.0))
            .then_with(|| a.1.session_id.cmp(&b.1.session_id))
    });
    if let Some((cur_ns, cur_id)) = cursor_key {
        session_rows.retain(|(ns, s)| {
            (Reverse(*ns), s.session_id.as_str()) > (Reverse(cur_ns), cur_id.as_str())
        });
    }
    let more_sessions = session_rows.len() > query.sessions_limit;
    session_rows.truncate(query.sessions_limit);
    let sessions_next_cursor = if more_sessions {
        session_rows
            .last()
            .map(|(ns, s)| format!("{ns}:{}", s.session_id))
    } else {
        None
    };

    // 关键事实事件（关联此应用或其会话的已授权事件）
    let owned_subjects: BTreeSet<String> = std::iter::once(query.app_id.clone())
        .chain(
            idx.sessions_by_app
                .get(&query.app_id)
                .into_iter()
                .flatten()
                .map(|s| s.id.as_str().to_owned()),
        )
        .collect();
    let mut fact_rows: Vec<(i64, KeyFactView)> = Vec::new();
    for (ev_key, ev) in &merged.events {
        if let Record::Observation {
            event_type,
            subject: Some(subj),
            attribution,
            completeness,
            ..
        } = &ev.record
            && owned_subjects.contains(subj.id.as_str())
        {
            let (conf, evidence) = match attribution {
                Attribution::Observed { evidence } => ("observed", evidence.as_str().to_owned()),
                Attribution::Inferred { evidence } => ("inferred", evidence.as_str().to_owned()),
                Attribution::Unknown => ("unknown", "unknown".to_owned()),
            };
            let summary = match completeness {
                Completeness::Complete => format!("{} -> {}", event_type.as_str(), subj.id.as_str()),
                Completeness::Partial { reason } => format!(
                    "{} -> {} (partial:{})",
                    event_type.as_str(),
                    subj.id.as_str(),
                    reason.as_str()
                ),
            };
            let unix_ns = ev.time.unix_ns.get();
            let ev_status = merged
                .event_status
                .get(ev_key)
                .copied()
                .unwrap_or(RecordStatus::Saved);
            fact_rows.push((
                unix_ns,
                KeyFactView {
                    fact_id: event_key_string(ev),
                    event_type: event_type.as_str().to_owned(),
                    unix_ns: unix_ns.to_string(),
                    source: ev.source.provider.as_str().to_owned(),
                    confidence: conf.to_owned(),
                    evidence,
                    summary,
                    status: ev_status,
                },
            ));
        }
    }
    fact_rows.sort_by(|a, b| Reverse(a.0).cmp(&Reverse(b.0)).then_with(|| a.1.fact_id.cmp(&b.1.fact_id)));
    fact_rows.truncate(query.facts_limit);

    // 正向关联文件（含共享标识与已删失效引用）
    let mut files_out: Vec<AppFileRelationView> = Vec::new();
    if let Some(facts) = idx.facts_by_app.get(&query.app_id) {
        for rf in facts {
            let Some(file_id) = body_str(rf, "to_id") else {
                continue;
            };
            let Some(file_obj) = idx.shared_files.get(file_id) else {
                continue;
            };
            let app_cnt = idx.file_apps.get(file_id).map_or(0, BTreeSet::len) as u64;
            files_out.push(AppFileRelationView {
                file_obj_id: file_id.to_owned(),
                path: body_str(file_obj, "path").unwrap_or("").to_owned(),
                verb: body_str(rf, "verb").unwrap_or("").to_owned(),
                direction: "out".to_owned(),
                file_state: body_str(file_obj, "file_state")
                    .unwrap_or("unknown")
                    .to_owned(),
                relation_state: body_str(rf, "state").unwrap_or("active").to_owned(),
                logical_bytes: safe_u64(body_u64(file_obj, "logical_bytes")),
                actual_bytes: file_obj
                    .body
                    .get("actual_bytes")
                    .and_then(Value::as_u64)
                    .map(safe_u64),
                shared: app_cnt >= 2,
                shared_app_count: safe_u64(app_cnt),
                first_seen_ns: body_str(rf, "first_seen_ns").unwrap_or("0").to_owned(),
                last_seen_ns: body_str(rf, "last_seen_ns").unwrap_or("0").to_owned(),
                action_count: safe_u64(body_u64(rf, "action_count")),
                source: body_str(rf, "source").unwrap_or("").to_owned(),
                confidence: body_str(rf, "confidence").unwrap_or("unknown").to_owned(),
                evidence: body_str(rf, "evidence").unwrap_or("").to_owned(),
            });
        }
    }
    files_out.sort_by(|a, b| {
        a.file_obj_id
            .cmp(&b.file_obj_id)
            .then_with(|| a.verb.cmp(&b.verb))
    });

    let (_, shared_referenced_bytes) = idx.app_shared_metrics(&query.app_id);
    let active_pin_ids = active_pins
        .get(&query.app_id)
        .cloned()
        .unwrap_or_default();
    let pinned = !active_pin_ids.is_empty();

    Ok(AppDetailResult {
        commit: merged.commit.to_string(),
        pending_included: merged.pending_included,
        profile: AppProfileView {
            app_id: query.app_id.clone(),
            name: body_str(app_obj, "name").unwrap_or("").to_owned(),
            package_id: body_str(app_obj, "package_id").map(str::to_owned),
            install_instance_id: body_str(app_obj, "install_instance_id").map(str::to_owned),
            volume_serial: body_str(app_obj, "volume_serial").map(str::to_owned),
            file_id_128: body_str(app_obj, "file_id_128").map(str::to_owned),
            identity_confidence: body_str(app_obj, "identity_confidence")
                .unwrap_or("unknown")
                .to_owned(),
            evidence: body_str(app_obj, "evidence").unwrap_or("").to_owned(),
            source: body_str(app_obj, "source").unwrap_or("").to_owned(),
            versions: parse_versions(app_obj),
            exclusive_bytes: safe_u64(body_u64(app_obj, "exclusive_bytes")),
            shared_referenced_bytes,
            amendment_count,
            status: app_status,
            pinned,
            active_pin_ids,
        },
        sessions_next_cursor,
        sessions: session_rows.into_iter().map(|(_, s)| s).collect(),
        key_facts: fact_rows.into_iter().map(|(_, f)| f).collect(),
        files: files_out,
    })
}

pub(crate) fn query_shared_files(
    core: &mut Core,
    query: &SharedFilesQuery,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<SharedFilesResult, ArchiveError> {
    if !(1..=MAX_PAGE_LIMIT).contains(&query.limit) {
        return Err(ArchiveError::InvalidInput("limit must be 1..=50".into()));
    }
    if let Some(t) = &query.text
        && !valid_text(t, 128)
    {
        return Err(ArchiveError::InvalidInput("invalid text filter".into()));
    }
    let cursor_key = match &query.cursor {
        Some(raw) => Some(parse_shared_file_cursor(raw)?),
        None => None,
    };

    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = pin_store::read_pin_store_readonly(&dir)?;
    let active_pins = pin_store::active_pins_index(&pin_file, now_ns);
    let scope = ArchiveScope::load(core, &dir, workspace, false)?;
    let merged = MergedStore::load_archive(core, &dir, tail)?;
    let idx = AuthorizedIndex::build(&merged, &scope);

    let needle = query
        .text
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut rows: Vec<SharedFileSummary> = Vec::new();
    for (file_id, obj) in &idx.shared_files {
        let file_state = body_str(obj, "file_state").unwrap_or("unknown").to_owned();
        if !query.include_deleted && file_state == "deleted" {
            continue;
        }
        let app_count = safe_u64(idx.file_apps.get(file_id).map_or(0, BTreeSet::len) as u64);
        let shared = app_count >= 2;
        if query.shared_only && !shared {
            continue;
        }
        let path = body_str(obj, "path").unwrap_or("").to_owned();
        let path_aliases = body_string_vec(obj, "path_aliases");
        let runtime_hint = body_str(obj, "runtime_hint").map(str::to_owned);
        if !needle.is_empty() {
            let hit = path.to_ascii_lowercase().contains(&needle)
                || file_id.to_ascii_lowercase().contains(&needle)
                || path_aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(&needle))
                || runtime_hint
                    .as_deref()
                    .is_some_and(|h| h.to_ascii_lowercase().contains(&needle));
            if !hit {
                continue;
            }
        }

        let mut active_ref_count = 0u64;
        let mut stale_ref_count = 0u64;
        if let Some(facts) = idx.facts_by_file.get(file_id) {
            for rf in facts {
                if body_str(rf, "state") == Some("stale_deleted") {
                    stale_ref_count = safe_add(stale_ref_count, 1);
                } else {
                    active_ref_count = safe_add(active_ref_count, 1);
                }
            }
        }
        let status = merged
            .object_status
            .get(file_id)
            .copied()
            .unwrap_or(RecordStatus::Saved);
        rows.push(SharedFileSummary {
            file_obj_id: file_id.clone(),
            path,
            path_aliases,
            volume_serial: body_str(obj, "volume_serial").unwrap_or("").to_owned(),
            file_id_128: body_str(obj, "file_id_128").unwrap_or("").to_owned(),
            lifecycle_gen: obj
                .body
                .get("lifecycle_gen")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0),
            logical_bytes: safe_u64(body_u64(obj, "logical_bytes")),
            actual_bytes: obj
                .body
                .get("actual_bytes")
                .and_then(Value::as_u64)
                .map(safe_u64),
            file_state,
            deleted_at_ns: body_str(obj, "deleted_at_ns").map(str::to_owned),
            runtime_hint,
            app_count,
            shared,
            active_ref_count,
            stale_ref_count,
            status,
            pinned: active_pins.contains_key(file_id),
        });
    }

    rows.sort_by(|a, b| {
        Reverse(a.app_count)
            .cmp(&Reverse(b.app_count))
            .then_with(|| Reverse(a.logical_bytes).cmp(&Reverse(b.logical_bytes)))
            .then_with(|| a.file_obj_id.cmp(&b.file_obj_id))
    });
    if let Some((c_cnt, c_bytes, c_id)) = cursor_key {
        rows.retain(|f| {
            (Reverse(f.app_count), Reverse(f.logical_bytes), f.file_obj_id.as_str())
                > (Reverse(c_cnt), Reverse(c_bytes), c_id.as_str())
        });
    }
    let has_more = rows.len() > query.limit;
    rows.truncate(query.limit);
    let next_cursor = if has_more {
        rows.last()
            .map(|f| format!("{}:{}:{}", f.app_count, f.logical_bytes, f.file_obj_id))
    } else {
        None
    };

    Ok(SharedFilesResult {
        commit: merged.commit.to_string(),
        pending_included: merged.pending_included,
        global_shared_file_count: idx.global_shared_file_count,
        global_shared_logical_bytes: idx.global_shared_logical_bytes,
        global_shared_actual_bytes: idx.global_shared_actual_bytes,
        unauthorized_excluded: idx.unauthorized_excluded,
        next_cursor,
        files: rows,
    })
}

pub(crate) fn query_file_relations(
    core: &mut Core,
    query: &FileRelationsQuery,
    tail: Option<&ArchiveTailView>,
    now_ns: i64,
) -> Result<FileRelationsResult, ArchiveError> {
    if !valid_id(&query.file_obj_id) || !(1..=MAX_PAGE_LIMIT).contains(&query.limit) {
        return Err(ArchiveError::InvalidInput(
            "invalid file_relations query".into(),
        ));
    }
    if let Some(dir) = &query.direction
        && !matches!(dir.as_str(), "both" | "in" | "out")
    {
        return Err(ArchiveError::InvalidInput(
            "direction must be both, in, or out".into(),
        ));
    }
    if let Some(v) = &query.verb
        && !valid_file_verb(v)
    {
        return Err(ArchiveError::InvalidInput("invalid relation verb".into()));
    }
    let cursor_key = match &query.cursor {
        Some(raw) => Some(parse_i64_id_cursor(raw)?),
        None => None,
    };

    let (dir, workspace) = require_ready_unlocked(core)?;
    let (pin_file, _) = pin_store::read_pin_store_readonly(&dir)?;
    let active_pins = pin_store::active_pins_index(&pin_file, now_ns);
    let scope = ArchiveScope::load(core, &dir, workspace, false)?;
    let merged = MergedStore::load_archive(core, &dir, tail)?;

    let Some(file_obj) = merged.objects.get(&query.file_obj_id) else {
        return Err(ArchiveError::NotFound("shared file not found".into()));
    };
    if file_obj.kind.as_str() != KIND_SHARED_FILE {
        return Err(ArchiveError::NotFound("shared file not found".into()));
    }
    if !scope.allows_shared_file(file_obj) {
        return Err(ArchiveError::PermissionDenied(
            "shared file is outside authorized scope".into(),
        ));
    }

    let idx = AuthorizedIndex::build(&merged, &scope);
    let want_dir = query.direction.as_deref().unwrap_or("both");

    let mut rows: Vec<(i64, FileRelationItem)> = Vec::new();
    for rf in &idx.relation_facts {
        let from_id = body_str(rf, "from_id").unwrap_or("");
        let to_id = body_str(rf, "to_id").unwrap_or("");
        let (direction, app_id) = if to_id == query.file_obj_id {
            ("in", from_id)
        } else if from_id == query.file_obj_id {
            ("out", to_id)
        } else {
            continue;
        };
        if want_dir != "both" && want_dir != direction {
            continue;
        }
        let verb = body_str(rf, "verb").unwrap_or("");
        if let Some(want_verb) = &query.verb
            && verb != want_verb
        {
            continue;
        }
        let state = body_str(rf, "state").unwrap_or("active");
        if !query.include_stale && state == "stale_deleted" {
            continue;
        }
        let app_name = idx
            .apps
            .get(app_id)
            .and_then(|a| body_str(a, "name"))
            .unwrap_or(app_id)
            .to_owned();
        let last_seen = body_i64(rf, "last_seen_ns").unwrap_or(0);
        let rf_id = rf.id.as_str().to_owned();
        let status = merged
            .object_status
            .get(&rf_id)
            .copied()
            .unwrap_or(RecordStatus::Saved);
        rows.push((
            last_seen,
            FileRelationItem {
                rel_fact_id: rf_id,
                app_id: app_id.to_owned(),
                app_name,
                verb: verb.to_owned(),
                direction: direction.to_owned(),
                source: body_str(rf, "source").unwrap_or("").to_owned(),
                first_seen_ns: body_str(rf, "first_seen_ns").unwrap_or("0").to_owned(),
                last_seen_ns: last_seen.to_string(),
                action_count: safe_u64(body_u64(rf, "action_count")),
                state: state.to_owned(),
                confidence: body_str(rf, "confidence").unwrap_or("unknown").to_owned(),
                evidence: body_str(rf, "evidence").unwrap_or("").to_owned(),
                status,
            },
        ));
    }

    rows.sort_by(|a, b| {
        Reverse(a.0)
            .cmp(&Reverse(b.0))
            .then_with(|| a.1.rel_fact_id.cmp(&b.1.rel_fact_id))
    });
    if let Some((cur_ns, cur_id)) = cursor_key {
        rows.retain(|(ns, r)| {
            (Reverse(*ns), r.rel_fact_id.as_str()) > (Reverse(cur_ns), cur_id.as_str())
        });
    }
    let has_more = rows.len() > query.limit;
    rows.truncate(query.limit);
    let next_cursor = if has_more {
        rows.last()
            .map(|(ns, r)| format!("{ns}:{}", r.rel_fact_id))
    } else {
        None
    };

    Ok(FileRelationsResult {
        commit: merged.commit.to_string(),
        pending_included: merged.pending_included,
        file: SharedFileDetail {
            file_obj_id: query.file_obj_id.clone(),
            path: body_str(file_obj, "path").unwrap_or("").to_owned(),
            path_aliases: body_string_vec(file_obj, "path_aliases"),
            volume_serial: body_str(file_obj, "volume_serial").unwrap_or("").to_owned(),
            file_id_128: body_str(file_obj, "file_id_128").unwrap_or("").to_owned(),
            lifecycle_gen: file_obj
                .body
                .get("lifecycle_gen")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0),
            logical_bytes: safe_u64(body_u64(file_obj, "logical_bytes")),
            actual_bytes: file_obj
                .body
                .get("actual_bytes")
                .and_then(Value::as_u64)
                .map(safe_u64),
            file_state: body_str(file_obj, "file_state")
                .unwrap_or("unknown")
                .to_owned(),
            deleted_at_ns: body_str(file_obj, "deleted_at_ns").map(str::to_owned),
            runtime_hint: body_str(file_obj, "runtime_hint").map(str::to_owned),
            source: body_str(file_obj, "source").unwrap_or("").to_owned(),
            confidence: body_str(file_obj, "confidence")
                .unwrap_or("unknown")
                .to_owned(),
            evidence: body_str(file_obj, "evidence").unwrap_or("").to_owned(),
            pinned: active_pins.contains_key(&query.file_obj_id),
        },
        next_cursor,
        relations: rows.into_iter().map(|(_, r)| r).collect(),
    })
}

fn parse_i64_id_cursor(raw: &str) -> Result<(i64, String), ArchiveError> {
    if !valid_text(raw, 256) || raw.is_empty() {
        return Err(ArchiveError::InvalidInput("invalid cursor".into()));
    }
    let (ts_str, id) = raw
        .split_once(':')
        .ok_or_else(|| ArchiveError::InvalidInput("malformed cursor".into()))?;
    let ts = ts_str
        .parse::<i64>()
        .map_err(|_| ArchiveError::InvalidInput("malformed cursor timestamp".into()))?;
    if ts.to_string() != ts_str || !valid_id(id) {
        return Err(ArchiveError::InvalidInput("malformed cursor".into()));
    }
    Ok((ts, id.to_owned()))
}

fn parse_shared_file_cursor(raw: &str) -> Result<(u64, u64, String), ArchiveError> {
    if !valid_text(raw, 256) || raw.is_empty() {
        return Err(ArchiveError::InvalidInput("invalid cursor".into()));
    }
    let mut parts = raw.splitn(3, ':');
    let (Some(a), Some(b), Some(id)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(ArchiveError::InvalidInput("malformed cursor".into()));
    };
    let cnt = a
        .parse::<u64>()
        .map_err(|_| ArchiveError::InvalidInput("malformed cursor count".into()))?;
    let bytes = b
        .parse::<u64>()
        .map_err(|_| ArchiveError::InvalidInput("malformed cursor bytes".into()))?;
    if cnt.to_string() != a || bytes.to_string() != b || !valid_id(id) {
        return Err(ArchiveError::InvalidInput("malformed cursor".into()));
    }
    Ok((cnt, bytes, id.to_owned()))
}
