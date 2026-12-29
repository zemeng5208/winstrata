//! U05-A：纯内存声明式过滤、精确去重、10s 整分钟窗聚合与独立字节核算引擎。
//!
//! 严格流水线顺序：
//! 1. 前置保护：`CollectionScope` + `protect`（拦截 `actor_self` 与未标记 `raw_packet`，
//!    显式放行外部进程对 WinStrata 路径的修改；任何规则或 `critical` 均不可复活前置拒绝项）；
//! 2. 有界精确去重：按 `(device, provider, epoch, sequence)` 建键（上限 `MAX_DEDUP_ENTRIES = 65_536`），
//!    确定性规范 FNV-1a 指纹比对——同指纹记 `duplicate_delivery`，异指纹记 `key_conflicts` 并拒绝覆盖；
//! 3. 8 字段索引匹配：`Exclude` 优先，同字段 `Include` 取或，不同字段 `Include` 取且；
//!    路径边界复用 `crate::scope::under_root`，防止 `C:\Cache` 误命中 `C:\Cache2`；
//! 4. 优先级 + 稳定 ID 路由：单事实唯一持久化路径，记录 `matched_rule_id` 与 `reason`；
//!    `Summary`/`Detail` 剥离 `full_text`/`sensitive_args` 并限制 `diff_preview <= 256 B`，
//!    绝不因 `critical == true` 放行全文、敏感参数或未标记原始包；
//! 5. 10s 对齐整分钟窗聚合：`count/sum/min/max/first/last`，空窗不产出；
//! 6. 独立核算四项字节：`raw_bytes`、`after_filter_bytes`、`after_aggregate_bytes`、
//!    `compressed_bytes`（强制仅调 `crate::hybrid::compress_batch_block`，零污染全局 `STAT_*`、零落盘）。

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::capture_policy::{
    CaptureMode, DEFAULT_AGGREGATE_WINDOW_SECS, DEFAULT_MAX_BUFFER_KIB, PolicyRule, PolicyVersion,
    RuleAction, RuleField,
};
use crate::hybrid::compress_batch_block;
use crate::scope::{CollectionScope, under_root};

pub const MAX_DEDUP_ENTRIES: usize = 65_536;
pub const MAX_CUSTOM_ITEMS: usize = 32;
pub const MAX_CUSTOM_JSON_BYTES: usize = 12 * 1024;
pub const MAX_DIFF_PREVIEW_BYTES: usize = 256;
const MAX_CONFLICT_KEYS_REPORTED: usize = 8;
const MAX_FIELD_BYTES: usize = 240;
const MAX_PATH_BYTES: usize = 260;
const MAX_SENSITIVE_INPUT_BYTES: usize = 1024;
const PRESET_BASE_UNIX_NS: i64 = 1_700_000_040_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreviewPreset {
    #[serde(rename = "standard_10043")]
    Standard10043,
    #[serde(rename = "small_mix")]
    SmallMix,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PreviewSample {
    Preset { preset: PreviewPreset },
    Custom { items: Vec<PreviewFactInput> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewFactInput {
    #[serde(default = "default_device")]
    pub device: String,
    pub provider: String,
    #[serde(default = "default_epoch")]
    pub epoch: String,
    pub sequence: u64,
    #[serde(default = "default_timestamp_ns")]
    pub timestamp_ns: i64,
    pub event: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub process: String,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub port: String,
    #[serde(default)]
    pub iface: String,
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub value: i64,
    #[serde(default)]
    pub actor_self: bool,
    #[serde(default)]
    pub raw_packet: bool,
    #[serde(default)]
    pub risk_tagged: bool,
    #[serde(default)]
    pub critical: bool,
    #[serde(default)]
    pub diff_preview: Option<String>,
    #[serde(default)]
    pub full_text: Option<String>,
    #[serde(default)]
    pub sensitive_args: Option<String>,
    #[serde(default)]
    pub attribution: Option<String>,
    #[serde(default)]
    pub completeness: Option<String>,
}

fn default_device() -> String {
    "local-host".to_owned()
}

fn default_epoch() -> String {
    "ep-u05".to_owned()
}

fn default_timestamp_ns() -> i64 {
    PRESET_BASE_UNIX_NS
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleHit {
    pub rule_id: String,
    pub action: RuleAction,
    pub mode: CaptureMode,
    pub count: u64,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipelineAccounting {
    pub total_input: u64,
    pub protected_dropped: u64,
    pub duplicate_delivery: u64,
    pub key_conflicts: u64,
    pub excluded: u64,
    pub live_only: u64,
    pub aggregated_input: u64,
    pub aggregated_buckets: u64,
    pub distinct_changes: u64,
    pub lost: u64,
    pub dedup_evicted: u64,
    pub dedup_bounded: bool,
    pub raw_bytes: u64,
    pub after_filter_bytes: u64,
    pub after_aggregate_bytes: u64,
    pub compressed_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewResult {
    pub policy_version_id: String,
    pub sample_kind: String,
    pub realtime_visible: u64,
    pub history_persisted_records: u64,
    pub max_buffer_kib: u64,
    pub worst_flush_ordinary_sec: u64,
    pub worst_flush_metric_sec: u64,
    pub rule_hits: Vec<RuleHit>,
    pub conflict_keys: Vec<String>,
    pub accounting: PipelineAccounting,
}

/// 剥离全文、敏感参数与未标记原包后的最小可核验持久化记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PersistedSummaryRecord {
    pub timestamp_ns: i64,
    pub provider: String,
    pub app: String,
    pub process: String,
    pub event: String,
    pub path: String,
    pub result: String,
    pub bytes: u64,
    pub value: i64,
    pub diff_preview: Option<String>,
    pub attribution: String,
    pub completeness: String,
    pub matched_rule_id: String,
    pub mode: CaptureMode,
}

/// 对齐整分钟的固定窗口（默认 10s）聚合桶，空窗不产出。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AggregateBucket {
    pub provider: String,
    pub app: String,
    pub event: String,
    pub result: String,
    pub window_start_ns: i64,
    pub window_secs: u64,
    pub count: u64,
    pub sum_bytes: u64,
    pub sum_value: i64,
    pub min_value: i64,
    pub max_value: i64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub matched_rule_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipelineEvaluation {
    pub result: PreviewResult,
    pub summary_records: Vec<PersistedSummaryRecord>,
    pub aggregate_buckets: Vec<AggregateBucket>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct EventKey {
    device: String,
    provider: String,
    epoch: String,
    sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct AggregateKey {
    window_start_ns: i64,
    window_secs: u64,
    provider: String,
    app: String,
    event: String,
    result: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HitKey {
    rule_id: String,
    action: RuleAction,
    mode: CaptureMode,
    reason: String,
}

struct RuleIndex<'a> {
    excludes: Vec<&'a PolicyRule>,
    includes: [Vec<&'a PolicyRule>; RuleField::COUNT],
}

impl<'a> RuleIndex<'a> {
    fn build(rules: &'a [PolicyRule]) -> Self {
        let mut excludes = Vec::new();
        let mut includes: [Vec<&'a PolicyRule>; RuleField::COUNT] = Default::default();
        for rule in rules {
            match rule.action {
                RuleAction::Exclude => excludes.push(rule),
                RuleAction::Include => includes[rule.field.index()].push(rule),
            }
        }
        excludes.sort_by(cmp_rule_rank);
        for bucket in &mut includes {
            bucket.sort_by(cmp_rule_rank);
        }
        Self { excludes, includes }
    }
}

fn cmp_rule_rank(a: &&PolicyRule, b: &&PolicyRule) -> std::cmp::Ordering {
    b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id))
}

pub fn validate_preview_sample(sample: &PreviewSample) -> io::Result<()> {
    match sample {
        PreviewSample::Preset { .. } => Ok(()),
        PreviewSample::Custom { items } => {
            if items.is_empty() || items.len() > MAX_CUSTOM_ITEMS {
                return Err(invalid_input("custom preview items must contain 1..=32 entries"));
            }
            for item in items {
                validate_fact(item)?;
            }
            let encoded = serde_json::to_vec(items)
                .map_err(|_| invalid_input("custom preview items could not be encoded"))?;
            if encoded.len() > MAX_CUSTOM_JSON_BYTES {
                return Err(invalid_input(
                    "custom preview items exceed 12 KiB serialized limit",
                ));
            }
            Ok(())
        }
    }
}

fn validate_fact(item: &PreviewFactInput) -> io::Result<()> {
    let check_short = |text: &str, max: usize, required: bool| -> io::Result<()> {
        if (required && text.is_empty()) || text.len() > max || text.chars().any(char::is_control) {
            return Err(invalid_input("preview fact field is empty, too long, or contains controls"));
        }
        Ok(())
    };
    check_short(&item.device, MAX_FIELD_BYTES, true)?;
    check_short(&item.provider, MAX_FIELD_BYTES, true)?;
    check_short(&item.epoch, MAX_FIELD_BYTES, true)?;
    check_short(&item.event, MAX_FIELD_BYTES, true)?;
    check_short(&item.path, MAX_PATH_BYTES, false)?;
    check_short(&item.process, MAX_FIELD_BYTES, false)?;
    check_short(&item.app, MAX_FIELD_BYTES, false)?;
    check_short(&item.protocol, MAX_FIELD_BYTES, false)?;
    check_short(&item.ip, MAX_FIELD_BYTES, false)?;
    check_short(&item.port, MAX_FIELD_BYTES, false)?;
    check_short(&item.iface, MAX_FIELD_BYTES, false)?;
    check_short(&item.result, MAX_FIELD_BYTES, false)?;
    for optional in [&item.diff_preview, &item.full_text, &item.sensitive_args] {
        if let Some(text) = optional {
            check_short(text, MAX_SENSITIVE_INPUT_BYTES, false)?;
        }
    }
    for optional in [&item.attribution, &item.completeness] {
        if let Some(text) = optional {
            check_short(text, MAX_FIELD_BYTES, false)?;
        }
    }
    Ok(())
}

pub fn evaluate_pipeline(
    policy: &PolicyVersion,
    scope: &CollectionScope,
    sample: &PreviewSample,
) -> io::Result<PipelineEvaluation> {
    validate_preview_sample(sample)?;
    match sample {
        PreviewSample::Preset { preset } => {
            let (effective_scope, items) = build_preset(*preset, scope);
            let kind = match preset {
                PreviewPreset::Standard10043 => "preset:standard_10043",
                PreviewPreset::SmallMix => "preset:small_mix",
            };
            evaluate_pipeline_bounded(policy, &effective_scope, kind, &items, MAX_DEDUP_ENTRIES)
        }
        PreviewSample::Custom { items } => {
            evaluate_pipeline_bounded(policy, scope, "custom", items, MAX_DEDUP_ENTRIES)
        }
    }
}

pub fn evaluate_pipeline_bounded(
    policy: &PolicyVersion,
    scope: &CollectionScope,
    sample_kind: &str,
    items: &[PreviewFactInput],
    max_dedup_entries: usize,
) -> io::Result<PipelineEvaluation> {
    let max_dedup = max_dedup_entries.max(1);
    let index = RuleIndex::build(&policy.rules);
    let source_map: HashMap<String, &crate::capture_policy::SourcePolicy> = policy
        .sources
        .iter()
        .map(|s| (s.source.to_ascii_lowercase(), s))
        .collect();

    let mut accounting = PipelineAccounting::default();
    let mut realtime_visible = 0u64;
    let mut dedup_map: HashMap<EventKey, u64> = HashMap::new();
    let mut dedup_order: VecDeque<EventKey> = VecDeque::new();
    let mut conflict_keys: Vec<String> = Vec::new();
    let mut hits: BTreeMap<HitKey, u64> = BTreeMap::new();
    let mut summary_records: Vec<PersistedSummaryRecord> = Vec::new();
    let mut buckets: BTreeMap<AggregateKey, AggregateBucket> = BTreeMap::new();

    for fact in items {
        accounting.total_input = accounting.total_input.saturating_add(1);
        let raw_len = encoded_fact_bytes(fact);
        accounting.raw_bytes = accounting.raw_bytes.saturating_add(raw_len);

        // 步骤 1：前置保护（CollectionScope + protect），任何规则或 critical 不可复活
        if let Some((rule_id, reason)) = pre_filter_rejection(fact, scope) {
            accounting.protected_dropped = accounting.protected_dropped.saturating_add(1);
            bump_hit(&mut hits, rule_id, RuleAction::Exclude, CaptureMode::LiveOnly, reason);
            continue;
        }

        // 步骤 2：按 (device, provider, epoch, sequence) 有界去重与确定性指纹冲突检测
        let key = EventKey {
            device: fact.device.clone(),
            provider: fact.provider.clone(),
            epoch: fact.epoch.clone(),
            sequence: fact.sequence,
        };
        let fp = canonical_fingerprint(fact);
        if let Some(&existing) = dedup_map.get(&key) {
            if existing == fp {
                accounting.duplicate_delivery = accounting.duplicate_delivery.saturating_add(1);
            } else {
                accounting.key_conflicts = accounting.key_conflicts.saturating_add(1);
                if conflict_keys.len() < MAX_CONFLICT_KEYS_REPORTED {
                    conflict_keys.push(format!(
                        "{}/{}/{}/{}",
                        key.device, key.provider, key.epoch, key.sequence
                    ));
                }
            }
            continue;
        }
        if dedup_map.len() >= max_dedup
            && let Some(evicted) = dedup_order.pop_front()
        {
            dedup_map.remove(&evicted);
            accounting.dedup_evicted = accounting.dedup_evicted.saturating_add(1);
            accounting.dedup_bounded = true;
        }
        dedup_order.push_back(key.clone());
        dedup_map.insert(key, fp);

        // 步骤 3：8 字段索引匹配（Exclude 优先；同字段 Include 取或；不同字段 Include 取且）
        if let Some(excluded_rule) = index.excludes.iter().copied().find(|r| rule_matches(fact, r)) {
            accounting.excluded = accounting.excluded.saturating_add(1);
            bump_hit(
                &mut hits,
                &excluded_rule.id,
                RuleAction::Exclude,
                excluded_rule.mode,
                "excluded_by_rule",
            );
            continue;
        }

        let mut matched_includes: Vec<&PolicyRule> = Vec::new();
        let mut failed_include = false;
        for field_rules in &index.includes {
            if field_rules.is_empty() {
                continue;
            }
            let mut matched_field = false;
            for rule in field_rules {
                if rule_matches(fact, rule) {
                    matched_field = true;
                    matched_includes.push(rule);
                }
            }
            if !matched_field {
                failed_include = true;
                break;
            }
        }
        if failed_include {
            accounting.excluded = accounting.excluded.saturating_add(1);
            bump_hit(
                &mut hits,
                "builtin:include-filter",
                RuleAction::Exclude,
                CaptureMode::LiveOnly,
                "unmatched_include_filter",
            );
            continue;
        }

        // 步骤 4：优先级 + 稳定 ID 路由（产出唯一路径与 matched_rule_id / reason）
        realtime_visible = realtime_visible.saturating_add(1);
        let source_policy = source_map
            .get(&fact.provider.to_ascii_lowercase())
            .copied();
        let window_secs = source_policy
            .map(|sp| sp.aggregate_window_secs)
            .unwrap_or(DEFAULT_AGGREGATE_WINDOW_SECS);

        let (mode, matched_rule_id, reason) = if let Some(winner) = matched_includes
            .iter()
            .copied()
            .min_by(cmp_rule_rank)
        {
            (winner.mode, winner.id.clone(), "matched_rule")
        } else if let Some(sp) = source_policy {
            if fact.critical && sp.mode == CaptureMode::Aggregate {
                (
                    CaptureMode::Summary,
                    format!("critical:{}", sp.source),
                    "critical_event_summary",
                )
            } else {
                (sp.mode, format!("source:{}", sp.source), "source_default")
            }
        } else {
            (
                CaptureMode::Summary,
                "builtin:default-summary".to_owned(),
                "builtin_default",
            )
        };

        bump_hit(&mut hits, &matched_rule_id, RuleAction::Include, mode, reason);

        match mode {
            CaptureMode::LiveOnly => {
                accounting.live_only = accounting.live_only.saturating_add(1);
            }
            CaptureMode::Aggregate => {
                accounting.aggregated_input = accounting.aggregated_input.saturating_add(1);
                accounting.after_filter_bytes =
                    accounting.after_filter_bytes.saturating_add(raw_len);
                let window_ns = (window_secs.max(1) as i64).saturating_mul(1_000_000_000);
                let window_start_ns = fact
                    .timestamp_ns
                    .div_euclid(window_ns)
                    .saturating_mul(window_ns);
                let agg_key = AggregateKey {
                    window_start_ns,
                    window_secs,
                    provider: fact.provider.clone(),
                    app: fact.app.clone(),
                    event: fact.event.clone(),
                    result: fact.result.clone(),
                };
                buckets
                    .entry(agg_key)
                    .and_modify(|bucket| {
                        bucket.count = bucket.count.saturating_add(1);
                        bucket.sum_bytes = bucket.sum_bytes.saturating_add(fact.bytes);
                        bucket.sum_value = bucket.sum_value.saturating_add(fact.value);
                        bucket.min_value = bucket.min_value.min(fact.value);
                        bucket.max_value = bucket.max_value.max(fact.value);
                        bucket.first_ns = bucket.first_ns.min(fact.timestamp_ns);
                        bucket.last_ns = bucket.last_ns.max(fact.timestamp_ns);
                    })
                    .or_insert_with(|| AggregateBucket {
                        provider: fact.provider.clone(),
                        app: fact.app.clone(),
                        event: fact.event.clone(),
                        result: fact.result.clone(),
                        window_start_ns,
                        window_secs,
                        count: 1,
                        sum_bytes: fact.bytes,
                        sum_value: fact.value,
                        min_value: fact.value,
                        max_value: fact.value,
                        first_ns: fact.timestamp_ns,
                        last_ns: fact.timestamp_ns,
                        matched_rule_id: matched_rule_id.clone(),
                    });
            }
            CaptureMode::Summary | CaptureMode::Detail => {
                accounting.distinct_changes = accounting.distinct_changes.saturating_add(1);
                accounting.after_filter_bytes =
                    accounting.after_filter_bytes.saturating_add(raw_len);
                // 最小可核验字段：剥离 full_text / sensitive_args，diff_preview 截断 <= 256B
                summary_records.push(PersistedSummaryRecord {
                    timestamp_ns: fact.timestamp_ns,
                    provider: fact.provider.clone(),
                    app: fact.app.clone(),
                    process: fact.process.clone(),
                    event: fact.event.clone(),
                    path: fact.path.clone(),
                    result: fact.result.clone(),
                    bytes: fact.bytes,
                    value: fact.value,
                    diff_preview: fact
                        .diff_preview
                        .as_deref()
                        .map(|text| truncate_utf8(text, MAX_DIFF_PREVIEW_BYTES)),
                    attribution: fact
                        .attribution
                        .clone()
                        .unwrap_or_else(|| "observed".to_owned()),
                    completeness: fact
                        .completeness
                        .clone()
                        .unwrap_or_else(|| "complete".to_owned()),
                    matched_rule_id,
                    mode,
                });
            }
        }
    }

    let aggregate_buckets: Vec<AggregateBucket> = buckets.into_values().collect();
    accounting.aggregated_buckets = aggregate_buckets.len() as u64;
    let history_persisted_records =
        (summary_records.len() as u64).saturating_add(accounting.aggregated_buckets);

    // 步骤 6：独立核算四项字节，强制且仅调用 crate::hybrid::compress_batch_block（零污染全局 STAT_*）
    let mut persisted_payload = Vec::new();
    for rec in &summary_records {
        serde_json::to_writer(&mut persisted_payload, rec).map_err(io::Error::other)?;
        persisted_payload.push(b'\n');
    }
    for bucket in &aggregate_buckets {
        serde_json::to_writer(&mut persisted_payload, bucket).map_err(io::Error::other)?;
        persisted_payload.push(b'\n');
    }
    accounting.after_aggregate_bytes = persisted_payload.len() as u64;
    accounting.compressed_bytes = if persisted_payload.is_empty() {
        0
    } else {
        compress_batch_block(&persisted_payload)?.len() as u64
    };

    let mut rule_hits: Vec<RuleHit> = hits
        .into_iter()
        .map(|(k, count)| RuleHit {
            rule_id: k.rule_id,
            action: k.action,
            mode: k.mode,
            count,
            reason: k.reason,
        })
        .collect();
    rule_hits.sort_by(|a, b| {
        Reverse(a.count)
            .cmp(&Reverse(b.count))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.reason.cmp(&b.reason))
    });

    let (worst_flush_ordinary_sec, worst_flush_metric_sec) = policy.flush_bounds();

    Ok(PipelineEvaluation {
        result: PreviewResult {
            policy_version_id: policy.id.clone(),
            sample_kind: sample_kind.to_owned(),
            realtime_visible,
            history_persisted_records,
            max_buffer_kib: DEFAULT_MAX_BUFFER_KIB,
            worst_flush_ordinary_sec,
            worst_flush_metric_sec,
            rule_hits,
            conflict_keys,
            accounting,
        },
        summary_records,
        aggregate_buckets,
    })
}

/// 前置保护：拦截自身反馈与未标记原始包，显式放行外部进程对 WinStrata 路径的修改，
/// 并强制满足 `CollectionScope` 范围约束。
fn pre_filter_rejection(
    fact: &PreviewFactInput,
    scope: &CollectionScope,
) -> Option<(&'static str, &'static str)> {
    if fact.actor_self {
        return Some(("builtin:protect-self", "self_process_suppressed"));
    }
    if (fact.raw_packet || fact.event.eq_ignore_ascii_case("packet.raw")) && !fact.risk_tagged {
        return Some(("builtin:protect-raw-packet", "untagged_raw_packet_dropped"));
    }
    if !fact.path.is_empty() && !scope.admits_file(Path::new(&fact.path)) {
        return Some(("builtin:collection-scope", "outside_collection_scope"));
    }
    if !fact.iface.is_empty()
        && !scope.interfaces.is_empty()
        && !scope.admits_interface(&fact.iface)
    {
        return Some(("builtin:collection-scope", "outside_collection_scope"));
    }
    if !fact.app.is_empty()
        && !scope.software.is_empty()
        && !scope.admits_software(&fact.app)
    {
        return Some(("builtin:collection-scope", "outside_collection_scope"));
    }
    None
}

fn rule_matches(fact: &PreviewFactInput, rule: &PolicyRule) -> bool {
    match rule.field {
        RuleField::Path => {
            !fact.path.is_empty() && under_root(Path::new(&fact.path), Path::new(&rule.pattern))
        }
        RuleField::Process => !fact.process.is_empty() && fact.process.eq_ignore_ascii_case(&rule.pattern),
        RuleField::App => !fact.app.is_empty() && fact.app.eq_ignore_ascii_case(&rule.pattern),
        RuleField::Event => !fact.event.is_empty() && fact.event.eq_ignore_ascii_case(&rule.pattern),
        RuleField::Protocol => {
            !fact.protocol.is_empty() && fact.protocol.eq_ignore_ascii_case(&rule.pattern)
        }
        RuleField::Ip => !fact.ip.is_empty() && fact.ip.eq_ignore_ascii_case(&rule.pattern),
        RuleField::Port => !fact.port.is_empty() && fact.port.eq_ignore_ascii_case(&rule.pattern),
        RuleField::Iface => !fact.iface.is_empty() && fact.iface.eq_ignore_ascii_case(&rule.pattern),
    }
}

fn bump_hit(
    hits: &mut BTreeMap<HitKey, u64>,
    rule_id: &str,
    action: RuleAction,
    mode: CaptureMode,
    reason: &str,
) {
    let key = HitKey {
        rule_id: rule_id.to_owned(),
        action,
        mode,
        reason: reason.to_owned(),
    };
    *hits.entry(key).or_insert(0) += 1;
}

/// 确定性规范编码 FNV-1a 64-bit 指纹（固定字段顺序，绝不依赖 HashMap 随机序）。
fn canonical_fingerprint(fact: &PreviewFactInput) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    let mut hash = OFFSET_BASIS;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(PRIME);
        }
    };
    let mut feed_str = |text: &str| {
        feed(&(text.len() as u64).to_le_bytes());
        feed(text.as_bytes());
        feed(&[0xff]);
    };

    feed(&fact.timestamp_ns.to_le_bytes());
    feed_str(&fact.event);
    feed_str(&fact.path);
    feed_str(&fact.process);
    feed_str(&fact.app);
    feed_str(&fact.protocol);
    feed_str(&fact.ip);
    feed_str(&fact.port);
    feed_str(&fact.iface);
    feed_str(&fact.result);
    feed(&fact.bytes.to_le_bytes());
    feed(&fact.value.to_le_bytes());
    feed(&[
        u8::from(fact.actor_self),
        u8::from(fact.raw_packet),
        u8::from(fact.risk_tagged),
        u8::from(fact.critical),
    ]);
    feed_str(fact.diff_preview.as_deref().unwrap_or(""));
    feed_str(fact.attribution.as_deref().unwrap_or(""));
    feed_str(fact.completeness.as_deref().unwrap_or(""));
    hash
}

fn encoded_fact_bytes(fact: &PreviewFactInput) -> u64 {
    // 确定性估算单条原始事实 JSON 字节长度，避免 10,043 批重复堆分配。
    let mut len = 180u64;
    len = len.saturating_add(fact.device.len() as u64);
    len = len.saturating_add(fact.provider.len() as u64);
    len = len.saturating_add(fact.epoch.len() as u64);
    len = len.saturating_add(fact.event.len() as u64);
    len = len.saturating_add(fact.path.len() as u64);
    len = len.saturating_add(fact.process.len() as u64);
    len = len.saturating_add(fact.app.len() as u64);
    len = len.saturating_add(fact.protocol.len() as u64);
    len = len.saturating_add(fact.ip.len() as u64);
    len = len.saturating_add(fact.port.len() as u64);
    len = len.saturating_add(fact.iface.len() as u64);
    len = len.saturating_add(fact.result.len() as u64);
    if let Some(s) = &fact.diff_preview {
        len = len.saturating_add(s.len() as u64 + 16);
    }
    if let Some(s) = &fact.full_text {
        len = len.saturating_add(s.len() as u64 + 14);
    }
    if let Some(s) = &fact.sensitive_args {
        len = len.saturating_add(s.len() as u64 + 18);
    }
    if let Some(s) = &fact.attribution {
        len = len.saturating_add(s.len() as u64 + 15);
    }
    if let Some(s) = &fact.completeness {
        len = len.saturating_add(s.len() as u64 + 16);
    }
    len
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn deterministic_virtual_root() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"C:\WinStrataVirtualScope")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/winstrata-virtual-scope")
    }
}

/// 当工作区 `scope.roots` 为空时安全回退至确定性虚拟路径，绝不接触真实文件系统、不 panic（#25 微调）。
fn preset_scope_and_root(scope: &CollectionScope) -> (CollectionScope, PathBuf, String) {
    let ext = scope
        .file_types
        .first()
        .cloned()
        .unwrap_or_else(|| "dat".to_owned());
    if let Some(first) = scope.roots.first() {
        let mut effective = scope.clone();
        // 预设演示批次使用固定应用名，避免受用户额外软件白名单过滤导致 0 演示样本
        effective.software.clear();
        return (effective, first.clone(), ext);
    }
    let virtual_root = deterministic_virtual_root();
    let effective = CollectionScope {
        roots: vec![virtual_root.clone()],
        file_types: scope.file_types.clone(),
        ..CollectionScope::default()
    };
    (effective, virtual_root, ext)
}

fn make_fact(
    provider: &str,
    sequence: u64,
    timestamp_ns: i64,
    event: &str,
    path: PathBuf,
    process: &str,
    app: &str,
) -> PreviewFactInput {
    PreviewFactInput {
        device: default_device(),
        provider: provider.to_owned(),
        epoch: default_epoch(),
        sequence,
        timestamp_ns,
        event: event.to_owned(),
        path: path.to_string_lossy().into_owned(),
        process: process.to_owned(),
        app: app.to_owned(),
        protocol: String::new(),
        ip: String::new(),
        port: String::new(),
        iface: String::new(),
        result: "ok".to_owned(),
        bytes: 0,
        value: 0,
        actor_self: false,
        raw_packet: false,
        risk_tagged: false,
        critical: false,
        diff_preview: None,
        full_text: None,
        sensitive_args: None,
        attribution: Some("observed".to_owned()),
        completeness: Some("complete".to_owned()),
    }
}

/// 内存确定性生成器：
/// - `standard_10043`：10,000 次缓存写 + 2 次同 ID 同指纹重投 + 40 次命中排除写 + 1 条 `startup.changed` = 10,043；
/// - `small_mix`：12 条涵盖自身抑制、未标记原包丢弃、外部修改 WinStrata 路径放行、重投、排除、合并与摘要的混合样本。
fn build_preset(preset: PreviewPreset, scope: &CollectionScope) -> (CollectionScope, Vec<PreviewFactInput>) {
    let (effective_scope, root, ext) = preset_scope_and_root(scope);
    match preset {
        PreviewPreset::Standard10043 => {
            let mut items = Vec::with_capacity(10_043);
            let cache_path = root.join("cache").join(format!("chunk.{ext}"));
            for seq in 1..=10_000u64 {
                let ts = PRESET_BASE_UNIX_NS + ((seq as i64 - 1) * 60_000_000);
                let mut fact = make_fact(
                    "strata.trace",
                    seq,
                    ts,
                    "file.cache_write",
                    cache_path.clone(),
                    "browser.exe",
                    "browser",
                );
                fact.bytes = 12_800;
                fact.value = 12_800;
                items.push(fact);
            }
            // 2 次同 ID 同指纹重投
            items.push(items[0].clone());
            items.push(items[1].clone());
            // 40 次命中排除写
            for idx in 1..=40u64 {
                let ts = PRESET_BASE_UNIX_NS + (idx as i64 * 1_000_000_000);
                let mut fact = make_fact(
                    "strata.trace",
                    10_000 + idx,
                    ts,
                    "file.temp_noise",
                    root.join("temp").join(format!("noise-{idx}.{ext}")),
                    "browser.exe",
                    "browser",
                );
                fact.bytes = 512;
                fact.value = 512;
                items.push(fact);
            }
            // 1 条允许的 startup.changed 新增
            let mut startup = make_fact(
                "strata.startup",
                1,
                PRESET_BASE_UNIX_NS + 125_000_000_000,
                "startup.changed",
                root.join("apps").join(format!("launcher.{ext}")),
                "installer.exe",
                "browser",
            );
            startup.result = "added".to_owned();
            startup.bytes = 256;
            startup.value = 1;
            startup.critical = true;
            startup.diff_preview = Some("added Run\\BrowserHelper".to_owned());
            items.push(startup);
            (effective_scope, items)
        }
        PreviewPreset::SmallMix => {
            let mut items = Vec::with_capacity(12);
            // 1. 自身进程普通写入 -> protected_dropped
            let mut own = make_fact(
                "strata.trace",
                1,
                PRESET_BASE_UNIX_NS,
                "storage.write",
                root.join("WinStrata").join(format!("segment.{ext}")),
                "winstrata-desktop.exe",
                "winstrata",
            );
            own.actor_self = true;
            own.bytes = 4096;
            items.push(own);
            // 2. 未标记原始包 -> protected_dropped
            let mut raw_pkt = make_fact(
                "strata.net",
                1,
                PRESET_BASE_UNIX_NS + 1_000_000_000,
                "packet.raw",
                PathBuf::new(),
                "browser.exe",
                "browser",
            );
            raw_pkt.raw_packet = true;
            raw_pkt.risk_tagged = false;
            raw_pkt.bytes = 1500;
            items.push(raw_pkt);
            // 3. 外部进程修改 WinStrata 路径 -> 放行进入 Summary
            let mut outside_ws = make_fact(
                "strata.security",
                1,
                PRESET_BASE_UNIX_NS + 2_000_000_000,
                "file.modified",
                root.join("WinStrata").join(format!("settings.{ext}")),
                "editor.exe",
                "editor",
            );
            outside_ws.actor_self = false;
            outside_ws.bytes = 1024;
            outside_ws.critical = true;
            items.push(outside_ws);
            // 4..7. 4 次同一 10s 窗内缓存写 -> Aggregate
            let cache_path = root.join("cache").join(format!("small.{ext}"));
            for seq in 2..=5u64 {
                let mut cache = make_fact(
                    "strata.trace",
                    seq,
                    PRESET_BASE_UNIX_NS + (seq as i64 * 1_000_000_000),
                    "file.cache_write",
                    cache_path.clone(),
                    "browser.exe",
                    "browser",
                );
                cache.bytes = 4096;
                cache.value = (seq as i64) * 100;
                items.push(cache);
            }
            // 8. 1 次同 ID 同指纹重投
            items.push(items[3].clone());
            // 9..10. 2 次排除写
            for seq in 6..=7u64 {
                let mut noise = make_fact(
                    "strata.trace",
                    seq,
                    PRESET_BASE_UNIX_NS + (seq as i64 * 1_000_000_000),
                    "file.temp_noise",
                    root.join("temp").join(format!("scratch-{seq}.{ext}")),
                    "browser.exe",
                    "browser",
                );
                noise.bytes = 256;
                items.push(noise);
            }
            // 11. 1 条 startup.changed -> Summary
            let mut startup = make_fact(
                "strata.startup",
                2,
                PRESET_BASE_UNIX_NS + 8_000_000_000,
                "startup.changed",
                root.join("apps").join(format!("helper.{ext}")),
                "installer.exe",
                "helper",
            );
            startup.critical = true;
            startup.diff_preview = Some("startup entry updated".to_owned());
            items.push(startup);
            // 12. 1 条 process.started -> Summary
            let proc_start = make_fact(
                "strata.process",
                1,
                PRESET_BASE_UNIX_NS + 9_000_000_000,
                "process.started",
                root.join("apps").join(format!("tool.{ext}")),
                "tool.exe",
                "tool",
            );
            items.push(proc_start);
            (effective_scope, items)
        }
    }
}

fn invalid_input(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}
