# PR roadmap

[简体中文](../zh-CN/roadmap/PLAN.md) · [Index](../INDEX.md)

<a id="section-14"></a>

## PR merge order

The owner reviews the proposed order in PR 000. Plan numbers are independent of GitHub PR numbers. On 2026-11-28 the owner inserted plan 052 and plan 051 between 013 and 014. The same day the owner assigned plan 053 immediately after 014 and before 015, plan 055 immediately after 030 and before 031, and plan 054 immediately after 055 and before 031. On 2026-12-01 the owner approved inserting plan 056 immediately after 032 and before 033 for the full official desktop GUI refactor and Chinese language selection fix (`ERR-032`), selecting White Acrylic as initial default theme (`OI-023`) and full locked `shadcn-admin` UI primitives + `recharts`. On 2026-12-02 the owner approved inserting plan 057 immediately after 056 and before 033 for the Option A built-in MIT component slot registry / Style Studio, frameless Win11 DWM Acrylic chrome, and sidebar overlap/collapse fix (`ERR-033`). Both plan 055's and plan 054's direct prerequisite is 030 only; plan 056's direct prerequisite is 032 only; plan 057's direct prerequisite is 056 only. Plans 000 through 014, 052, 051, 053, and 015 through 032 keep their relative order, and plans 033 through 050 keep theirs. Plan 015 still precedes plan 016. The dependency cells of 015 and 016 do not list 053, and the dependency cell of 031 does not list 055 or 054. Table order makes 015 wait until 053 is merged, 016 wait behind 015, 054 merge after 055, 031 wait until 054 is merged, 056 wait behind 032, 058 wait behind 057, 059 wait for 058, 060 wait for 059, and 033 wait for 060. On 2026-12-11 the owner approved plan 058 for a private desktop per Node plugin, synchronized records and a Phase 2 acceptance review. On the same date the owner approved inserting plan 059 between 058 and 033 to review merged functionality and fix first-use defects. After merging 059 on 2026-12-11, the owner approved the independent kernel review and fixes in 060 before 033. The order of all other plans is unchanged. Dependencies listed are direct and also imply their ancestors. Use named component paths and directly affected documents. Seek approval for scope expansion, unapproved interfaces or dependencies, or additions, reordering, splits and combinations. Every PR requests a merge position under the [Git standard](../standards/GIT_AND_PR.md#section-13) and applies the [acceptance plan](ACCEPTANCE.md). Confirm interfaces, exact test scenarios, and measurable criteria before implementing affected work. Record evidence for each scope during review.

The owner approved 061 on 2026-12-12 between 033 and 034. Existing direct prerequisites stay unchanged.

**Progress on 2026-12-12.** 033 merged at `ad4a14f`. The [061 Windows client report](../records/CLIENT_061.md) covers an update to [#50](https://github.com/zemeng5208/winstrata/pull/50). The separate 034 [draft #51](https://github.com/zemeng5208/winstrata/pull/51) still requires verification after 061. See the [Phase 2 review](../records/STATUS.md#phase-2-review).

### Phase 0. Foundation and feasibility

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-000"></a>000 | Project foundation, AGENTS, docs, contribution policies and license | Initial baseline | Check all requirements and 65 rules, links and bilingual consistency, then obtain owner approval. AG-64 and AG-65 are proposed after PR 000 and are not accepted by the already merged plan 000. |
| <a id="pr-001"></a>001 | Cargo and pnpm, toolchains, developer entry point and project dependency paths | 000 | Initialize and build in the available environment, detect missing dependencies and verify resolution after moving the checkout. Keep outputs out of Git. |
| <a id="pr-002"></a>002 | .github, merge-order requests, main protection and shared checks | 001 | Exercise order and defect blocking, protection against bypass and reuse of the checks. |
| <a id="pr-003"></a>003 | Linux to Windows x64 cross-build and driver proof of concept | 001 | Link and inspect real artifacts and verify signing, load and security feasibility. Record blockers and distinguish the proof of concept. |
| <a id="pr-004"></a>004 | Feasibility of native sources, isolation, MCP and GUI | 001 | Try real candidates, report reuse and selection evidence, and evaluate Amicro, Glasswork, and shadcn-admin under [§9](../architecture/FRONTEND.md#section-9) for licenses, performance, and WebView2. UI Moments, designated on 2026-11-27, has not received the same verification. |

Accept after PR 000 is in effect, enforced gates and feasibility risks are understood, and critical unknowns are resourced. Pause affected work and seek approval if Linux driver builds or sandbox feasibility fail.

### Phase 1. Infrastructure and real collection

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-005"></a>005 | protocols for event, object, error and version contracts | 002,003,004 | Verify real examples, version and error compatibility, and source and gap semantics. |
| <a id="pr-006"></a>006 | core config, paths, current-user identity and run state | 005 | Test real permissions, migration prerequisites, manual storage fallback and user isolation. [Implementation and verification scope](../architecture/CORE-STORAGE.md) |
| <a id="pr-007"></a>007 | core bounded scheduling, bus, backpressure and minimum resource protection | 005 | Measure real event throughput and queues, cancel tasks, record gaps and check for leaks. |
| <a id="pr-008"></a>008 | services and kernel for controlled IPC, privileges and driver management | 005,006,007 | Test Windows load and unload, identity, permissions, and fault handling with the GUI unprivileged. |
| <a id="pr-009"></a>009 | kernel and core for file and registry collection | 008 | Observe real file and registry changes with source, accuracy, stability and on-demand loading. |
| <a id="pr-010"></a>010 | kernel and core for processes, threads, modules and system sources | 008 | Test process trees and PID lifecycle, indirect service events and deduplication. |
| <a id="pr-011"></a>011 | kernel and core for network sources, interfaces and attribution | 008 | Observe real inbound/outbound traffic, interface differences, encryption and gaps. Verify selective persistence behavior. |
| <a id="pr-012"></a>012 | core shared structured, event, metric, snapshot and capture storage | 006,007 | Write and query actual data, segment and index it, measure capacity, and test corruption and rollback. |
| <a id="pr-013"></a>013 | core encryption, backup, restore, migration and data isolation | 012 | Verify passwords and locking, encryption and decryption, cross-location and cross-device integrity. |
| <a id="pr-052"></a>052 | core process-tree exit sample | 013 | The real process-tree test reports one exit only after the child leaves a complete sample. A visible PID without a start time is not an exit. Plan 051 does not implement this fix. |
| <a id="pr-051"></a>051 | Standards and records: AG-62, AG-63, the UI Moments designation, and the open-item and error backfill | 052 | Owner approval of the new rule text. The bilingual registers match plans 000 through 013. UI Moments stays unverified. This plan does not fix ERR-013. |
| <a id="pr-014"></a>014 | core and runtimes plugin contracts, dependencies and lifecycle | 005,007,008,012 | Load, disable, update and isolate real plugins and recover dependencies. |
| <a id="pr-053"></a>053 | Standards only: AG-64, bilingual architecture, requirements, acceptance, and the GUI source register | 014 | Owner approval of the AG-64 text. The bilingual documents agree. The source register records that main `0accacb` has no product GUI file. This plan does not implement apps/desktop and does not add itself to the dependency cells of 015 or 016. |
| <a id="pr-015"></a>015 | runtimes and sdk for Python/TS/JS and isolation | 004,014 | Run real scripts and plugins, test revocation and boundary enforcement, release resources and check project-level dependencies. |
| <a id="pr-016"></a>016 | apps/desktop and packages for GUI, navigation, languages, tray, IPC, upstream UI and three themes | 006,014 | Use real Windows GUI and tray under ordinary privileges. Verify theme persistence, reuse and adaptation, performance and licenses. This row accepts the official default GUI only. E2E-17, E2E-18, and E2E-19 are not this acceptance. This row's place, after 015 and before 017, is unchanged. |
| <a id="pr-017"></a>017 | core and apps for onboarding, enablement, baseline, modes and scope | 009,010,012,014,016 | Run real onboarding and verify scope, pause/resume, live/history and loss markers. |

Once contracts are approved, independent plugin preparation can proceed under the merge order. Demonstrate an actual collection-to-storage-to-GUI or query flow and verify lifecycle and security.

### Phase 2. Monitoring and data protection

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-018"></a>018 | plugins/strata-process | 010,014,016 | Verify real process, thread, module, tree and provenance events and release on disable. |
| <a id="pr-019"></a>019 | plugins/strata-registry | 009,014,016 | Verify before/after on real current-user and relevant system keys and values with provenance. |
| <a id="pr-020"></a>020 | plugins/strata-env | 019 | Observe real user and relevant system environment and PATH changes. |
| <a id="pr-021"></a>021 | plugins/strata-trace | 009,010,017,018,019 | Verify file changes, permissions, cross-source events, paths and evidence without content versions. |
| <a id="pr-022"></a>022 | plugins/strata-services | 010,018 | Observe actual service and driver states, changes, permissions and failures. |
| <a id="pr-023"></a>023 | plugins/strata-startup | 019,022 | Observe real startup and task changes, attribution and history. |
| <a id="pr-024"></a>024 | plugins/strata-pulse | 010,012,014,016 | Check CPU/GPU/memory/hardware counters, history and unsupported readings. |
| <a id="pr-025"></a>025 | plugins/strata-health | 007,008,012,014,016 | Verify own diagnostic data for faults, queues, latency and loss. |
| <a id="pr-026"></a>026 | plugins/strata-budget | 024,025 | Simulate real resource pressure, adjust limits, pause and resume, and verify loss marking. |
| <a id="pr-027"></a>027 | plugins/strata-script | 015,016 | Use the editor, three languages, debugging, triggers, logs, disablement and permissions. Verify empty presets. |
| <a id="pr-028"></a>028 | plugins/strata-filter | 021,025,027 | Prevent self-event recursion and preserve outside changes. Test GUI and script filtering, batch writes and I/O. |
| <a id="pr-029"></a>029 | plugins/strata-tag | 012,014,016,027 | Tag real events manually and by scripts with evidence, permissions and attribution. Verify the untagged packet policy. |
| <a id="pr-030"></a>030 | plugins/strata-storage | 012,013,027,029 | Trigger, decline and repeat thresholds across restart. Confirm deletion, indexes and GUI/script configuration. |
| <a id="pr-055"></a>055 | Standards only: AG-65, bilingual PLATFORM_ISOLATION.md, mandatory reading entry, and linked governance records | 030 | Owner approval of the AG-65 text and PLATFORM_ISOLATION.md. Bilingual standards match baseline `4f257ae`. This plan keeps existing Linux reserves, makes no runtime code changes, and does not add itself to the dependency cell of 031. |
| <a id="pr-054"></a>054 | Windows 11 local verification, AppContainer/WebView2/tray fixes, external PCAPNG check, and prerequisite dispositions | 030 | Execute local Windows 11 ordinary-user checks, fix AppContainer Python/Node prefix and venv isolation (ERR-026), fix WebView2 loader lookup, COM controller lifetime, WM_SIZE, WM_PAINT fallback, and pending storage tray tooltip (ERR-027, OI-057), verify tshark/editcap on risk-tagged PCAPNG segments (OI-006), fix toolchains/dev formatting (OI-021), update bilingual PLATFORM_ISOLATION.md under AG-65, and record ERR-028/OI-062 and local prerequisite dispositions. |
| <a id="pr-031"></a>031 | plugins/strata-net | 011,017,018,026,028,029,030 | Verify actual capture, traffic, topology, authorized discovery, risk-only writes and PCAPNG. |
| <a id="pr-032"></a>032 | plugins/strata-disk | 024,025,028,030 | Check real drive health and I/O, logical/physical distinction, unsupported counters and write impact. |
| <a id="pr-056"></a>056 | apps/desktop, packages/ui refactor for full official GUI, customizable dashboard, implemented plugin pages, 3 themes, and zh-CN fix (ERR-032) | 032 | Verify CSP-clean InkSwitch and header/onboarding Chinese language selection with OS locale fallback, White Acrylic initial theme (`OI-023`), all 3 themes, customizable layout persistence, all 12 routes bound to real Core/Desktop state, WebView2 on Windows 11, and zero unapproved dependencies (`AG-64`, `AG-65`). |
| <a id="pr-057"></a>057 | apps/desktop, packages/ui Option A MIT Style Studio, frameless Win11 DWM Acrylic chrome, and sidebar overlap/collapse fix (ERR-033) | 056 | Verify Tailwind v4 parenthesized sidebar-width utilities compile (`layout.css`), expanded/collapsed sidebar geometry without overlap or clipped labels, frameless Win11 `WM_NCCALCSIZE` + DWM Acrylic + transparent WebView2 chrome, persisted Option A MIT component slot registry (`1C/2C/3C/4C/5C/6C/7C/8A`, `desktop`, `14/18/68`, all 18 UI Moments original loaders + Hold to Confirm), strict CSP (`0` errors), and updated bilingual governance records (`AG-64`, `AG-65`). |
| <a id="pr-058"></a>058 | Windows Node isolation, runtime regressions, records and PR notification in .github | 057 | Verify [ERR-028](../records/modules/core.md#err-028), SDK paths, containment, desktop permissions and cleanup on ordinary and restricted desktops. Review Phase 2. Repair automatic policy notification under the public repository defaults. Verify candidate identity, order and exact-head approval. [ERR-037](../records/ERRORS.md#err-037). |
| <a id="pr-059"></a>059 | Defensive review of merged work, development setup, Core and official desktop onboarding fixes, and roadmap order test | 058 | Exercise each page in an isolated workspace. Verify draft preservation, scope and retention validation, retention with optional encryption, restart and locking, and unavailable data. Record full regression and outstanding Windows client checks. Per owner request, record process startup resources in `logs/desktop-startup.log`, reduce idle I/O and memory, and compare repeated launches. |
| <a id="pr-060"></a>060 | Kernel and service lifecycle, Windows native tables and SCM test isolation, process and network sampling, regression and order test | 059 | Check all four modules, failure cleanup, packet bounds, attribution and resource use on repeated sampling. Verify both x64 targets. Keep [signed-driver acceptance](../records/OPEN_ITEMS.md#oi-007) open until supported Windows evidence exists. [Results](../records/STATUS.md#pr-060). |

Verify real process, file, registry, environment, service, task, network, selective retention, scripts, data management, and budgets together. Resolve confirmed defects.

### Phase 3. Software lifecycle and correlation

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-033"></a>033 | plugins/strata-trust, Core host, shared storage | 018,021,028 | Verify actual signatures, certificates, integrity and origin. Keep hashes local and show unsigned status objectively. The owner approved shared commit/recovery repair in #47. [ERR-039](../records/modules/core.md#err-039). |
| <a id="pr-061"></a>061 | Kernel and service shutdown, startup accounting, encrypted recovery and script containment, desktop onboarding, monitoring and presentation | 033 | Verify cancellation with live IPC, repeated sampling, failure recovery, restricted writes and the real local UI. Use existing APIs and platform libraries. No installation, driver signing, client certification or new plugin. Keep Windows 11 and isolated hardware checks separate from the Windows 10 matrix. |
| <a id="pr-034"></a>034 | plugins/strata-dependency | 018,021,022,033 | Trace real DLL, runtime and shared dependencies, conflicts, and ownership evidence. |
| <a id="pr-062"></a>062 | packages/ui, apps/desktop official V1 GUI adoption | 034,061 | Adopt the owner-approved V1 Bento Glass Cockpit, authentic Liquid Glass optical refraction, 13 routes, restored runtime language/settings controls, and zero design-workbench UI on Windows 11 x64 WebView2 using the four pinned MIT sources only. |
| <a id="pr-063"></a>063 | apps/desktop, packages/ui live per-process and software-grouped monitor | 062 | Provide read-only `process-query` sampling on Windows (`windows-sys` Toolhelp/ProcessStatus/Threading) and Linux (`/proc` reserve) without new dependencies or background daemons, render grouped software and per-process CPU/RAM/disk/thread/handle views in `/activity` and top-process summary on `/`, and pass both x64 CI targets. |
| <a id="pr-035"></a>035 | plugins/strata-apps | 019,020,021,022,023,032,033,034 | Install, run, update and uninstall real software. Check manual sessions, reconstructed history, remnants and size attribution. |
| <a id="pr-036"></a>036 | plugins/strata-update | 021,022,035 | Observe Windows updates, features, drivers, errors and related changes read-only. |
| <a id="pr-037"></a>037 | plugins/strata-security | 019,022,023,031,033 | Observe actual security configuration, permissions and certificate events and report objective state. |
| <a id="pr-038"></a>038 | plugins/strata-snapshot | 012,013,017,021,027 | Verify real full and incremental manual snapshots, differences, import/export, default-off automation and no presets. |
| <a id="pr-039"></a>039 | plugins/strata-rules | 021,024,027,029,031 | Check user rules, correlations, thresholds, notifications, permissions and read-only behavior. |
| <a id="pr-040"></a>040 | core and apps for shared index, profiles, search and relations | 031,035,036,037,038 | Search real software across sources and check permissions, provenance, latency and attribution. |
| <a id="pr-041"></a>041 | plugins/strata-timeline | 040 | Use multiple timelines, historical playback, gaps, confidence, source jumps and export on real data. |
| <a id="pr-042"></a>042 | apps and core for one customizable dashboard, full flows and exports | 016,031,035,039,040,041 | Exercise drag and save, language changes, dynamic widgets, real JSON/CSV/HTML exports and history mode. |

Verify the whole software lifecycle, cross-plugin analysis, snapshots, timelines and GUI in Windows. Build in the available environment and check unsupported states and observable loss.

### Phase 4. Extensions and local agents

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-043"></a>043 | core and apps for shared market, composite packages and management views | 015,027,042 | Install, disable, uninstall, change permissions, manage dependency conflicts, use local and public indexes and check publication rules. |
| <a id="pr-044"></a>044 | core and services for versioning, signed updates, pinning and transactional rollback | 013,014,043 | Verify updates, compatibility and failure rollback with data and settings intact, and prompt for driver restarts. |
| <a id="pr-045"></a>045 | plugins/strata-mcp local connection and queries | 040,041,043 | Connect a real local agent, update tools, revoke, disable, reject remote calls and query history. |
| <a id="pr-046"></a>046 | MCP plugin/script development and publication workflows | 027,043,044,045 | Have an external agent create, edit, build, install, reload, test and package real extensions. Verify publication confirmation and credential isolation. |
| <a id="pr-047"></a>047 | plugins/strata-rescue and services temporary restricted channel | 008,037,045 | Exercise authorized actions against harmless isolated Windows targets. Verify default off, remote and unauthorized denial, revocation and auditing. |

Verify an actual extension ecosystem, external local agents, authorization, publication and rescue boundaries. Ship every built-in with opt-in activation and verify resource release.

### Phase 5. Development build delivery

| PR | Scope | Direct prerequisites | Acceptance evidence |
|---|---|---|---|
| <a id="pr-048"></a>048 | Approved performance, I/O, storage and sustained stability work | 042,044,046,047 | Compare actual benchmarks and budgets, preserve coverage, study errors and quantify hardware overhead. |
| <a id="pr-049"></a>049 | Approved security, compatibility and real user regression fixes | 048 | Validate the supported Windows 10/11 range, driver safeguards, MCP, plugins, imports, encryption and real end-to-end flows. |
| <a id="pr-050"></a>050 | Development build delivery, docs, SDK, reproducibility and acceptance | 049 | Check every requirement, 25 plugins, 65 rules, available-host verification, both build capabilities, platform build/packaging isolation (`OI-061`), real artifacts and debug material. Obtain final approval. AG-64 and AG-65 are included once the owner has merged them. Requirements with no roadmap row stay open until the owner assigns one. |
| <a id="pr-064"></a>064 | Owner-approved Zstandard (RFC 8878) + structured log dictionary automatic storage compression | 050 | Verify pinned `zstd = "=0.14.5"` (`zstd-sys` 1.6.0 static, zero `libc` on Windows), transparent `WSD1`/`WSZ1` compress-then-encrypt in `Hybrid`, RFC 8878 `.log.zst` multi-frame logs, backward compatibility, zip-bomb defense, and >= 50%/85% real compression savings on both x64 targets. |
| <a id="pr-065"></a>065 | apps/desktop, packages/ui developer & security auditor forensic detail and Zstd telemetry UI | 064 | Expose read-only Windows process security/developer telemetry (`TokenElevation`, `TokenIntegrityLevel`, `TokenSessionId`, `IsWow64Process`, parent name, kernel/user CPU ms, peak working set, page faults, I/O ops, uptime, objective path zones & audit flags) via existing pinned `windows-sys` (`Win32_Security`) with Linux `/proc` reserve, surface live Zstd 1.6 compression telemetry in `/storage` & `/`, add security-auditor endpoint filters & forensic copy/CSV export in `/activity` & `/network`, keep strict `style-src 'self'` CSP and zero new dependencies, and pass both x64 CI targets. |
| <a id="pr-066"></a>066 | [AG-64 official feature delivery standard](../../AGENTS.md#ui-completion) and REQ-19.17 | 065 | Check both languages, shared UI source requirements, [per-feature acceptance](ACCEPTANCE.md#ui-completion) and the PR checklist. Standards only. Each feature still needs runtime evidence. |
| <a id="pr-067"></a>067 | Incremental upgrade plan and all-plugin benchmark evidence | 066 | Review bilingual U01–U11, coverage of 25 plugins, Windows baseline, established algorithms, verification and rollback. Planning only. Implementation and new dependencies require separate review. |
| <a id="pr-068"></a>068 | Desktop self-monitoring · U01 live counters | 067 | Reuse the Core process tree, authenticated bridge and Settings. Check CPU, RSS and logical I/O, missing samples, lock and recovery. No persistence or new dependencies. Keep broader U01 tests open. |
| <a id="pr-069"></a>069 | U02 · Process tree checkpoints | 068 | Keep 200 ms sampling and all events, compare the compatibility tree exactly, verify live counts, pause, PID reuse, restart and Windows writes. |
| <a id="pr-070"></a>070 | U02 · Startup inventory | 069 | Skip unchanged facts and summaries. Verify failed sources, active counters, restart attribution and preservation of newer inventories. |
| <a id="pr-071"></a>071 | U02 · Service summaries | 070 | Keep service and driver changes while suppressing unchanged summaries. Verify counts, real source gaps, pause, release and paired Windows measurements. |
| <a id="pr-072"></a>072 | U03 · Multi-point Pulse batches | 071 | Keep live summaries. Test bounded waits, shutdown, exact historical points, peaks and Windows writes. |
| <a id="pr-073"></a>073 | U03 · Pulse writer reuse | 072 | Validate each transaction, handle other writers, release query data and verify every point after reopening. |
| <a id="pr-074"></a>074 | U03 · Protect Pulse history and drain on desktop stop | 073 | Keep live readings under vault protection without new plaintext copies. Surface save errors and verify desktop pause, stop, reopening and the three themes. |
| <a id="pr-075"></a>075 | U03 · Bound event selection and index copies | 074 | Keep the earliest requested events in stable order and publish only a fully validated candidate index. Include the handover. Recheck Pulse short batches and restart tests after the 074 merge. Isolate slow Linux sensor scans and verify time-stamped live cache and measured history. Repair first setup and clipped Overview details. |
| <a id="pr-076"></a>076 | U03 · Browse saved history | 075 | Reuse Hybrid for both directions of object, event and gap paging in one authorized snapshot. Check 100,000 objects, 10,043 events, concurrent appends, revocation, reopen and all three desktop themes. Keep the stored format. |
| <a id="pr-077"></a>077 | U03 · Encrypted Pulse history | 076 | Opt in from Telemetry for the current session. Transfer measured scalar readings to the authorized Core writer over bounded native frames. Page stored series in the desktop. Verify vault lock, old files, restart, error reporting, repeated timestamps and all three themes. Preserve existing formats and live-only defaults. |
| <a id="pr-078"></a>078 | U03 · Concurrent Windows monitor selection and writes | 077 | Fix [ERR-131](../records/modules/core.md#err-131). Use Core private workspace checks for plugin writes. Verify concurrent Net opt-out, permission rejection, transient and sustained contention, five other instances and reopened history. Keep the existing retry bounds. |
| <a id="pr-079"></a>079 | U02 · Sampler pause and resume | 078 | Repair [ERR-138 through 141](../records/ERRORS.md#err-138). Confirm Process, Services and Startup pauses after checkpoint completion. Verify rejection, market controls, access, all-plugin measurements and native regressions with original deadlines. |
| <a id="pr-080"></a>080 | U04 · Process and Apps share a single sample | 079 | Reuse the Process worker and project unique authorized program paths in Apps. Verify explicit GUI requests, filtering, revocation, lock, exit, recovery and all 25 plugins. Track [ERR-151 and 152](../records/ERRORS.md#err-151) and [OI-067](../records/OPEN_ITEMS.md#oi-067). |
| <a id="pr-081"></a>081 | U04 · Share the next sample across pending views | 080 | Register requests for the same workspace and authorized instances, close the group before sampling, recheck each delivery and release on the last request. Verify GUI counts, revocation, recovery and load with all plugins. Track [OI-067](../records/OPEN_ITEMS.md#oi-067). |
| <a id="pr-082"></a>082 | First-party license: MIT + NO CLAUDE | 081 | Adopt MITNC-1.0 for authorized first-party material only. Preserve upstream terms, notices, and previously distributed grants; align workspace license metadata. |
| <a id="pr-083"></a>083 | U04 · Share identified Pulse frames across resource views | 082 | Reuse the worker and host call for a frame with sequence, sample time, live readings and current storage state. Plot each frame once. Preserve legacy calls, temperature labels and history boundaries. Test pause and resume, UI, isolation and all-plugin load on both target builds where available. Track [OI-067](../records/OPEN_ITEMS.md#oi-067). |
| <a id="pr-084"></a>084 | U04 · Recover the first live reading | 083 | Fix [ERR-160](../records/modules/desktop.md#err-160) with bounded initial reads in Overview and Telemetry. Keep sampling and grants unchanged. Check normal and rapid return, manual refresh, automatic lock, reopen, all 25 plugins and [ERR-147](../records/modules/desktop.md#err-147). |
| <a id="pr-085"></a>085 | U04 · Reuse Process modules in program dependencies | 084 | Keep the [034 dependency graph](../architecture/DEPENDENCY.md#shared-modules) and open it from Activity and plugin details. Verify scope, sequence, paging, same-name libraries, services, locking, exit, [ERR-162 through ERR-166](../records/ERRORS.md#err-162) and all 25 plugins. |
| <a id="pr-086"></a>086 | U04 · Concurrent program lists and dependency readers | 085 | Reuse the [081 registry](../architecture/PLUGINS.md#activity-readers) and [085 graph](../architecture/DEPENDENCY.md#shared-modules). Verify independent pages and release, revocation and sample timing. Compare with all 25 plugins running. |
| <a id="pr-087"></a>087 | U04 · Share scoped module observations with Security | 086 | Reuse [037](../architecture/SECURITY_PLUGIN.md), the Process sampler and reader registration. Open read-only status, permission checks, optional modules and live comparisons from Plugins and Activity. Check access and release on both systems, then measure with all 25 plugins. |
| <a id="pr-088"></a>088 | U04 · Clean up the temporary profile at exit | 087 | Fix [ERR-174](../records/modules/desktop.md#err-174). Verify browser release, replacement safety, original deadlines, tray restore and exit. Retain both platforms and all-plugin regression checks. Recheck [concurrent dependency reads](../records/modules/core.md#err-176) and fix [ERR-177](../records/modules/strata-apps.md#err-177). Repair service enumeration on the same path under [ERR-179](../records/modules/strata-services.md#err-179). |
| <a id="pr-089"></a>089 | U04 · Share one Process observation across program lists and Activity | 088 | Add optional sizes and PIDs to [Program dependencies](../architecture/DEPENDENCY.md#program-details). Verify atomic registration, authorization per reader, same-name exclusions, individual exits and cleanup. Compare actual samples at equal delivery counts, both desktop paths and all 25 plugins. |
| <a id="pr-090"></a>090 | U04 · Share resource readings across Pulse, Health and Budget | 089 | [Resource preview](../architecture/PLUGINS.md#resource-preview) separates diagnostic and sample times and estimates current limits. Verify concurrent reads, revocation, release, unchanged reports and regulator, both desktop paths, all 25 plugins and reopened measurements. |
| <a id="pr-091"></a>091 | U04 · Share disk, Pulse and storage preview readings | 090 | [Disk preview](../architecture/PLUGINS.md#disk-preview) combines one read-only Disk snapshot, one Pulse live frame and Core's read-only storage thresholds without process scans, disk writes or enabling `strata.storage`. Verify concurrent reads, SMART cooldown, revocation, lock, release, `/disks` and `/storage` UI, all 25 plugins and reopened measurements. |

Address findings from real integrated validation and approved optimizations. Resolve earlier confirmed defects before their next merge. Ask for a roadmap amendment if a planned PR has no work. Installer and portable releases are outside this phase.


<a id="section-19"></a>

## Open decisions and feasibility risks

| Area | Decision or evidence needed |
|---|---|
| Repository and name | The owner selected and created zemeng5208/winstrata. Another software business uses winstrata.com. Formal trademark verification is pending. |
| Frontend | Specified sources are Amicro, Glasswork, shadcn-admin, and UI Moments. Three themes remain. The plan 004 report verifies only the first three; UI Moments has not received the same verification. Verify version, coverage, license text, WebView2, resource cost, and initial theme before integration. Designation does not approve Fluent UI or Astryx as product dependencies. AG-64 is plan 053, the standards row immediately after 014. That row does not implement the GUI and does not add another plan ID for the replacement work. |
| Native Linux Windows build | PR 003 verifies WDK, linking, signing, and Windows loading under actual protections. |
| Runtime and isolation | PRs 004 and 015 verify isolation and overhead before approving packages. |
| Windows and interfaces | Validate supported Windows 10/11 x64 versions and observable devices. |
| Performance | Review representative workloads, averages and peaks, accounting, and exact hardware. |
| Untagged connection metadata | Decide whether to persist it. Untagged raw packets remain memory-only. |
| Capacity and deletion | Confirm units, saved log accounting, default cleanup selection and expiration authorization. Agreed initial and repeat warning levels still apply. |
| Dependencies | Evaluate and approve runtime, SDK, reuse sources and versions before adoption. |
| Roadmap | Owner approval covers PR order, path organization, and specific acceptance. Actual CI status belongs in the progress record. |
