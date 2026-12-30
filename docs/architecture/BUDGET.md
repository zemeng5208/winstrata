# Resource budgets

[简体中文](../zh-CN/architecture/BUDGET.md) · [Index](../INDEX.md) · [Plugin host](../../core/src/plugins/mod.rs) · [Plan 026](../roadmap/PLAN.md#pr-026)

Plan 026 adjusts CPU, memory, and queue limits under measured pressure, pauses and resumes `emit`, and marks loss. The program is `winstrata-strata-budget`. It uses the existing native frame protocol: absolute `--manifest` and `--state` paths, and one JSON frame at a time. It does not add a frame operation, a permission, or a crate from outside the workspace. The Windows reading uses the pinned `windows-sys` 0.61.2 feature `Win32_System_ProcessStatus`, the same crate version StrataPulse already links.

## Registration

`PluginHost::open` registers `strata.budget` only when that program is a regular file in the same directory as the runtime given to the host. The entry is builtin, version 1.0.0, and disabled. Its only grant is `storage.private`. It declares `budget.regulate` and no events. Third-party `install` still returns `builtin_closed`. `uninstall` still returns `builtin_retained`. Without the program, `enable` still returns `implementation_absent`.

Enable starts the regulator process. The host does not grant `event.subscribe` or `event.publish`. Pause and resume of the plugin frame keep the process. A frame pause returns `action=keep` and does not append a regulation line or apply a new limit. Disable and stop reply, write the bytes `joined` to `released`, and exit 0. A new host starts unpaused. The pause flag is not stored in `host.json`.

## Limits

Plan 007 ceilings stay in place. This plan does not raise workers, queues, subscriptions, admission, or batch size. The adjustable budgets cannot exceed 1,000,000 CPU ppm, 4,194,304 KiB of memory, or 65,536 queued events. Those three defaults equal the ceilings, so a normal process holds. Zero is a valid tight limit.

A caller of `budget.regulate` may send `cpu_ppm`, `mem_kib`, `queue`, `plugin`, and `plugin_queue`. An empty payload keeps the current limits. `plugin=none` clears the single plugin target. `plugin=<id>` with `plugin_queue=<n>` stores one plugin queue budget. `keep` and `none` are sentinels, not plugin ids. A measurement key from the caller is `invalid_input`. A value above a ceiling is `invalid_limit`. A padded number is rejected.

## Pressure

The host replaces the caller payload with one snapshot of at most 1,024 bytes. It reads this process, not a number supplied by the caller. On Linux the resident set is `VmRSS` from `/proc/self/status`, and CPU time is measured in nanoseconds with `CLOCK_PROCESS_CPUTIME_ID`. On Windows the resident set is `GetProcessMemoryInfo` `WorkingSetSize`, and CPU time is `GetProcessTimes` in 100 ns units. Any other operating system reports those readings absent. An absent reading is not replaced with zero.

The first CPU sample is a baseline and does not pause. A later sample is parts per million of elapsed wall time. The measured value is not capped at 1,000,000, because more than one thread can run at once. The limit ceiling stays 1,000,000. Queue pressure is the sum of the attached bus queue and the attached scheduler queue when that source is present. A missing bus or scheduler stays absent and is left out of the sum. One plugin budget is that plugin's subscription backlog, and only while that plugin is running.

The regulator compares the snapshot with the stored limits. Queue pressure wins, then memory, then CPU, then the one plugin backlog. A present reading above its limit pauses. Entering that pause sets `loss=1`. The same pause with an unchanged bus loss count sets `loss=0`. If bus loss increases while the regulator is still paused, `loss` is 1 again. When every present reading is within its limit, a pause that is in force resumes, and otherwise the action is hold. The same line is appended to `regulation.jsonl` in the private state directory. At 1 MiB the log is renamed to `regulation.prev.jsonl` before the next append, and one previous generation is kept.

The host publishes the loss marker. The plugin does not. The marker is a protocol `Record::Gap` with `GapReason::Lost` and no range, on device `local-plugin-host`, provider `strata.budget`, the host epoch, and a sequence starting at 1. A repeated pause does not invent another hole. An earlier overflow gap on another source stays `Lost`. The host sets `budget_paused` on pause and clears it on hold or resume. While that flag is set, `emit` returns `budget_paused` before the grant check. `EventBus::publish` is not stopped. After resume, `emit` from this plugin still returns `permission_denied`, because the manifest does not declare `event.publish`.

## What this plan does not do

Plan 026 omitted disk I/O, network, storage and GUI refresh budgets. Later [Net](NET.md) and [Disk](DISK.md) accounting remains distinct from a unified budget. That gap is [OI-051](../records/OPEN_ITEMS.md#oi-051). This plan does not read another process's CPU or resident set. Service and driver snapshots, drive health, and a GUI page stay outside this plan, in [OI-047](../records/OPEN_ITEMS.md#oi-047). File and registry collectors keep the separate buses from plan 009. This plan does not attach those buses. [OI-048](../records/OPEN_ITEMS.md#oi-048) stays open. Sustained pressure remains plan 048. [061 quick setup](FRONTEND.md) selects Budget. A manual `budget-query` invokes `budget.regulate` on the running instance. The [desktop startup sample](#desktop-startup) is independent of this evaluation. E2E-08 and E2E-15 are not complete.

## Verification

The Linux authoring host did not run Windows tests. Windows Server 2022 later satisfied [OI-050](../records/OPEN_ITEMS.md#oi-050). The [061 Windows 11 checks](../records/CLIENT_061.md) covered the live desktop controls. [OI-001](../records/OPEN_ITEMS.md#oi-001) remains open.

<a id="desktop-startup"></a>

## Desktop startup

On the first authenticated state request the [desktop host](../../apps/desktop/src/startup.rs) captures one sample. The performance page also works with all plugins disabled. With an available workspace the host appends one line of JSON to `<selected-root>/<user-id>/logs/desktop-startup.log` through Core. Before selection the sample stays in memory and is saved after a successful choice. Exiting without a choice discards it. Failed writes are visible and do not trigger repeated appends. The file counts toward log thresholds and follows confirmed cleanup. It is a local plaintext diagnostic containing only numeric counters and timestamps, separate from encrypted monitoring payloads.

Version 1 records Unix milliseconds, elapsed microseconds from bridge initialization through first state preparation, process CPU microseconds, resident and peak resident KiB and logical read/write bytes. Unavailable readings are null. The elapsed time includes waiting for the browser to open the page. It does not measure first paint. The sample excludes separate WebView, services and plugins. [Full performance acceptance](../roadmap/ACCEPTANCE.md#section-10) still requires measuring the complete process tree and representative workloads. [Before and after](../records/STATUS.md#pr-059).

An orderly exit before the first state or location request records `closedBeforeStateUs` with `elapsedUs` set to null if an existing workspace is available. This duration includes the close path. Exclude it from successful startup comparisons. Forced termination before the first sample can leave no record. [Regression](../records/modules/desktop.md#err-057).

[061](../records/STATUS.md#pr-061) · The existing launch record adds nullable `treeProcesses`, `treeGaps`, `treeRssKiB`, `treeCpuUs`, `treeReadBytes`, `treeWriteBytes`, `serviceRssKiB` and `serviceCpuUs`. Only the connected server is sampled separately. At most 512 tree entries and 65,536 table entries are considered. Unknown totals stay null. Summed working sets can count shared pages more than once. The record covers one moment, excludes later launches and contains no process identity.

[092 · ERR-194](../records/modules/core.md#err-194) · For identified members, count one gap per process missing RSS, CPU or I/O counters or causing overflow. Keep the affected field empty and retain other verified totals. Unresolved membership still invalidates all tree totals.

If another session holds the exclusive workspace lock, the new window shows a localized busy message. Its startup sample stays in memory. After the other window exits, the next refresh or orderly close tries to save the original counters through Core. A window closed while the lock is still held cannot append to that workspace. A pending sample is never written to an alternate directory. [ERR-086](../records/modules/desktop.md#err-086).

## 090 · Current limits in a preview

[Resource preview](PLUGINS.md#resource-preview) runs the existing decision function against a snapshot of the current limits, pause state and loss marker. Host CPU, RSS and queues drive the estimate. The system memory ratio is for display only. A separate preview baseline keeps the first regular CPU evaluation independent. No change to limits, scheduling, report sequence, loss markers or stored data.

<a id="u07b-plugin-budgets"></a>

## 102 · U07-B per-plugin resource budgets

`core/src/plugins/budget_policy.rs` (`#![forbid(unsafe_code)]`, zero background threads) persists optional per-plugin limits in protected control file `plugin-budgets.json` (`<= 64 KiB`, `schema_version: 1`, reusing `files::write_json`). Unknown schema versions fail closed with `unsupported_version` without overwriting the file.

- **Schema**: `PluginBudget { cpu_ppm, mem_kib, io_bytes_per_sec, queue_limit, max_retries, sleep_idle_secs }`. Every limit stays at or below the Plan 026 ceilings (`1_000_000` ppm, `4_194_304` KiB, `65_536` queue) plus bounded `io_bytes_per_sec <= 10 GiB/s`, `max_retries` in `1..=20`, and `sleep_idle_secs` in `1..=86_400` (default `None` = auto-sleep disabled). `strata.rescue` is excluded (`rescue_excluded`).
- **Single-PID counters**: `core/src/resources.rs` adds `ProcessResources::for_pid(pid)` using existing pinned `windows-sys = "=0.61.2"` (`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`) on Windows and a pure std `/proc/<pid>/{status,stat,io}` read-only reserve on Linux. Unavailable counters stay strictly `None` (never fabricated as `0`).
- **Tiered degradation (scoped per plugin)**: Reaching `>= 80%` enters `Warn` (counts warnings only). Exceeding `100%` enters `Pause`, pausing **only that plugin's** `emit()` and publishing one `GapReason::Lost` attributed to that plugin's `provider` without setting global `budget_paused` or disturbing healthy siblings. Sustained breaches (`>= 3`) escalate to `Sleep` only when `sleep_idle_secs` is explicitly configured and the plugin is idle.
