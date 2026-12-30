#![forbid(unsafe_code)]

//! Per-plugin resource budget policy, persistence (`plugin-budgets.json`), and tiered degradation.
//!
//! All configured limits must stay at or below the Plan 026 host ceilings. Missing OS
//! counters remain strictly `None` (never fabricated as `0`). Exceeding a single plugin's
//! budget pauses only that plugin's publication and emits a `GapReason::Lost` marker
//! attributed to that plugin—healthy siblings continue undisturbed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use winstrata_protocols::{
    Counter, Event, EventTime, GapReason, Id, Record, SignedNanos, Source, Version,
};

use super::budget::{CPU_CEILING, MEM_CEILING_KIB, QUEUE_CEILING};
use super::{PluginError, manifest_error, safe_id, unix_ns};
use crate::files;
use crate::platform::Anchor;

/// Control file name persisted inside the plugin host anchor directory.
pub(super) const BUDGET_FILE: &str = "plugin-budgets.json";
/// Current schema version for `plugin-budgets.json`.
pub const BUDGET_SCHEMA_VERSION: u32 = 1;
/// Upper bound for optional per-plugin I/O rate limit (10 GiB/s).
pub const IO_CEILING_BYTES_PER_SEC: u64 = 10_737_418_240;
/// Upper bound for per-plugin `max_retries`.
pub const MAX_RETRIES_CEILING: u32 = 20;
/// Upper bound for optional `sleep_idle_secs` (24 hours).
pub const SLEEP_IDLE_CEILING_SECS: u64 = 86_400;
/// Consecutive over-limit evaluations before explicit sleep escalation applies.
const SUSTAINED_BREACH_THRESHOLD: u32 = 3;

/// Per-plugin configurable resource budget.
///
/// Defaults keep auto-sleep disabled (`sleep_idle_secs: None`) and leave limits unset
/// until explicitly configured by the owner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginBudget {
    pub cpu_ppm: Option<u64>,
    pub mem_kib: Option<u64>,
    pub io_bytes_per_sec: Option<u64>,
    pub queue_limit: Option<u64>,
    pub max_retries: Option<u32>,
    /// Default `None` = automatic idle sleep disabled; manual `sleep`/`wake` still available.
    pub sleep_idle_secs: Option<u64>,
}

impl PluginBudget {
    /// Validate every field against fixed Plan 026 ceilings.
    pub fn validate(&self) -> Result<(), PluginError> {
        if let Some(cpu) = self.cpu_ppm
            && cpu > CPU_CEILING
        {
            return Err(PluginError::new(
                "invalid_limit",
                "cpu_ppm exceeds the fixed ceiling of 1000000",
            ));
        }
        if let Some(mem) = self.mem_kib
            && mem > MEM_CEILING_KIB
        {
            return Err(PluginError::new(
                "invalid_limit",
                "mem_kib exceeds the fixed ceiling of 4194304 KiB",
            ));
        }
        if let Some(io) = self.io_bytes_per_sec
            && io > IO_CEILING_BYTES_PER_SEC
        {
            return Err(PluginError::new(
                "invalid_limit",
                "io_bytes_per_sec exceeds the fixed ceiling",
            ));
        }
        if let Some(queue) = self.queue_limit
            && queue > QUEUE_CEILING
        {
            return Err(PluginError::new(
                "invalid_limit",
                "queue_limit exceeds the fixed ceiling of 65536",
            ));
        }
        if let Some(retries) = self.max_retries
            && !(1..=MAX_RETRIES_CEILING).contains(&retries)
        {
            return Err(PluginError::new(
                "invalid_limit",
                "max_retries must be within 1..=20",
            ));
        }
        if let Some(idle) = self.sleep_idle_secs
            && (idle == 0 || idle > SLEEP_IDLE_CEILING_SECS)
        {
            return Err(PluginError::new(
                "invalid_limit",
                "sleep_idle_secs must be within 1..=86400",
            ));
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.cpu_ppm.is_none()
            && self.mem_kib.is_none()
            && self.io_bytes_per_sec.is_none()
            && self.queue_limit.is_none()
            && self.max_retries.is_none()
            && self.sleep_idle_secs.is_none()
    }
}

/// Measured per-plugin resource consumption. Absent counters stay `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetUsage {
    pub cpu_ppm: Option<u64>,
    pub rss_kib: Option<u64>,
    pub io_bytes_per_sec: Option<u64>,
    pub queue_depth: Option<u64>,
}

/// Tiered degradation level for a single plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetLevel {
    #[default]
    Normal,
    Warn,
    Pause,
    Sleep,
    Isolate,
}

impl BudgetLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Warn => "warn",
            Self::Pause => "pause",
            Self::Sleep => "sleep",
            Self::Isolate => "isolate",
        }
    }
}

/// Result of evaluating one plugin's budget against current measured usage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetEvaluation {
    pub id: String,
    pub level: BudgetLevel,
    pub reason: Option<String>,
    pub warn_count: u64,
    pub paused: bool,
    pub usage: BudgetUsage,
    pub budget: Option<PluginBudget>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
struct StoredBudgets {
    schema_version: u32,
    #[serde(default)]
    budgets: BTreeMap<String, PluginBudget>,
}

/// In-memory per-plugin budget policies, baselines, warnings, and pause flags.
#[derive(Default)]
pub(super) struct PluginBudgetState {
    budgets: BTreeMap<String, PluginBudget>,
    paused: HashSet<String>,
    warn_counts: HashMap<String, u64>,
    breach_streaks: HashMap<String, u32>,
    last_levels: HashMap<String, BudgetLevel>,
    last_reasons: HashMap<String, String>,
    last_usage: HashMap<String, BudgetUsage>,
    loss_sequences: HashMap<String, u64>,
    cpu_baselines: HashMap<String, (u64, u64, Instant)>,
    io_baselines: HashMap<String, (u64, Instant)>,
}

impl PluginBudgetState {
    /// Load `plugin-budgets.json` if present. Unknown `schema_version` returns
    /// `unsupported_version` without overwriting the file on disk.
    pub(super) fn load(dir: &Anchor) -> Result<Self, PluginError> {
        let stored = match files::read_json::<StoredBudgets>(dir, BUDGET_FILE) {
            Ok(stored) => stored,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };
        if stored.schema_version != BUDGET_SCHEMA_VERSION {
            return Err(PluginError::new(
                "unsupported_version",
                "plugin-budgets.json schema_version is not supported",
            ));
        }
        for (id, budget) in &stored.budgets {
            if !safe_id(id) || id == super::lifecycle::RESCUE_PLUGIN {
                return Err(PluginError::new(
                    "invalid_record",
                    "plugin-budgets.json contains an invalid plugin id",
                ));
            }
            budget.validate()?;
        }
        Ok(Self {
            budgets: stored.budgets,
            ..Self::default()
        })
    }

    pub(super) fn save(&self, dir: &Anchor) -> Result<(), PluginError> {
        let stored = StoredBudgets {
            schema_version: BUDGET_SCHEMA_VERSION,
            budgets: self.budgets.clone(),
        };
        files::write_json(dir, BUDGET_FILE, &stored)?;
        Ok(())
    }

    pub(super) fn get(&self, id: &str) -> Option<&PluginBudget> {
        self.budgets.get(id)
    }

    pub(super) fn set(&mut self, dir: &Anchor, id: &str, budget: PluginBudget) -> Result<(), PluginError> {
        if !safe_id(id) {
            return Err(PluginError::new("invalid_input", "plugin id is not safe"));
        }
        if id == super::lifecycle::RESCUE_PLUGIN {
            return Err(PluginError::new(
                "rescue_excluded",
                "strata.rescue cannot be configured with per-plugin budgets",
            ));
        }
        budget.validate()?;
        if budget.is_empty() {
            self.budgets.remove(id);
            self.clear_runtime(id);
        } else {
            self.budgets.insert(id.to_owned(), budget);
        }
        self.save(dir)
    }

    pub(super) fn clear(&mut self, dir: &Anchor, id: &str) -> Result<(), PluginError> {
        if !safe_id(id) {
            return Err(PluginError::new("invalid_input", "plugin id is not safe"));
        }
        self.budgets.remove(id);
        self.clear_runtime(id);
        self.save(dir)
    }

    pub(super) fn remove_uninstalled(&mut self, dir: &Anchor, id: &str) -> Result<(), PluginError> {
        let existed = self.budgets.remove(id).is_some();
        self.clear_runtime(id);
        if existed {
            self.save(dir)?;
        }
        Ok(())
    }

    pub(super) fn clear_runtime(&mut self, id: &str) {
        self.paused.remove(id);
        self.breach_streaks.remove(id);
        self.last_levels.remove(id);
        self.last_reasons.remove(id);
        self.cpu_baselines.remove(id);
        self.io_baselines.remove(id);
    }

    pub(super) fn is_paused(&self, id: &str) -> bool {
        self.paused.contains(id)
    }

    pub(super) fn last_usage(&self, id: &str) -> BudgetUsage {
        self.last_usage.get(id).copied().unwrap_or_default()
    }

    pub(super) fn last_level(&self, id: &str) -> BudgetLevel {
        self.last_levels.get(id).copied().unwrap_or(BudgetLevel::Normal)
    }

    pub(super) fn last_reason(&self, id: &str) -> Option<String> {
        self.last_reasons.get(id).cloned()
    }

    pub(super) fn warn_count(&self, id: &str) -> u64 {
        self.warn_counts.get(id).copied().unwrap_or(0)
    }

    /// Compute CPU ppm delta from the previous tick for `id`; returns `None` on baseline.
    pub(super) fn sample_cpu_ppm(
        &mut self,
        id: &str,
        reading: Option<(u64, u64)>,
        now: Instant,
    ) -> Option<u64> {
        let Some((ticks, hz)) = reading else {
            return None;
        };
        if hz == 0 {
            return None;
        }
        let prev = self.cpu_baselines.insert(id.to_owned(), (ticks, hz, now));
        let Some((prev_ticks, prev_hz, prev_at)) = prev else {
            return None;
        };
        if prev_hz != hz {
            return None;
        }
        let elapsed_ns = now.saturating_duration_since(prev_at).as_nanos();
        if elapsed_ns == 0 {
            return None;
        }
        let delta = ticks.saturating_sub(prev_ticks);
        let ppm = u128::from(delta)
            .saturating_mul(1_000_000)
            .saturating_mul(1_000_000_000)
            / (u128::from(hz) * elapsed_ns);
        u64::try_from(ppm).ok().or(Some(u64::MAX))
    }

    /// Compute I/O bytes/sec delta from the previous tick for `id`; returns `None` on baseline.
    pub(super) fn sample_io_rate(
        &mut self,
        id: &str,
        read_bytes: Option<u64>,
        write_bytes: Option<u64>,
        now: Instant,
    ) -> Option<u64> {
        let total = match (read_bytes, write_bytes) {
            (Some(r), Some(w)) => r.saturating_add(w),
            _ => return None,
        };
        let prev = self.io_baselines.insert(id.to_owned(), (total, now));
        let Some((prev_total, prev_at)) = prev else {
            return None;
        };
        let elapsed_ns = now.saturating_duration_since(prev_at).as_nanos();
        if elapsed_ns == 0 {
            return None;
        }
        let delta = total.saturating_sub(prev_total);
        let rate = u128::from(delta).saturating_mul(1_000_000_000) / elapsed_ns;
        u64::try_from(rate).ok().or(Some(u64::MAX))
    }

    /// Evaluate `usage` against `id`'s configured budget.
    ///
    /// Returns `(evaluation, emit_loss_gap)`. `emit_loss_gap` is true only on the
    /// transition into `Pause` (or `Sleep` escalation) so callers emit a single
    /// honest `GapReason::Lost` marker without spamming the bus.
    pub(super) fn evaluate(
        &mut self,
        id: &str,
        usage: BudgetUsage,
    ) -> (BudgetEvaluation, bool) {
        self.last_usage.insert(id.to_owned(), usage);
        let budget = self.budgets.get(id).cloned();
        let Some(ref policy) = budget else {
            self.paused.remove(id);
            self.breach_streaks.remove(id);
            self.last_levels.insert(id.to_owned(), BudgetLevel::Normal);
            self.last_reasons.remove(id);
            return (
                BudgetEvaluation {
                    id: id.to_owned(),
                    level: BudgetLevel::Normal,
                    reason: None,
                    warn_count: self.warn_count(id),
                    paused: false,
                    usage,
                    budget: None,
                },
                false,
            );
        };

        let mut breach_reason: Option<&'static str> = None;
        let mut warn_reason: Option<&'static str> = None;

        for (name, measured, limit) in [
            ("cpu", usage.cpu_ppm, policy.cpu_ppm),
            ("memory", usage.rss_kib, policy.mem_kib),
            ("io", usage.io_bytes_per_sec, policy.io_bytes_per_sec),
            ("queue", usage.queue_depth, policy.queue_limit),
        ] {
            let (Some(actual), Some(cap)) = (measured, limit) else {
                continue;
            };
            if actual > cap {
                if breach_reason.is_none() {
                    breach_reason = Some(name);
                }
            } else if is_warn(actual, cap) && warn_reason.is_none() {
                warn_reason = Some(name);
            }
        }

        let was_paused = self.paused.contains(id);
        let (level, reason, emit_gap) = if let Some(reason) = breach_reason {
            let streak = self
                .breach_streaks
                .entry(id.to_owned())
                .and_modify(|s| *s = s.saturating_add(1))
                .or_insert(1);
            let escalate_sleep =
                *streak >= SUSTAINED_BREACH_THRESHOLD && policy.sleep_idle_secs.is_some();
            self.paused.insert(id.to_owned());
            let level = if escalate_sleep {
                BudgetLevel::Sleep
            } else {
                BudgetLevel::Pause
            };
            (level, Some(reason.to_owned()), !was_paused)
        } else if let Some(reason) = warn_reason {
            self.paused.remove(id);
            self.breach_streaks.remove(id);
            let count = self.warn_counts.entry(id.to_owned()).or_insert(0);
            *count = count.saturating_add(1);
            (BudgetLevel::Warn, Some(reason.to_owned()), false)
        } else {
            self.paused.remove(id);
            self.breach_streaks.remove(id);
            (BudgetLevel::Normal, None, false)
        };

        self.last_levels.insert(id.to_owned(), level);
        match &reason {
            Some(r) => {
                self.last_reasons.insert(id.to_owned(), r.clone());
            }
            None => {
                self.last_reasons.remove(id);
            }
        }
        let evaluation = BudgetEvaluation {
            id: id.to_owned(),
            level,
            reason,
            warn_count: self.warn_count(id),
            paused: self.paused.contains(id),
            usage,
            budget,
        };
        (evaluation, emit_gap)
    }

    pub(super) fn next_loss_sequence(&mut self, id: &str) -> Result<u64, PluginError> {
        let entry = self.loss_sequences.entry(id.to_owned()).or_insert(0);
        let next = entry.checked_add(1).ok_or_else(|| {
            PluginError::new("resource_limit", "plugin budget loss sequence exhausted")
        })?;
        *entry = next;
        Ok(next)
    }
}

fn is_warn(actual: u64, cap: u64) -> bool {
    if cap == 0 {
        return false;
    }
    u128::from(actual).saturating_mul(100) >= u128::from(cap).saturating_mul(80)
}

/// Build a validated `GapReason::Lost` event attributed strictly to `plugin_id`.
pub(super) fn plugin_loss_event(
    epoch: &str,
    plugin_id: &str,
    sequence: u64,
) -> Result<Event, PluginError> {
    let event = Event {
        version: Version::CURRENT,
        source: Source {
            device: Id::new("local-plugin-host").map_err(manifest_error)?,
            provider: Id::new(plugin_id).map_err(manifest_error)?,
            epoch: Id::new(epoch).map_err(manifest_error)?,
        },
        sequence: Counter::new(sequence).map_err(manifest_error)?,
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns()),
            precision_ns: None,
        },
        record: Record::Gap {
            reason: GapReason::Lost,
            range: None,
        },
    };
    event
        .validate()
        .map_err(|_| PluginError::new("invalid_record", "plugin budget gap event is invalid"))?;
    Ok(event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempAnchor {
        path: PathBuf,
        anchor: Option<Anchor>,
    }

    impl TempAnchor {
        fn new(name: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let parent = std::env::temp_dir();
            let base = Anchor::open(&parent).unwrap();
            let dir_name = format!(
                "ws-budget-policy-{name}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            // Match production PluginHost private-directory semantics (private = true releases
            // the read-only leaf guard on Windows so atomic replace works without os error 32).
            let anchor = base.child(OsStr::new(&dir_name), true, true).unwrap();
            Self {
                path: parent.join(dir_name),
                anchor: Some(anchor),
            }
        }

        fn anchor(&self) -> &Anchor {
            self.anchor.as_ref().expect("anchor still open")
        }
    }

    impl Drop for TempAnchor {
        fn drop(&mut self) {
            self.anchor.take();
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn enforces_plan_026_ceilings_and_safe_defaults() {
        let default = PluginBudget::default();
        assert_eq!(default.sleep_idle_secs, None);
        assert!(default.validate().is_ok());

        let too_high_cpu = PluginBudget {
            cpu_ppm: Some(CPU_CEILING + 1),
            ..default.clone()
        };
        assert_eq!(too_high_cpu.validate().unwrap_err().code(), "invalid_limit");

        let too_high_mem = PluginBudget {
            mem_kib: Some(MEM_CEILING_KIB + 1),
            ..default.clone()
        };
        assert_eq!(too_high_mem.validate().unwrap_err().code(), "invalid_limit");

        let too_high_queue = PluginBudget {
            queue_limit: Some(QUEUE_CEILING + 1),
            ..default.clone()
        };
        assert_eq!(too_high_queue.validate().unwrap_err().code(), "invalid_limit");

        let zero_sleep = PluginBudget {
            sleep_idle_secs: Some(0),
            ..default
        };
        assert_eq!(zero_sleep.validate().unwrap_err().code(), "invalid_limit");
    }

    #[test]
    fn unknown_schema_version_fails_without_overwriting_file() {
        let temp = TempAnchor::new("schema");
        let payload = serde_json::json!({"schema_version": 99, "budgets": {}});
        files::write_json(temp.anchor(), BUDGET_FILE, &payload).unwrap();
        let before = std::fs::read_to_string(temp.path.join(BUDGET_FILE)).unwrap();
        let err = PluginBudgetState::load(temp.anchor()).err().unwrap();
        assert_eq!(err.code(), "unsupported_version");
        assert_eq!(
            std::fs::read_to_string(temp.path.join(BUDGET_FILE)).unwrap(),
            before
        );
    }

    #[test]
    fn tiered_warn_pause_and_sibling_isolation() {
        let temp = TempAnchor::new("tiers");
        let mut state = PluginBudgetState::default();
        state
            .set(
                temp.anchor(),
                "fixture.alpha",
                PluginBudget {
                    mem_kib: Some(1000),
                    ..Default::default()
                },
            )
            .unwrap();

        // 80% -> Warn (no pause, no gap).
        let (eval, gap) = state.evaluate(
            "fixture.alpha",
            BudgetUsage {
                rss_kib: Some(800),
                ..Default::default()
            },
        );
        assert_eq!(eval.level, BudgetLevel::Warn);
        assert_eq!(eval.reason.as_deref(), Some("memory"));
        assert_eq!(eval.warn_count, 1);
        assert!(!eval.paused);
        assert!(!gap);

        // >100% -> Pause ONLY fixture.alpha and emit a gap once.
        let (eval, gap) = state.evaluate(
            "fixture.alpha",
            BudgetUsage {
                rss_kib: Some(1001),
                ..Default::default()
            },
        );
        assert_eq!(eval.level, BudgetLevel::Pause);
        assert!(eval.paused);
        assert!(gap);
        assert!(state.is_paused("fixture.alpha"));
        assert!(!state.is_paused("fixture.beta"));

        // Second consecutive breach stays Pause without re-emitting gap.
        let (eval2, gap2) = state.evaluate(
            "fixture.alpha",
            BudgetUsage {
                rss_kib: Some(1200),
                ..Default::default()
            },
        );
        assert_eq!(eval2.level, BudgetLevel::Pause);
        assert!(!gap2);

        // Absent counters remain None and never trigger a fake breach.
        let (eval3, gap3) = state.evaluate("fixture.alpha", BudgetUsage::default());
        assert_eq!(eval3.level, BudgetLevel::Normal);
        assert_eq!(eval3.usage.cpu_ppm, None);
        assert!(!eval3.paused);
        assert!(!gap3);
    }

    #[test]
    fn rescue_budget_is_rejected_and_sleep_escalation_requires_explicit_config() {
        let temp = TempAnchor::new("rescue");
        let mut state = PluginBudgetState::default();
        let err = state
            .set(temp.anchor(), "strata.rescue", PluginBudget::default())
            .unwrap_err();
        assert_eq!(err.code(), "rescue_excluded");

        state
            .set(
                temp.anchor(),
                "fixture.alpha",
                PluginBudget {
                    queue_limit: Some(10),
                    sleep_idle_secs: Some(30),
                    ..Default::default()
                },
            )
            .unwrap();
        let high = BudgetUsage {
            queue_depth: Some(11),
            ..Default::default()
        };
        assert_eq!(state.evaluate("fixture.alpha", high).0.level, BudgetLevel::Pause);
        assert_eq!(state.evaluate("fixture.alpha", high).0.level, BudgetLevel::Pause);
        assert_eq!(state.evaluate("fixture.alpha", high).0.level, BudgetLevel::Sleep);
    }
}
