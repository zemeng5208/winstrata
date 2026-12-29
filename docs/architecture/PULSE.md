# Pulse counters

[简体中文](../zh-CN/architecture/PULSE.md) · [Collector](../../plugins/strata-pulse/src/main.rs) · [Host](../../core/src/plugins/mod.rs) · [Plan 024](../roadmap/PLAN.md#pr-024)

Plan 024 runs StrataPulse in `plugins/strata-pulse`. The program is `winstrata-strata-pulse`. It uses the existing native frame protocol: absolute `--manifest` and `--state` paths, and one JSON frame at a time. It does not add a frame operation, a protocol permission, or a dependency.

Direct prerequisites 010, 012, 014, and 016 are already on main. This plan does not implement plans 020, 021, 022, 023, 025, 026, 027, or 032.

## Registration

<a id="plugin"></a>

`PluginHost::open` registers `strata.pulse` only when `winstrata-strata-pulse` is a regular file in the same directory as the runtime given to the host. The entry is builtin, version 1.0.0, and disabled. Its grants are `event.publish` and `storage.private`. Third-party `install` still returns `builtin_closed`. `uninstall` still returns `builtin_retained`. Without that adjacent file, `enable` still returns `implementation_absent`.

`strata.process` keeps its own adjacent-file check. `strata.registry` stays in process. Enabling pulse does not start those collectors, and their sample paths are unchanged.

## Sample

The collector samples about every 200 ms on a `ws-pulse` thread. A reading is one of `measured`, `baseline`, `unsupported`, or `failed`.

A measured reading has an integer value and a source. A baseline is a counter that has been seen once and does not yet have a delta. Unsupported means this host has no such source, or this collector has no reader for that API. Failed means the source was present and the read or the arithmetic did not produce a value. Baseline, unsupported, and failed readings have no value. A missing counter is not stored as 0.

CPU usage is the delta of busy ticks over total ticks, in parts per million. Busy excludes idle and iowait. The first sample is baseline. Memory total, available, and used come from `MemAvailable` on Linux and `GlobalMemoryStatusEx` on Windows. Used is total minus available only when both values were read and available does not exceed total. Swap total is recorded from `SwapTotal` when that line exists, including a real 0. Load is the one-minute load average in milli-units when `/proc/loadavg` exists.

Frequency, CPU temperature, hwmon, battery capacity, battery power, and RAPL energy are read from sysfs when the files exist. A 0 frequency file is not treated as a measurement. GPU busy percent and VRAM come from DRM sysfs when those files exist. An idle GPU that reports 0 percent is measured. A missing DRM counter is unsupported with reason `no_counter`.

Hardware performance counters use `perf_event_open` for cycles and instructions. The collector tries each online CPU, then one counter for this process. Denial is `perf_denied`. Any other open failure is `perf_unavailable`. The first successful read is baseline. Later reads store the delta. A partial CPU set uses source `perf.cpu.partial` and records how many CPUs opened.

Process count, the eight highest RSS values, and the eight highest CPU-tick deltas are kept in the sample document. Per-process rows are not metric series. The first process-CPU sample is baseline. A process whose RSS cannot be read is omitted from the RSS list and the sample is marked limited. This collector does not emit `process.started` or any other process-lifecycle event.

On Windows the same document is filled from `GetSystemTimes`, `GlobalMemoryStatusEx`, `CallNtPowerInformation`, `GetSystemPowerStatus`, and Toolhelp plus `GetProcessTimes` and `GetProcessMemoryInfo`. In 061, PDH adds GPU engine utilization, dedicated memory in use and thermal zones. D3DKMT queries dedicated capacity by adapter LUID. A generic thermal zone supplies a sensor reading. CPU temperature requires a CPU-specific source. Load, swap, RAPL and perf stay unsupported with reason `reader_absent` or `no_loadavg` or `no_swap`. `reader_absent` means this collector does not call that API. It does not mean the device reported the counter missing. Battery percent 255 and the no-battery flag stay unsupported and have no value. [OI-046](../records/OPEN_ITEMS.md#oi-046) tracks the Windows GPU, VRAM, and thermal readers.

Drive SMART, logical and physical writes, and wear belong to `strata.disk` in plan 032 ([Disk plugin](DISK.md)). This collector does not read them and does not invent them.

<a id="sensor-cadence"></a>

### [075](../records/STATUS.md#pr-075) · Temperature and battery cadence

Each Linux development session has at most one scan in flight. The first sample starts the existing thermal zone, [hwmon](https://docs.kernel.org/hwmon/sysfs-interface.html) and power readers on a Rust standard-library thread. The 200 ms loop checks [is_finished](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html#method.is_finished) without waiting on the device. Wait at least ten monotonic seconds after collecting a result before starting another scan. Skip missed intervals. Pause and disable collect any outstanding scan in a final frame under the existing flush and acknowledgement limits. Worker creation failure or panic yields `failed` with `sensor_worker`. Windows retains its existing counters and cadence.

Each scan contributes to exactly one sample. Frame `unix_ns` records when the sampler takes that group of readings and starts assembling the frame. Individual devices have no inferred internal timestamps. Intervening frames omit the four fields. Only measured values contribute to measurement counts, peaks and Hybrid. Equal measurements on consecutive scans remain distinct. The live summary separately retains the last two temperature fields. Failure and missing support replace previous values without supplying zero.

The `summary` response keeps six columns and a 1,024-byte limit. Current readings still carry ID, status, value, unit, source and reason. Between scans the last measured temperature has status `cached` and the original frame time as decimal nanoseconds in the final column. The desktop accepts this variant only for the two temperatures and converts the time to integer `observedAtMs`. Overview and Telemetry label the last reading in local time. Old desktops ignore values with unfamiliar statuses. New desktops accept old collectors. The cache status never enters samples, historical files, metrics or exports.

<a id="live-frame"></a>

## Following a sample from Overview to Telemetry

[083](../records/STATUS.md#pr-083) reuses the running worker and the existing `pulse.observe` grant. Request `live-v1` for a JSON array `[sequence, sampledNs, storage, rows]` of at most 1,024 bytes. The worker numbers each frame with the existing history counter. One lock covers the sequence, time and up to eight rows. Storage describes progress at query time. It cannot certify that this frame was saved. Before the first frame both numbers are zero and rows are empty. Pause clears live rows and cached temperatures and blocks live requests. Resume preserves the counter.

The desktop checks the running instance, fields, units and statuses. The bridge returns `sourcePid` and a `sample` with decimal strings for `sequence` and `sampledNs`. An old counter response or an oversized frame reported as `too_wide` selects the existing `summary` and `storage` calls without assigning a sequence. The bridge rejects malformed frames.

Open Telemetry & Budget from Overview to check the sequence and local time. Both views share up to 24 observed CPU points. Repeated reads of the same frame on one instance add only one point. Different samples may have identical values or times. Missing samples stay absent. Telemetry labels legacy trends drawn by refresh. Leaving both pages, hiding the view, locking, pausing, disabling, changing instances or failing a query releases the trend. With automatic vault locking enabled, manual refresh still checks host state once per second. Views never write samples. Health and Budget keep their own host process measurements.

[084](../records/STATUS.md#pr-084) · A running process can precede its first measurement after start or resume. Only a successful reply from the same instance with a null `sample` and an empty `readings` array triggers extra reads of the existing frame. Use the same timer for at most four reads after 200, 400, 800 and 1,000 ms. Stop at the first frame, including a CPU baseline. Manual refresh then stays idle and automatic refresh follows the selected interval. At the limit, Telemetry suggests Refresh and Overview links to it. Navigation, hiding, pause, lock or instance change cancels the wait. This adds no sampling worker, history point or saving permission.

## History

[072](../records/STATUS.md#pr-072) collects up to eight samples for compatibility. Check a two-second monotonic deadline from the first queued sample at each loop. Flush on pause and normal shutdown. A crash can lose the uncommitted tail. Group measured points by series and sort by time within each group for the existing lossless encoder. Preserve observation order for JSON and running peaks. The telemetry page and live counters refresh independently of the saved files. The collector [acknowledges pause](../records/modules/core.md#err-106) after handling the tail and releasing the session. On a 2.6 s timeout it returns failure.

[074](../records/STATUS.md#pr-074) · Open Telemetry & Budget. The existing Pulse badges and alerts show the first pending batch, last saved batch, live-only protection, incomplete save or a gap after recovery. Use Refresh or open Settings to check the storage location. A failed write drops that batch. The next batch tries again without duplicating an uncertain commit. Plan 074 queried `pulse.observe` separately for `storage` and `summary`. Plan 083 retains this path for compatibility. An older collector returns an unknown save status. Plan 074 provided live display only. Plan 077 adds opt-in encrypted saving for one session. Existing plaintext files stay untouched. A normal desktop pause, stop or host release now sends the bounded Pulse stop request before forced cleanup.

Starting in 093, Hybrid commits history. Pulse no longer appends `history.jsonl`, rotates `history.prev.jsonl` or replaces `latest.json`. Existing files remain untouched. Only changed peaks update `peaks.json`. Unsupported and baseline readings do not move a peak. `samples` holds the last published sample number in this session. Gaps are possible. The single-plugin pause command stops new samples and leaves the process running. [Desktop pause](PLUGINS.md#desktop-monitors) releases the session. Disable and stop join the `ws-pulse` thread, write `joined` to `released`, and exit 0.

Measured values are also committed through [`PluginMetricWriter`](CORE-STORAGE.md#plugin-metric-writer) into the plan 012 metric store. On Windows the canonical `\\?\` prefix is removed before the workspace anchor is opened. The series id is `pulse.` plus the reading id, for example `pulse.memory.total.bytes` and `pulse.cpu.usage.ppm`. The state directory must be `<user>/plugins/state/strata.pulse`. With `vault.wsv` present, the collector works in memory and cannot write metrics or plaintext history directly. In an unencrypted workspace a sample without measured values is `private_only` and adds no metric point. These observations are not published with `emit`. By default `pulse.observe` returns sample, measured and unsupported counts. The desktop command `pulse-query` requests `summary` from the running instance. It reads the in-memory view for CPU usage, used and total memory, GPU usage, used and total dedicated memory, CPU temperature and maximum sensor temperature. Only measurements and explicitly identified last temperature readings carry values.

### [077](../records/STATUS.md#pr-077) · Encrypted workspaces

Unlock in Settings, choose a scope, enable Pulse in the plugin market and start live monitoring. In Telemetry & Budget choose Save for this session. Check the measurement count and commit, then choose View performance history to search by metric and time. Stop saving returns to live display only. Opt in again after desktop pause, stop, explicit lock, scope change, revocation, exit or reopen.

The sampler acknowledges between frames. Queue measured scalars from new frames only. An already running Linux temperature and battery scan still feeds the live view. Exclude cached values, baselines, failures, unsupported readings and process details. Queue up to 16 frames with at most 1,024 bytes per row. Reuse the native supervisor and `pulse.observe`. Reserve `archive-v1/begin`, `end` and `take/<last received sequence>` for internal use. Read up to eight frames every 1.4 seconds and up to two batches after freezing. A sequence acknowledges transfer. Only a successful [Core commit](CORE-STORAGE.md#plugin-metric-writer) counts as saved.

Overflow and write failure retain the first unconfirmed time. After recovery commit a gap with the new data. Stop automatic saving after three consecutive failed batches. Check storage and opt in again under the same scope. Never replay an uncertain batch. Abrupt exit or sustained failure can lose unconfirmed frames and a gap still in memory. See [open work](../records/OPEN_ITEMS.md#e2e-10).

Plan 024 supplied the counters. [061 quick setup](FRONTEND.md) selects Pulse alongside [Health](HEALTH.md) and [Budget](BUDGET.md). The performance page supports manual and timed refresh and suspends queries while hidden.

## Verification

On this Linux x86_64 host the pulse tests read `/proc/stat`, `/proc/meminfo`, and `/proc/loadavg`. This host has no DRM GPU counter, cpufreq, thermal zone, hwmon, battery, or RAPL directory, so those readings are unsupported. The observe test required a measured memory total, available memory no greater than that total, used memory equal to the difference, a CPU delta from 0 through 1,000,000 ppm, a process count of at least one, a baseline CPU reading with no value in the first history line, peaks for memory total, a committed hybrid series `pulse.memory.total.bytes`, and no hybrid series for an unsupported GPU reading. Pause held the sample count. Disable wrote `joined`. Counts for the workspace run are in the [engineering record](../records/STATUS.md).

The original Linux host did not run Windows tests. The [061 Windows 11 checks](../records/CLIENT_061.md) later observed changing GPU usage, dedicated memory and a thermal zone. CPU temperature was unavailable on that device. E2E-08 remains open.

## 090 · Preview time

[Resource preview](PLUGINS.md#resource-preview) uses the existing live-v1 decoder, now in Core. The frame sequence and timestamp identify the measurement. Repeated previews retain that identity and cached temperatures stay separate. The memory ratio uses measured used and total bytes from that frame. An absent measurement leaves the ratio unavailable. The preview leaves sampling cadence and history unchanged.

<a id="disk-preview"></a>

## 091 · Shared disk preview pairing

[Disk preview](PLUGINS.md#disk-preview) reuses the same `live-v1` frame decoder without modifying `strata.pulse`. It carries `pulseSequence`, `pulseSampledNs`, storage progress and the eight-reading breakdown (`measured`, `cached`, `unavailable`) alongside the Disk snapshot and Core storage thresholds. Cached temperatures remain excluded from `measured`, missing initial frames return `unavailable`, and sampling cadence and history remain unchanged.

<a id="pulse-buffer"></a>

## 098 · Pending Pulse history and save interval

In unencrypted workspaces, [Plan 098](../records/STATUS.md#pr-098) stores the Pulse save interval in host-owned `pulse-interval.json` (`version: 1`, `revision`, `seconds` in `60 | 300 | 1800`, defaulting to `300` s / 5 minutes). The collector receives only the validated period from the trusted host, buffers measured frames up to the active deadline or memory bound (`4 MiB`), and flushes on deadline, explicit save, interval change, pause, scope change, or clean stop.

- **Buffer controls**: Desktop sessions use `pulse-buffer-status`, `pulse-buffer-save`, and `pulse-buffer-interval` ([PROTOCOLS.md](PROTOCOLS.md#pulse-buffer-protocol)). Changing the interval flushes pending frames from the previous period first and verifies `revision`; a concurrent change returns `revision_conflict` without overwriting newer settings, and a persistence failure rolls the live period back.
- **Merged pending history**: `history-v1` `pulse` and `pulse_page` accept an optional `pending_pid` for the running unencrypted `strata.pulse` instance. Core captures a bounded tail snapshot from the collector (`buffer-v1/read/{capture,slice,close}`), merges pending and committed Hybrid points in exact `(unix_ns, value)` order, reports `tail: { count, gap, blocked }` plus per-point `pending`, and releases the tail view on `close`.
- **Fault retry sequence preservation ([ERR-245](../records/modules/core.md#err-245))**: `PluginMetricWriter::commit_buffered` passes the actual committed sequence (`commit: u64`) inside the write lock so `Pending::submit` updates confirmed frames and `commit` together even when a compatibility metadata file (`samples.tmp` / `peaks.json`) fails; subsequent metadata repair skips empty batches and never replays committed points.
- **Unapplied choice retention**: In `/telemetry`, `PulseBuffer` tracks an unapplied selection as `{ seconds, revision }`. Status refreshes and manual saves preserve the unapplied choice; only a confirmed `pulse-buffer-interval` update (or `revision_conflict`) clears it, while a changed server revision flags `staleChoice` until the user chooses again.
