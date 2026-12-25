# Acceptance and performance

[简体中文](../zh-CN/roadmap/ACCEPTANCE.md) · [Index](../INDEX.md)

## Current client coverage

The [2026-12-12 Windows 11 report](../records/CLIENT_061.md) records the tested revisions, commands, outcomes and limits. The [requirements matrix](REQUIREMENTS.md) and [open items](../records/OPEN_ITEMS.md) track remaining work. The criteria below still apply in full.

[076](../records/STATUS.md#pr-076) covers [Saved history](../architecture/FRONTEND.md#saved-history) on GitHub-hosted Windows Server 2022 WebView2 and the Ubuntu development host. [GUI runs](https://github.com/zemeng5208/winstrata/actions/runs/49310611594) used a real encrypted workspace with controlled records, ordinary navigation, unlock, filtering, paging, relationships, gaps, reopening and lock. Real Windows client applications, timelines, exports, migration and resource targets remain subject to [E2E-09](../records/OPEN_ITEMS.md#e2e-09), [E2E-10](#e2e-10) and [E2E-15](#e2e-15).

| Scenario | New evidence from 061 | Outstanding coverage |
|---|---|---|
| [E2E-01](#e2e-01), [E2E-11](#e2e-11) | Empty profile, quick and custom setup, both languages, three themes, desktop controls, safe exit and reopen | Full persisted dashboard and reference performance runs |
| [E2E-04](#e2e-04), [E2E-08](#e2e-08) | Seven simultaneous monitors, live network read, GPU and volume data, health and budget controls | Elevated capture, hardware-specific readings and sustained load |
| [E2E-05](#e2e-05), [E2E-06](#e2e-06), [E2E-07](#e2e-07) | Confirmed cleanup, cancelled proposal, script execution and isolated runtime tests | Full threshold, extension and automation workflows |
| [E2E-10](#e2e-10) | Locked pause and stop markers survived restart | Complete migration and rollback matrix |

Two final first-state observations from the debug GUI took 511,632 and 525,431 µs. The seven-process RSS sums were 372,748 and 411,828 KiB with zero missing processes. Both excluded a service because none was attached. These sums can include shared pages more than once. Timing starts at bridge creation. Neither the cold-start target nor the 350 MB steady GUI target is certified by these samples.

<a id="section-10"></a>

## Performance targets

These targets require measurements of the complete development build against representative work.

| Measure | Target |
|---|---:|
| Normal background monitoring memory | ≤ 150 MB |
| Normal background monitoring total CPU | ≤ 1% |
| Normal complete GUI memory | ≤ 350 MB |
| Complete runtime artifact size | ≤ 250 MB |
| Cold start to usable UI | ≤ 3 seconds |
| Exclusive resources for a disabled plugin | Near zero |
| Persisted untagged raw packets | 0 bytes |
| Needless redundant I/O | Identify, measure, and remove where practical |

Include Core, GUI/WebView, services, plugin processes, runtimes and attributable kernel cost. Distinguish private working set, shared physical memory and committed memory and avoid double counting. Normalize CPU to total machine capacity. Record peak, average, window, I/O, amplification, store growth, throughput, latency, gaps, launch time and byte size. Measure baseline scans, high-rate capture, large snapshots, scripts and heavy analysis separately. Keep precision, scope, supported features, and loss accounting consistent. Investigate and fix or obtain approval for regressions.

Suggested reference hardware is a Windows 11 x64, eight-core, 16 GB, NVMe machine. Freeze the exact Windows build, WebView2, tooling, hardware model, workload, enabled plugins, and units in the evidence. The candidate procedure is a 10-minute stabilized window sampled every second for background and GUI workloads, repeated three times, and five cold starts after a reboot or a verified equivalent cold state. Report means, peaks, and individual cold starts. For artifact size, include all required official plugins, runtimes and shared dependencies, including externally distributed required project components. Report optional debug symbols, OS WebView2, user data, additional third-party extensions, tools, and caches separately. Verify the measurement definitions and thresholds with the owner before declaring results.

[080 hosted window retests](../records/modules/desktop.md#err-147) preserve the timeout and four comparisons. Check controller attachment and authenticated first state separately. The 3 s Windows client cold-start target remains open. Main exceeded the 10 s attachment deadline again after 083. Repeat the original test and compare independent hosts, separating first and later launches.

Unmeasured engineering estimates are 80–160 MB and 0.3–1.5% CPU for background operation, 180–320 MB and 1–3% for the GUI, 150–300 MB and 1–4% with all regular monitoring plugins, and higher for heavy load. Runtime size was estimated at 90–230 MB and debug builds with symbols at 300–800 MB. Consider on-demand loading and reusing OS WebView2 subject to evidence and approval. Selective capture retention reduces writes while parsing still consumes CPU.

<a id="section-15"></a>

## Real user scenarios

Use real Windows, software and scoped data. Prioritize integrated user flows, cross-plugin behavior, longevity and performance. Use targeted unit and contract tests for critical algorithms and faults. Consolidate test assets. Mark missing verification accurately. Avoid publishing sensitive inputs, large captures or raw personal logs. High-risk actions use an authorized isolated Windows environment.

<a id="ui-completion"></a>

**[AG-64](../../AGENTS.md#ui-completion) applies across scenarios.** For each feature, record its requirement ID, build, Windows/WebView2 environment, visible entry path, shared component source and observed result. Verify from a normal launch with a fresh profile and after reopening an existing one.

1. Navigate through the shipped controls. Exercise the task with real scoped data, verify the effect independently of the success message, then leave and reopen it. Check saved settings where applicable.
2. Exercise a relevant unavailable or failure condition, follow the displayed recovery instructions and retry. Confirm the path remains usable in both languages, all three themes and at supported window sizes.
3. Compare the affected view with the named reference screen at the same scale and theme. Record a visual check at default size, on both sides of relevant breakpoints and with the sidebar expanded and collapsed where supported. Use long labels and populated data. Reject misaligned controls, overcrowding, obscured text or actions, and unintended page-wide horizontal scrolling.
4. Fail missing or dead entries, blank pages, placeholders, controls without an effect and style forks. A successful build, API test, direct route or screenshot alone cannot establish completion.

| ID | Action and expected evidence |
|---|---|
| <a id="e2e-01"></a>E2E-01 | Start with approved dependencies. Select language, D or a manual location, plugins, scope, encryption and boot behavior. Confirm no automatic C drive fallback, and build the chosen baseline. |
| <a id="e2e-02"></a>E2E-02 | On a chosen disk, create, edit, move and delete files and alter test keys and PATH. Query path, process, before/after and history. Verify exclusion of unselected locations and other users' private data. Open the [shared view](../architecture/PLUGINS.md#shared-activity). Verify missing scope, empty results, long UTF-8 selections and exclusion of namesakes and other users. [081](../records/STATUS.md#pr-081) Reject tickets from another workspace. Verify release after the final cancellation. |
| <a id="e2e-03"></a>E2E-03 | Install, run, update and uninstall legitimate software. Check automatic and manual sessions, process tree, service, dependency, signature, registry and environment provenance, remnants and size. Preserve shared ownership. Start several instances from one file. Check length, allocation, PIDs and start times. Exit one and request another sample. Check the new source sequence, time and remaining instances. [081](../records/STATUS.md#pr-081) Submit six concurrent views. Check the request count, paths and process rows per sequence. Late arrivals require a new sequence. [085](../architecture/DEPENDENCY.md#shared-modules) From Activity and both plugin details select same-name programs in different folders. Check process identities, shared and same-name private libraries, services and coverage. Close one and compare same-folder files without deleting anything. Change selection and replay an old page. Preserve the newer graph. Narrow the folder or process scope, verify denial and prevent revival. With all 25 plugins active, compare complete direct and shared queries in both orders for latency and coverage. [086](../architecture/DEPENDENCY.md#dependency-readers) Open simultaneous views as the same user. Check the visible request count, sequence, library names and PIDs. Page and release independently. Compare equal deliveries with 1, 2 and 6 readers in both orders under all 25 plugins. |
| <a id="e2e-04"></a>E2E-04 | Generate real incoming and outgoing traffic on authorized network and interfaces. Check topology, connections, protocols, and attribution. Tag a sample, export captures and prove untagged raw packets never hit disk. |
| <a id="e2e-05"></a>E2E-05 | Trigger 1 GB capture and 2 GB log notices with real collected data, using lower thresholds first if useful. Decline, progress to 1 GB and 500 MB follow-up increments, restart, confirm deletion and check indexes. Exercise GUI/script thresholds and absence of deletion without confirmation. |
| <a id="e2e-06"></a>E2E-06 | Enable, disable, replace and hot-update real plugins and install community extensions. Verify pages, dependencies, permission revocation, rollback, history, resource release, isolation, and continued independent modules. Targeted overlap, denial and recovery checks passed. 078 verified Net opt-out on the candidate and main under [ERR-131](../records/modules/core.md#err-131). [079](../records/STATUS.md#pr-079) pauses and resumes each sampler in the market. Compare PIDs and counts, rejection, revocation, global release and background checkpoints. Verify [ERR-138 through 141](../records/ERRORS.md#err-138) on the actual candidate and merged main. [080](../records/STATUS.md#pr-080) retests Process and Apps exit in turn, recovery, surviving PID, pause, revocation, automatic lock and clearing. [081](../records/STATUS.md#pr-081) Reject old tickets after lock and unlock, deselection and selection, revocation and regrant, pause and resume. [085](../architecture/DEPENDENCY.md#shared-modules) Check list paths against the original authorized roots and bind pages to one sample. Test manual refresh, automatic lock, independent recovery and the exit of either provider. Check stale cursors, the surviving process and reactivation. [086](../architecture/DEPENDENCY.md#dependency-readers) Reject invalid providers, expired registrations and released readers. A second reader must finish after the first cancels. Selection, scope, identity or permission changes must not revive old pages. See [ERR-168](../records/ERRORS.md#err-168). [ERR-169](../records/modules/core.md#err-169) and [ERR-170](../records/modules/core.md#err-170) passed on [086 candidate and main](../records/STATUS.md#post-086). Deselecting and reselecting must invalidate old pages. Reject an invalid offset without disrupting another reader. For [087](../architecture/SECURITY_PLUGIN.md#live-security) check system settings and loaded files concurrently on the same host. Stop or reselect only Process. Independent checks still deliver and module requests expire. Withdrawing Security invalidates both kinds of old request. |
| <a id="e2e-07"></a>E2E-07 | Write, test, run, trigger and pause real scripts with logs and faults. Create and compare manual snapshots. Verify no preset scripts, authorized automation only, and filter fallback. |
| <a id="e2e-08"></a>E2E-08 | Read actual CPU/GPU/memory and SSD counters, diagnostics, and budgets. Apply authorized load and verify delay, limits, pause, resume, failure and loss markers, writes and resources. Retain short-batch recovery and protected restart checks. Track [ERR-110](../records/modules/core.md#err-110) and [ERR-111](../records/modules/core.md#err-111). For [ERR-112](../records/modules/core.md#err-112), cross two Linux sensor scans and verify Overview, Telemetry refresh, timestamps, failure replacement, point counts, peaks and reopened history. [077](../records/STATUS.md#pr-077) · Select Pulse, check live-only operation, opt in, inspect the receipt, open history, verify exact values in both directions, refresh, stop, lock and reopen on both hosts. Check missing, cached and interrupted sources in both languages and all themes. [083](../architecture/PULSE.md#live-frame) Read the same frame repeatedly across both pages. Expect one CPU point. Retain distinct samples with equal values or times. Check actions, tables, Health and Budget at 480 through 1590 px. [084](../records/STATUS.md#pr-084) Disable automatic refresh, unlock, resume and immediately return to each view. Expect a new measurement after an empty initial frame, no further automatic reads and saving still off. |
| <a id="e2e-09"></a>E2E-09 | Search a real application across sources. Check timeline and zoom, playback, relation graph, origin and uncertainty, and JSON/CSV/HTML/PCAPNG exports. Observe that playback has no system effects. |
| <a id="e2e-10"></a>E2E-10 | Lock/unlock while monitoring, test encrypted backup, migration, restore and rollback. Check plugin isolation, key access and import path confinement. [077](../architecture/PULSE.md) · Preserve the original files byte for byte, reject other PIDs and unauthorized writes, drain before scope changes and compare committed measurements across restart. |
| <a id="e2e-11"></a>E2E-11 | In real Windows WebView2, exercise and persist all three themes, verify upstream components, rendering and performance, switch language, resize, drag and persist one dashboard, show honest empty, error and unsupported states, handle close and tray, exit, switch live/history and resume. The 087 main regression [ERR-174](../records/modules/desktop.md#err-174) passed targeted 088 retests with the original assertions and deadlines. Candidate and main pending. |
| <a id="e2e-12"></a>E2E-12 | Connect a real local agent through MCP, query, build and install plugins, edit scripts and use authorized capabilities. Reject remote access, revoke and disable tools, confirm publication and keep monitored data local. |
| <a id="e2e-13"></a>E2E-13 | Use harmless isolated Windows targets to verify default-off rescue, temporary authorization, allowed actions, denied admin and config operations, closure, audit and true results. |
| <a id="e2e-14"></a>E2E-14 | Observe real update, service, driver, security and certificate changes in an authorized Windows environment. Keep the observer read-only and report gaps, faults and unsupported sources. Verify the [cold task scan](../architecture/STARTUP.md#task-scan), unreadable and oversized tasks, original three-sample deadline, shutdown and reopened counts. Open [Security status](../architecture/SECURITY_PLUGIN.md#live-security) from plugins and Activity. Read settings and certificates without Process. Check unavailable and partial records. Change the read-only flag of an authorized fixture and compare prior evidence. Include loaded files and verify same-name processes, exclusions, filtering, clear, lock, each provider exiting and recovery. Check small buffers with real service and driver lists, configuration, access denial and no false deletion on failure. See [ERR-179](../records/modules/strata-services.md#err-179). |
| <a id="e2e-15"></a>E2E-15 | Run sustained, burst, driver and plugin failure, disk-full, disconnected storage, resource scarcity and unexpected-exit scenarios. Check stable recovery, loss markers, resource leaks and recursion. [077](../architecture/PULSE.md) · Interrupt the vault, test transient recovery and sustained failure, bound retries, check the first unconfirmed time and single recovered gap and verify no repeated batch or plaintext fallback. [083](../architecture/PULSE.md#live-frame) Check pause, disable, automatic lock, unlock, reopen and manual refresh. Compare requests and calls with all 25 plugins. Confirm that only measurements reach history. |
| <a id="e2e-16"></a>E2E-16 | Exercise the exact merge candidate and actual main. Check old behavior, prior fixes, tree, references, dependency resolution, config, permissions, versions, artifacts and applicable enforced gates. |
| <a id="e2e-17"></a>E2E-17 | With the official GUI still installed, install, enable, disable, update, and uninstall a real third-party GUI plugin, then restore the default interface. Change theme, color, material, fonts, motion, interaction, layout, navigation, sidebar, header, and dashboard. Replace a shared component and another plugin's presentation, then replace the whole interface. Background monitoring continues, unrelated services stay up, and stored data remains. One complete GUI renderer runs. The plugin is managed in the existing market. |
| <a id="e2e-18"></a>E2E-18 | From that third-party GUI, attempt to bypass permission, isolation, rescue authorization, and deletion confirmation. The trusted host performs those interactions. A forged authorization is rejected. |
| <a id="e2e-19"></a>E2E-19 | Every official GUI and official plugin component or layout file in the commit has a source-register row. The upstream repository, revision, source path, license, reuse method, and modifications match the file. A missing upstream component is an owner-approved gap. A visual rewrite without that approval fails. |

E2E-11 is unchanged and remains the official-default-GUI scenario. E2E-17, E2E-18, and E2E-19 have no implementation plan ID. Plan 053 records the rule and sits immediately after 014. Table order makes plan 015 wait for 053, and plan 016 waits behind 015. The dependency cells of 015 and 016 do not list 053.

<a id="gui-proposal"></a>

## Replaceable-GUI proposal

Before implementation of E2E-17 or E2E-18, a development agent researches and verifies a technical approach and the owner approves it. This acceptance plan does not select that approach. The candidates already named in the system architecture remain unapproved. Plan 053 does not add an implementation plan ID for the proposal or the GUI.

Each record identifies commit, OS and Windows version, hardware, driver and tools, actual command and steps, expected and observed outcome, error, rerun, and evidence. Test changes and existing behavior in the available environment. Required Windows driver and GUI checks stay pending without a Windows environment. Record unrun platforms explicitly. Verify actual main and finish phase acceptance after merges.

The [Phase 2 review](../records/STATUS.md#phase-2-review) links each group of plans to executed checks, outstanding user workflows and their owners.

<a id="section-20"></a>

## Development build completion

1. Verify all 25 approved native capabilities with opt-in enablement, independent lifecycle and default-off temporary rescue.
2. Verify shared Core, collection, storage, permissions, runtimes, GUI, market, scripts and local MCP with real data and local privacy. Validate the specified frontend sources, three themes, behavior and performance. E2E-17, E2E-18, and E2E-19 stay open until the owner assigns them a roadmap row.
3. Establish Windows 10/11 x64 operation and both development/build capabilities with separate evidence. Record visibility limits.
4. Verify selective raw capture, both warning ladders, authorized cleanup, manual storage fallback, self-filtering, I/O and resource budgets, integrity, encryption, backup and migration.
5. Pass real usability, integrated regression, sustained stability, security and performance without open confirmed defects. Retain evidence.
6. Reconcile every atomic requirement, all 65 rules, records, files and documentation, and verify platform build/packaging isolation (`OI-061`, excluding non-runtime engineering docs from runtime packages). The owner merges in order and reviews the verified release. AG-64 and AG-65 count only after the owner merges them.
