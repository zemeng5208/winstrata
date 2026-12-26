# Disk Plugin (`strata.disk`)

[简体中文](../zh-CN/architecture/DISK.md) · [Index](../INDEX.md) · [Plugins](PLUGINS.md) · [Budgets](BUDGET.md) · [Data](DATA.md) · [Engineering status](../records/STATUS.md)

Plan 032 implements the built-in drive health, SMART telemetry, I/O attribution, and workspace logical-write monitoring plugin **`strata.disk`** (`StrataDisk`, `PL-19`), running out-of-process in binary `winstrata-strata-disk`.

---

## 1. Registration & Process Isolation

- `winstrata-core` registers `strata.disk` automatically only when the `winstrata-strata-disk` executable (`winstrata-strata-disk.exe` on Windows, `winstrata-strata-disk` on Linux) sits beside `winstrata-runtime`. Without that adjacent binary, `strata.disk` reports `implementation_absent`.
- The collector speaks the standard version-1 stdin/stdout `PluginFrame` protocol with `Core::plugin_workspace_footprint`, `Core::commit_plugin_metrics`, and `Core::write_plugin_private`. Read-only invocations perform **zero disk writes** (`self_plugin_written_bytes == 0`).
- Capabilities: `disk.observe`, `disk.smart`, `disk.io`, `disk.budget`.
- Events projected onto `EventBus`: `disk.health`, `disk.io`, `disk.warning`, `disk.gap` (`GapReason::Lost` when paused under budget regulation).

---

## 2. Explicit Three-Way Write Distinction & Honest Telemetry

`StrataDisk` strictly separates three distinct write quantities and **never fabricates `0`** when an OS counter, privilege, or controller pass-through is missing or denied:

1. **`ws_logical_w` (`winstrata_logical_bytes`)**: Actual byte footprint managed inside the active user's WinStrata workspace (`data/databases`, `data/events`, `data/metrics`, `data/captures`, `data/snapshots`, `data/indexes`, and saved `logs/`), computed read-only by `Core::plugin_workspace_footprint` without creating files or touching `Hybrid`.
2. **`os_write` (`os_logical_write_bytes`)**: OS-level block/disk performance write bytes (`IOCTL_DISK_PERFORMANCE` on Windows; `/proc/diskstats` sectors on Linux), tagged `FieldState::Ok` / `FieldState::Cached`, `FieldState::Inaccessible` (e.g., Win32 `ERROR_ACCESS_DENIED` code `5`), or `FieldState::Unsupported` (`value: null`).
3. **`smart_write` (`physical_data_written_bytes`)**: Controller-reported physical flash/NAND write bytes from NVMe Health Log (`0x02` via `StorageDeviceProtocolSpecificProperty`) or ATA SMART (`IOCTL_STORAGE_PREDICT_FAILURE` attribute `241`). Missing attributes, USB/virtual/RAID bridges, unelevated raw pass-through denial, or unprivileged Linux sysfs remain `unsupported` or `inaccessible` with `value: null`.

Per-process I/O attribution uses Win32 `CreateToolhelp32Snapshot` + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `GetProcessIoCounters` (or Linux `/proc/<pid>/io`), counting denied processes in `proc_denied` without substituting zeros. Notice that OS process write counters (`GetProcessIoCounters`) include stdout IPC pipe traffic to the host runtime, so plugin disk writes are accounted separately as `self_plugin_written_bytes`.

---

## 3. Cooldown Caching, Threshold Warnings, and Budget Pauses

- **SMART cooldown cache**: `min_smart_interval_ms` defaults to `15_000` ms (`15s`), preventing redundant hardware SMART IOCTLs during rapid polls (`smart_cached: true`), overridable via `force_smart: true` or `disk.budget`.
- **Budget pause & gap**: Under host `budget_paused` or plugin `disk.budget { "pause": true }`, `disk.observe`, `disk.smart`, and `disk.io` skip OS/hardware probes, increment `budget_lost`, and emit `disk.gap` (`GapReason::Lost`).
- **Threshold warnings**: `disk.budget` configures `logical_warn_bytes`, `wear_warn_pct`, `temp_warn_c`, and `free_warn_pct`, emitting `disk.warning` events when breached.
- **Metrics persistence & Vault boundary**: `disk.observe { "persist": true }` writes series points via `Core::commit_plugin_metrics`. When `vault.wsv` is locked, writes are skipped cleanly (`vault_locked: true`, `metrics_now: 0`) without failing observation.

---

## 4. Open Boundaries

[061](../records/CLIENT_061.md) connects `/disks` to a running Disk instance. Automatic `disk.observe` requests use the fixed `volumes_only` option and retrieve up to 26 volumes in pages. Free space reflects the caller’s quota. Automatic refresh stops while hidden and runs no SMART or process I/O probes. Separate manual requests can read SMART, I/O or budget status. Missing readings stay empty.

Elevated Windows NVMe/ATA tests, USB/RAID bridge limits and the full [PR 042](../roadmap/PLAN.md#pr-042) page remain tracked by [OI-047](../records/OPEN_ITEMS.md#oi-047), [OI-051](../records/OPEN_ITEMS.md#oi-051) and [OI-063](../records/OPEN_ITEMS.md#oi-063).

<a id="disk-preview"></a>

## 091 · Shared read-only preview

[Disk preview](PLUGINS.md#disk-preview) adds an internal `disk.observe` payload `preview-v1` invoked only by the host through `invoke_raw` (rejected by public `PluginHost::call`). It runs a dedicated read-only collector (`collect_disk_only_with_smart_cache`, `force_smart = false`): Windows calls `collect_volumes(false)` (fixed and RAM drives only, never removable, network or optical drives) plus `collect_physical_drives(!cooldown_active)`, Linux calls `collect_volumes()` plus `collect_block_drives(!cooldown_active)`, and both targets skip `collect_processes()`.

The preview reuses the existing `last_smart_at` / `cached_drives` / `min_smart_interval_ms` SMART cooldown cache and monotonic `preview_sequence`, never writes `stats.json`, never commits Hybrid metrics, and leaves `warnings_raised`, `budget_lost`, `metrics_committed` and `self_plugin_written_bytes` unchanged. When paused it returns `Err("paused")`. `os_w` is freshly sampled (`cached = false`); `smart_w` preserves `cached = smart_cached`; unavailable or denied fields stay `null` and never fabricate `0`. The compact internal response stays within 940 bytes (`MAX_FRAME_JSON_BYTES`, worst-case ~565 B) without dropping fields.
