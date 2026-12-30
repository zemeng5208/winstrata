# Native plugin contracts and lifecycle

[简体中文](../zh-CN/architecture/PLUGINS.md) · [Index](../INDEX.md) · [Rust host](../../core/src/plugins/mod.rs) · [Runtime](../../runtimes/src/main.rs) · [Language runtimes](RUNTIMES.md) · [Plan 014](../roadmap/PLAN.md#pr-014)

Plan 014 introduced the native package contract, dependency checks and process lifecycle. The official catalog reserves 25 identities.

<a id="desktop-monitors"></a>

## Desktop monitors in 061

The [061 Windows client checks](../records/CLIENT_061.md) found 16 implementations in the tested build. That build connected seven desktop controls.

[093](../roadmap/PLAN.md#pr-093) lists 24 non-rescue plugins in `supportedMonitors` on `/state`. Selection still depends on setup, workspace, roots, network interfaces, process scope, platform and existing grants. A live, unlocked host can [reload one plugin](PROTOCOLS.md#reload-plugin). It rechecks manifest and grants, ends the old instance and related subscriptions, and leaves siblings running. In-process collectors replace their session. External plugins retain their collection mode and get a new PID. The rescue channel stays separate.

- During onboarding, `opt-in` records the selection. On completion the host persists enablement for eligible selections. It checks the installed program, manifest and existing grants. Pending permissions block activation. A folder is required. Adding the missing interface can activate an already selected Net.
- After onboarding one selection changes the enabled state in a ready, unlocked workspace. The `changed` field identifies the single change or a retry of that selection. Removing a selection can disable an instance even after a fault or loss of scope or grants. The switch cannot issue new grants, authorize rescue or confirm deletion.
- Only live monitoring runs these instances. A live change affects the selected instance and preserves unrelated processes. A query never starts a missing instance. Desktop pause, history, stop, lock and exit release the monitoring session. This differs from pausing a single plugin through the general host API. Reopening restores preferences and leaves monitoring stopped.

<a id="sampler-controls"></a>

## 079 · Pause and resume one sampler

The market adds Process, Services and Startup to the seven monitors from 061 using the existing opt-in, built-in identity checks and permissions. Quick setup leaves them off. Require a completed setup, unlocked workspace and selected folder. Process also requires process monitoring or a list of names. Verify the saved workspace, scope and selection before starting the real binary. The desktop starts the same sampler with `--activity-view`. Keep only the successful count and latest source state (waiting, complete, partial or unavailable). Do not expose paths, service lists, startup commands or event details. Leave the compatibility files untouched. Failed reads do not advance the count. Ordinary background collection retains existing events, inventories and counts. Refuse to change a live instance between modes.

The [market](FRONTEND.md#sampler-controls) accepts `sampler-status`, `pause-sampler` and `resume-sampler` only for an enabled, authorized instance with a matching PID. Permit exactly `command`, `plugin` and `pid`. No implicit start or grant. Read status through the existing `*.observe` calls. Return a decimal count string, `phase` and `quality`. Before changing phase or subscriptions, check the child PID and positive acknowledgment. For these three samplers also check the requested phase. Reject stale PIDs, wrong phases and additional fields. Global pause releases the session. Individual pause applies only to this session. On host drop use the existing bounded stop and reap path for these three and Pulse.

## Contract

The versioned records live in `protocols`. A manifest is a named JSON object at protocol version 1.0. It carries the plugin id, display name, `plugin_version` (`major`, `minor`, `patch`), `kind`, `runtime`, capabilities, permissions, dependencies, events, and `rescue`.

A plugin id is 1 to 64 bytes. It starts with a lowercase letter and then uses lowercase letters, digits, `.` or `-`. It cannot contain `..` or end with `.`. Capability, event, and dependency ids use the same token. `exact` requires an equal version. `compatible` keeps major 0 on the same minor with a patch at least as high as required, and keeps major 1 or higher on the same major with a minor and patch at least as high as required. An update must be strictly newer.

Permissions are `event.publish`, `event.subscribe`, `history.read`, `plugin.call`, and `storage.private`. `rescue` is legal only for `strata.rescue`. Any other manifest that sets it is `rescue_isolated`. `kind` must be `third_party` for a package this host installs. `runtime` is `native` or one of the [language runtimes](RUNTIMES.md).

The host and the plugin process exchange one frame at a time on stdio: a little-endian `u32` length and then JSON, from 1 to 65,536 bytes. The operations are `ping`, `pause`, `resume`, `stop`, `disable`, `emit`, `invoke`, `read_state`, `fault`, and `result`. Text fields are at most 1,024 bytes and cannot contain control characters. The runtime reports its process id. The host compares that id with `Child::id()`.

## Host

`Core::open()` still uses the operating-system locator. `Core::open_at` is public for a caller that names the locator directory. `Core::open_plugins` requires a selected user directory and opens `<user>/plugins`. The control files are regular private files beside `core.json`. They are not inside `vault.wsv`. Plan 006 migration copies regular files in the user directory. This plan did not add a plugin migration test and does not encrypt these files.

| Path | Contents |
|---|---|
| `host.json` | Installed entries, grants, pending permissions, pins, enabled state, and the `strata.registry`, `strata.env`, and `strata.trace` enabled flags, availability, and scopes |
| `history/<id>.jsonl` | Lifecycle actions, kept to the last 1,024 lines |
| `packages/<id>/` | The running package |
| `recovery/<id>/` | The last package that was installed or successfully updated |
| `state/<id>/` | That plugin's private directory |
| `staging/<id>/` | A candidate package during update |

A package is a flat directory of regular files. Names are 1 to 48 bytes, start with a lowercase letter, and use lowercase letters, digits, `.`, `_`, or `-`. The host accepts at most 16 files and 64 KiB each, and rejects a symlink. At most 256 plugins can be installed and 64 can run.

The native program is `winstrata-runtime`. The host starts it with absolute `--manifest` and `--state` paths and sets the working directory to the private state directory. Stderr is discarded. On Unix the child environment is cleared. On Windows the child keeps the process environment, because plan 004 found that a cleared environment can stop process creation. One `ws-plugin` thread forwards frames for that child. It does not take a Core scheduler worker. Closing the host kills live children and does not mark them faulted, so the next open shows an enabled plugin as `stopped`.

## Official catalog

`list` always returns these 25 identities. `strata.registry` is the in-process watch in [Registry plugin](REGISTRY.md). `strata.env` is the in-process watch in [Environment plugin](ENV.md). `strata.trace` is the in-process file watch in [Trace plugin](TRACE.md). None of the three has a package or starts `winstrata-runtime`. `load`, `update`, `pin`, `grant`, `call`, and `ping` on them return `builtin_closed`. `uninstall` on them returns `builtin_retained`. `strata.process` is registered only when `winstrata-strata-process` is beside the runtime, and it stays disabled until enabled. Plan 022 registers `strata.services` the same way plan 018 registers `strata.process`: only when `winstrata-strata-services` is beside the runtime, and it stays disabled until enabled. Plan 023 registers `strata.startup` the same way: only when `winstrata-strata-startup` is beside the runtime, and it stays disabled until enabled. `strata.pulse` is registered only when `winstrata-strata-pulse` is beside the runtime, and it stays disabled until enabled. `strata.health` is registered only when `winstrata-strata-health` is beside the runtime, and it stays disabled until enabled. `strata.budget` is registered only when `winstrata-strata-budget` is beside the runtime, and it stays disabled until enabled. `strata.script` is registered only when `winstrata-strata-script` is beside the runtime, and it stays disabled until enabled. See [Script plugin](SCRIPT.md). `strata.filter` is registered only when `winstrata-strata-filter` is beside the runtime, and it stays disabled until enabled. See [Filter plugin](FILTER.md). `strata.tag` is registered only when `winstrata-strata-tag` is beside the runtime, and it stays disabled until enabled. See [Tag plugin](TAG.md). `strata.storage` is registered only when `winstrata-strata-storage` is beside the runtime, and it stays disabled until enabled. See [Storage plugin](STORAGE.md). `strata.net` is registered only when `winstrata-strata-net` is beside the runtime, and it stays disabled until enabled. See [Network plugin](NET.md). `strata.disk` is registered only when `winstrata-strata-disk` is beside the runtime, and it stays disabled until enabled. See [Disk plugin](DISK.md). `enable` returns `implementation_absent` for an official id that still has no implementation. `uninstall` returns `builtin_retained` for every official id, including `strata.registry`, `strata.env`, `strata.trace`, `strata.process`, `strata.services`, `strata.startup`, `strata.pulse`, `strata.health`, `strata.budget`, `strata.script`, `strata.filter`, `strata.tag`, `strata.storage`, `strata.net`, and `strata.disk`. A third-party package cannot take one of these ids or set `kind` to `builtin`. Only `strata.rescue` has batch enablement turned off.

| Id | Name | Plan |
|---|---|---|
| `strata.pulse` | StrataPulse | 24 |
| `strata.net` | StrataNet | 31 |
| `strata.trace` | StrataTrace | 21 |
| `strata.apps` | [StrataApps](APPS.md) | 35 |
| `strata.registry` | StrataRegistry | 19 |
| `strata.env` | StrataEnv | 20 |
| `strata.process` | StrataProcess | 18 |
| `strata.services` | StrataServices | 22 |
| `strata.startup` | StrataStartup | 23 |
| `strata.security` | [StrataSecurity](SECURITY_PLUGIN.md) | 37 |
| `strata.snapshot` | [StrataSnapshot](SNAPSHOT.md) | 38 |
| `strata.rules` | [StrataRules](RULES.md) | 39 |
| `strata.health` | StrataHealth | 25 |
| `strata.timeline` | [StrataTimeline](TIMELINE.md) | 41 |
| `strata.budget` | StrataBudget | 26 |
| `strata.mcp` | [StrataMCP](MCP.md) | 45 |
| `strata.rescue` | StrataRescue | 47 |
| `strata.filter` | StrataFilter | 28 |
| `strata.disk` | StrataDisk | 32 |
| `strata.script` | StrataScript | 27 |
| `strata.dependency` | [StrataDependency](DEPENDENCY.md) | 34 |
| `strata.trust` | StrataTrust | 33 |
| `strata.update` | [StrataUpdate](UPDATE.md) | 36 |
| `strata.tag` | StrataTag | 29 |
| `strata.storage` | StrataStorage | 30 |

## Lifecycle

`install` copies the package into `packages` and `recovery`, creates the private state directory, and leaves the plugin disabled. The declared permissions are granted. `load` checks that every dependency is installed and version-compatible. A disabled dependency can still be loaded. `enable` records the plugin as enabled and then starts it. A failed start can leave it enabled and `unavailable` or `faulted`.

`start` refuses a disabled plugin, a dependency cycle, and a running plugin that already provides the same capability. It starts an enabled, stopped dependency. A disabled, faulted, or unavailable dependency returns `dependency_unhealthy`. The child must answer `ping` with its own process id and the manifest version. Exit code 3 is `unavailable` and does not replace a plugin that is already running. Optional `startup.json` with `ready: false`, or an invalid `startup.json`, makes the runtime exit 3 before it reads stdin.

`pause` and `resume` keep the process and drop or restore its bus subscriptions. `stop` asks for exit 0 and leaves the plugin enabled. `disable` asks for exit 0, clears enabled, and keeps history. `fault` asks for exit 7. `uninstall` applies only to a third-party plugin. The history file remains.

`update` stages the new package. When the plugin is running, a second process health-checks the staged copy before the old process stops. A decline or a failed handshake deletes the stage and leaves the old process running. After a clean stop, the host writes `packages` and `recovery` and adopts the new process. A new permission stays `pending` and is not granted. `pin` must equal the installed version. A pin blocks every other update until `unpin`.

`recover` returns the current package when its manifest is readable and the plugin is not faulted. Otherwise it restores `recovery/<id>` and starts the plugin when it is enabled. A missing or invalid recovery copy is `dependency_unrecoverable`. `enable_batch` starts plugins that are already enabled, not running, and allowed in a batch. It does not enable a disabled plugin. `strata.rescue` stays absent.

## Permissions, calls, and events

`grant` accepts only a permission that is currently pending. `revoke` removes a grant. If the installed manifest still declares that permission, it returns to pending so a later grant can restore it. Revoking `event.subscribe` drops that plugin's bus subscriptions immediately.

`call` stays in the caller's process when the caller declares the capability. Otherwise the caller needs `plugin.call`, and the host forwards the invocation to the one running provider. A call to `strata.health` capability `health.observe` replaces the caller payload with the host snapshot described in [Health diagnostics](HEALTH.md). A call to `strata.budget` capability `budget.regulate` replaces the caller payload with the pressure snapshot in [Resource budgets](BUDGET.md), and the host applies the returned action. A call to `strata.net` capabilities `net.observe`, `net.policy`, `net.tag`, and `net.export` uses Core host-assisted handling so raw packet bytes stay inside `PacketLedger` and `Hybrid` without crossing stdio frames ([Network plugin](NET.md)). A call to `strata.disk` capabilities `disk.observe`, `disk.smart`, `disk.io`, and `disk.budget` injects `host_pid` and `budget_paused`, queries `Core::plugin_workspace_footprint` read-only (`0` bytes self-written on read-only polls), and projects `disk.health`, `disk.io`, `disk.warning`, and `disk.gap` events onto the bus ([Disk plugin](DISK.md)). Other capabilities keep the caller payload. `read_private` requires `storage.private` and asks the plugin to read one file name in its state directory. The runtime rejects `..`, a symlink, and a name outside that directory. While the resource budget is paused, `emit` returns `budget_paused` before the grant check. `EventBus::publish` is not stopped by that pause. `emit` requires `event.publish` and a declared event type. The published event uses device `local-plugin-host`, the plugin id as provider, a new epoch from each host open, and a per-plugin sequence starting at 1. `poll` returns events already queued for that plugin's declared types. The shared bus stays up when one plugin pauses.

## What this plan does not do

Separate processes, private directories, and a failed sibling are the isolation plan 014 runs for the native runtime. They are not an AppContainer, Job Object, or seccomp sandbox. Python, TypeScript, and JavaScript runtimes and their OS containment are [plan 015](RUNTIMES.md). The official default GUI is plan 016. The original plan 017 `Core::opt_in` records choices in `onboarding.json` without calling `enable` or starting collectors. The [061 desktop host](#desktop-monitors) handles activation separately. Rescue is a separate flag and is excluded from that batch. Plan 018 supplies the `strata.process` collector in [Process sources](PROCESS.md#plugin). The host registers it only when `winstrata-strata-process` is beside the runtime, and it stays disabled until enabled. Plan 019 runs `strata.registry` in process. Plan 020 runs `strata.env` in process. Plan 021 runs `strata.trace` in process. Plan 022 registers `strata.services` the same way plan 018 registers `strata.process`. The collector is specified in [Services plugin](SERVICES.md). Plan 023 registers `strata.startup` the same way. The collector is specified in [Startup plugin](STARTUP.md). Plan 024 supplies the `strata.pulse` collector in [Pulse counters](PULSE.md). The host registers it only when `winstrata-strata-pulse` is beside the runtime, and it stays disabled until enabled. Plan 025 runs `strata.health` only when `winstrata-strata-health` is beside the runtime, and it stays disabled until enabled. Plan 026 runs `strata.budget` only when `winstrata-strata-budget` is beside the runtime, and it stays disabled until enabled. The regulator is specified in [Resource budgets](BUDGET.md). Plan 027 supplies the script workbench in [Script plugin](SCRIPT.md). The host registers it only when `winstrata-strata-script` is beside the runtime, and it stays disabled until enabled. That plan does not change collection by `strata.process`, `strata.registry`, `strata.env`, `strata.trace`, `strata.services`, `strata.startup`, `strata.pulse`, `strata.health`, or `strata.budget`. Plan 028 supplies [StrataFilter](FILTER.md). The host registers it only when `winstrata-strata-filter` is beside the runtime, and it stays disabled until enabled. Plan 029 supplies tagging in [Tag plugin](TAG.md). The host registers it only when `winstrata-strata-tag` is beside the runtime, and it stays disabled until enabled. Plan 030 supplies confirmed cleanup in [Storage plugin](STORAGE.md). The host registers it only when `winstrata-strata-storage` is beside the runtime, and it stays disabled until enabled. Plan 031 supplies network observation, topology, authorized local discovery, and PCAPNG export in [Network plugin](NET.md). The host registers `strata.net` only when `winstrata-strata-net` is beside the runtime, and it stays disabled until enabled. Plan 032 supplies drive health, SMART telemetry, per-process disk I/O attribution, and workspace logical-write monitoring in [Disk plugin](DISK.md). The host registers `strata.disk` only when `winstrata-strata-disk` is beside the runtime, and it stays disabled until enabled. Plan 033 registers the disabled [StrataTrust](TRUST.md) when its native program is beside the runtime. The remaining collectors are plans 035 through 047. The market is plan 043. Signed updates and transactional rollback are plan 044. Rescue behavior is plan 047. Full GUI replacement is [AG-64](../../AGENTS.md#ag-64), recorded as plan 053. It is not implemented here and it is not plan 016's acceptance. Plan 053 adds no implementation plan ID. E2E-06, E2E-11, and E2E-15 are not complete. The evidence is in the [engineering record](../records/STATUS.md).

Plan 034 adds the disabled native [StrataDependency](DEPENDENCY.md) program. Its existing host capability boundary checks the caller, provider, file, process, workspace and vault for every trace and page. The plugin owns sampling and graph interpretation.

Plan 035 adds the disabled native [StrataApps](APPS.md) program (`winstrata-strata-apps`), checking caller/provider grants, unlocked vault, and authorized roots on every `apps.observe`, `apps.session`, and `apps.profile` call while projecting lifecycle events onto the shared `EventBus`.

Plan 036 adds the disabled native [StrataUpdate](UPDATE.md) program (`winstrata-strata-update`), observing Windows KBs, drivers, optional features, update errors, pending restart markers, and cache/residual size strictly read-only with host scope/vault/grant checks and `EventBus` projection.

Plan 037 adds the disabled native [StrataSecurity](SECURITY_PLUGIN.md) program (`winstrata-strata-security`), observing Windows security posture, certificates, authorized ACL attributes, and non-system loaded modules strictly read-only with host boundary checks and `EventBus` projection.

Plan 038 adds the disabled native [StrataSnapshot](SNAPSHOT.md) program (`winstrata-strata-snapshot`), providing manual scoped full/incremental snapshots, paginated diffs, integrity-checked import/export with explicit plaintext-conversion authorization, and default-off automation with zero bundled presets.

Plan 039 adds the disabled native [StrataRules](RULES.md) program (`winstrata-strata-rules`), running user-defined visual rules, multi-source correlation windows, numeric/string thresholds, and local notification queues strictly read-only with zero bundled presets.

Plan 041 adds the disabled native [StrataTimeline](TIMELINE.md) program (`winstrata-strata-timeline`), providing multi-track historical timelines, zoom bucketing, gap and confidence markers, source jumps, strictly analysis-only playback (`system_side_effects: 0`), and authorized JSON/CSV range exports.

Plan 045 adds the disabled native [StrataMCP](MCP.md) program (`winstrata-strata-mcp`), authenticating local-only agents (`stdio`/loopback), rejecting LAN/WAN callers, dynamically managing authorized tools, enforcing per-agent budgets, and auditing local encrypted history queries.

<a id="shared-activity"></a>

## 080 · Share one real sample between Process and Apps

The first pair of [U04 consumers](../roadmap/UPGRADE.md#collection) uses the existing `PluginHost` and built-in protocol. The authenticated desktop command `shared-activity` accepts only its name and the current `sourcePid` and `appsPid`. Paths, process rows and grants come from the host. Ordinary plugin calls cannot issue private transfer commands.

Each delivery is bound to one host. Before sampling, after receipt and before delivery, verify user workspace, protection, saved and active scope, both built-in manifests and original grants, user selection and live instances. Pause, budget suspension, lock and revocation block delivery. State reads inspect child handles without sampling. Reap the exited instance, record the fault and preserve user intent. Only an explicit view request refreshes the unlock session.

The next [Process](PROCESS.md#shared-activity) snapshot supplies rows for the view and images for [Apps](APPS.md#shared-activity). Check each row before grouping by observed path. Validate canonical path, base protections and parent directory handle. Inspect each canonical program path once. Return both PIDs, sequence and nanosecond sample time as decimal strings, available precision, partial status and program groups. A group supplies name, path, length, nullable allocation and a list of PIDs, start times and process names. No history record. Drop the result when the 3 s budget expires. Track other sources and field projections in [OI-067](../records/OPEN_ITEMS.md#oi-067).

<a id="activity-readers"></a>

## 081 · Share the next sample across pending views

The desktop registers only requests with the session cookie and exact command shape. Each host has its own registry bound to one user and workspace. The source and fields are fixed to the Process and Apps result above, with native precision and next-sample timing. Both provider PIDs must match. The client cannot supply paths, filters, grants or extra fields. A single-use ticket holds only a weak reference to the registry and a serial number. It grants no read access.

At most 16 requests may be outstanding per host. Keep the registry lock separate from the desktop session lock and release it before IPC or path checks. The first reader validates access and scope and fixes the `requests` count immediately before sending `take`. Each waiting reader must independently pass the original authorization checks to receive the same read-only result. Later requests require a new sample, sequence and time. The 3 s budget starts at the first registration in a group. Errors remain distinct from empty samples.

Lock, grant changes, scope changes, pause, provider exit and workspace closure invalidate pending deliveries. Restoring permission cannot replay an old ticket. Release pending data on completion or cancellation of the last ticket. The browser discards late responses after cancellation. An issued synchronous read stays under the original deadline. Ordinary state reads never trigger sampling.

<a id="shared-dependencies"></a>

## 085 · Desktop dependency requests

Authenticated `shared-dependencies` accepts only `sourcePid`, `dependencyPid`, `op` and operation-specific fields. Use `programs` without arguments for an on-demand list. Supply `paths` for `trace`, plus `sample` and `offset` for `page`. A single reader uses `clear` with `sample`. Return the [dependency graph](DEPENDENCY.md#shared-modules) or an explicit error. Replacement or revocation invalidates old pages. These operations require opt-in for both providers and no additional Apps grant. Ordinary plugins retain `dependency.inspect`. Only the host can transfer modules. [086](DEPENDENCY.md#dependency-readers) extends the 081 registry to group lists and graphs separately by operation and ordered selection. Check each reader number. See [OI-067](../records/OPEN_ITEMS.md#oi-067).

<a id="security-view"></a>

## 087 · Independent and shared security checks

[Security status](SECURITY_PLUGIN.md#live-security) uses the 081 registry. Within a user’s restricted workspace host, match the Security instance, module choice, optional Process instance and original ordered paths. Only requests registered before collection starts share a reading. Keep 16 requests across the queue and the three-second budget. The first reader triggers collection. Recheck vault, consent, enabled state, current instances, `history.read`, `storage.private`, scope and resolved paths for every recipient. Reject links, reparse points, nonlocal paths and duplicate targets. Release after the last reader. Reselection cannot revive old requests. Process pause, exit and withdrawal invalidate requests that depend on it. Global lock and scope changes clear all requests.

Internal transfer uses the existing Process framing. Public calls keep manifest and argument checks. Internal instructions cannot be passed to `security.observe`. Failure and final frames clear temporary content. No new resident tasks, history points or storage format. General scheduling across consumers remains in [OI-067](../records/OPEN_ITEMS.md#oi-067).

## 089 · Two views of one Process observation

[Program details](DEPENDENCY.md#program-details) use the existing host queue. Register the list and Activity together. Reject both if fewer than two of 16 slots remain. Keep the 3 s budget from the earlier registration. Separate requests may also join. Match the user, workspace, trusted host, Process instance, scope and identical next-sample semantics.

Fix both groups before requesting the sample. Keep IPC and path checks outside the registry lock. Verify current instances, grants and permission generations independently. Transfer the raw frame once to the other group. Project results separately and authorize every delivery. Cancellation, revocation or expiry invalidates affected requests. Release after the last reader. Later requests cannot reuse a completed observation. Graph and Security reads retain their own sampling rules.

<a id="resource-preview"></a>

## 090 · One resource preview for pending readers

The desktop registers Pulse, Health and Budget by PID on the existing host. The fixed preview fits one slot of the shared 16-request, three-second registry. Matching requests received before work starts share one immutable result. A later reader obtains new diagnostic counters and may still see the same Pulse sequence and measurement time. No new sampler or history record is created.

Check the user, workspace, vault, collection scope, saved opt-ins, grants, running instances and request lifetime before reading, after plugin calls and before delivery to each reader. A process watch and program paths are unnecessary. A change of authorization, pause or exit invalidates the affected requests and the preview CPU baseline. The last reader releases the shared result. The host keeps one separate CPU baseline for the next comparison. Host and plugin calls run outside the registry lock.

Read the latest published [Pulse frame](PULSE.md), attached counters, host CPU and RSS once per group. [Health](HEALTH.md) counts measurements and faults. [Budget](BUDGET.md) evaluates a copy of the regulator. Only the host returns selected values through the [desktop command](PROTOCOLS.md#resource-preview). The existing independent diagnostic actions remain available.

<a id="disk-preview"></a>

## 091 · One disk and storage preview for pending readers

The desktop registers Disk and Pulse by PID on the existing host. The fixed preview uses one slot in the shared 16-request, three-second registry (`View::Disk`). Matching requests received before work starts share one immutable `DiskPreview`. Later readers start a new group. 093 includes `strata.storage` in `MONITORS` and `monitor_candidate`. Explicit enablement and reload are separate from preview. Cleanup confirmation and threshold ladders stay in Core.

Before reading, after plugin calls and before delivering to each reader, verify the user, workspace, unlocked vault and generation, `host_restricted`, `saved.complete`, active and saved `collection_scope` equality, saved opt-ins, grants (`storage.private` and `history.read`), `!budget_paused`, running phases and matching provider PIDs. Neither process watches nor non-empty root lists are required. A change to `strata.disk` invalidates only `View::Disk`, without disrupting Process, Apps, Dependency, Security or Resource previews; a change to `strata.pulse` invalidates `View::Resources` and `View::Disk`; lock or scope changes clear all pending groups. The last reader releases `Arc<DiskPreview>`. All host checks and plugin IPC run outside the registry lock.

The host calls `invoke_raw` directly with `preview-v1` on [Disk](DISK.md#disk-preview), bypassing `disk_call` (no bus event, no `live.sequence` increment, no disk writes), reads the latest [Pulse `live-v1` frame](PULSE.md#disk-preview) and queries Core's read-only [storage preview](STORAGE.md#disk-preview). Public `PluginHost::call` rejects `preview-v1`. Only the host returns selected values through the [desktop command](PROTOCOLS.md#disk-preview). Existing independent Disk, Pulse and Storage actions remain available.

<a id="shared-persistence"></a>

## 092 · Share Services and Startup across Security and Dependency

The [U04 group for services, drivers, tasks and startup entries](../roadmap/UPGRADE.md#collection) connects running `strata.services` and `strata.startup` collectors to `strata.security` (`shared-persistence`) and `strata.dependency` (optional 7-key `shared-dependencies` `trace`) on the existing 16-request, three-second registry (`View::Persistence` and `View::Graph`). All host validation and plugin IPC run outside the registry lock.

Concurrent `shared-persistence` `op: "open"` requests group strictly by `(servicesPid, startupPid, securityPid)` (excluding initial `kind`) so readers requesting different initial categories share one capture. Each reader receives a distinct `reader` ID (`1..=16`; `reader` and `requests` are emitted when `count >= 2` and omitted for a single reader). `op: "open"` calls `trust_unlocked()` and always resets `flaggedOnly = false`; `op: "page"` calls `trust_access(false)` so paging never renews the idle lock. Before and after every operation, the host verifies user, workspace, unlocked vault, `host_restricted`, `saved.complete`, active and saved scope equality with `!scope.roots.is_empty()` (no `watchProcesses` required for Services, Startup or Security), `!budget_paused`, running phases, provider PIDs, `history.read` and `storage.private`, generation, and `readers.accepts(reader)`. An individual `clear` removes only that reader; `persistence-v1/forget` is sent only when `live.is_empty() && !activity_readers.pending(group)` (or on the next host check, revocation, pause, exit or shutdown).

When an open `View::Persistence` group and a `View::Graph` group bind the same `servicesPid` (or `startupPid`), sealing the first group pairs them (`State::PairedPersistence`) to reuse one `Arc<ServiceSample>` or `Arc<StartupSample>` while authorizing each consumer independently.

[ERR-192](../records/modules/core.md#err-192) · Pair only provider PIDs still awaiting measurement. A group cannot forward a frame inherited from an earlier group to a later registrant. Failed first-page transfer or validation clears the host cursor and calls `forget` to release plugin chunks and cache.

Host security boundary and invalidation isolation:

- `core/src/plugins/mod.rs::invoke_payload` blocks public `PluginHost::call` payloads starting with `activity-v1/` on `strata.services` and `strata.startup` (alongside `strata.process`), `persistence-v1/` on `strata.security`, and `services-v1/` or `startup-v1/` on `strata.dependency` (returning `permission_denied`), reinforcing strict JSON deserialization at public entry points.
- `ActivitySessions::selection_changed`, `PluginHost::invalidate_activity` and `reap_activity_providers()` include `strata.services` and `strata.startup` (calling `release_idle_persistence()`).
- `Queue` tracks `services_generation` and `startup_generation` independently of pure-process `graph_generation`. `Queue::cancel(Some(id))` on `strata.services` invalidates only `View::Persistence` and `View::Graph` groups referencing `services: Some(_)`, and on `strata.startup` invalidates only groups referencing `startup: Some(_)`, never disrupting Process, Apps, Pulse, Resources, Disk, standalone Security, or pure Process+Dependency graphs. Global lock or scope changes clear all pending groups. See [desktop protocol](PROTOCOLS.md#shared-persistence), [Services](SERVICES.md#shared-persistence), [Startup](STARTUP.md#shared-persistence), [Security](SECURITY_PLUGIN.md#shared-persistence) and [Dependency](DEPENDENCY.md#shared-persistence).

<a id="u07b-lifecycle"></a>

## 102 · U07-B on-demand sleep/wake and backoff fault isolation

`core/src/plugins/lifecycle.rs` (`#![forbid(unsafe_code)]`, zero background threads) adds two deterministic mechanisms to `PluginHost`:

- **Sleep/wake without losing the first event**: Before stopping an idle child-process plugin, `PluginHost::sleep_plugin` moves `live.subscriptions` (retaining each `EventBus` bounded queue and sequence cursor) into `dormant`. `EventBus` continues buffering incoming events (recording `GapReason::Lost` on overflow, never silently dropping). `wake_plugin` / `wake_pending` / `poll` / `call` re-check authorization, vault lock state, and `event.subscribe` grants, restart the child via `start_mode`, and return the original `Subscription` vector with zero unsubscribe/resubscribe gap. `strata.rescue` is hard-excluded (`rescue_excluded`), in-process plugins (`strata.registry`/`strata.env`/`strata.trace`) are excluded (`in_process_unsupported`), and active jobs or pending writes return `busy`. `disable`, `uninstall`, `revoke(event.subscribe)`, scope changes, and vault lock clear dormant buffers immediately. Auto-sleep defaults off (`sleep_idle_secs: null`).
- **Exponential-backoff fault isolation**: `FaultState` uses caller-supplied `Instant` values (`max_attempts = 5`, `1s -> 2s -> 4s -> 8s -> 16s`, capped at `60s`, `stable_window = 60s`). Reaching `max_attempts`, built-in plugins enter `RecoveryPending` and invoke existing `recover(id)` from `recovery/<id>/` once (subsequent crash before `stable_window` enters `Quarantined`); third-party plugins enter `Quarantined` directly without silent self-heal or permission expansion. Quarantining emits a `GapReason::Lost` marker and bounded `history/<id>.jsonl` audit entry without affecting sibling plugins or restarting `EventBus`. `reset_fault(id)` clears fault state explicitly without granting new permissions.
- **Compatible reporting**: `PluginReport.phase` keeps existing values (`"stopped"` / `"faulted"`). Detailed lifecycle state is exposed incrementally via `PluginHost::lifecycle_status` / `lifecycle_snapshot` and the desktop `lifecycle-v1` command. Process merging for same-permission read-only plugins is intentionally excluded pending separate measurement.
