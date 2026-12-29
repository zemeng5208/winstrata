# WinStrata incremental upgrade plan

[简体中文](../zh-CN/roadmap/UPGRADE.md) · [Index](../INDEX.md) · [Active plan](PLAN.md) · [Verification and rollback](#delivery)

**[Plan 067](PLAN.md#pr-067) · 2026-12-13 · Product baseline [b5ddbde](https://github.com/zemeng5208/winstrata/commit/b5ddbde5e37cf2fa2f312e6ddd7dc69d04251d46) (plan 065)**. Upgrade the existing product in place. Product goals guide the design. Timings, buffer sizes, candidate versions and performance targets are engineering proposals. This plan leaves the product, data, dependencies, gates and merge order unchanged. There are no post-upgrade measurements yet.

## In one minute

1. **Show live detail and keep compact history.** Collect each source once. Group history by application, combine repetitions and let users inspect important changes.
2. **Avoid writes before compressing.** Skip unchanged snapshots. Combine routine records in bounded memory and compress with the existing Zstd implementation. Persist essential audits promptly.
3. **Reduce detail after a day.** Progressively summarize older routine data after 24 hours. Protect existing history, important records and manual holds separately. Explain irreversible effects first.
4. **Make defaults usable immediately.** Ship one official policy with GUI, script and user-agent controls. Show a live 2D network and a separate universe of saved history. Both link to evidence.
5. **Switch one small part at a time.** Measure, change, compare with existing results and switch back on failure. Preserve all 25 plugins. Prioritize writes and memory. Deliver visualizations independently.

> Example history card. “Browser 10:00–10:10 · 10,000 cache writes, 128 MB · 1 new startup entry.” Open the entry for before and after values. The 128 MB belongs to observed browser activity. Settings → Self-monitoring separately reports WinStrata's own writes. This is illustrative.

[Measurements](#baseline) · [Existing code](#reuse) · [Collection](#collection) · [Algorithms and routing](#pipeline) · [App history](#history) · [Memory and disk](#storage) · [Open interfaces](#extensions) · [GUI and graphs](#views) · [Sources](#sources) · [Delivery](#delivery)

<a id="baseline"></a>

## 1. Keep a reproducible starting point

[Windows run](https://github.com/zemeng5208/winstrata/actions/runs/49146405515) · [Harness](https://github.com/zemeng5208/winstrata/blob/3a49b4e44a6f3259fc1a45f387708eafd937303b/core/tests/all_live.rs) · [Sampler](https://github.com/zemeng5208/winstrata/blob/3a49b4e44a6f3259fc1a45f387708eafd937303b/.github/scripts/sample.py). Separate benchmark branch on the product base above, Windows Server 2022, Release. Five seconds of warm-up and 60 seconds of sampling per phase. The host checked 25/25 `running` every second. 22 plugins used processes. Trace, Registry and Env ran inside the host. Totals include the test host and 22 conhost processes. Scope covered a test directory and a specified loopback interface. No desktop WebView2. On-demand functions could be idle. Concurrent operation at full load remains untested.

| Sequential phases in one session | CPU seconds | Mean logical cores | Mean summed RSS MB | Process logical writes MB | VM disk writes MB |
|---|---:|---:|---:|---:|---:|
| Idle | 26.406 | 0.440 | 367.22 | 90.116 | 39.838 |
| 2 writes/s × 4096 bytes | 29.000 | 0.483 | 372.35 | 88.769 | 45.209 |
| 100 writes/s × 4096 bytes | 32.266 | 0.538 | 373.43 | 90.323 | 85.120 |

- Idle per minute. Process 72.014 MB / 0.324 cores, Startup 15.771 MB / 0.045 cores, Pulse 2.312 MB / 0.035 cores, Services 0.019 MB / 0.035 cores. The first two account for **97.4%**. Attribute writes to individual paths before drawing conclusions about particular files.
- Summed RSS counts shared pages repeatedly. Idle conhost RSS totaled about 245.59 MB. Launch code already uses `CREATE_NO_WINDOW`. Verify ownership and private pages before estimating savings.
- MB means 10⁶ bytes. Process I/O includes pipes. VM counters include the OS and load generator. Caching coalesces and defers writes. There was no product-off control and history grew between phases. These numbers cannot establish NAND writes, SSD life lost or typical annual writes.

<a id="reuse"></a>

## 2. Extend the implementation in place

**Upgrade constraints.** Before each change, inventory callers, readers, writers, settings, errors, GUI entries and regression cases on the latest base. Preserve uncommitted work and unrelated functions. Extend existing functions, plugins and pages first. No directory replacement, database reset, configuration reset, overwriting unknown versions, hand edits to generated output or removing tests to accommodate new behavior. Teach new readers to handle old records first. Move writers one at a time. Keep the old path until its replacement is verified.

| Entry point from repository root | First change | Behavior to preserve |
|---|---|---|
| `sample_loop/write_sample` in `plugins/strata-process/src/session.rs` | Keep the 200 ms interval for like-for-like tests. Serve `tree.json` and `samples` state from memory, track meaningful changes, fetch trees on demand and checkpoint for compatibility when required | Full thread, module, parent and lifetime events. Preserve extra on-demand desktop detail in `apps/desktop/src/processes.rs` |
| `plugins/strata-startup/src/session.rs` | Compare sorted inventory facts ignoring timestamps and counters alone. Safely update `inventory.json` on initialization and genuine changes | `resume` comparisons across restarts. Distinguish empty, corrupt, incomplete and deleted states. Keep the last valid baseline on failure |
| `plugins/strata-services/src/session.rs` | Skip redundant summary and sample counter writes. Serve status from the active session | Before and after service and driver state, clear failure reporting |
| `plugins/strata-pulse/src/session.rs` and `core/src/lib.rs` | Each sample now batches one point per series, reopens Hybrid through `commit_plugin_metrics` and also maintains private history, latest, peaks and counts. Batch multiple points per series, use a Core session and retire redundant writes after migrating readers | Preserve peaks, availability, restart and range queries. Private plaintext must never bypass the vault |
| `core/src/hybrid/{mod,writer,series,compress}.rs` | Keep transactions, writer locks, recovery, delta coding and dictionaries. Measure opening, replay, index copies and lock waits before optimizing verified bottlenecks | Existing journal positions, CRCs, segments, encryption and multi-process consistency. Still check generations and revisions alongside old writers |
| `core/src/index.rs`, `core/src/bus.rs` and `core/src/runtime.rs` | Extend `search_index/object_profile/relation_graph`, `EventBus` and the scheduler with merged reads, shared subscriptions and budgets | Scope, order, source gaps and legacy protocols. No second database or resident agent |
| `core/src/plugins/`, `apps/desktop/src/{bridge,host}.rs` and `packages/ui/compose/` | Add capabilities to existing hosts, bridge, slots and pages. Complete one workflow before expanding | Seven current desktop monitor switches, independent plugin lifecycles, recovery GUI, languages and layout |

Review plugin `tests/observe.rs` cases that read `tree.json`, `inventory.json`, `latest.json`, `history.jsonl` and `peaks.json` directly. Add equivalent user workflows for live reads, recovery after restart and visible failures. Maintain compatibility for legitimate file consumers. Compare both paths on one input with the candidate computing differences in memory only. Keep one authoritative write to production data.

<a id="collection"></a>

## 3. Eight shared data families, independent plugins

The groups map the entire [official catalog](../architecture/PRODUCT.md#section-4) by PL number. Start with existing providers and let analysis plugins subscribe on demand, avoiding repeated enumeration. All 25 identities are covered.

| Family | Sources and consumers | Official approach |
|---|---|---|
| Processes, threads, modules | 07 Process → 04 Apps, 21 Dependency, 10 Security, desktop | Lifetime and module events plus existing snapshot reconciliation. Fetch expensive details on demand. Require ETW coverage evidence before replacing polling |
| Files and directories | 03 Trace → 04 Apps, 11 Snapshot, 22 Trust | Reuse watchers and file identity. Use scoped directory notifications, reconcile affected folders on overflow and keep file contents out of history |
| Registry and environment | 05 Registry, 06 Env → 09 Startup, 23 Update | Share key notifications, reread changed values and distinguish user, machine and registry view |
| Network | 02 Net → 24 Tag, 12 Rules, live network page | Reuse connection, interface and in-memory packet data. Track traffic deltas separately from connection state. Update live within scope |
| Resources and sensors | 01 Pulse → 13 Health, 15 Budget, desktop | Share counters. Propose 1 s foreground and 5 s subscribed background display intervals, 10 s temperature and battery updates. Calculate peaks from original samples |
| Disk, I/O, device health | 19 Disk → 01 Pulse, 25 Storage | Share OS counters. Request SMART on demand or every 30 minutes subject to device cooldown, permissions and support |
| Services, drivers, tasks, startup | 08 Services, 09 Startup → 10 Security, 21 Dependency | Combine SCM and registry notifications with incremental verification. Keep existing collectors where notifications are insufficient |
| Software, updates, trust, dependencies | 04 Apps, 23 Update, 22 Trust, 21 Dependency → 14 Timeline | Refresh affected inventory on install changes, check on demand and reconcile while idle. Cache signatures by file identity and version |

18 Filter selects, 12 Rules correlates and notifies, 24 Tag records evidence, 25 Storage manages retention, 13 Health and 15 Budget measure and control resources. 20 Script and 16 MCP share authorized interfaces. 17 Rescue stays off by default. A live host in a benchmark grants no rescue access.

### Sharing and cutover

- Register subscriptions with `PluginHost`. Key them by user, workspace, source, granted scope, authorization generation, fields, precision and time semantics. Coalesce identical concurrent requests. Satisfy the highest compatible precision, project fields and recheck each recipient. Separate users and trust boundaries. On revocation stop delivery, invalidate caches and discard unauthorized pending data. Release dedicated resources after the last subscription and monitoring task ends.
- Prefer reliable events and use counters for continuous quantities. Subscribe before taking a baseline with a known position, then replay intervening events. Record gaps and reconcile affected scope after overflows, reconnection, resume or sequence jumps. A fresh state cannot reconstruct intervening actions. Keep current collection with a visible warning if notifications fail. Require coverage, latency, peak and attribution comparisons before switching.
- Schedule acquisition, presentation and archival independently. Provide one versioned policy with per-source and per-plugin overrides. Preview affected subscriptions, precision, memory and writes. Show effective settings, overrides and degradation reasons. Expose scene detection, trigger and switching interfaces without preset gaming or other automation scripts.

<a id="pipeline"></a>

## 4. Established algorithms for filtering, classification and routing

Existing collection → scope and identity → base protection → authorized live stream / history rules → attribution and class → grouped aggregates → compression → optional encryption → Hybrid commit

Live display and storage have separate switches. Reject disallowed collection at the source. Live-only observations stay out of temporary files, indexes, error logs, script input files, the universe and permanent caches. A separate minimal authorization audit channel excludes filtered payloads.

| Step | Reuse | Decision and failure behavior |
|---|---|---|
| 1. Protection | `CollectionScope`, [Filter](../architecture/FILTER.md) `protect` and [Net](../architecture/NET.md) `PacketLedger` | Suppress self-feedback and keep external changes to the product. Untagged raw packets may only stay briefly in the authorized memory ledger. Rules, scripts and pins cannot restore rejected data |
| 2. Rule lookup | Existing equality and path prefix semantics, Rust `HashSet` and `BTreeMap` | Index process, app, path, event, protocol, IP, port and interface. Exclusions win. OR within an include field, AND across fields. Respect Windows identity and directory boundaries. Evaluate Aho–Corasick only for demonstrated multi-keyword bottlenecks |
| 3. Attribution and class | Existing type enums, object index, decision tables and [Rules](../architecture/RULES.md) | Classify by source type, action, object, app and importance. Prefer validated object IDs, package identity and process start evidence over inferences. Retain provenance for unknowns. Weak guesses must never cause discards |
| 4. Versioned routing | Existing publish/subscribe, priority queues and batch rules | After scope and exclusions, check protected tags, important events, specific user rules and type defaults in that order. Resolve user-rule conflicts by explicit priority then stable ID. One persistence route per fact with multiple read-only consumers. Explain the matched rule and reason |
| 5. Exact deduplication | [Protocol](../architecture/PROTOCOLS.md) `(device, provider, epoch, sequence)`, bounded sets and committed positions | Count deliveries of the same event once. Report conflicting content for the same key. Join sources only by established correlation IDs and retain evidence. Ten thousand actual repetitions still count ten thousand |
| 6. Grouping | Fixed windows, session windows, hash grouping and streaming `count/sum/min/max/first/last` | Group by app, object or class, operation, outcome and time bucket. Record state transitions and durations. Split failures from successes. Keep sums and counts for means, use time weighting for irregular gauges. Split at counter resets. Missing samples stay missing |
| 7. Policy release | [Script](../architecture/SCRIPT.md) batching and version management | Compare old and new results on authorized in-memory inputs before atomic activation. Bound batch time, bytes and output count. Keep legacy `batch.txt`, `WFB1` and `stats.json` out of the new primary path. Warn and retain protective policies when safe delivery to scripts is unavailable |

**Per-plugin and per-type choices.** Allow authorized full detail, essential fields, grouped statistics or live-only. Keep verifiable details for installations, removals, process starts and exits, key registry and permission changes and authorized security events. Group routine cache activity, repeated queries and connections. Keep first and last occurrence, count and first cause for repeated errors. Essential fields cover time, subject, action, result, necessary before and after differences, source and completeness. Importance alone grants no access to content, sensitive arguments or packets.

**Routing fixture.** 10,000 actual cache writes, 2 same-ID redeliveries, 40 excluded writes and 1 allowed startup addition give 10,043 inputs. Expect 10,000 grouped actions, 2 retries, 40 exclusions, 1 separate change and 0 lost. Report acquisition losses by source and range separately. Account for filtering, aggregation, lossless compression and storage overhead independently.

<a id="history"></a>

## 5. One application profile with progressive rollups after 24 hours

**One visible entry backed by appended segments.** Reuse [Apps](../architecture/APPS.md), [Dependency](../architecture/DEPENDENCY.md), [Timeline](../architecture/TIMELINE.md), `ObjectRecord` and `Relation`. An application profile contains multiple sessions. Seal short runs on exit and append time slices for long runs. Collapse by app at query time. Store structured facts and render one or two lines in the selected language. Avoid rewriting a growing JSON document.

- **Identity.** Separate device, user and workspace. Prefer evidenced package or installation identities, retaining versions as history. Identify processes by boot instance, PID and creation time. Track volume, file ID and lifetime, recording paths and hard links separately. Never automatically merge identical names, reinstalls, reused paths, PIDs or file IDs. Separate uncertain matches and mark inferred or unknown.
- **Relations.** Attribute children only with evidence. Two apps using one DLL share one object version with two directed, dated and sourced edges. Query creation, use, modification and deletion in either direction. Count shared disk space once globally and display shared references per application. Retain historical references and mark deleted targets. Matching endpoints alone do not prove duplicate actions.
- **Records.** Keep app and session references, interval, action class, counts, byte totals, results, relevant peaks or changes, evidence references, policy version, precision and gaps. Omit meaningless nulls. Reference a single copy of each important fact. Page or segment high-cardinality objects. Bound miscellaneous detail. Let users set intervals, fields, dimensions and drill-down depth.
- **Time and reads.** Use UTC event time, half-open windows and a monotonic clock for elapsed time. Bound reordering. Append traceable corrections for late arrivals after sealing. Read a committed position and the pending tail from one generation. Deduplicate by event key or aggregate slice ID. Label pending, saved, summarized and incomplete results. Count once across flushes and page boundaries. Expire live-only observations.
- **Pins.** Select relationship depth, type, period and expiry from a record. Preview affected counts and capacity. Hold available, authorized evidence and its required references through compaction. Reevaluate retention on release or expiry. A pin cannot recover discarded data or authorize deletion or capture.

**Group and flush on separate clocks.** For the first day propose 10-second windows aligned to the minute for routine high-frequency activity. Omit empty windows. A 5-minute batch can contain 30 windows. A 10-minute summary can combine two such batches. If users choose coarser windows, later rollups and replay must respect that lower precision.

| Routine history age | Proposed official granularity | Questions still answerable |
|---|---|---|
| Under 24 hours | Filtered necessary changes, short windows for repetitions and authorized metric precision | What happened, who did it, how often |
| 24 hours to under 7 days | One minute, removing repeated states, redundant fields and unnecessary intermediate values | Minute of onset and peak magnitude |
| 7 to under 30 days | One hour with abnormal intervals, totals and first and last evidence | Busy hours and contributors |
| 30 days onward | Daily and app lifecycle summaries with essential transitions and relations | Trends, important changes and dependency evolution |

Rollups are **lossy**. Compression is **lossless**. Combine the finest available buckets only when wholly past an age boundary. Add counts and totals, take extrema and keep timestamped first and last values. Recompute weighted averages. Never sum distinct counts or average percentiles. Report unavailable when exact recomputation is impossible. Exempt important events, holds, audits and required dependency baselines from ordinary lossy rollups. Keep essential summaries until explicit disposition.

**Existing users.** The current [data policy](../architecture/DATA.md#section-8) defaults to indefinite retention. [OI-024](../records/OPEN_ITEMS.md#oi-024) includes unresolved expiry authorization. Offer the proposed schedule with a loss explanation at onboarding. Preserve existing settings and records on upgrade. Require a preview and an explicit choice of scope before retroactive reduction. Without authorization only remove equivalent representations or compress losslessly. [Storage](../architecture/STORAGE.md) keeps separate capacity alerts and cleanup confirmation, including initial 1 GB capture and 2 GB log warnings with their existing increments. Consent to summaries never authorizes clearing history.

<a id="storage"></a>

## 6. Batched persistence and memory limits

### 6.1 Flush policy

| Channel | Proposed trigger | Crash implications |
|---|---|---|
| Critical audits, critical security changes and explicit immediate saves | Commit promptly through the trusted writer. Report saved only after durable success | Test failure before, during and after acknowledgement. An unconfirmed write is pending |
| Ordinary changes, app summaries and authorized network summaries | Oldest pending item reaches 5 minutes, capacity limit or Save now | Up to roughly 5 minutes of uncommitted data at risk with a healthy writer |
| Performance series | Original proposal of 30 minutes. For [098](PLAN.md#pr-098) the owner chose a five-minute default for unencrypted desktop Pulse with one and 30 minutes available. Count from the oldest pending frame and save sooner when full. Route anomalies to the important channel | An interruption can lose the uncommitted tail of one interval with a healthy writer. Encrypted archiving keeps its own authorization and timing |
| Live-only, excluded or unchanged state | No business record. Count in memory if needed | No history to recover |

Start deadlines with the first queued item. Continuous arrivals cannot postpone a flush indefinitely. Drain on orderly exit, workspace switch, monitoring stop and before backups requiring a consistent view. Respect vault behavior on lock. An authorized encrypted writer may continue. Block locked history reads and plaintext fallback. On missing media, disk full or permission failure show the oldest pending timestamp and gaps. Bound retries. Never silently change drives or fall back to C. The loss windows above do not hold during these failures.

### 6.2 Evolve the existing store in this order

1. **Reduce write frequency.** Use bounded queues and shared references in [Core runtime](../architecture/CORE-RUNTIME.md). Trial a combined 4 MiB ordinary payload buffer per workspace. Start early flush at 75% and return to normal below 50%. Budget tables, queue allocations, codec scratch and critical reserves separately within an overall bound. Measure actual peak allocations. Prevent monopolization by one app. The 4 MiB value is experimental.
2. **Aggregate before packing.** [Filter](../architecture/FILTER.md) currently allows batches of 1–32 and at most 60 seconds between flushes. Native frames are limited to 64 KiB and text to 1024 bytes. Deliver small batches to Core with ordered paging, batch IDs, acknowledgements and flow control across processes. The 5/30 minute persistence clocks require no larger frames. Use `Batch::append_metrics` for up to 8192 points and existing `Batch` operations for objects and events. Split by actual encoded record, segment and journal limits. Buffer capacity is independent of individual record size.
3. **Reuse [064](PLAN.md#pr-064).** Keep timestamp delta-of-delta, value deltas, ZigZag and variable-length integers in `series.rs`. Retain `zstd = 0.14.5` at level 6. Skip payloads below 48 bytes, use the existing dictionary through 8 KiB and keep the original payload when smaller. Keep `WSD1/WSZ1`, immutable dictionary v1, uncompressed legacy reads and `.log.zst`. Compress before optional encryption. Preserve directly readable plaintext PCAPNG. Compare levels 1/3/6 on hot writes. Keep 6 for cold segments and recompress only during required consolidation with demonstrated net benefit.
4. **Commit using current transactions.** Prefer one reusable Core writing session per workspace. Keep `writer.rs` cross-process locking, `refresh_locked`, generation checks and `journal.wsj` recovery. Append by class then commit index positions. A business batch can involve several OS writes. Check stable batch IDs and source positions on recovery to avoid duplicates. Keep small batches in the current format. Require compatible readers, writers and rollback before format changes.
5. **Read lazily.** Share immutable objects and a bounded LRU cache only inside one permission, vault and generation boundary. Select by time and object before decompressing. Check length, version and integrity. `all_events_in_time` currently collects all matching positions then sorts and limits. First try a bounded heap for the earliest K with deterministic source and sequence tie breaks. Add segment time indexes only if still slow. Replace full-index copies only after profiling and preserve atomic failure behavior.
6. **Compact incrementally.** Select changed sealed segments by age and process small batches while idle. Yield to heavy load, foreground use, games and battery pressure. Check free space before writing. Verify counts, totals, extrema, references, holds and policy version. Under lock recheck source positions and new pins, switch the active manifest atomically and reclaim only with authority after readers and rollback requirements allow. Keep original segments on failure. Skip rewrites without savings and count compaction writes.

### 6.3 Under pressure

Evict rebuildable caches, stop invisible rendering and defer compaction and optional analysis first. Then apply backpressure to slow subscribers. Reserve critical space and rotate ordinary sources fairly. Report pause intervals, affected objects, deliberate filtering and actual loss separately. Preserve accuracy in benchmarks. Give each plugin CPU, memory, I/O, queue, priority and recovery settings within [Budget](../architecture/BUDGET.md) global limits. Retain bounded IPC across processes. Consider read-only shared memory with release on revocation only after demonstrating benefit under identical permissions.

<a id="extensions"></a>

## 7. Plugins, scripts and the user's own agent

**Expose capabilities through interfaces and make implementations pluggable.** Extend the [plugin host](../architecture/PLUGINS.md), [extension system](../architecture/EXTENSIONS.md), [MCP](../architecture/MCP.md) and `core/src/{market,updates,mcp_dev}.rs`. Keep Rust for official native functions and reuse Python, JavaScript and TypeScript runtimes. No embedded model, cloud account or user-designed algorithm is required.

### 7.1 Interfaces and operation

| Responsibility | Target contract |
|---|---|
| Minimum trusted Core | Identity, authorization and revocation, isolation, lifecycle, version negotiation, resource ceilings, data contracts, audit and recovery. The trusted host alone handles required permission, cleanup and rescue confirmations |
| Replaceable capabilities | Register providers for acquisition, filtering, classification, archival, compression, storage implementations, layouts, views, scripts and tools. Extend to future capabilities. Both GUIs, SDK, scripts and MCP share descriptions and validation |
| Manifest and composition | Declare capability ID, versions, input and output, rights, resources, formats, retry semantics, dependencies and conflicts. Allow composites and nesting. Check dependencies with topological ordering, detect cycles, missing providers, conflicts and duplicates. Intersect rights across nested calls |
| Selection and dispatch | Allow provider selection, version pinning, priority, serial and parallel execution. Automatic selection prefers healthy running instances among authorized compatible providers, then user order, cost and stable ID. Parallelize independent reads and order writes per object. Never replay uncertain side effects on another provider |
| Data portability | Users own data. Standardize identity, relationships, timestamps, gaps, versions and interchange. Rehearse conversion, verification and readback before replacing storage. Retain old decoders and unknown fields. Disabling or removing providers preserves history |

Trial grouping only for trusted official read-only modules with matching permissions and recovery boundaries. Start with the existing three in-process monitors and remaining isolated processes. Migrate one group at a time after comparison. Separate scripts, unknown third parties, high-risk native extensions, sensitive actions, Rescue, privileged services and graphics processes. Retain logical subscriptions and wake conditions for dormant on-demand plugins. Preserve the first event on wake. Revert grouping when failures spread or costs fail to improve. Disable releases subscriptions, queues, caches, handles and dedicated processes.

### 7.2 One default, multiple personal profiles

- Keep a restorable built-in policy under Core configuration. Let users clone, compare, dry-run, version, activate, roll back, import, export and share profiles. Strip identity, private paths, secrets, grants and observations on export. Check versions, capabilities and permission changes before import. Scripts and GUI edit one versioned configuration and expose stale edit conflicts.
- Use declarative settings with editable copies of the official default. Use StrataScript or an authorized local agent to edit filters, grouping, cadence, retention, routing and presentation. Users may grant every grantable capability, narrow scope or revoke. No additional mandatory risk tiers. No inherited plugin grants or bypass of OS rights, locks, packet rules or existing confirmations.
- Agents interpret natural language, generate settings or repair their own extensions. MCP offers discovery, queries, subscriptions, filtering, aggregation, paged pulls, batch pushes, relationship pins, previews and version restore. Retain local identity, quotas, audits and immediate revocation. The user's agent handles model use, token consumption, queuing, offline retries and context. No dedicated agent queue, arbitrary admin commands or secondary remote control endpoint.
- Failed policy scripts default to the previous healthy version, then the official policy. Users may opt for pause and notification. Never broaden retention or authority on rollback. Pause affected persistence if uncertain. Isolate, stop and report broken custom plugins by default. Provide redacted diagnostics, sandbox tests, version restore and authorized agent repair interfaces. Users or their authorized agents control reactivation.

### 7.3 Updates, recovery and sources

1. Reuse existing update rollback. Stage separately and verify provenance, integrity, signatures, compatibility, configuration migration and new permissions. Use a read-only health check. Pause the old writer, drain batches, transfer the last committed position and exclusive writing authority, then switch atomically. Restore package, settings and cursor on failure. Support version locks and compatible downgrades. Show restart requirements where hot replacement is unsafe.
2. Isolate official component failures first, retry with bounded exponential backoff and restore the last healthy version or official default on exhaustion. Record affected functions and gaps. Use the recovery GUI when needed and prevent crash loops from affecting unrelated plugins. Follow user policy above for third-party repairs.
3. Keep one market. The project maintains its own source only. Authors publish independently. Users add GitHub, GitLab, self-hosted, private, local or offline sources and search across them locally. Show source, author signature status, license, version, changed permissions and conflicts. Prevent silent cross-source substitution. Separate source removal and uninstall. No official hosting, central listing, recommendation or moderation of third-party content. Clients still validate package format and compatibility and allow local blocking. Reconcile the existing `EXTENSIONS` public index and reporting/removal design before adoption. Applicable law and licenses govern liability.

<a id="views"></a>

## 8. A working official interface for every feature

Apply the [AG-64 delivery standard](../../AGENTS.md#ui-completion) and [GUI acceptance](ACCEPTANCE.md#ui-completion) to existing features and backend changes too. Prove first entry → usable default → simple action → actual result → failure explanation and recovery → reopen. These are target paths. Reuse matching navigation before creating pages.

| Entry | Primary action | Evidence |
|---|---|---|
| Settings → Self-monitoring, dedicated page | Show totals, plugin rankings, day and month writes, savings, anomalies and gaps | Drill down to sources. Verify counters respond to disable or budget changes. Separate shared costs and mark unknown attribution |
| Settings → Collection and storage | Use the official profile or change detail, summary, grouping and live-only settings by type | Preview live and historical results on one batch, memory estimate and maximum pending time. Apply, reopen and restore |
| Existing Filter, Tag and Storage pages | Set rules, explain matches, protect related items, preview compaction and save now | Inspect exclusions, write totals, committed position, retained precision and cleanup cancellation |
| App profile → Activity / Dependencies / Timeline | Expand a short summary and reverse-query shared DLLs and related apps | Stable identities across pages, visible unknown, inferred and pending states |
| Market → Sources / Installed / Updates | Add sources, inspect grants, select, toggle, update, pin, roll back and recover the official GUI | Actionable errors and component guidance. Revoked access must stop |
| Script workbench, Settings → Local agents | Visually edit or import profiles, preview, grant, revoke, diagnose and restore | Official functions work without an agent. Configure and verify agent-only actions through the GUI within existing rescue restrictions |
| Network → Live topology / World map | Switch 2D views and select apps and connections | Update on interface changes and disconnects. Explain missing data |
| Data universe → Overview / Replay | Load saved facts, locate relations, switch lists and graphs and save layouts | Refresh history, follow evidence, show replay precision and release resources on close |

**One UI implementation.** Reuse `packages/ui/compose/{shell.tsx,shell.css,slots.tsx,api.ts,types.ts,copy.ts}`, existing feature pages, `bento-widgets.tsx` and theme resources. Retain Amicro, Glasswork, shadcn-admin, UI Moments and the [source register](../records/GUI_SOURCES.md). Plugins supply data and behavior. Maintain a single shared component implementation. Report gaps and candidates for approval before integrating shared components. No page-local imitations, second layout framework or direct `dist` edits. Match sidebar, header, grid, typography, spacing, density and breakpoints. Keep primary actions visible and group advanced settings.

**Tray and monitoring.** Stop refreshing and drawing as soon as hidden. Propose releasing WebView2 and graphics buffers after 5 minutes. Retain only permissible navigation, filters and layout state. Restore authorization and lock state before resubscribing. Monitoring survives window release. Self-monitoring reuses `resources.rs`, [Health](../architecture/HEALTH.md), [Disk](../architecture/DISK.md), Budget and current telemetry pages. Internal writes cannot feed back as business events or recursively trigger rules. Display diagnostics on demand and retain bounded essential audits separately.

### 8.1 Live 2D network only

- Extract existing bindings, filters, selection and side inspector from `ProfessionalNetworkTopology` in `network-page.tsx` and `data-viz.tsx` incrementally. Verify the 2D path before retiring the network's 3D projection and toggle. Preserve connection lists, protocols, routes, interfaces and grant status. Map old 3D preferences to the 2D default with reversible migration.
- Use licensed device symbols and clear layered links inspired by the readability of Cisco topologies. Offer zoom, drag, reflow, direction, rate, status, selection highlights and inspector. Link applications, processes, local ports, flows and peers in both directions. Distinguish physical and virtual interfaces, VPNs, VMs, containers, loopback and authorized visible devices. Show evidenced links, distinguish inferences with line style and mark unknowns. Keep existing authorization and introduce no new active probing.
- The world map is also live-only. Pair offline geometry with a replaceable local IP geography database. Show address, region, provenance and precision on hover. Label private, unknown and proxy endpoints. No IP uploads or guessed physical addresses. Fall back to topology and list when unavailable.
- **Persist authorized summaries only.** For permitted flows group first and last times, connection counts and transferred bytes by app, visible address or domain, port, protocol, direction and interval. Project fields to scope and count toward logs. Never persist topology frames. Current [OI-025](../records/OPEN_ITEMS.md#oi-025) and [DATA](../architecture/DATA.md#section-7) still block untagged connection metadata. Reconcile policy and permissions before enabling this product decision. Untagged raw packets must always have zero application writes, including temporary files. Use the existing PCAPNG path only for valid risk tags and an allowing policy.

### 8.2 The data universe shows saved history only

**Data and boundary.** Design an optional official plugin with its own lifecycle. Preserve the 25 built-ins and uninstall rules. Prefer a separate optional package after aligning official identity verification and distribution. Bundling requires explicit changes to catalog, tests and size accounting first. Disable, absence and failure leave monitoring, search and timeline intact. Keep one full GUI. A separate drawing process receives only authorized viewport data. The existing GUI keeps the shell and controls. Neither a worker thread nor WebView2's own GPU process proves separate plugin isolation. Verify process boundaries and release.

- **Content.** Project committed objects, events, relations and authorized connection summaries. Connect files, apps, processes, dependencies, registry, services, drivers, system events and plugin extensions. Exclude uncommitted data. Save now still runs filtering. Update incrementally after successful commit. Avoid full history copies or a separate graph database.
- **A legible universe.** At distance show galaxies by software category and dependency strength. At medium zoom show app stars, process planets and object clusters. Up close show file satellites and edges. Blue apps, green processes, cyan network, yellow files, purple registry, orange services and drivers, red risk and white system. Size reflects activity. Width, direction and flow indicate relationship strength and direction. Add risk symbols, legends, text labels, lists and reduced motion.
- **Controls.** Offer an optional dashboard thumbnail and a full page with fullscreen, 2D, 3D and list views. Support search, filters, zoom, rotation, drag, stabilization and related-only highlighting on hover, evidence on click, drill-down on double click and back navigation. Pin, name, group and save multiple layouts. Share controls for colors, background, effects, speed, quality and reset.
- **Rendering.** Start with known app categories and apply Louvain communities only to dense, evidenced relations. Use deterministic seeds and previous positions with Barnes–Hut approximation for local 3D force layout. Grouping only affects presentation. Load by viewport and level of detail. Instance shared geometry, slow idle rendering, stop hidden draws and release GPU resources and process on close. Degrade effects, cluster, switch to 2D or list while preserving search.
- **Replay.** Use saved snapshots or rebuildable sparse checkpoints plus deltas, seeking from the nearest checkpoint. Provide a slider, pause, backward and forward seek, speed and interval comparison. Replay has no real-world side effects. Show only retained bucket precision and visible gaps. Scripts and authorized agents can register node types, relations, layouts and effects and operate selection, navigation, filters and playback. Revoke viewport data and caches immediately on lock or withdrawal.

<a id="sources"></a>

## 9. Selection evidence and adoption criteria

**Reuse first.** Existing [Rust collections](https://doc.rust-lang.org/std/collections/), bounded bus, native plugins and [Zstd](https://docs.rs/zstd/0.14.5/zstd/) ([RFC 8878](https://www.rfc-editor.org/rfc/rfc8878.html)) suffice for initial work. Use conventional [fixed and session windows](https://beam.apache.org/documentation/programming-guide/) without installing Beam. Classify by trusted objects, enums, evidence and decision tables. No model training, vector database or custom codec.

| Area | Preferred implementation and limits |
|---|---|
| OS sources | Retain `windows-sys 0.61.2` and existing Windows modules. Evaluate [ETW](https://learn.microsoft.com/en-us/windows/win32/etw/event-tracing-portal) for access, overhead and losses. [Directory notifications](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) may succeed with zero bytes on overflow. Mark a gap and reconcile. [Registry notifications](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regnotifychangekeyvalue) require local authorized handles, rearming and comparison. [Service notifications](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-notifyservicestatuschangew) exclude driver services. Keep existing driver checks |
| Advanced filters and dependencies | Keep standard collections for exact rules. Consider [aho-corasick 1.1.5](https://docs.rs/aho-corasick/1.1.5/aho_corasick/) (MIT option) only when multi-pattern text filtering needs it. Reuse existing dependency checks and test [petgraph 0.8.3](https://docs.rs/petgraph/0.8.3/petgraph/algo/fn.toposort.html) (MIT / Apache-2.0) topological ordering for complex composites. Neither library grants rights |
| 2D and geography | Reuse current 2D projection first. Consider [Dagre 3.1.5](https://github.com/dagrejs/dagre) (MIT) for complex directed layers. Test [d3-geo 3.1.2](https://d3js.org/d3-geo) (ISC) for offline projections with public-domain [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) geometry. [maxminddb 0.33.0](https://docs.rs/maxminddb/0.33.0/maxminddb/) (ISC) only reads MMDB. Review IP data provenance, license and updates separately |
| 3D and grouping | Candidates [graphology-communities-louvain 2.0.2](https://graphology.github.io/standard-library/communities-louvain.html) and [d3-force-3d 3.0.8](https://github.com/vasturiano/d3-force-3d) (both MIT) process visible subgraphs in bounded GUI computation tasks. Batch layout changes to an official Rust drawing process. Test [wgpu 31.0.1](https://docs.rs/wgpu/31.0.1/wgpu/) (MIT / Apache-2.0) only for Windows D3D12 rendering, single-window composition, process isolation and GPU failure recovery. It supplies no complete graph widget. Keep usable views and record 3D as incomplete if reuse, size or performance checks fail |

Source pages and candidate registry metadata checked on 2026-12-13. New package versions identify research samples only. No installation, approval or compatibility verification. Follow the [dependency rules](../standards/DEPENDENCIES.md) for source and maintenance, advisories, transitive dependencies, licenses, pins, toolchain, CSP, target isolation, footprint and replacement cost. Check the [four designated sources](../architecture/FRONTEND.md#section-9) first and seek approval for demonstrated gaps. Calculation libraries cannot introduce a second UI. Obtain approval before adoption, preferring direct use over forks.

<a id="delivery"></a>

## 10. Incremental delivery, verification and rollback

### 10.1 Suggested implementation sequence

U IDs track the work packages of plan 067. They are separate from PR numbers. REQ refers to [requirement groups](REQUIREMENTS.md) and E2E to [real scenarios](ACCEPTANCE.md). Each slice includes its GUI, permissions, failure cases, migration, rollback and bilingual guidance. Check latest main for overlapping work before extending it. Split large slices further. Never replace the entire system in one change.

| ID · Prerequisite | Deliverable and observable result | REQ / E2E | Revert |
|---|---|---|---|
| U01 · Base | Reproduce 25 concurrent plugins, attribute processes and files, deliver self-monitoring and fixed workload controls | 08, 13, 27 / 08, 15 | Disable new measurements and keep existing telemetry |
| U02 · U01 | Process first, then Startup and Services separately. Target 0 redundant whole-table rewrites at steady state. Detect real changes across restart | 05–07, 13 / 02, 03, 14 | Reenable previous writers per plugin with last valid inventory |
| U03 · U01 | Multi-point Pulse batches, session reuse and history paging. Same results after reopen, no repeated full replay on sustained reads | 08, 11, 14 / 08, 10, 15 | Restore previous batch entry and reads while retaining new commits |
| U04 · U02, U03 | Pilot sharing between process and app consumers, then expand to eight families. Verify subscriptions, coverage, revocation and release at zero demand | 03–09, 17, 20 / 02–04, 14, 15 | Return each source to its original collector at the last sequence |
| U05 · U03, U04 | Live and history routing, app profiles, deduplication, pending reads and visual policies. Pass the 10,043-input fixture and a real shared-DLL scenario | 05, 07, 11, 13, 18 / 03, 07, 09 | Restore previous policy and read records by version |
| U06 · U05 | Holds, 24-hour tiers, recovery and capacity confirmation. Preserve totals at boundaries. No duplicates or erroneous deletions on forced exit | 11–15 / 05, 07, 10, 15 | Stop compaction and select verified older segments where available. Rollback cannot recreate intentionally discarded detail |
| U07 · U01, U04 | Wake on demand, grouping, tray release and budgets. Verify first event, failure isolation and continuity across window recreation | 08, 19, 20, 27 / 06, 08, 11, 15 | Restore previous process and window policies |
| U08 · U04, U05 | Live 2D network and map, approved summary toggle. Test disconnects, missing databases, denial and expired risk tags | 09, 10, 26 / 04, 05 | Return to connection list, pause summaries and retain saved history |
| U09 · U05, U07 | Provider selection, Script and MCP settings, decentralized sources and update recovery. Exercise cycles, revocation, invalid packages, repair and official GUI recovery | 16, 19–26 / 06, 07, 12, 13, 17, 18 | Restore official providers, prior packages and healthy settings within grants |
| U10 · U06, U09 | Optional history universe, replay, layouts and extension interfaces. Test gaps, reverse queries, no GPU and resource release | 18–21, 27 / 09, 11, 15, 19 | Disable graphics independently. Keep profiles, timeline and lists |
| U11 · All | Full regression on actual merge candidate. Compare before and after, packaging isolation, upgrade, downgrade, backup restore and real GUI acceptance | 01–30 / 01–19 | Halt rollout on blockers and keep the last readable version |

**First increment.** Deliver U01 and the Process part of U02 first. Measure real savings before continuing. Neither requires history migration, process grouping, graphics libraries or agent integration. Keep the most direct write reduction independent of later work.

### 10.2 Performance experiment and acceptance

1. **Concurrency.** Reuse the Windows harness. Every second log all 25 plugin states, actual subscriptions, effective inputs, outputs, errors and gaps. Separate all-running and all-applicable-workloads-active results. Assign bounded read-only or isolated workloads to on-demand functions and verify execution. For Rescue confirm default off and rejection of unauthorized actions. Include the three in-process monitors in host cost. Process counts may change with architecture. Plugin coverage stays fixed. A missing plugin invalidates the round.
2. **Comparability.** Reproduce section 1, then compare Windows 10/11 x64 Release on the same account, hardware, plugins, rights, inputs, duration, precision and initial data size. Reference 8 cores, 16 GB and NVMe. Record logical cores, Windows, WebView2, memory and storage models. Add product-off controls with identical load. Alternate old and new runs after warm-up. Sample once a second for 10 minutes × 3 each in background, full GUI and released tray states, plus 5 cold starts. Separately measure initialization, bursts, multiple applications, gaming pressure, networking, encryption and large histories. Short windows miss 30-minute flushes. Drain pending tails and report exit cost separately. Add 24- and 72-hour runs covering compaction and recovery. Separate accelerated 7/30-day boundaries from real long tests.
3. **CPU and memory.** Mean logical cores = total related process user and kernel CPU seconds divided by elapsed seconds. Whole-machine percentage = mean cores divided by available logical cores × 100. Report mean, P95, peak, CPU seconds, private working set, shared pages, RSS, committed memory and GPU memory. Track processes joining or leaving, including host, services, plugins, runtimes, [WebView2 children](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model), renderer and attributable kernel costs. Count shared costs once and separate unallocated costs.
4. **SSD.** Separate [process logical writes](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-io_counters), file-attributed writes, net growth, whole-device writes and available device counters. Count data, indexes, logs, settings, plugin state, temporary files, caches, compaction, upgrades and exit. `ws_logical_w` measures footprint. NVMe [Data Units Written](https://learn.microsoft.com/en-us/windows/win32/api/nvme/ns-nvme-nvme_health_info_log) delta × 512,000 bytes describes host writes to the entire device in rounded thousands of units. Report media writes only with a reliable separate NAND counter. Mark unavailable or denied data unknown. Show coverage for daily and monthly totals. Do not present short-run projections as measurements.

### 10.3 Delivery gates

- Keep [current acceptance](ACCEPTANCE.md#section-10) unchanged. Ordinary background total ≤150 MB and ≤1% machine CPU, standard full GUI ≤350 MB, runtime distribution ≤250 MB and cold start ≤3 seconds. Zero persisted untagged raw packet bytes and near-zero disabled-plugin resources. Report all-enabled measurements separately from ordinary targets.
- **Proposed experiments subject to [OI-026](../records/OPEN_ITEMS.md#oi-026).** In matched idle workloads target zero redundant full rewrites of both hot files when state is unchanged and at least 90% lower process-tree logical writes per minute. Explore ≤0.05 average logical cores and ≤100 MB application-attributable file writes over 24 hours with 25 plugins running and no external business changes. Explore ≤10 MB subsequently. Include final drains, logs, indexes and compaction. Preserve necessary events and original precision. Publish measured gaps. Never disable plugins, accumulate unbounded pending data or omit costs to meet targets. Zero SSD wear cannot be guaranteed.
- **Correctness first.** Require zero missing essential events or double counts on controlled input. Exercise same names, PID reuse, hard links, shared DLLs, reordering, clock changes, midnight, counter resets, 100,000 distinct objects and paging beyond 4096 historical records. Test ages 23:59:59, 24:00:00, 7 and 30 days with pins racing compaction. Verify provenance, totals, anomalies and error per window. Report actual visibility gaps without inventing data.
- **Reliability.** Test concurrent and legacy writers, damaged segments, truncated tails, forced exits at commit stages, full or disconnected storage, writes while locked, key rotation, cross-account restore and revocation. Verify acknowledged data survives reopen without duplicates, excess access or plaintext bypass. Extend `core/tests/{perf_budgets,shared_index,zstd_compression,updates_rollback,security_regressions}.rs`, Hybrid recovery, plugin, desktop and real Windows end-to-end tests.
- **GUI and scale.** Click through fresh install and upgrade in all three themes, both languages, default window, both sides of breakpoints, expanded and collapsed sidebar, scaling and long text. Compare layout, readability and recovery with similar pages on real clients. Test 1,000, 10,000 and 100,000 historical objects for first view, frame time, interaction latency, GPU memory and residue after closing. Fail missing entries, blank pages, ineffective controls, style divergence, hidden permission errors or missing provenance. Include [E2E-17 through 19](ACCEPTANCE.md#e2e-17).
- **Results.** Record version, configuration, system, workload, per-plugin running evidence, inputs, valid results, exclusions, loss, count errors, collection and query P95, CPU seconds and cores, memory MB, logical and file writes MB, disk growth MB, device counters, exit time and rollback. Separate raw, filtered, aggregated, compressed and total persisted bytes. Show undefined ratios as unavailable.

### 10.4 Safeguards before and after activation

1. Check latest main, existing work and [open items](../records/OPEN_ITEMS.md) before each slice. Record old results on identical input. Rehearse with an isolated copy and verify configuration, tags, grants, keys, indexes, snapshot chains and historical counts. Test backup restoration. Never run destructive tests on live user data.
2. Release compatible readers first. Compare in memory before gradual activation by plugin and workspace. Freeze the old writer, drain and record the committed position, verify the target and switch to a single new writer. Keep the previous release and recovery entry. Negotiate added fields and capabilities. Older readers must go read-only or request an upgrade if they cannot understand a format.
3. Halt the affected step on persistent regression, broader authority, unusable GUI, data differences or new gaps. Check committed positions and revert when compatible. If the old release cannot read new writes, preserve deltas with a verified converter first. On failure keep the newer release readable and exportable in read-only mode. Never overwrite fresh records directly with an old backup. Reclaim redundant copies only after restore drills and applicable authorization.
4. Plan 067 covers the design only. Implementation PR numbers remain unassigned. Review product decisions, engineering suggestions and measurements separately. Move approved slices into the [active plan](PLAN.md), requirements and open items through existing governance. Apply [066](PLAN.md#pr-066) to GUI delivery. Handle mandatory standards changes independently, including retention authority, network summaries, third-party sources and optional official plugin identity. Update [AG-65](../standards/PLATFORM_ISOLATION.md) records with platform or dependency changes. Preserve Linux reserves and Windows 10/11 x64 targets. Owner review and merge remain in place.

**Handover.** Design and evidence review only. U01–U11 remain unimplemented. This plan closes no [errors](../records/ERRORS.md), open items or E2E scenarios. See the [engineering record](../records/STATUS.md#pr-067) for base and review scope.
