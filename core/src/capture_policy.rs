//! U05-A：版本化采集与保存策略（`capture-policy.json`）。
//!
//! 关键不变量：
//! - 复用 `core/src/files.rs` 的受保护控制文件读写（Windows 受保护 DACL + 重解析点校验 +
//!   `retry_control`，Linux `0o600` + `O_NOFOLLOW` + 单硬链接校验），文件上限 `<= 64 KiB`；
//! - 老用户升级或空策略时缺失文件只读返回官方默认（`revision: 0, persisted: false`），不写盘；
//! - 未知 `schema_version != 1` 返回 `InvalidData("unsupported_version")` 拒绝覆盖；
//! - 全部 5 个写动作（`save` / `activate` / `restore_official` / `rollback` / `import_portable(apply:true)`）
//!   均强校验 `expected_revision`，冲突返回 `AlreadyExists("revision_conflict:<current>")`；
//! - 严守 `OI-024`（不实现自动过期删除或 24h 有损精简），`strata.rescue` 永不纳入采集策略；
//! - 脱敏导出剥离用户、工作区、本机绝对路径、密钥、授权与监测数据；导入限 `<= 12 KiB`，先预览差异。

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::files;
use crate::platform::Anchor;
use crate::scope::{CollectionScope, under_root};

pub const POLICY_FILE_NAME: &str = "capture-policy.json";
pub const POLICY_SCHEMA_VERSION: u32 = 1;
pub const OFFICIAL_DEFAULT_ID: &str = "official-default";
pub const MAX_VERSIONS: usize = 16;
pub const MAX_RULES: usize = 64;
pub const MAX_SOURCES: usize = 32;
pub const MAX_POLICY_FILE_BYTES: usize = 64 * 1024;
pub const MAX_PORTABLE_JSON_BYTES: usize = 12 * 1024;
pub const MAX_RULE_ID_BYTES: usize = 48;
pub const MAX_PATTERN_BYTES: usize = 240;
pub const MAX_VERSION_NAME_BYTES: usize = 64;

pub const DEFAULT_AGGREGATE_WINDOW_SECS: u64 = 10;
pub const DEFAULT_ORDINARY_FLUSH_SECS: u64 = 300;
pub const DEFAULT_METRIC_FLUSH_SECS: u64 = 1800;
pub const DEFAULT_MAX_BUFFER_KIB: u64 = 4096;

const RESCUE_SOURCE: &str = "strata.rescue";
const REVISION_CONFLICT_PREFIX: &str = "revision_conflict:";
const UNSUPPORTED_VERSION_MSG: &str = "unsupported_version";
const REDACTED_LOCAL_PREFIX: &str = "<local-path>";
const MAX_SCOPE_WARNINGS: usize = 32;

const METRIC_SOURCES: [&str; 4] = [
    "strata.pulse",
    "strata.disk",
    "strata.health",
    "strata.budget",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Detail,
    Summary,
    Aggregate,
    LiveOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleAction {
    Include,
    Exclude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleField {
    Process,
    App,
    Path,
    Event,
    Protocol,
    Ip,
    Port,
    Iface,
}

impl RuleField {
    pub(crate) const COUNT: usize = 8;

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Process => 0,
            Self::App => 1,
            Self::Path => 2,
            Self::Event => 3,
            Self::Protocol => 4,
            Self::Ip => 5,
            Self::Port => 6,
            Self::Iface => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRule {
    pub id: String,
    pub field: RuleField,
    pub action: RuleAction,
    pub pattern: String,
    pub mode: CaptureMode,
    #[serde(default)]
    pub priority: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcePolicy {
    pub source: String,
    pub mode: CaptureMode,
    #[serde(default = "default_window_secs")]
    pub aggregate_window_secs: u64,
    #[serde(default = "default_flush_secs")]
    pub flush_interval_secs: u64,
}

fn default_window_secs() -> u64 {
    DEFAULT_AGGREGATE_WINDOW_SECS
}

fn default_flush_secs() -> u64 {
    DEFAULT_ORDINARY_FLUSH_SECS
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyDraft {
    pub name: String,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
    #[serde(default)]
    pub sources: Vec<SourcePolicy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyVersion {
    pub id: String,
    pub name: String,
    pub built_in: bool,
    pub created_unix_s: u64,
    pub rules: Vec<PolicyRule>,
    pub sources: Vec<SourcePolicy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyStore {
    pub schema_version: u32,
    pub revision: u64,
    pub persisted: bool,
    pub active_version_id: String,
    pub last_healthy_version_id: Option<String>,
    pub official_default_id: String,
    pub versions: Vec<PolicyVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortablePolicy {
    pub schema_version: u32,
    pub name: String,
    pub redacted: bool,
    pub rules: Vec<PolicyRule>,
    pub sources: Vec<SourcePolicy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportPortableResult {
    pub schema_version: u32,
    pub version_id: String,
    pub redacted: bool,
    pub portable_json: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortableDiff {
    pub rules_added: usize,
    pub rules_changed: usize,
    pub rules_removed: usize,
    pub sources_changed: usize,
    pub scope_warnings: Vec<String>,
    pub protected_overrides_rejected: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportPortableResult {
    pub applied: bool,
    pub diff: PortableDiff,
    pub store: Option<PolicyStore>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PersistedStore {
    schema_version: u32,
    revision: u64,
    active_version_id: String,
    last_healthy_version_id: Option<String>,
    next_version_seq: u64,
    user_versions: Vec<PolicyVersion>,
}

impl Default for PersistedStore {
    fn default() -> Self {
        Self {
            schema_version: POLICY_SCHEMA_VERSION,
            revision: 0,
            active_version_id: OFFICIAL_DEFAULT_ID.to_owned(),
            last_healthy_version_id: None,
            next_version_seq: 1,
            user_versions: Vec::new(),
        }
    }
}

pub fn official_default_version() -> PolicyVersion {
    let source = |id: &str, mode: CaptureMode, flush_interval_secs: u64| SourcePolicy {
        source: id.to_owned(),
        mode,
        aggregate_window_secs: DEFAULT_AGGREGATE_WINDOW_SECS,
        flush_interval_secs,
    };
    PolicyVersion {
        id: OFFICIAL_DEFAULT_ID.to_owned(),
        name: "Official Default".to_owned(),
        built_in: true,
        created_unix_s: 0,
        rules: vec![PolicyRule {
            id: "official-exclude-temp-noise".to_owned(),
            field: RuleField::Event,
            action: RuleAction::Exclude,
            pattern: "file.temp_noise".to_owned(),
            mode: CaptureMode::LiveOnly,
            priority: 400,
        }],
        sources: vec![
            // 安装/进程起止/启动项/注册表/安全/服务默认 Summary
            source(
                "strata.apps",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.process",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.startup",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.registry",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.env",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.security",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.services",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.update",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.trust",
                CaptureMode::Summary,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            // 缓存/高频写/网络流默认 Aggregate（普通 5 min / 4 MiB）
            source(
                "strata.trace",
                CaptureMode::Aggregate,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            source(
                "strata.net",
                CaptureMode::Aggregate,
                DEFAULT_ORDINARY_FLUSH_SECS,
            ),
            // 性能指标默认 Aggregate（30 min）
            source(
                "strata.pulse",
                CaptureMode::Aggregate,
                DEFAULT_METRIC_FLUSH_SECS,
            ),
            source(
                "strata.disk",
                CaptureMode::Aggregate,
                DEFAULT_METRIC_FLUSH_SECS,
            ),
            source(
                "strata.health",
                CaptureMode::Aggregate,
                DEFAULT_METRIC_FLUSH_SECS,
            ),
            source(
                "strata.budget",
                CaptureMode::Aggregate,
                DEFAULT_METRIC_FLUSH_SECS,
            ),
        ],
    }
}

impl PolicyStore {
    pub fn official_default() -> Self {
        Self {
            schema_version: POLICY_SCHEMA_VERSION,
            revision: 0,
            persisted: false,
            active_version_id: OFFICIAL_DEFAULT_ID.to_owned(),
            last_healthy_version_id: None,
            official_default_id: OFFICIAL_DEFAULT_ID.to_owned(),
            versions: vec![official_default_version()],
        }
    }

    pub fn active_version(&self) -> &PolicyVersion {
        self.versions
            .iter()
            .find(|v| v.id == self.active_version_id)
            .unwrap_or_else(|| &self.versions[0])
    }

    pub fn version(&self, id: &str) -> Option<&PolicyVersion> {
        self.versions.iter().find(|v| v.id == id)
    }
}

impl PolicyVersion {
    pub fn from_draft(id: String, draft: PolicyDraft, created_unix_s: u64) -> io::Result<Self> {
        draft.validate()?;
        Ok(Self {
            id,
            name: draft.name,
            built_in: false,
            created_unix_s,
            rules: draft.rules,
            sources: draft.sources,
        })
    }

    pub(crate) fn flush_bounds(&self) -> (u64, u64) {
        let mut ordinary = 0u64;
        let mut metric = 0u64;
        for src in &self.sources {
            if is_metric_source(&src.source) {
                metric = metric.max(src.flush_interval_secs);
            } else {
                ordinary = ordinary.max(src.flush_interval_secs);
            }
        }
        (
            if ordinary == 0 {
                DEFAULT_ORDINARY_FLUSH_SECS
            } else {
                ordinary
            },
            if metric == 0 {
                DEFAULT_METRIC_FLUSH_SECS
            } else {
                metric
            },
        )
    }
}

impl PolicyDraft {
    pub fn validate(&self) -> io::Result<()> {
        validate_name(&self.name)?;
        if self.rules.len() > MAX_RULES {
            return Err(invalid_input("policy exceeds maximum rule count (64)"));
        }
        if self.sources.len() > MAX_SOURCES {
            return Err(invalid_input("policy exceeds maximum source count (32)"));
        }
        let mut rule_ids = BTreeSet::new();
        for rule in &self.rules {
            validate_rule(rule)?;
            if !rule_ids.insert(rule.id.as_str()) {
                return Err(invalid_input("duplicate policy rule id"));
            }
        }
        let mut source_ids = BTreeSet::new();
        for src in &self.sources {
            validate_source(src)?;
            if !source_ids.insert(src.source.to_ascii_lowercase()) {
                return Err(invalid_input("duplicate source policy entry"));
            }
        }
        Ok(())
    }
}

pub fn revision_conflict_current(error: &io::Error) -> Option<u64> {
    if error.kind() != ErrorKind::AlreadyExists {
        return None;
    }
    error
        .to_string()
        .strip_prefix(REVISION_CONFLICT_PREFIX)?
        .parse::<u64>()
        .ok()
}

pub fn is_unsupported_version(error: &io::Error) -> bool {
    error.kind() == ErrorKind::InvalidData && error.to_string() == UNSUPPORTED_VERSION_MSG
}

fn revision_conflict_error(current: u64) -> io::Error {
    io::Error::new(
        ErrorKind::AlreadyExists,
        format!("{REVISION_CONFLICT_PREFIX}{current}"),
    )
}

fn unsupported_version_error() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, UNSUPPORTED_VERSION_MSG)
}

fn invalid_input(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}

fn invalid_data(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

fn is_metric_source(source: &str) -> bool {
    METRIC_SOURCES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(source))
}

fn has_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

fn validate_name(name: &str) -> io::Result<()> {
    if name.is_empty()
        || name.trim() != name
        || name.len() > MAX_VERSION_NAME_BYTES
        || has_control(name)
    {
        return Err(invalid_input(
            "policy version name must be 1..=64 bytes without leading/trailing whitespace or control characters",
        ));
    }
    Ok(())
}

fn validate_id_token(id: &str, max_bytes: usize, label: &'static str) -> io::Result<()> {
    if id.is_empty()
        || id.len() > max_bytes
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(invalid_input(label));
    }
    Ok(())
}

fn validate_rule(rule: &PolicyRule) -> io::Result<()> {
    validate_id_token(&rule.id, MAX_RULE_ID_BYTES, "invalid policy rule id")?;
    if rule.pattern.is_empty()
        || rule.pattern.len() > MAX_PATTERN_BYTES
        || has_control(&rule.pattern)
    {
        return Err(invalid_input(
            "policy rule pattern must be 1..=240 bytes without control characters",
        ));
    }
    Ok(())
}

fn validate_source(src: &SourcePolicy) -> io::Result<()> {
    validate_id_token(&src.source, MAX_RULE_ID_BYTES, "invalid source identifier")?;
    if src.source.eq_ignore_ascii_case(RESCUE_SOURCE) {
        return Err(invalid_input(
            "strata.rescue cannot be configured by capture policy",
        ));
    }
    if !(10..=3600).contains(&src.aggregate_window_secs) {
        return Err(invalid_input(
            "aggregate_window_secs must be between 10 and 3600",
        ));
    }
    if src.flush_interval_secs != 0 && !(10..=3600).contains(&src.flush_interval_secs) {
        return Err(invalid_input(
            "flush_interval_secs must be 0 or between 10 and 3600",
        ));
    }
    Ok(())
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn load_persisted(dir: &Anchor) -> io::Result<Option<PersistedStore>> {
    let read = || files::read_json::<Value>(dir, POLICY_FILE_NAME);
    #[cfg(windows)]
    let value = match files::retry_control(dir, read) {
        Ok(value) => value,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    #[cfg(not(windows))]
    let value = match read() {
        Ok(value) => value,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let Some(version) = value.get("schema_version").and_then(Value::as_u64) else {
        return Err(invalid_data("capture policy is missing schema_version"));
    };
    if version != u64::from(POLICY_SCHEMA_VERSION) {
        return Err(unsupported_version_error());
    }
    let persisted: PersistedStore =
        serde_json::from_value(value).map_err(|_| invalid_data("invalid capture policy file"))?;
    validate_persisted(&persisted)?;
    Ok(Some(persisted))
}

fn validate_persisted(persisted: &PersistedStore) -> io::Result<()> {
    if persisted.schema_version != POLICY_SCHEMA_VERSION {
        return Err(unsupported_version_error());
    }
    if 1 + persisted.user_versions.len() > MAX_VERSIONS {
        return Err(invalid_data("capture policy exceeds MAX_VERSIONS"));
    }
    let mut seen_ids = BTreeSet::new();
    seen_ids.insert(OFFICIAL_DEFAULT_ID.to_owned());
    for ver in &persisted.user_versions {
        if ver.built_in || ver.id == OFFICIAL_DEFAULT_ID {
            return Err(invalid_data("user version cannot claim built-in identity"));
        }
        validate_id_token(&ver.id, MAX_RULE_ID_BYTES, "invalid stored version id")
            .map_err(|_| invalid_data("invalid stored version id"))?;
        if !seen_ids.insert(ver.id.clone()) {
            return Err(invalid_data("duplicate version id in capture policy"));
        }
        let draft = PolicyDraft {
            name: ver.name.clone(),
            rules: ver.rules.clone(),
            sources: ver.sources.clone(),
        };
        draft
            .validate()
            .map_err(|_| invalid_data("invalid version in capture policy"))?;
    }
    if !seen_ids.contains(&persisted.active_version_id) {
        return Err(invalid_data("active_version_id does not exist"));
    }
    if let Some(last) = &persisted.last_healthy_version_id
        && !seen_ids.contains(last)
    {
        return Err(invalid_data("last_healthy_version_id does not exist"));
    }
    Ok(())
}

fn to_public(persisted: Option<PersistedStore>) -> PolicyStore {
    let Some(state) = persisted else {
        return PolicyStore::official_default();
    };
    let mut versions = Vec::with_capacity(1 + state.user_versions.len());
    versions.push(official_default_version());
    versions.extend(state.user_versions);
    PolicyStore {
        schema_version: state.schema_version,
        revision: state.revision,
        persisted: true,
        active_version_id: state.active_version_id,
        last_healthy_version_id: state.last_healthy_version_id,
        official_default_id: OFFICIAL_DEFAULT_ID.to_owned(),
        versions,
    }
}

fn write_persisted(dir: &Anchor, state: &PersistedStore) -> io::Result<()> {
    let encoded = files::encode_json(state)?;
    if encoded.len() > MAX_POLICY_FILE_BYTES {
        return Err(invalid_input("capture policy exceeds 64 KiB file limit"));
    }
    #[cfg(windows)]
    drop(files::prepare_control(dir, POLICY_FILE_NAME)?);
    files::write_encoded(dir, POLICY_FILE_NAME, &encoded)
}

fn load_for_write(dir: &Anchor, expected_revision: u64) -> io::Result<PersistedStore> {
    let state = load_persisted(dir)?.unwrap_or_default();
    if state.revision != expected_revision {
        return Err(revision_conflict_error(state.revision));
    }
    Ok(state)
}

fn evict_if_full(state: &mut PersistedStore) {
    while 1 + state.user_versions.len() >= MAX_VERSIONS {
        let candidate = state.user_versions.iter().position(|ver| {
            ver.id != state.active_version_id
                && state
                    .last_healthy_version_id
                    .as_deref()
                    .is_none_or(|last| ver.id != last)
        });
        if let Some(index) = candidate {
            state.user_versions.remove(index);
        } else {
            break;
        }
    }
}

pub(crate) fn read_store(dir: &Anchor) -> io::Result<PolicyStore> {
    Ok(to_public(load_persisted(dir)?))
}

pub(crate) fn save_version(
    dir: &Anchor,
    expected_revision: u64,
    draft: PolicyDraft,
    activate: bool,
) -> io::Result<PolicyStore> {
    draft.validate()?;
    let mut state = load_for_write(dir, expected_revision)?;
    evict_if_full(&mut state);
    let seq = state.next_version_seq.max(1);
    let id = format!("v{seq}");
    state.next_version_seq = seq.saturating_add(1);
    let version = PolicyVersion::from_draft(id.clone(), draft, now_unix_secs())?;
    state.user_versions.push(version);
    if activate {
        if state.active_version_id != id {
            state.last_healthy_version_id = Some(state.active_version_id.clone());
        }
        state.active_version_id = id;
    }
    state.revision = state.revision.saturating_add(1);
    write_persisted(dir, &state)?;
    Ok(to_public(Some(state)))
}

pub(crate) fn activate_version(
    dir: &Anchor,
    expected_revision: u64,
    version_id: &str,
) -> io::Result<PolicyStore> {
    validate_id_token(version_id, MAX_RULE_ID_BYTES, "invalid version_id")?;
    let mut state = load_for_write(dir, expected_revision)?;
    let exists = version_id == OFFICIAL_DEFAULT_ID
        || state.user_versions.iter().any(|ver| ver.id == version_id);
    if !exists {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "policy version not found",
        ));
    }
    if state.active_version_id != version_id {
        state.last_healthy_version_id = Some(state.active_version_id.clone());
        state.active_version_id = version_id.to_owned();
    }
    state.revision = state.revision.saturating_add(1);
    write_persisted(dir, &state)?;
    Ok(to_public(Some(state)))
}

pub(crate) fn restore_official(dir: &Anchor, expected_revision: u64) -> io::Result<PolicyStore> {
    let mut state = load_for_write(dir, expected_revision)?;
    if state.active_version_id != OFFICIAL_DEFAULT_ID {
        state.last_healthy_version_id = Some(state.active_version_id.clone());
        state.active_version_id = OFFICIAL_DEFAULT_ID.to_owned();
    }
    state.revision = state.revision.saturating_add(1);
    write_persisted(dir, &state)?;
    Ok(to_public(Some(state)))
}

pub(crate) fn rollback_version(dir: &Anchor, expected_revision: u64) -> io::Result<PolicyStore> {
    let mut state = load_for_write(dir, expected_revision)?;
    let Some(target) = state.last_healthy_version_id.take() else {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "no last healthy policy version available",
        ));
    };
    let exists =
        target == OFFICIAL_DEFAULT_ID || state.user_versions.iter().any(|ver| ver.id == target);
    if !exists {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "last healthy policy version no longer exists",
        ));
    }
    state.active_version_id = target;
    state.revision = state.revision.saturating_add(1);
    write_persisted(dir, &state)?;
    Ok(to_public(Some(state)))
}

pub(crate) fn export_portable(
    dir: &Anchor,
    version_id: Option<&str>,
    current_user: &str,
    workspace_root: Option<&Path>,
) -> io::Result<ExportPortableResult> {
    let store = read_store(dir)?;
    let target_id = version_id.unwrap_or(store.active_version_id.as_str());
    validate_id_token(target_id, MAX_RULE_ID_BYTES, "invalid version_id")?;
    let version = store
        .version(target_id)
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "policy version not found"))?;

    let workspace_text = workspace_root.map(|p| p.to_string_lossy().into_owned());
    let redacted_name = redact_text(&version.name, current_user, workspace_text.as_deref());
    let rules = version
        .rules
        .iter()
        .map(|rule| {
            let mut clean = rule.clone();
            if clean.field == RuleField::Path {
                clean.pattern =
                    redact_path_pattern(&clean.pattern, current_user, workspace_text.as_deref());
            } else {
                clean.pattern =
                    redact_text(&clean.pattern, current_user, workspace_text.as_deref());
            }
            clean
        })
        .collect();
    let sources = version
        .sources
        .iter()
        .filter(|src| !src.source.eq_ignore_ascii_case(RESCUE_SOURCE))
        .cloned()
        .collect();

    let portable = PortablePolicy {
        schema_version: POLICY_SCHEMA_VERSION,
        name: if redacted_name.is_empty() {
            "Exported Policy".to_owned()
        } else {
            redacted_name
        },
        redacted: true,
        rules,
        sources,
    };
    let portable_json = serde_json::to_string(&portable)
        .map_err(|_| invalid_input("failed to serialize portable policy"))?;
    if portable_json.len() > MAX_PORTABLE_JSON_BYTES {
        return Err(invalid_input("portable policy exceeds 12 KiB export limit"));
    }
    Ok(ExportPortableResult {
        schema_version: POLICY_SCHEMA_VERSION,
        version_id: version.id.clone(),
        redacted: true,
        portable_json,
    })
}

pub(crate) fn import_portable(
    dir: &Anchor,
    portable_json: &str,
    apply: bool,
    expected_revision: Option<u64>,
    scope: &CollectionScope,
) -> io::Result<ImportPortableResult> {
    if portable_json.is_empty() || portable_json.len() > MAX_PORTABLE_JSON_BYTES {
        return Err(invalid_input("portable_json must be 1..=12288 bytes"));
    }
    if apply && expected_revision.is_none() {
        return Err(invalid_input(
            "expected_revision is required when apply is true",
        ));
    }
    let raw_value: Value = serde_json::from_str(portable_json)
        .map_err(|_| invalid_input("portable_json is not valid JSON"))?;
    let Some(version) = raw_value.get("schema_version").and_then(Value::as_u64) else {
        return Err(invalid_input("portable_json is missing schema_version"));
    };
    if version != u64::from(POLICY_SCHEMA_VERSION) {
        return Err(unsupported_version_error());
    }
    let parsed: PortablePolicy = serde_json::from_value(raw_value)
        .map_err(|_| invalid_input("portable_json does not match portable policy schema"))?;

    let mut protected_overrides_rejected = 0usize;
    let mut clean_rules = Vec::with_capacity(parsed.rules.len());
    for rule in parsed.rules {
        if is_protected_override_rule(&rule) {
            protected_overrides_rejected += 1;
            continue;
        }
        clean_rules.push(rule);
    }
    let mut clean_sources = Vec::with_capacity(parsed.sources.len());
    for src in parsed.sources {
        if src.source.eq_ignore_ascii_case(RESCUE_SOURCE) {
            protected_overrides_rejected += 1;
            continue;
        }
        clean_sources.push(src);
    }

    let draft = PolicyDraft {
        name: parsed.name,
        rules: clean_rules,
        sources: clean_sources,
    };
    draft.validate()?;

    let current = read_store(dir)?;
    let diff = compute_diff(
        current.active_version(),
        &draft,
        scope,
        protected_overrides_rejected,
    );

    if !apply {
        return Ok(ImportPortableResult {
            applied: false,
            diff,
            store: None,
        });
    }

    let expected = expected_revision
        .ok_or_else(|| invalid_input("expected_revision is required when apply is true"))?;
    let updated = save_version(dir, expected, draft, false)?;
    Ok(ImportPortableResult {
        applied: true,
        diff,
        store: Some(updated),
    })
}

fn is_protected_override_rule(rule: &PolicyRule) -> bool {
    if rule.action != RuleAction::Include {
        return false;
    }
    match rule.field {
        RuleField::Event => rule.pattern.eq_ignore_ascii_case("packet.raw"),
        RuleField::Process => {
            rule.pattern.eq_ignore_ascii_case("actor_self")
                || rule.pattern.eq_ignore_ascii_case("winstrata")
                || rule.pattern.eq_ignore_ascii_case("winstrata.exe")
        }
        _ => false,
    }
}

fn compute_diff(
    active: &PolicyVersion,
    imported: &PolicyDraft,
    scope: &CollectionScope,
    protected_overrides_rejected: usize,
) -> PortableDiff {
    let active_rules: BTreeMap<&str, &PolicyRule> =
        active.rules.iter().map(|r| (r.id.as_str(), r)).collect();
    let imported_rules: BTreeMap<&str, &PolicyRule> =
        imported.rules.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut rules_added = 0usize;
    let mut rules_changed = 0usize;
    for (id, rule) in &imported_rules {
        match active_rules.get(id) {
            None => rules_added += 1,
            Some(existing) if *existing != *rule => rules_changed += 1,
            Some(_) => {}
        }
    }
    let rules_removed = active_rules
        .keys()
        .filter(|id| !imported_rules.contains_key(*id))
        .count();

    let active_sources: BTreeMap<String, &SourcePolicy> = active
        .sources
        .iter()
        .map(|s| (s.source.to_ascii_lowercase(), s))
        .collect();
    let imported_sources: BTreeMap<String, &SourcePolicy> = imported
        .sources
        .iter()
        .map(|s| (s.source.to_ascii_lowercase(), s))
        .collect();
    let mut sources_changed = 0usize;
    for (key, src) in &imported_sources {
        if active_sources
            .get(key)
            .is_none_or(|existing| *existing != *src)
        {
            sources_changed += 1;
        }
    }
    for key in active_sources.keys() {
        if !imported_sources.contains_key(key) {
            sources_changed += 1;
        }
    }

    let mut scope_warnings = Vec::new();
    for rule in &imported.rules {
        if rule.field != RuleField::Path || scope_warnings.len() >= MAX_SCOPE_WARNINGS {
            continue;
        }
        if rule.pattern.starts_with(REDACTED_LOCAL_PREFIX) {
            scope_warnings.push(format!(
                "path rule '{}' uses a redacted local path placeholder; bind it to an authorized root",
                rule.id
            ));
        } else {
            let candidate = Path::new(&rule.pattern);
            let inside = candidate.is_absolute()
                && scope.roots.iter().any(|root| under_root(candidate, root));
            if !inside {
                scope_warnings.push(format!(
                    "path rule '{}' is outside the current collection scope",
                    rule.id
                ));
            }
        }
    }

    PortableDiff {
        rules_added,
        rules_changed,
        rules_removed,
        sources_changed,
        scope_warnings,
        protected_overrides_rejected,
    }
}

fn is_local_absolute_path(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    pattern.starts_with('/')
        || pattern.starts_with('\\')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

fn redact_case_insensitive(text: &str, secret: &str, replacement: &str) -> String {
    if secret.is_empty() || !contains_ignore_ascii_case(text, secret) {
        return text.to_owned();
    }
    let lower_text = text.to_ascii_lowercase();
    let lower_secret = secret.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    while let Some(pos) = lower_text[cursor..].find(&lower_secret) {
        let start = cursor + pos;
        let end = start + lower_secret.len();
        if text.is_char_boundary(start) && text.is_char_boundary(end) {
            out.push_str(&text[cursor..start]);
            out.push_str(replacement);
            cursor = end;
        } else {
            break;
        }
    }
    out.push_str(&text[cursor..]);
    out
}

fn redact_text(text: &str, current_user: &str, workspace_root: Option<&str>) -> String {
    let mut out = text.to_owned();
    if let Some(root) = workspace_root
        && !root.is_empty()
    {
        out = redact_case_insensitive(&out, root, REDACTED_LOCAL_PREFIX);
    }
    if !current_user.is_empty() {
        out = redact_case_insensitive(&out, current_user, "[redacted]");
    }
    out
}

fn redact_path_pattern(pattern: &str, current_user: &str, workspace_root: Option<&str>) -> String {
    if !is_local_absolute_path(pattern)
        && !contains_ignore_ascii_case(pattern, current_user)
        && !workspace_root.is_some_and(|root| contains_ignore_ascii_case(pattern, root))
    {
        return pattern.to_owned();
    }
    let safe_leaf = pattern.split(['/', '\\']).rfind(|part| {
        !part.is_empty()
            && !part.ends_with(':')
            && !contains_ignore_ascii_case(part, current_user)
            && !workspace_root.is_some_and(|root| contains_ignore_ascii_case(root, part))
    });
    match safe_leaf {
        Some(leaf) if !leaf.is_empty() && leaf.len() <= 64 => {
            format!("{REDACTED_LOCAL_PREFIX}/{leaf}")
        }
        _ => REDACTED_LOCAL_PREFIX.to_owned(),
    }
}
