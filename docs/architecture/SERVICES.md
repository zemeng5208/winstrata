# Services plugin

[简体中文](../zh-CN/architecture/SERVICES.md) · [Plugin host](PLUGINS.md) · [Process sources](PROCESS.md) · [Service control plane](SERVICE-KERNEL.md) · [Plan 022](../roadmap/PLAN.md#pr-022)

Plan 022 is `plugins/strata-services`. The binary is `winstrata-strata-services`. The plugin id is `strata.services`. It reuses the native frame protocol. It adds no frame operation and no new external crate. `windows-sys` 0.61.2 is already approved and is used only on Windows.

## Registration

`PluginHost` registers `strata.services` only when `winstrata-strata-services` is a regular file beside the runtime. The entry is builtin, version 1.0.0, and disabled until enabled. Its grants are `event.publish` and `storage.private`. `uninstall` stays `builtin_retained`. Collection by `strata.process` and `strata.registry` is unchanged.

The collector is read-only. It does not create, start, stop, or delete a service, and it does not load a driver. `CatalogHost` still returns `image_absent`. [OI-014](../records/OPEN_ITEMS.md#oi-014) stays open.

The official shell already lists the plugin. This plan adds no page, theme, or visual system. [GUI_SOURCES.md](../records/GUI_SOURCES.md) is unchanged.

## Collector

Events go to the private `events.jsonl`. They are not published with `emit`. `invoke` of `services.observe` returns the sample count and the event count. Pause stops samples. Disable and stop join the thread, write the bytes `joined` to `released`, and exit 0.

[071](../records/STATUS.md#pr-071) writes `state.json` once per session and on summary changes or deletion. Identical counts never suppress service or driver events. Read live counts with the existing call. The compatibility count is saved on the first sample, every 30 seconds on successful samples, on pause and on normal exit. A crash can leave an older count. Failed reads and denied permissions remain distinct from a successful empty list.

[079](../records/STATUS.md#pr-079) · The [worker](../../plugins/sampler_control.rs) acknowledges pause and resume. The existing background mode finishes the current capture and compatibility checkpoint before confirming pause. One command fits in the queue. Use Pulse's 2.6 second acknowledgment limit within the existing three-second host deadline. Block while paused, sample on resume and retain the 200 ms interval. Reject a lost worker, timeout or failed checkpoint. Stop closes the sender and joins the thread. See [market live mode](PLUGINS.md#sampler-controls).

## Sources

The provider is `windows.scm` on Windows and `procfs` on Linux. The device is `strata.services`. `precision_ns`, user, and process are omitted. A pid stays inside evidence, not a `ProcessRef`.

Windows uses `EnumServicesStatusExW` for `SERVICE_WIN32` and `SERVICE_DRIVER`, and `QueryServiceConfigW`. Access denied on the manager is a `SourceFailure` gap plus one `service.permission` event, and that failure does not delete prior rows. A per-service config failure keeps the status and marks the event partial with `config-unavailable`.

[085 Program dependencies](DEPENDENCY.md#shared-modules) reuses this read-only implementation on demand and preserves configuration time and permission gaps. It starts no service monitoring task and writes no service events.

[088](../records/STATUS.md#pr-088) starts with 64 KiB of aligned memory. On a partial read Windows reports the remaining length. Restart with a strictly larger buffer using the kernel doubling rule up to 256 KiB. Report source failure for an incomplete enumeration without inferring deletion. Query configuration only for the retained 1,024 entries per kind and keep the truncation flag. Copy each result before reusing one aligned 8 KiB buffer. Keep state and errors for individual denials. No configuration cache. See [ERR-179](../records/modules/strata-services.md#err-179).

Linux reads running cgroup units that end in `.service`, skipping `user@*.service`, and reads `/proc/modules`. It does not call `systemctl`, and it does not treat unit files as running. Empty lists are successful empty observations. Unreadable cgroups skip the service diff. `EACCES` on `/proc/modules` does not emit `driver.unloaded`. This authoring host's pid 1 is `tini`. That is not a permission denial.

## Events

The first sample emits `service.state` or `driver.state` for rows already present. An already stopped service is not recorded as a stop. An already installed service is not recorded as a creation. Later changes use `service.created`, `service.deleted`, `service.started`, `service.stopped`, `service.start-type`, `service.config`, `service.failure`, `driver.loaded`, `driver.unloaded`, and `driver.removed`.

`service.stopped` is the stop record deferred by plans 010 and 018. It is emitted once. A truncated sample does not invent deletions.

Linux is active-only. A disappeared service is `service.stopped`, not `service.deleted`. A disappeared module is `driver.unloaded`. Windows is a complete inventory. A missing service is `service.deleted`, plus `service.stopped` when it was not already stopped. A missing driver is `driver.removed`, plus `driver.unloaded` when it was running.

## Limits that remain

Startup items and scheduled tasks are [plan 023](STARTUP.md). E2E-03 and E2E-14 are not complete. Windows 10 and Windows 11, signed driver load, Secure Boot, and HVCI were not run.

<a id="shared-persistence"></a>

## 092 · Shared read-only view

[Shared persistence](PLUGINS.md#shared-persistence) adds a `Readers` single-waiter slot (`Mutex<Option<Waiting>>` + `sync_channel(1)` + `Arc/Weak` ticket) on the existing 200 ms `ws-services` sampler thread (`Progress::observe` and `sample_loop`, zero new threads). Under `--activity-view` it performs zero disk writes; background `ServiceTracker`, `events.jsonl` and `state.json` remain unchanged.

`next_shared_sample()` joins an in-flight capture completing after registration (`after = Some(now_ns)` + `control.notify(None, read)`), bounded to `2,000 ms` within the 2.6 s pause acknowledgment and 3 s host budget without preempting `pause`. In Windows-only `plugins/strata-services/src/windows.rs`, `sampled_unix_ns` is recorded at capture completion (matching Linux `strata-services/src/linux.rs` and Windows `strata-startup/src/windows.rs`) so an in-flight SCM enumeration can be joined rather than triggering a second scan.

The plugin embeds `plugins/activity_transfer.rs` (`MAX_TRANSFER = 384 × 1,023 = 392,832 B`) for host-only `invoke_raw` `activity-v1/{take,next,clear}` (blocked from public `PluginHost::call` by host `invoke_payload`). When `phase != "running"`, commands other than `clear` drop transfer state and return `Err("paused")`; non-invoke frames clear `transfer`; `read_state` stays rejected in `view_only` mode. Rows sort deterministically by `(kind, name)`, headers report exact `totalServices` and `totalDrivers`, and oversized payloads split the byte budget evenly across services and drivers with remainder sharing (`truncated = true`) so drivers are never starved. Windows retains the 088 `ERR-179` bounded SCM enumeration (64→256 KiB, `MAX_EACH = 1024`, aligned 8 KiB `ConfigBuffer`, per-item `config_error`), and the Linux technical reserve retains `/proc/*/cgroup` and `/proc/modules` (`Coverage::ActiveOnly`, `evidence = "procfs"`).
