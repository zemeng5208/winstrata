//! StrataDisk (`strata.disk`) plugin engine.
//!
//! Tracks real physical drive health, SMART wear/temperature counters, OS logical I/O vs
//! WinStrata logical workspace writes vs SMART physical flash writes, and per-process disk I/O
//! attribution. Read-only queries perform zero disk writes (`self_plugin_written_bytes == 0`).

#[cfg(target_os = "linux")]
mod linux;
pub mod model;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use winstrata_core::{Batch, Core, Point, WorkspaceDiskFootprint};
use winstrata_protocols::Id;

pub use model::{
    FieldState, HealthStatus, MANIFEST, MediaKind, MetricVal, PLUGIN_ID, PhysicalDriveInfo,
    PlatformSnapshot, ProcessIoSample, SmartTelemetry, VolumeInfo,
};

const DEFAULT_SMART_COOLDOWN_MS: u64 = 15_000;
const MAX_FRAME_JSON_BYTES: usize = 940;

#[derive(Clone, Debug)]
pub struct EngineError {
    pub code: &'static str,
    pub detail: String,
}

impl EngineError {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
struct ObserveArgs {
    host_pid: Option<u32>,
    budget_paused: bool,
    volumes_only: bool,
    offset: usize,
    force_smart: bool,
    persist: bool,
    persist_stats: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
struct SmartArgs {
    index: usize,
    budget_paused: bool,
    force_smart: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
struct IoArgs {
    limit: Option<usize>,
    target_pid: Option<u32>,
    budget_paused: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
struct BudgetArgs {
    pause: Option<bool>,
    min_smart_interval_ms: Option<u64>,
    logical_warn_bytes: Option<u64>,
    wear_warn_pct: Option<u8>,
    temp_warn_c: Option<i16>,
    free_warn_pct: Option<u8>,
    persist_stats: bool,
}

#[derive(Clone, Debug)]
struct Thresholds {
    min_smart_interval_ms: u64,
    logical_warn_bytes: Option<u64>,
    wear_warn_pct: u8,
    temp_warn_c: i16,
    free_warn_pct: u8,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            min_smart_interval_ms: DEFAULT_SMART_COOLDOWN_MS,
            logical_warn_bytes: None,
            wear_warn_pct: 90,
            temp_warn_c: 70,
            free_warn_pct: 10,
        }
    }
}

pub struct DiskEngine {
    state: PathBuf,
    paused: bool,
    stop_requested: bool,
    thresholds: Thresholds,
    last_smart_at: Option<Instant>,
    cached_drives: Vec<PhysicalDriveInfo>,
    smart_queries: u64,
    smart_cache_hits: u64,
    budget_lost: u64,
    metrics_committed: u64,
    self_plugin_written_bytes: u64,
    warnings_raised: u64,
    preview_sequence: u64,
}

impl DiskEngine {
    pub fn open(state: &Path) -> std::io::Result<Self> {
        let canonical = std::fs::canonicalize(state)?;
        Ok(Self {
            state: canonical,
            paused: false,
            stop_requested: false,
            thresholds: Thresholds::default(),
            last_smart_at: None,
            cached_drives: Vec::new(),
            smart_queries: 0,
            smart_cache_hits: 0,
            budget_lost: 0,
            metrics_committed: 0,
            self_plugin_written_bytes: 0,
            warnings_raised: 0,
            preview_sequence: 0,
        })
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    pub fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    pub fn release(&mut self) -> std::io::Result<()> {
        Core::write_plugin_private(&self.state, "released", b"joined")
    }

    pub fn dispatch(&mut self, capability: &str, payload: &str) -> Result<String, EngineError> {
        match capability {
            "disk.observe" => self.handle_observe(payload),
            "disk.smart" => self.handle_smart(payload),
            "disk.io" => self.handle_io(payload),
            "disk.budget" => self.handle_budget(payload),
            _ => Err(EngineError::new(
                "rejected",
                "capability is not provided by strata.disk",
            )),
        }
    }

    fn handle_observe(&mut self, payload: &str) -> Result<String, EngineError> {
        // 宿主专用只读预览通道：跳过进程枚举与可移动/网络卷，不写盘、不改计数。
        if payload == "preview-v1" {
            return self.handle_preview();
        }
        let args: ObserveArgs = parse_args(payload)?;
        if self.paused || args.budget_paused {
            self.budget_lost = self.budget_lost.saturating_add(1);
            return Ok(compact_json(&json!({
                "paused": true,
                "budget_lost_delta": 1,
                "budget_lost": self.budget_lost,
                "self_plugin_written_bytes": self.self_plugin_written_bytes,
            })));
        }

        // The desktop's automatic refresh must not open physical devices, inspect
        // processes, traverse the workspace or change the SMART cache.
        if args.volumes_only {
            if args.persist || args.persist_stats || args.force_smart {
                return Err(EngineError::new(
                    "invalid_input",
                    "volume queries are read-only",
                ));
            }
            #[cfg(windows)]
            let volumes = windows::collect_volumes(false);
            #[cfg(target_os = "linux")]
            let volumes = linux::collect_volumes();
            #[cfg(not(any(windows, target_os = "linux")))]
            let volumes = Vec::new();
            return volume_page(&volumes, args.offset);
        }
        let (snapshot, smart_cached) = self.collect_with_smart_cache(args.force_smart);
        let footprint = Core::plugin_workspace_footprint(&self.state)
            .map_err(|e| EngineError::new("storage_error", e.to_string()))?;
        let winstrata_logical_bytes = footprint
            .data_bytes
            .saturating_add(footprint.saved_logs_bytes);

        let warning_codes = self.evaluate_warnings(&snapshot, winstrata_logical_bytes);
        if !warning_codes.is_empty() {
            self.warnings_raised = self
                .warnings_raised
                .saturating_add(warning_codes.len() as u64);
        }

        let mut committed_now = 0u64;
        let mut vault_locked = footprint.vault_locked;
        if args.persist {
            match self.commit_snapshot_metrics(&snapshot, &footprint, winstrata_logical_bytes) {
                Ok((points_written, disk_delta)) => {
                    committed_now = points_written;
                    self.metrics_committed = self.metrics_committed.saturating_add(points_written);
                    self.self_plugin_written_bytes =
                        self.self_plugin_written_bytes.saturating_add(disk_delta);
                }
                Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                    vault_locked = true;
                }
                Err(err) => {
                    return Err(EngineError::new("storage_error", err.to_string()));
                }
            }
        }
        if args.persist_stats {
            self.write_private_stats()?;
        }

        let os_write = sum_ok_or_state(
            snapshot.drives.iter().map(|d| &d.os_logical_write_bytes),
            smart_cached,
        );
        let smart_write = sum_ok_or_state(
            snapshot
                .drives
                .iter()
                .map(|d| &d.smart.physical_data_written_bytes),
            smart_cached,
        );
        let top_temp = snapshot
            .drives
            .iter()
            .filter_map(|d| d.smart.temperature_c.value)
            .max();
        let max_wear = snapshot
            .drives
            .iter()
            .filter_map(|d| d.smart.wear_used_percent.value)
            .max();
        let vols_free: u64 = snapshot
            .volumes
            .iter()
            .map(|v| v.available_bytes)
            .fold(0u64, u64::saturating_add);
        let proc_self_io_write = args
            .host_pid
            .or(Some(std::process::id()))
            .and_then(|pid| snapshot.processes.iter().find(|p| p.pid == pid))
            .map(|p| p.write_bytes);

        let obj = json!({
            "drives": snapshot.drives.len(),
            "volumes": snapshot.volumes.len(),
            "vol_free": vols_free,
            "processes": snapshot.processes.len(),
            "proc_seen": snapshot.total_processes_seen,
            "proc_denied": snapshot.inaccessible_processes,
            "smart_cached": smart_cached,
            "ws_logical_w": winstrata_logical_bytes,
            "hybrid_b": footprint.hybrid_bytes,
            "vault_locked": vault_locked,
            "os_write": os_write,
            "smart_write": smart_write,
            "self_plugin_written_bytes": self.self_plugin_written_bytes,
            "proc_io_write_bytes": proc_self_io_write,
            "max_temp_c": top_temp,
            "max_wear_pct": max_wear,
            "metrics_now": committed_now,
            "metrics_total": self.metrics_committed,
            "warnings": warning_codes.len(),
            "warn_codes": warning_codes,
        });
        Ok(fit_json(obj, "warn_codes"))
    }

    fn handle_smart(&mut self, payload: &str) -> Result<String, EngineError> {
        let args: SmartArgs = parse_args(payload)?;
        if self.paused || args.budget_paused {
            self.budget_lost = self.budget_lost.saturating_add(1);
            return Ok(compact_json(&json!({
                "paused": true,
                "budget_lost_delta": 1,
                "budget_lost": self.budget_lost,
                "self_plugin_written_bytes": self.self_plugin_written_bytes,
            })));
        }

        let (snapshot, smart_cached) = self.collect_with_smart_cache(args.force_smart);
        let total = snapshot.drives.len();
        let Some(drive) = snapshot.drives.get(args.index) else {
            return Ok(compact_json(&json!({
                "drives": total,
                "index": args.index,
                "found": false,
                "smart_cached": smart_cached,
                "self_plugin_written_bytes": self.self_plugin_written_bytes,
            })));
        };

        let warnings = usize::from(matches!(
            drive.smart.health,
            HealthStatus::Warning | HealthStatus::Critical
        ));
        let obj = json!({
            "drives": total,
            "index": args.index,
            "found": true,
            "smart_cached": smart_cached,
            "id": truncate_str(&drive.device_id, 28),
            "model": truncate_str(&drive.model, 32),
            "bus": drive.bus_type,
            "media": drive.media_kind,
            "cap_b": compact_metric(&drive.capacity_bytes),
            "health": drive.smart.health,
            "wear_pct": compact_metric(&drive.smart.wear_used_percent),
            "life_pct": compact_metric(&drive.smart.remaining_life_percent),
            "spare_pct": compact_metric(&drive.smart.available_spare_percent),
            "temp_c": compact_metric(&drive.smart.temperature_c),
            "poh": compact_metric(&drive.smart.power_on_hours),
            "smart_r": compact_metric(&drive.smart.physical_data_read_bytes),
            "smart_w": compact_metric(&drive.smart.physical_data_written_bytes),
            "os_w": compact_metric(&drive.os_logical_write_bytes),
            "warnings": warnings,
            "self_plugin_written_bytes": self.self_plugin_written_bytes,
        });
        Ok(fit_smart_json(obj))
    }

    fn handle_io(&mut self, payload: &str) -> Result<String, EngineError> {
        let args: IoArgs = parse_args(payload)?;
        if self.paused || args.budget_paused {
            self.budget_lost = self.budget_lost.saturating_add(1);
            return Ok(compact_json(&json!({
                "paused": true,
                "budget_lost_delta": 1,
                "budget_lost": self.budget_lost,
                "self_plugin_written_bytes": self.self_plugin_written_bytes,
            })));
        }

        // `disk.io` skips full SMART polling by reusing OS counters + cached drive summaries.
        let snapshot = collect_platform(false);
        let mut procs = snapshot.processes;
        procs.sort_by(|a, b| {
            let ta = a.write_bytes.saturating_add(a.read_bytes);
            let tb = b.write_bytes.saturating_add(b.read_bytes);
            tb.cmp(&ta).then_with(|| a.pid.cmp(&b.pid))
        });

        let limit = args.limit.unwrap_or(3).clamp(1, 5);
        let mut top = Vec::new();
        if let Some(target_pid) = args.target_pid
            && let Some(target) = procs.iter().find(|p| p.pid == target_pid)
        {
            top.push(compact_proc(target));
        }
        for proc in procs.iter().take(limit) {
            if top.len() >= limit {
                break;
            }
            if args.target_pid == Some(proc.pid) {
                continue;
            }
            top.push(compact_proc(proc));
        }

        let footprint = Core::plugin_workspace_footprint(&self.state)
            .map_err(|e| EngineError::new("storage_error", e.to_string()))?;
        let winstrata_logical_bytes = footprint
            .data_bytes
            .saturating_add(footprint.saved_logs_bytes);
        let os_read = sum_ok_or_state(
            snapshot.drives.iter().map(|d| &d.os_logical_read_bytes),
            false,
        );
        let os_write = sum_ok_or_state(
            snapshot.drives.iter().map(|d| &d.os_logical_write_bytes),
            false,
        );

        let total_procs = procs.len();
        let obj = json!({
            "processes": total_procs,
            "proc_seen": snapshot.total_processes_seen,
            "proc_denied": snapshot.inaccessible_processes,
            "ws_logical_w": winstrata_logical_bytes,
            "os_read": os_read,
            "os_write": os_write,
            "self_plugin_written_bytes": self.self_plugin_written_bytes,
            "top": top,
        });
        Ok(fit_json(obj, "top"))
    }

    fn handle_budget(&mut self, payload: &str) -> Result<String, EngineError> {
        let args: BudgetArgs = parse_args(payload)?;
        if let Some(p) = args.pause {
            self.paused = p;
        }
        if let Some(ms) = args.min_smart_interval_ms {
            self.thresholds.min_smart_interval_ms = ms.max(100);
        }
        if args.logical_warn_bytes.is_some() {
            self.thresholds.logical_warn_bytes = args.logical_warn_bytes;
        }
        if let Some(pct) = args.wear_warn_pct {
            self.thresholds.wear_warn_pct = pct.min(100);
        }
        if let Some(temp) = args.temp_warn_c {
            self.thresholds.temp_warn_c = temp;
        }
        if let Some(pct) = args.free_warn_pct {
            self.thresholds.free_warn_pct = pct.min(100);
        }
        if args.persist_stats {
            self.write_private_stats()?;
        }
        Ok(compact_json(&json!({
            "paused": self.paused,
            "min_smart_ms": self.thresholds.min_smart_interval_ms,
            "logical_warn_b": self.thresholds.logical_warn_bytes,
            "wear_warn_pct": self.thresholds.wear_warn_pct,
            "temp_warn_c": self.thresholds.temp_warn_c,
            "free_warn_pct": self.thresholds.free_warn_pct,
            "smart_queries": self.smart_queries,
            "smart_cache_hits": self.smart_cache_hits,
            "budget_lost": self.budget_lost,
            "metrics_committed": self.metrics_committed,
            "warnings_raised": self.warnings_raised,
            "self_plugin_written_bytes": self.self_plugin_written_bytes,
        })))
    }

    fn handle_preview(&mut self) -> Result<String, EngineError> {
        if self.paused {
            return Err(EngineError::new("paused", "disk preview is paused"));
        }
        let (snapshot, smart_cached) = self.collect_disk_only_with_smart_cache();
        let footprint = Core::plugin_workspace_footprint(&self.state)
            .map_err(|e| EngineError::new("unavailable", e.to_string()))?;
        let winstrata_logical_bytes = footprint
            .data_bytes
            .saturating_add(footprint.saved_logs_bytes);
        let hybrid_bytes = footprint.hybrid_bytes.unwrap_or(footprint.data_bytes);
        let warning_codes = self.evaluate_warnings(&snapshot, winstrata_logical_bytes);

        let vols_total: u64 = snapshot
            .volumes
            .iter()
            .map(|v| v.total_bytes)
            .fold(0u64, u64::saturating_add);
        let vols_free: u64 = snapshot
            .volumes
            .iter()
            .map(|v| v.available_bytes.min(v.total_bytes))
            .fold(0u64, u64::saturating_add)
            .min(vols_total);
        let os_write = preview_metric_sum(
            snapshot.drives.iter().map(|d| &d.os_logical_write_bytes),
            false,
        );
        let smart_write = preview_metric_sum(
            snapshot
                .drives
                .iter()
                .map(|d| &d.smart.physical_data_written_bytes),
            smart_cached,
        );
        let top_temp = snapshot
            .drives
            .iter()
            .filter_map(|d| match d.smart.temperature_c.state {
                FieldState::Ok | FieldState::Cached => d.smart.temperature_c.value,
                FieldState::Unsupported | FieldState::Inaccessible => None,
            })
            .filter(|t| (-100..=300).contains(t))
            .max();
        let max_wear = snapshot
            .drives
            .iter()
            .filter_map(|d| match d.smart.wear_used_percent.state {
                FieldState::Ok | FieldState::Cached => d.smart.wear_used_percent.value,
                FieldState::Unsupported | FieldState::Inaccessible => None,
            })
            .map(|w| w.min(100))
            .max();

        let next_seq = self
            .preview_sequence
            .checked_add(1)
            .ok_or_else(|| EngineError::new("unavailable", "preview sequence exhausted"))?;
        let encoded = encode_preview_json(
            next_seq,
            unix_ns(),
            snapshot.drives.len(),
            snapshot.volumes.len(),
            vols_total,
            vols_free,
            smart_cached,
            winstrata_logical_bytes,
            hybrid_bytes,
            footprint.vault_locked,
            os_write,
            smart_write,
            top_temp,
            max_wear,
            &warning_codes,
        )?;
        self.preview_sequence = next_seq;
        Ok(encoded)
    }

    fn collect_disk_only_with_smart_cache(&mut self) -> (PlatformSnapshot, bool) {
        let now = Instant::now();
        let cooldown_active = !self.cached_drives.is_empty()
            && self.last_smart_at.is_some_and(|prev| {
                now.duration_since(prev).as_millis() < self.thresholds.min_smart_interval_ms as u128
            });
        let mut snapshot = collect_disk_only(!cooldown_active);
        if cooldown_active {
            self.smart_cache_hits = self.smart_cache_hits.saturating_add(1);
            for drive in &mut snapshot.drives {
                if let Some(prev) = self
                    .cached_drives
                    .iter()
                    .find(|d| d.device_id == drive.device_id)
                {
                    drive.smart = prev.smart.clone();
                }
            }
        } else {
            self.smart_queries = self.smart_queries.saturating_add(1);
            self.last_smart_at = Some(now);
            self.cached_drives = snapshot.drives.clone();
        }
        (snapshot, cooldown_active)
    }

    fn collect_with_smart_cache(&mut self, force_smart: bool) -> (PlatformSnapshot, bool) {
        let now = Instant::now();
        let cooldown_active = !force_smart
            && !self.cached_drives.is_empty()
            && self.last_smart_at.is_some_and(|prev| {
                now.duration_since(prev).as_millis() < self.thresholds.min_smart_interval_ms as u128
            });
        let mut snapshot = collect_platform(!cooldown_active);
        if cooldown_active {
            self.smart_cache_hits = self.smart_cache_hits.saturating_add(1);
            for drive in &mut snapshot.drives {
                if let Some(prev) = self
                    .cached_drives
                    .iter()
                    .find(|d| d.device_id == drive.device_id)
                {
                    drive.smart = prev.smart.clone();
                }
            }
        } else {
            self.smart_queries = self.smart_queries.saturating_add(1);
            self.last_smart_at = Some(now);
            self.cached_drives = snapshot.drives.clone();
        }
        (snapshot, cooldown_active)
    }

    fn evaluate_warnings(
        &self,
        snapshot: &PlatformSnapshot,
        winstrata_logical_bytes: u64,
    ) -> Vec<&'static str> {
        let mut codes = Vec::new();
        if let Some(limit) = self.thresholds.logical_warn_bytes
            && winstrata_logical_bytes >= limit
        {
            codes.push("winstrata_logical_high");
        }
        for drive in &snapshot.drives {
            if matches!(drive.smart.health, HealthStatus::Critical) {
                push_unique(&mut codes, "drive_critical");
            } else if matches!(drive.smart.health, HealthStatus::Warning) {
                push_unique(&mut codes, "drive_warning");
            }
            if drive.smart.predict_failure.value == Some(true) {
                push_unique(&mut codes, "smart_predict_failure");
            }
            if drive
                .smart
                .wear_used_percent
                .value
                .is_some_and(|w| w >= self.thresholds.wear_warn_pct)
            {
                push_unique(&mut codes, "wear_high");
            }
            if drive
                .smart
                .temperature_c
                .value
                .is_some_and(|t| t >= self.thresholds.temp_warn_c)
            {
                push_unique(&mut codes, "temp_high");
            }
        }
        for vol in &snapshot.volumes {
            if vol.kind == "fixed" && vol.total_bytes > 0 {
                let free_pct = vol.available_bytes.saturating_mul(100) / vol.total_bytes;
                if free_pct <= self.thresholds.free_warn_pct as u64 {
                    push_unique(&mut codes, "volume_free_low");
                }
            }
        }
        codes
    }

    fn commit_snapshot_metrics(
        &self,
        snapshot: &PlatformSnapshot,
        before: &WorkspaceDiskFootprint,
        winstrata_logical_bytes: u64,
    ) -> std::io::Result<(u64, u64)> {
        let mut batch = Batch::new();
        let now_ns = unix_ns();
        let mut points_count = 0u64;

        let logical_id = Id::new("disk.winstrata.logical_bytes")
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()))?;
        batch.append_metrics(
            logical_id,
            vec![Point {
                unix_ns: now_ns,
                value: i64::try_from(winstrata_logical_bytes).unwrap_or(i64::MAX),
            }],
        )?;
        points_count += 1;

        let free_total: u64 = snapshot
            .volumes
            .iter()
            .map(|v| v.available_bytes)
            .fold(0u64, u64::saturating_add);
        let free_id = Id::new("disk.volumes.available_bytes")
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()))?;
        batch.append_metrics(
            free_id,
            vec![Point {
                unix_ns: now_ns,
                value: i64::try_from(free_total).unwrap_or(i64::MAX),
            }],
        )?;
        points_count += 1;

        for (idx, drive) in snapshot.drives.iter().take(4).enumerate() {
            if let Some(temp) = drive.smart.temperature_c.value
                && let Ok(sid) = Id::new(&format!("disk.drive{idx}.temp_c"))
            {
                batch.append_metrics(
                    sid,
                    vec![Point {
                        unix_ns: now_ns,
                        value: temp as i64,
                    }],
                )?;
                points_count += 1;
            }
            if let Some(wear) = drive.smart.wear_used_percent.value
                && let Ok(sid) = Id::new(&format!("disk.drive{idx}.wear_pct"))
            {
                batch.append_metrics(
                    sid,
                    vec![Point {
                        unix_ns: now_ns,
                        value: wear as i64,
                    }],
                )?;
                points_count += 1;
            }
        }

        Core::commit_plugin_metrics(&self.state, batch)?;
        let after = Core::plugin_workspace_footprint(&self.state)?;
        let delta = after.data_bytes.saturating_sub(before.data_bytes);
        Ok((points_count, delta))
    }

    fn write_private_stats(&mut self) -> Result<(), EngineError> {
        let body = compact_json(&json!({
            "smart_queries": self.smart_queries,
            "smart_cache_hits": self.smart_cache_hits,
            "budget_lost": self.budget_lost,
            "metrics_committed": self.metrics_committed,
            "warnings_raised": self.warnings_raised,
            "self_plugin_written_bytes": self.self_plugin_written_bytes,
        }));
        Core::write_plugin_private(&self.state, "stats.json", body.as_bytes())
            .map_err(|e| EngineError::new("storage_error", e.to_string()))?;
        self.self_plugin_written_bytes = self
            .self_plugin_written_bytes
            .saturating_add(body.len() as u64);
        Ok(())
    }
}

fn volume_page(volumes: &[VolumeInfo], offset: usize) -> Result<String, EngineError> {
    let mut page = json!({ "volume_count": volumes.len(), "volumes": [] });
    for (index, volume) in volumes.iter().enumerate().skip(offset) {
        let row = json!({
            "mount": volume.mount,
            "fs": (!volume.filesystem.is_empty()).then_some(&volume.filesystem),
            "total_bytes": volume.total_bytes,
            "free_bytes": volume.available_bytes,
        });
        let list = page["volumes"].as_array_mut().expect("volume list");
        list.push(row);
        if index + 1 < volumes.len() {
            page["next_offset"] = json!(index + 1);
        } else {
            page.as_object_mut()
                .expect("volume page")
                .remove("next_offset");
        }
        if compact_json(&page).len() > MAX_FRAME_JSON_BYTES {
            if index == offset {
                return Err(EngineError::new(
                    "invalid_record",
                    "volume exceeds frame limit",
                ));
            }
            page["volumes"].as_array_mut().expect("volume list").pop();
            page["next_offset"] = json!(index);
            break;
        }
    }
    Ok(compact_json(&page))
}

fn collect_disk_only(include_smart: bool) -> PlatformSnapshot {
    #[cfg(windows)]
    {
        let volumes = windows::collect_volumes(false);
        let drives = windows::collect_physical_drives(include_smart);
        PlatformSnapshot {
            drives,
            volumes,
            processes: Vec::new(),
            total_processes_seen: 0,
            inaccessible_processes: 0,
        }
    }
    #[cfg(target_os = "linux")]
    {
        let volumes = linux::collect_volumes();
        let drives = linux::collect_block_drives(include_smart);
        PlatformSnapshot {
            drives,
            volumes,
            processes: Vec::new(),
            total_processes_seen: 0,
            inaccessible_processes: 0,
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = include_smart;
        PlatformSnapshot::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn encode_preview_json(
    seq: u64,
    sampled_ns: i64,
    drives: usize,
    volumes: usize,
    vol_total: u64,
    vol_free: u64,
    smart_cached: bool,
    ws_logical_w: u64,
    hybrid_b: u64,
    vault_locked: bool,
    os_w: Value,
    smart_w: Value,
    max_temp_c: Option<i16>,
    max_wear_pct: Option<u8>,
    warn_codes: &[&str],
) -> Result<String, EngineError> {
    let encoded = compact_json(&json!({
        "seq": seq.to_string(),
        "ns": sampled_ns.to_string(),
        "drives": drives,
        "volumes": volumes,
        "vol_total": vol_total.to_string(),
        "vol_free": vol_free.to_string(),
        "smart_cached": smart_cached,
        "ws_logical_w": ws_logical_w.to_string(),
        "hybrid_b": hybrid_b.to_string(),
        "vault_locked": vault_locked,
        "os_w": os_w,
        "smart_w": smart_w,
        "max_temp_c": max_temp_c,
        "max_wear_pct": max_wear_pct,
        "warn_codes": warn_codes,
    }));
    if encoded.len() > MAX_FRAME_JSON_BYTES {
        return Err(EngineError::new(
            "invalid_record",
            "disk preview exceeds frame limit",
        ));
    }
    Ok(encoded)
}

fn preview_metric_sum<'a, I>(iter: I, cached: bool) -> Value
where
    I: Iterator<Item = &'a MetricVal<u64>>,
{
    let mut sum = 0u64;
    let mut ok_count = 0usize;
    let mut inaccessible = false;
    for item in iter {
        match item.state {
            FieldState::Ok => {
                if let Some(v) = item.value {
                    ok_count += 1;
                    sum = sum.saturating_add(v);
                }
            }
            FieldState::Inaccessible => {
                inaccessible = true;
            }
            FieldState::Unsupported | FieldState::Cached => {}
        }
    }
    if ok_count > 0 {
        json!({
            "s": if cached { "cached" } else { "ok" },
            "v": sum.to_string(),
        })
    } else if inaccessible {
        json!({
            "s": "inaccessible",
            "v": Value::Null,
        })
    } else {
        json!({
            "s": "unsupported",
            "v": Value::Null,
        })
    }
}

fn collect_platform(include_smart: bool) -> PlatformSnapshot {
    #[cfg(windows)]
    {
        windows::collect(include_smart)
    }
    #[cfg(target_os = "linux")]
    {
        linux::collect(include_smart)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = include_smart;
        PlatformSnapshot::default()
    }
}

fn parse_args<T: for<'de> Deserialize<'de> + Default>(raw: &str) -> Result<T, EngineError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(trimmed)
        .map_err(|e| EngineError::new("invalid_input", format!("invalid json args: {e}")))
}

fn sum_ok_or_state<'a, I>(iter: I, cached: bool) -> Value
where
    I: Iterator<Item = &'a MetricVal<u64>>,
{
    let mut sum = 0u64;
    let mut ok_count = 0usize;
    let mut denied_err = None;
    for item in iter {
        match item.state {
            FieldState::Ok => {
                if let Some(v) = item.value {
                    ok_count += 1;
                    sum = sum.saturating_add(v);
                }
            }
            FieldState::Inaccessible => {
                if denied_err.is_none() {
                    denied_err = item.os_error;
                }
            }
            FieldState::Unsupported | FieldState::Cached => {}
        }
    }
    if ok_count > 0 {
        json!({
            "s": if cached { "cached" } else { "ok" },
            "v": sum,
        })
    } else if let Some(err) = denied_err {
        json!({
            "s": "inaccessible",
            "v": Value::Null,
            "os_err": err,
        })
    } else {
        json!({
            "s": "unsupported",
            "v": Value::Null,
        })
    }
}

fn compact_metric<T: Serialize>(metric: &MetricVal<T>) -> Value {
    match metric.os_error {
        Some(err) => json!({
            "s": metric.state,
            "v": metric.value,
            "e": err,
        }),
        None => json!({
            "s": metric.state,
            "v": metric.value,
        }),
    }
}

fn compact_proc(proc: &ProcessIoSample) -> Value {
    json!({
        "pid": proc.pid,
        "n": truncate_str(&proc.name, 22),
        "r": proc.read_bytes,
        "w": proc.write_bytes,
        "ops": proc.read_ops.saturating_add(proc.write_ops),
    })
}

fn truncate_str(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}

fn compact_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned())
}

fn fit_json(mut value: Value, trim_array_key: &str) -> String {
    loop {
        let encoded = compact_json(&value);
        if encoded.len() <= MAX_FRAME_JSON_BYTES {
            return encoded;
        }
        let popped = value
            .as_object_mut()
            .and_then(|obj| obj.get_mut(trim_array_key))
            .and_then(Value::as_array_mut)
            .filter(|arr| arr.len() > 1)
            .and_then(|arr| arr.pop())
            .is_some();
        if !popped {
            return encoded;
        }
    }
}

fn fit_smart_json(mut value: Value) -> String {
    let encoded = compact_json(&value);
    if encoded.len() <= MAX_FRAME_JSON_BYTES {
        return encoded;
    }
    if let Some(obj) = value.as_object_mut() {
        obj.remove("model");
    }
    compact_json(&value)
}

fn push_unique(list: &mut Vec<&'static str>, code: &'static str) {
    if !list.contains(&code) {
        list.push(code);
    }
}

fn unix_ns() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_pages_obey_frame_limit_and_preserve_every_row_and_quota() {
        let drives: Vec<_> = ('A'..='Z')
            .map(|letter| VolumeInfo {
                mount: format!("{letter}:\\"),
                filesystem: "NTFS".into(),
                kind: "fixed".into(),
                total_bytes: 1_000_000_000_000,
                free_bytes: 900_000_000_000,
                available_bytes: 800_000_000_000,
            })
            .collect();
        let mut offset = 0;
        loop {
            let text = volume_page(&drives, offset).unwrap();
            assert!(text.len() <= MAX_FRAME_JSON_BYTES);
            let page: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(page["volume_count"], drives.len());
            let rows = page["volumes"].as_array().unwrap();
            assert!(!rows.is_empty());
            for row in rows {
                assert_eq!(row["mount"], drives[offset].mount);
                assert_eq!(row["free_bytes"], drives[offset].available_bytes);
                offset += 1;
            }
            if offset == drives.len() {
                assert!(page.get("next_offset").is_none());
                break;
            }
            assert_eq!(page["next_offset"], offset);
        }
        let empty: Value = serde_json::from_str(&volume_page(&[], 0).unwrap()).unwrap();
        assert_eq!(empty, json!({ "volume_count": 0, "volumes": [] }));
    }

    #[test]
    fn sum_ok_or_state_never_invents_zero_when_denied_or_unsupported() {
        let denied = [MetricVal::<u64>::inaccessible(Some(5), "denied")];
        let v = sum_ok_or_state(denied.iter(), false);
        assert_eq!(v["s"], "inaccessible");
        assert!(v["v"].is_null());
        assert_eq!(v["os_err"], 5);

        let unsup = [MetricVal::<u64>::unsupported("no smart")];
        let v2 = sum_ok_or_state(unsup.iter(), false);
        assert_eq!(v2["s"], "unsupported");
        assert!(v2["v"].is_null());
    }

    #[test]
    fn preview_metric_sum_never_invents_zero_or_exposes_os_error() {
        let denied = [MetricVal::<u64>::inaccessible(Some(5), "denied")];
        let v = preview_metric_sum(denied.iter(), true);
        assert_eq!(v, json!({"s": "inaccessible", "v": Value::Null}));
        assert!(v.get("os_err").is_none());

        let unsup = [MetricVal::<u64>::unsupported("no smart")];
        let v2 = preview_metric_sum(unsup.iter(), true);
        assert_eq!(v2, json!({"s": "unsupported", "v": Value::Null}));

        let ok = [MetricVal::ok(100u64), MetricVal::ok(250u64)];
        assert_eq!(
            preview_metric_sum(ok.iter(), false),
            json!({"s": "ok", "v": "350"})
        );
        assert_eq!(
            preview_metric_sum(ok.iter(), true),
            json!({"s": "cached", "v": "350"})
        );
    }

    #[test]
    fn preview_worst_case_payload_fits_within_frame_limit() {
        let warns = [
            "winstrata_logical_high",
            "drive_critical",
            "drive_warning",
            "smart_predict_failure",
            "wear_high",
            "temp_high",
            "volume_free_low",
        ];
        let encoded = encode_preview_json(
            u64::MAX,
            i64::MAX,
            64,
            64,
            u64::MAX,
            u64::MAX,
            true,
            u64::MAX,
            u64::MAX,
            true,
            json!({"s": "inaccessible", "v": u64::MAX.to_string()}),
            json!({"s": "inaccessible", "v": u64::MAX.to_string()}),
            Some(-100),
            Some(100),
            &warns,
        )
        .expect("worst-case preview must fit within 940 bytes");
        assert!(
            encoded.len() <= MAX_FRAME_JSON_BYTES,
            "encoded length {} > {}",
            encoded.len(),
            MAX_FRAME_JSON_BYTES
        );
        let parsed: Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(parsed["warn_codes"].as_array().unwrap().len(), 7);
    }

    #[test]
    fn preview_v1_is_monotonic_read_only_and_paused_keeps_budget_lost_zero() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "winstrata-disk-preview-unit-{}-{stamp}",
            std::process::id()
        ));
        let locator = root.join("locator");
        let data = root.join("data");
        std::fs::create_dir_all(&locator).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let mut core = Core::open_at(&locator, None).unwrap();
        core.select_directory(&data).unwrap();
        let state = data
            .join(core.current_user())
            .join("plugins")
            .join("state")
            .join("strata.disk");
        std::fs::create_dir_all(&state).unwrap();

        let mut engine = DiskEngine::open(&state).unwrap();
        let first_raw = engine.dispatch("disk.observe", "preview-v1").unwrap();
        let first: Value = serde_json::from_str(&first_raw).unwrap();
        assert_eq!(first["seq"], "1");
        assert!(first["ns"].as_str().unwrap().parse::<i64>().unwrap() >= 0);
        assert_eq!(engine.self_plugin_written_bytes, 0);
        assert_eq!(engine.warnings_raised, 0);
        assert_eq!(engine.metrics_committed, 0);
        assert_eq!(engine.budget_lost, 0);
        assert!(!state.join("stats.json").exists());

        let second_raw = engine.dispatch("disk.observe", "preview-v1").unwrap();
        let second: Value = serde_json::from_str(&second_raw).unwrap();
        assert_eq!(second["seq"], "2");
        if second["drives"].as_u64().unwrap() > 0 {
            assert_eq!(second["smart_cached"], true);
            assert!(engine.smart_cache_hits >= 1);
        }
        assert_eq!(engine.self_plugin_written_bytes, 0);
        assert_eq!(engine.warnings_raised, 0);
        assert_eq!(engine.metrics_committed, 0);

        engine.pause();
        let paused = engine.dispatch("disk.observe", "preview-v1").unwrap_err();
        assert_eq!(paused.code, "paused");
        assert_eq!(engine.budget_lost, 0);
        assert_eq!(engine.preview_sequence, 2);

        drop(engine);
        drop(core);
        let _ = std::fs::remove_dir_all(&root);
    }
}
