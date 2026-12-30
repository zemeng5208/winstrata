#![forbid(unsafe_code)]

//! On-demand plugin sleep/wake and deterministic exponential-backoff fault isolation.
//!
//! Zero background threads and zero unsafe code. Timers are evaluated strictly on
//! caller-supplied `Instant` values so behavior is deterministic and testable.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::bus::Subscription;

/// Hard-excluded rescue plugin ID (never sleeps, never batch-enabled).
pub(super) const RESCUE_PLUGIN: &str = "strata.rescue";

/// In-process built-in plugin IDs (no standalone child process to sleep).
pub(super) const IN_PROCESS_PLUGINS: [&str; 3] = [
    "strata.registry",
    "strata.env",
    "strata.trace",
];

/// Conservative default retry limit before built-in recovery or third-party quarantine.
pub const DEFAULT_MAX_ATTEMPTS: u32 = 5;
/// Initial exponential backoff delay (`1s -> 2s -> 4s -> 8s -> 16s`).
pub const DEFAULT_BASE_BACKOFF: Duration = Duration::from_secs(1);
/// Per-step backoff cap (`60s`).
pub const DEFAULT_MAX_BACKOFF: Duration = Duration::from_secs(60);
/// Continuous healthy uptime required before fault attempt counter resets (`60s`).
pub const DEFAULT_STABLE_WINDOW: Duration = Duration::from_secs(60);

/// Held while a plugin process is asleep so its EventBus queues and sequences stay intact.
pub(super) struct DormantPlugin {
    pub(super) subscriptions: Vec<Subscription>,
    pub(super) sequence: u64,
    pub(super) view_only: bool,
    pub(super) slept_unix_ns: i64,
    pub(super) reason: String,
}

impl DormantPlugin {
    /// Total queued events and pending gap markers across all retained subscriptions.
    pub(super) fn backlog(&self) -> (usize, usize) {
        self.subscriptions.iter().fold((0usize, 0usize), |acc, sub| {
            let (events, gaps) = sub.backlog();
            (acc.0.saturating_add(events), acc.1.saturating_add(gaps))
        })
    }

    /// True if at least one event or gap marker is waiting to wake this plugin.
    pub(super) fn has_pending(&self) -> bool {
        let (events, gaps) = self.backlog();
        events > 0 || gaps > 0
    }
}

/// Fault isolation policy with conservative defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultPolicy {
    pub max_attempts: u32,
    pub base_backoff: Duration,
    pub max_backoff: Duration,
    pub stable_window: Duration,
}

impl Default for FaultPolicy {
    fn default() -> Self {
        Self {
            max_attempts: DEFAULT_MAX_ATTEMPTS,
            base_backoff: DEFAULT_BASE_BACKOFF,
            max_backoff: DEFAULT_MAX_BACKOFF,
            stable_window: DEFAULT_STABLE_WINDOW,
        }
    }
}

impl FaultPolicy {
    /// Create a policy overriding `max_attempts` while keeping safe backoff bounds.
    pub fn with_max_attempts(max_attempts: Option<u32>) -> Self {
        let mut policy = Self::default();
        if let Some(value) = max_attempts {
            policy.max_attempts = value.clamp(1, 20);
        }
        policy
    }

    /// Compute exponential backoff delay for 1-indexed `attempt`: `base * 2^(attempt-1)` capped at `max_backoff`.
    pub fn backoff_for(&self, attempt: u32) -> Duration {
        let shift = attempt.saturating_sub(1).min(31);
        let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
        self.base_backoff
            .saturating_mul(factor)
            .min(self.max_backoff)
    }
}

/// Deterministic fault isolation phase for a single plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultPhase {
    #[default]
    Healthy,
    Isolated,
    RecoveryPending,
    Quarantined,
}

impl FaultPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Isolated => "isolated",
            Self::RecoveryPending => "recovery_pending",
            Self::Quarantined => "quarantined",
        }
    }
}

/// Per-plugin fault isolation state machine (zero timers, zero threads).
#[derive(Clone, Debug)]
pub(super) struct FaultState {
    pub(super) phase: FaultPhase,
    pub(super) attempts: u32,
    pub(super) next_retry_at: Option<Instant>,
    pub(super) last_code: Option<String>,
    pub(super) first_fault_ns: Option<i64>,
    pub(super) recovery_attempted: bool,
    pub(super) healthy_since: Option<Instant>,
}

impl Default for FaultState {
    fn default() -> Self {
        Self {
            phase: FaultPhase::Healthy,
            attempts: 0,
            next_retry_at: None,
            last_code: None,
            first_fault_ns: None,
            recovery_attempted: false,
            healthy_since: None,
        }
    }
}

impl FaultState {
    /// Record a crash or handshake failure and advance the state machine.
    ///
    /// Returns the new [`FaultPhase`]. Built-in plugins reaching `max_attempts`
    /// enter [`FaultPhase::RecoveryPending`] so the host invokes `recover(id)`
    /// exactly once; third-party plugins go straight to [`FaultPhase::Quarantined`].
    pub(super) fn record_fault(
        &mut self,
        now: Instant,
        now_unix_ns: i64,
        code: &str,
        is_builtin: bool,
        policy: FaultPolicy,
    ) -> FaultPhase {
        self.healthy_since = None;
        self.last_code = Some(code.to_owned());
        if self.first_fault_ns.is_none() {
            self.first_fault_ns = Some(now_unix_ns);
        }

        // Already quarantined or crashed again after one recovery attempt: stop retrying.
        if self.phase == FaultPhase::Quarantined
            || self.phase == FaultPhase::RecoveryPending
            || self.recovery_attempted
        {
            self.phase = FaultPhase::Quarantined;
            self.next_retry_at = None;
            return self.phase;
        }

        self.attempts = self.attempts.saturating_add(1);
        if self.attempts >= policy.max_attempts {
            self.next_retry_at = None;
            self.phase = if is_builtin {
                FaultPhase::RecoveryPending
            } else {
                FaultPhase::Quarantined
            };
        } else {
            let delay = policy.backoff_for(self.attempts);
            self.phase = FaultPhase::Isolated;
            self.next_retry_at = now.checked_add(delay);
        }
        self.phase
    }

    /// Mark that the host started the single allowed built-in `recover(id)` attempt.
    pub(super) fn mark_recovery_attempted(&mut self, now: Instant) {
        self.recovery_attempted = true;
        self.healthy_since = Some(now);
        self.next_retry_at = None;
    }

    /// Mark built-in recovery as failed (e.g. `dependency_unrecoverable`), locking into quarantine.
    pub(super) fn mark_recovery_failed(&mut self, code: &str) {
        self.recovery_attempted = true;
        self.phase = FaultPhase::Quarantined;
        self.next_retry_at = None;
        self.healthy_since = None;
        self.last_code = Some(code.to_owned());
    }

    /// Note that the plugin is currently running so the stable-window countdown can run.
    pub(super) fn note_running(&mut self, now: Instant) {
        if matches!(self.phase, FaultPhase::Isolated | FaultPhase::RecoveryPending)
            && self.healthy_since.is_none()
        {
            self.healthy_since = Some(now);
        }
    }

    /// True if an isolated plugin is ready for its next retry attempt.
    pub(super) fn retry_ready(&self, now: Instant) -> bool {
        self.phase == FaultPhase::Isolated
            && self.next_retry_at.is_some_and(|deadline| now >= deadline)
    }

    /// Advance the stable-window check. Resets attempts back to `Healthy` once
    /// the plugin has remained healthy for `policy.stable_window`.
    pub(super) fn record_healthy_tick(&mut self, now: Instant, policy: FaultPolicy) -> bool {
        let Some(since) = self.healthy_since else {
            return false;
        };
        if now.saturating_duration_since(since) >= policy.stable_window {
            self.reset();
            return true;
        }
        false
    }

    /// Explicit manual reset back to `Healthy`. Never grants permissions.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Remaining backoff milliseconds relative to `now`, if isolated.
    pub(super) fn next_retry_ms(&self, now: Instant) -> Option<u64> {
        if self.phase != FaultPhase::Isolated {
            return None;
        }
        let deadline = self.next_retry_at?;
        let remaining = deadline.saturating_duration_since(now);
        u64::try_from(remaining.as_millis()).ok().or(Some(u64::MAX))
    }
}

/// Read-only lifecycle snapshot exposed alongside compatible `PluginReport.phase`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLifecycleStatus {
    pub id: String,
    pub state: String,
    pub sleeping: bool,
    pub buffered_events: usize,
    pub buffered_gaps: usize,
    #[serde(default, with = "decimal_i64")]
    pub slept_unix_ns: Option<i64>,
    pub slept_reason: Option<String>,
    pub fault_attempts: u32,
    pub max_attempts: u32,
    pub next_retry_ms: Option<u64>,
    pub last_code: Option<String>,
    #[serde(default, with = "decimal_i64")]
    pub first_fault_ns: Option<i64>,
    pub recovery_attempted: bool,
    pub is_builtin: bool,
}

mod decimal_i64 {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(super) fn serialize<S: Serializer>(
        value: &Option<i64>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(v) => serializer.serialize_str(&v.to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<i64>, D::Error> {
        let Some(raw) = Option::<String>::deserialize(deserializer)? else {
            return Ok(None);
        };
        let parsed = raw.parse::<i64>().map_err(Error::custom)?;
        if parsed.to_string() != raw {
            return Err(Error::custom("expected canonical decimal i64 string"));
        }
        Ok(Some(parsed))
    }
}

/// Check whether `id` is structurally allowed to sleep.
pub(super) fn check_sleep_eligible(id: &str, is_rescue: bool) -> Result<(), &'static str> {
    if is_rescue || id == RESCUE_PLUGIN {
        return Err("rescue_excluded");
    }
    if IN_PROCESS_PLUGINS.contains(&id) {
        return Err("in_process_unsupported");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_schedule_doubles_and_caps_at_60s() {
        let policy = FaultPolicy::default();
        assert_eq!(policy.backoff_for(1), Duration::from_secs(1));
        assert_eq!(policy.backoff_for(2), Duration::from_secs(2));
        assert_eq!(policy.backoff_for(3), Duration::from_secs(4));
        assert_eq!(policy.backoff_for(4), Duration::from_secs(8));
        assert_eq!(policy.backoff_for(5), Duration::from_secs(16));
        assert_eq!(policy.backoff_for(6), Duration::from_secs(32));
        assert_eq!(policy.backoff_for(7), Duration::from_secs(60));
        assert_eq!(policy.backoff_for(30), Duration::from_secs(60));
    }

    #[test]
    fn builtin_attempts_recovery_once_then_quarantines() {
        let policy = FaultPolicy::default();
        let start = Instant::now();
        let mut state = FaultState::default();

        for i in 1..=4 {
            let phase = state.record_fault(start, 100 + i64::from(i), "exit=1", true, policy);
            assert_eq!(phase, FaultPhase::Isolated);
            assert_eq!(state.attempts, i);
            assert_eq!(state.first_fault_ns, Some(101));
            let expected = policy.backoff_for(i);
            assert!(!state.retry_ready(start + expected.saturating_sub(Duration::from_millis(1))));
            assert!(state.retry_ready(start + expected));
        }

        let fifth = state.record_fault(start, 200, "exit=1", true, policy);
        assert_eq!(fifth, FaultPhase::RecoveryPending);
        assert_eq!(state.next_retry_ms(start), None);

        // Host invokes recover(id) once.
        state.mark_recovery_attempted(start + Duration::from_secs(10));
        assert!(state.recovery_attempted);

        // A crash before stable_window completes quarantines immediately.
        let again = state.record_fault(start + Duration::from_secs(20), 300, "exit=2", true, policy);
        assert_eq!(again, FaultPhase::Quarantined);
        assert!(!state.retry_ready(start + Duration::from_secs(120)));

        // Further faults stay quarantined without retrying.
        assert_eq!(
            state.record_fault(start + Duration::from_secs(30), 400, "exit=3", true, policy),
            FaultPhase::Quarantined
        );
    }

    #[test]
    fn third_party_quarantines_directly_without_recovery() {
        let policy = FaultPolicy::default();
        let start = Instant::now();
        let mut state = FaultState::default();

        for i in 1..=4 {
            assert_eq!(
                state.record_fault(start, i64::from(i), "crash", false, policy),
                FaultPhase::Isolated
            );
        }
        assert_eq!(
            state.record_fault(start, 5, "crash", false, policy),
            FaultPhase::Quarantined
        );
        assert!(!state.recovery_attempted);
    }

    #[test]
    fn stable_window_resets_attempts_back_to_healthy() {
        let policy = FaultPolicy::default();
        let start = Instant::now();
        let mut state = FaultState::default();

        assert_eq!(
            state.record_fault(start, 10, "crash", true, policy),
            FaultPhase::Isolated
        );
        state.note_running(start + Duration::from_secs(1));
        assert!(!state.record_healthy_tick(start + Duration::from_secs(60), policy));
        assert!(state.record_healthy_tick(start + Duration::from_secs(61), policy));
        assert_eq!(state.phase, FaultPhase::Healthy);
        assert_eq!(state.attempts, 0);
        assert_eq!(state.first_fault_ns, None);
        assert_eq!(state.last_code, None);
    }

    #[test]
    fn sleep_guard_rejects_rescue_and_in_process_plugins() {
        assert_eq!(check_sleep_eligible("strata.rescue", false), Err("rescue_excluded"));
        assert_eq!(check_sleep_eligible("custom.rescue", true), Err("rescue_excluded"));
        assert_eq!(check_sleep_eligible("strata.registry", false), Err("in_process_unsupported"));
        assert_eq!(check_sleep_eligible("strata.env", false), Err("in_process_unsupported"));
        assert_eq!(check_sleep_eligible("strata.trace", false), Err("in_process_unsupported"));
        assert_eq!(check_sleep_eligible("strata.health", false), Ok(()));
    }

    #[test]
    fn lifecycle_status_serializes_nanos_as_canonical_decimal_strings() {
        let status = PluginLifecycleStatus {
            id: "fixture.alpha".to_owned(),
            state: "sleeping".to_owned(),
            sleeping: true,
            buffered_events: 1,
            buffered_gaps: 0,
            slept_unix_ns: Some(i64::MAX),
            slept_reason: Some("manual".to_owned()),
            fault_attempts: 1,
            max_attempts: 5,
            next_retry_ms: Some(1000),
            last_code: Some("exit=1".to_owned()),
            first_fault_ns: Some(9_007_199_254_740_993),
            recovery_attempted: false,
            is_builtin: false,
        };
        let encoded = serde_json::to_value(&status).unwrap();
        assert_eq!(encoded["sleptUnixNs"], serde_json::json!(i64::MAX.to_string()));
        assert_eq!(encoded["firstFaultNs"], serde_json::json!("9007199254740993"));
        let decoded: PluginLifecycleStatus = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded, status);
    }
}
