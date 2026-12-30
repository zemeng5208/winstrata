# Progress and engineering records

[简体中文](../zh-CN/records/STATUS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md) · [Index](../INDEX.md)

STATUS.md is the progress and decision record. It is not the open-item register or the error register. Those records are required by [AG-62](../../AGENTS.md#ag-62) and [AG-63](../../AGENTS.md#ag-63).

<a id="pr-099"></a>

## 2026-12-30 · 099 · U07 tray hide suspension, auto-release of WebView2, and authenticated reopen

Based on [098 main](#post-098) `3dcb2f05200d94005e16f54e7a6f489456d3cd11` (branch `pr/099-tray-release`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at revision `8e8ded34a641314143ef8230113ad31faf7b7834` before rebasing and integration. Preserves all Plan 098 changes (including `c38af7c` `reject_oversize` bounded 413 handling and shared `Textarea` path wrapping) and adds the pure Plan 099 (U07-A) desktop lifecycle and UI slice with freshly rebuilt `packages/ui/dist/*` (`1,479,448` bytes).

### Scope and design summary

- **Windows tray hide suspension & non-blocking WebView2 release** ([FRONTEND.md](../architecture/FRONTEND.md#tray-release), [PROTOCOLS.md](../architecture/PROTOCOLS.md#tray-release)): hiding to tray immediately calls `ICoreWebView2Controller::put_IsVisible(0)`, marks the hide epoch in `TrayLifecycle`, sets `<html data-window-hidden="true">` (suspending offscreen animations, transitions, `liquidGlass()`/`rAF`, and heavy glass filters under strict `style-src 'self'`), and releases WebView2 only after two-phase hidden-page confirmation (`tray-hide` / `tray-ready`, gated by `!edited && canReleaseHiddenPage()`, with `data-tray-hold={!!choice || changed || busy}` on `PulseBuffer`, `data-tray-hold="true"` on Overview dashboard customization, and conservative `edited` retention until route change).
- **Six-step delay & safety hardening**: `gui.json` v1 adds mutually exclusive `tray_release_secs` (`{0, 60, 300, 900, 1800}`, default `300`) and `tray_release_immediate: bool`, exposed as `'immediate' | 60 | 300 | 900 | 1800 | 0` via `TrayReleaseControl` on `/settings` and `/self-usage`. `apps/desktop/src/host.rs` (`restore_from_tray`) increments `webview_generation` before retiring an unfinished `active_profile` on `reopen_after_cleanup` to block stale attach callbacks; `apps/desktop/src/bridge.rs` gates `set-tray-release`, `tray-hide`, and `tray-ready` with `!cfg!(windows)` (HTTP 403 on non-Windows); `apps/desktop/src/prefs.rs` tests reject the ambiguous `{ tray_release_secs: 300, tray_release_immediate: true }` combination and invalid values including `u32::MAX`.
- **Authenticated reopen & lock clearing**: reopening uses in-process authenticated navigation (`GET /?token=...`, never logged or persisted) with a fresh `WebViewProfile` and restores allowlisted static routes (`OFFICIAL_ROUTES`, 19 routes), `sidebarCollapsed`, and `pluginFilter` once after verifying unlocked/`Ready`/post-onboarding `GET /state`; manual and automatic idle vault locks immediately clear in-memory `uiResume`.

### Isolated trials, preflight CI, and remaining merge-candidate checks

- [Isolated Windows tray + Linux assets trial (`4e4c9c7c`)](https://github.com/zemeng5208/winstrata/actions/runs/52479726900): `tray_windows` and `assets_linux` **PASS** (covering the `restore_from_tray` generation increment, `!cfg!(windows)` gate, and `prefs.rs` mutual-exclusion test).
- [Isolated UI choice hold trial (`43541c71`)](https://github.com/zemeng5208/winstrata/actions/runs/52482887615): `assets_linux` **PASS** (superseded by `07857e26`).
- [Latest isolated Windows tray + Linux assets trial (`07857e26`)](https://github.com/zemeng5208/winstrata/actions/runs/52483128891): `tray_windows` and `assets_linux` **PASS** (adding `data-tray-hold={!!choice || changed || busy}`).
- [Dual-OS preflight CI (`52496057130` on prep slice `9ecaee94`)](https://github.com/zemeng5208/winstrata/actions/runs/52496057130): 3/3 **PASS** with `RUSTFLAGS="-Dwarnings"` (Linux `474/0/0` incl. `official_gui` `28/28` + `isolation_gate` `3/3`; Windows `526/0/0` incl. `official_gui` `33/33` + `webview_close` `1/1` + `isolation_gate` `3/3`; 8/8 `packages/ui/dist/*` SHA-256 parity).
- **Local checks on rebased `pr/099-tray-release`**: `node packages/ui/build.mjs` rebuilt `packages/ui/dist/{shell.css,shell.js,stamp.json}` (`1,479,448` bytes, 88/88 `stamp.json` SHA-256 verified); `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` **9/9 PASS**; `node --test --test-isolation=none packages/ui/tests/first-use.test.mjs` **27/27 PASS**; `git diff --check` clean.
- **Pending before acceptance**: formal PR 099 merge-candidate `WinStrata CI` (`Linux workspace checks`, `Windows workspace checks`, `isolation_gate`, dual-OS `dist` parity, `merge-policy`), Windows 10/11 client verification, and post-merge `main` re-verification remain **open** ([OPEN_ITEMS.md](OPEN_ITEMS.md#e2e-11)).

<a id="post-098"></a>

## 2026-12-29 · 098 merge and main verification

[#108](https://github.com/zemeng5208/winstrata/pull/108) · head `8e8ded34a641314143ef8230113ad31faf7b7834` ([owner gate approval](https://github.com/zemeng5208/winstrata/pull/108#issuecomment-8189345626), pre-merge [`winstrata/merge-policy` `52545319919`](https://github.com/zemeng5208/winstrata/actions/runs/52545319919)) merged normally into `main` **`3dcb2f05200d94005e16f54e7a6f489456d3cd11`** (parents `6ebe8078dc108e0bb4ca90f669727f6e5200d5c0` and `8e8ded34a641314143ef8230113ad31faf7b7834`, tree `94c6d3c87c38ecdeafe4345f18bf9ecf8fc8b0f6`) at `2026-12-29T14:50:41Z`.

- Post-merge `main` checks: [`WinStrata CI` `52545517417`](https://github.com/zemeng5208/winstrata/actions/runs/52545517417) passed 3/3 (Linux `466/0/0`, Windows `510/0/0`, including `isolation_gate.rs`), and `WinStrata merge policy` ([`52545517526`](https://github.com/zemeng5208/winstrata/actions/runs/52545517526) / [`52545553772`](https://github.com/zemeng5208/winstrata/actions/runs/52545553772)) passed.

<a id="pr-098"></a>

## 2026-12-29 · 098 · Batched performance history and pending reads

Based on [097 main](#post-097) `6ebe8078dc108e0bb4ca90f669727f6e5200d5c0`. Reread [platform isolation](../standards/PLATFORM_ISOLATION.md) at `5b75801ccd7a63fe22912dec4f73bd6efbfa38bd`. The [owner's interval choice](OWNER_CONFIRMATIONS.md) and [U05](../roadmap/UPGRADE.md#pipeline) use the existing metric writer, history snapshots, desktop commands and shared settings page. Source precision, lossless encoding, compression and encrypted authorization stay unchanged. No new dependency, resident thread or foreign delivery content.

### Changes and checks

- Select and apply one, five or thirty minutes in Settings. Five minutes is the default. Refresh and Save now preserve a pending choice. Unchanged configuration avoids a write. Open performance history from Settings to include labeled pending points. Cached temperature values never create measurements.
- Unencrypted desktop Pulse starts the timer with the first frame and commits early at 8,192 points in one series or 3 MiB of point buffers. Pause, stop and interval changes flush first. Preflight failures retain the batch. Uncertain commits record gaps and cannot replay. A confirmed commit retries only failed auxiliary files. Workspace and scope checks remain in force. Power loss can lose the uncommitted tail. A blocked writer can extend that exposure. See [commit boundaries](../architecture/CORE-STORAGE.md#buffered-commit) and [protocol](../architecture/PROTOCOLS.md#pulse-buffer).
- [Workspace preflight](https://github.com/zemeng5208/winstrata/actions/runs/52496055964) checked warnings, tests and isolation on both targets. [Failure and paging](https://github.com/zemeng5208/winstrata/actions/runs/52434217287) passed 111 Windows and 115 Linux cases covering 10,043 generated paging fixtures, equal-time ordering and commit recovery. [ERR-245](modules/core.md#err-245) retains the initial evidence. The policy workload of 10,043 mixed events has separate acceptance.
- [Built-in GUI](https://github.com/zemeng5208/winstrata/actions/runs/52525984982) ran on Windows WebView2 and Ubuntu Chromium in two languages, three themes and six widths. All 72 card layouts, 72 path wrapping cases, 24 preserved choices and 12 application and recovery sequences passed. See [ERR-248](modules/desktop.md#err-248) and [ERR-254](modules/desktop.md#err-254). Only the corresponding hosted UI assets were imported after manifest verification.
- Commit `c38af7c` (same product diff as remote `e8057450`) integrates the [ERR-253](modules/desktop.md#err-253) `reject_oversize` fix and shared `Textarea` path wrapping: [dual-target preflight `52529813403`](https://github.com/zemeng5208/winstrata/actions/runs/52529813403) (`codex/u05-98-preflight-g` @ `6701eb12`), [shared-read timing `52530995143`](https://github.com/zemeng5208/winstrata/actions/runs/52530995143) (`codex/u05-098-shared-read-timing` @ `c19a4a02`), [path settings `52524703093`](https://github.com/zemeng5208/winstrata/actions/runs/52524703093) and [tray settings `52524742997`](https://github.com/zemeng5208/winstrata/actions/runs/52524742997) all passed. Formal PR 098 candidate CI and post-merge `main` verification remain pending.
- Reviewed [OI-067](OPEN_ITEMS.md#oi-067), [OI-068](OPEN_ITEMS.md#oi-068) and [OI-069](OPEN_ITEMS.md#oi-069). Full-day client traces, live source coverage, real shared library loads and sudden power loss remain open. Tray and policy development stays separate from 098. For rollback, verify zero pending frames before switching to the 097 reader. Committed records keep their original format.

### Five-minute interval measurement

Development trial `59c8a05400d60aa39ddf98911dec35bdb1121960` ran on GitHub with 24 desktop plugins, idle Rescue in an isolated workspace and active polling in production WebView2. Units are decimal MB. At the full-hour rate including one startup and exit, direct writes and mapped VM disk completions for the two directories each project below 100 MB/day. The visible window used 0.227 cores, above the long-term experimental target of 0.05. Candidate and main require separate checks.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52435027740) · 4 logical processors · 17174.36 MB RAM · 3600.031 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 36.2344 | 0.0101 | 17.3078 | 8.5716 | 57.1815 | 11.3448 |
| WebView2 | 610.7969 | 0.1697 | 194.331 | 133.0356 | 370.2523 | 370.6562 |
| Plugins and runtime | 169.1562 | 0.047 | 102.3587 | 28.2548 | 11.905 | 35.0744 |
| Total | 816.188 | 0.227 | 313.997 | 169.862 | 439.339 | 417.075 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.370847 / 0.991271 | 0.363911 / 0.831406 | 0.099551 |
| Live | 0.889354 / 0.518694 | 0.138787 / 0.932117 | 0 |
| Exit | 0.003232 / 0.029791 | 0.009011 / 0.029023 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.884807 / 1.5007. System disk reads and writes were 35.782 / 150.102 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.881151 / 0.003264 / 0.003434 / 0.001452 / 0.000053 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.683456 / 2.248704 / 0.08192 MB. Metrics and journal during observation accounted for 0.970752 MB. All virtual disks completed 150.102 MB during observation, including 0.153088 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 35.188 | 23.963 |
| VM disk completions for both directories | 55.734 | 34.128 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.001137 / 0.273016 MB (including possible replacements). Removals visible to the one-second sampler 0.004547 / 0.023898 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.92132 / 0 MB.

Network observations on disk before close 1661 and in memory 1802, reopened after exit 1802 with the joined marker. Status for the old process was rejected.

Saved Pulse sequence before closing 17005, live sequence 17018, saved sequence after exit 17019, reopened total-memory series 17019 points, including the last observed timestamp and value.

<a id="post-097"></a>

## 2026-12-29 · 097 merge and main verification

[#107](https://github.com/zemeng5208/winstrata/pull/107) · head `5b75801ccd7a63fe22912dec4f73bd6efbfa38bd` merged normally into `main` **`6ebe8078dc108e0bb4ca90f669727f6e5200d5c0`** at `2026-12-29T12:35:21Z`.

- Post-merge `main` checks: [`WinStrata CI` `52521809191`](https://github.com/zemeng5208/winstrata/actions/runs/52521809191) and `WinStrata merge policy` ([`52521809213`](https://github.com/zemeng5208/winstrata/actions/runs/52521809213) / [`52521833799`](https://github.com/zemeng5208/winstrata/actions/runs/52521833799)) passed.
- Post-merge isolated regressions on `main` passed, including [`codex/u04-096-gui-long` `52522004102`](https://github.com/zemeng5208/winstrata/actions/runs/52522004102) (`5903b7aa`, `12:36:35Z–13:41:30Z`; prior rerun [`52478990493`](https://github.com/zemeng5208/winstrata/actions/runs/52478990493) on `7746c8c0` also passed at `10:26:40Z`), [`codex/u04-097-exit-matrix` `52522208021`](https://github.com/zemeng5208/winstrata/actions/runs/52522208021) (`f4c9fd76`), [`codex/u04-097-recheck` `52526903015`](https://github.com/zemeng5208/winstrata/actions/runs/52526903015) (`3c1e2ca5`) and [`codex/u04-097-dependency-phases` `52524244087`](https://github.com/zemeng5208/winstrata/actions/runs/52524244087) (`6b36471a`).

<a id="pr-097"></a>

## 2026-12-29 · 097 · On-demand process detail and dashboard updates

Based on [096 main](#post-096) `84555c12720269fa0267dc9dfc3c158d5ef70679`. Reread [platform isolation](../standards/PLATFORM_ISOLATION.md) at `19b96529f92437f06fe8040e36c77dd18f86756c`. Reuse the single [U04](../roadmap/UPGRADE.md#collection) sampler and existing separate paths for desktop viewing and continuous tracking. Sampling intervals, background event coverage, history precision, logging and compression are unchanged.

### Evidence and change

[Profiling all 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52233485962) measured 137.376 elapsed seconds across 500 full Windows process scans. Module work took 126.625 s including 94.253 s for module snapshots. The timings overlap. Desktop viewing discarded those results without a reader. Each cycle still walks the process table. A waiting reader gets full detail. A late request waits for the next full scan. Background tracking, network attribution and Linux collection retain their semantics.

[Cross-platform trial](https://github.com/zemeng5208/winstrata/actions/runs/52236005254) passed 118 Windows and 100 Linux cases. Windows checks included no idle detail scans, real image, start time, threads and modules on demand, progress stopping while paused, a fresh sequence after resume and no view files on exit. [GUI trial](https://github.com/zemeng5208/winstrata/actions/runs/52279870134) opened Process from Plugins, paused and resumed the same PID, and checked dashboard meters and links to storage and telemetry. WebView2 and Chrome covered 72 combinations of language, theme and width. Only the frequently updated dashboard meter dimensions lose interpolation. Values, refresh frequency and theme resources stay intact.

### All-plugin comparisons

All runs used GitHub Windows Server 2022, 4 logical processors, 17,174.36 MB RAM, production WebView2 with active polling, 24 desktop plugins and idle Rescue in an isolated workspace. No rescue action ran. Decimal MB. Process and browser costs are included in totals. The first pair investigates Process cost. The second pair changes only dashboard transitions. Separate machines and system activity limit causal attribution.

| Trial | Seconds | Cores, all / Process / browser | Mean RSS / private MB | Logical R / W MB | Direct MB in both directories | Growth, workspace / browser MB | VM disks R / W MB |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Earlier baseline](https://github.com/zemeng5208/winstrata/actions/runs/52233351922) | 300.015 | 0.912 / 0.29618 / 0.56659 | 431.017 / 198.45 | 125.886 / 123.456 | 0.75334 | 0.234543 / 1.500699 | 11.291 / 37.891 |
| [Process trial](https://github.com/zemeng5208/winstrata/actions/runs/52235760175) | 300 | 0.39 / 0.00167 / 0.35521 | 431.627 / 185.549 | 95.614 / 93.178 | 0.76236 | 0.236239 / 1.5007 | 10.694 / 39.591 |
| [With meter transition](https://github.com/zemeng5208/winstrata/actions/runs/52278323481) | 300 | 0.493 / 0.00151 / 0.44818 | 417.452 / 172.967 | 96.266 / 94.944 | 0.75793 | 0.235087 / 1.5007 | 4.293 / 33.929 |
| [Direct update](https://github.com/zemeng5208/winstrata/actions/runs/52278298538) | 300 | 0.237 / 0.00104 / 0.19943 | 407.782 / 168.784 | 47.806 / 45.377 | 0.74952 | 0.236228 / 1.496091 | 11.009 / 35.527 |

### Combined trial using the 096 performance history interval

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52282147752) · 4 logical processors · 17174.36 MB RAM · 660.016 s · 661 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 5.8438 | 0.0089 | 18.7737 | 8.4505 | 10.584 | 2.0724 |
| WebView2 | 112.9688 | 0.1712 | 234.3782 | 132.4579 | 77.0041 | 77.408 |
| Plugins and runtime | 21.2031 | 0.0321 | 102.2407 | 28.3151 | 3.1855 | 6.7624 |
| Total | 140.016 | 0.212 | 355.393 | 169.223 | 90.774 | 86.243 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.373836 / 0.991273 | 0.335943 / 0.943395 | 0.099553 |
| Live | 0.523426 / 0.518699 | 2.326666 / 0.878517 | 0 |
| Exit | 0.002596 / 0.029792 | 0.006114 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.519205 / 1.5007. System disk reads and writes were 14.356 / 65.88 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.412017 / 0.107168 / 0.000619 / 0.002178 / 0.001444 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.55648 / 5.005312 / 0.08192 MB. Metrics and journal during observation accounted for 3.747840 MB. All virtual disks completed 65.88 MB during observation, including 1.318912 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 137.818 | 70.185 |
| VM disk completions for both directories | 656.863 | 515.205 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.003255 / 0.273016 MB (including possible replacements). Removals visible to the one-second sampler 0.004221 / 0.023903 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.558077 / 0 MB.

Network observations on disk before close 302 and in memory 332, reopened after exit 332 with the joined marker. Status for the old process was rejected.

Both full-window file and attributed VM disk projections remain above target. WebView2 accounted for about 0.171 of 0.212 cores. Keep [OI-067](OPEN_ITEMS.md#oi-067) open for all eight shared sources and [OI-068](OPEN_ITEMS.md#oi-068) for Windows clients, a full day and device measurements. See [ERR-236](modules/desktop.md#err-236) for the controller timeout.

### Windows exit and reopening

[Original order](https://github.com/zemeng5208/winstrata/actions/runs/52429349468) missed two of 48 browser exits. [Earlier controller release](https://github.com/zemeng5208/winstrata/actions/runs/52432054500) exposed a stale window snapshot across threads. [After reset](https://github.com/zemeng5208/winstrata/actions/runs/52432956572) all 64 exits cleared the snapshot but one browser still ran past the deadline. See [ERR-237](modules/desktop.md#err-237) and [ERR-243](modules/desktop.md#err-243). Both confirmed exit paths now detach the window, hide and close the view and release its controller before stopping the session. Cleanup keeps the same deadline and ownership checks. Hiding to the tray still keeps the session running.

Two further rounds on eight GitHub Windows Server 2022 runners covered [96](https://github.com/zemeng5208/winstrata/actions/runs/52433782995) and [128](https://github.com/zemeng5208/winstrata/actions/runs/52434471844) real exits. All 112 tray restore exits and 112 live polling exits released the browser and cleaned their profiles. Browser handle waits had a median of 326 ms, P95 of 797 ms and a maximum of 1,885 ms. The first round on each machine kept all 27 tests. Every round checked that attachment and tray text were cleared. Timings exclude the synthetic live handle test which intentionally retains the directory. The original internal browser delay remains unexplained.

### Exact candidate `fe160186` and 2026-12-29 owner decision

On PR #107 draft candidate `fe16018617e9480a855cdef4353ea23e8289bcf4`:
- [`WinStrata CI` `52439350440`](https://github.com/zemeng5208/winstrata/actions/runs/52439350440): 3/3 PASS (Linux 452 / Windows 494 tests, including `isolation_gate.rs`).
- [660 s 25-plugin + ETW run `52440161346`](https://github.com/zemeng5208/winstrata/actions/runs/52440161346): 13/13 PASS (`winstrata-strata-process.exe` `1.1406 s` / `0.043%` host / `0 B` read and write, `Cache_Data` `0 B`, `EBWebView` `3.39 MiB`, ETW `lost=0`, graceful exit clean).
- [72-combination dual-platform GUI `52440162283`](https://github.com/zemeng5208/winstrata/actions/runs/52440162283): PASS (Windows 24 + Linux 21 modules, `DASH_MOTION []`, no `ERR-244`).
- [4-host exit/tray run `52440161563`](https://github.com/zemeng5208/winstrata/actions/runs/52440161563): 2/4 hosts failed, reproducing [ERR-236](modules/desktop.md#err-236) (Host 1 Iter 1 `12.32 s` cold-start attach + zombie window contamination at line 1781) and two [ERR-237](modules/desktop.md#err-237) slow exits (Host 1 Iter 2 ~`4.6 s`, Host 3 Iter 13 ~`6.2 s`).
- [8-host 256-exit isolated diagnostic `52442542138`](https://github.com/zemeng5208/winstrata/actions/runs/52442542138): 8/8 PASS, `0/256 > 2.275 s` (`p50=316 ms`, `p95=667 ms`, `p99=1,602 ms`, `max=2,037 ms`), ruling out H2 (`bridge_workers=0`) and message-pump starvation while strongly supporting Edge two-phase shutdown tail (H3). On 2026-12-29 the owner approved splitting the verified browser handle exit wait into a strictly bounded `10 s` cap (retaining `2.275 s` directory retries, `file_identity` checks, and fail-closed retention) plus an `official_gui.rs` test-thread `Drop` guard ([OWNER_CONFIRMATIONS.md](OWNER_CONFIRMATIONS.md#section-4)). The follow-up results are below.

### Close during startup and temporary profiles

Reread [platform isolation](../standards/PLATFORM_ISOLATION.md) at `0b0730cf`. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52447474414), [128 exits across four hosts](https://github.com/zemeng5208/winstrata/actions/runs/52447649720), [72 dashboard combinations](https://github.com/zemeng5208/winstrata/actions/runs/52447649835) and the [25-plugin short trace](https://github.com/zemeng5208/winstrata/actions/runs/52447650268) passed. Browser drain took 271.066 ms at the median, 663.493 ms at p95 and 1,388.807 ms at the maximum.

Two cold launches on merge `19e4ebf6` missed the original 10 s attach assertion. The [first hour job](https://github.com/zemeng5208/winstrata/actions/runs/52473872530/job/162331775601) received its callback about 185 ms later. On an [independent cold VM](https://github.com/zemeng5208/winstrata/actions/runs/52474536475/job/162333956697), destruction of the parent aborted controller creation while the browser still held the profile. Both failures and the assertion remain on record. See [ERR-236](modules/desktop.md#err-236), [ERR-237](modules/desktop.md#err-237) and [ERR-246](modules/desktop.md#err-246).

On [two unmodified hosts](https://github.com/zemeng5208/winstrata/actions/runs/52476922622), requesting close 55 ms after directory creation left a profile on both. [Original startup order](https://github.com/zemeng5208/winstrata/actions/runs/52476389548) and [earlier environment creation](https://github.com/zemeng5208/winstrata/actions/runs/52476870894) each ran on eight fresh Windows Server 2022 VMs. Both passed 48 ordinary exits and 64 timed closes. In each group 58 close requests preceded attachment and six followed it. The six cold attachments per group had medians of 4.862 and 5.416 s. The comparison does not establish a benefit from creating the environment earlier. The original order stays.

On confirmed exit the host hides the parent and stops the session. If creation is still pending, the hidden parent survives until the original STA drains the callback. A late controller only supplies the browser handle and closes. It cannot display a page, navigate or publish an attachment. The callback and process share one 10 s budget. Directory retries keep their own 2,275 ms limit and verify ownership on every attempt. Uncertain ownership retains the directory. No extra persistent data or background thread. The original GUI suite and a separate interrupted-start test share the cleanup guard.

### Separate performance history pilot outside the 097 product changes

The owner selected 5 minutes by default with 1 and 30 minutes available. The [one-hour trial](https://github.com/zemeng5208/winstrata/actions/runs/52231860911) reopened 17,083 total-memory points matching the exit frame count and last measurement. With one start and exit, the two directories project to 35.4 MB/day of direct writes and 61.6 MB/day of VM disk completions. A sudden interruption can lose roughly the last five uncommitted minutes on healthy storage. Keep [ERR-238](modules/core.md#err-238), [ERR-240](modules/desktop.md#err-240) and [ERR-242](modules/desktop.md#err-242).

<a id="post-096"></a>

## 2026-12-29 · 096 merge and main verification

[#106](https://github.com/zemeng5208/winstrata/pull/106) · base `c03f73e36be91db7e99b15503f9b78e3645b4504` · head `227854f61c3330315b5ce0419678bcfc18914df7`. Under the owner’s AG-24 authorization for this upgrade, self-review and [exact commit confirmation](https://github.com/zemeng5208/winstrata/pull/106#issuecomment-8170991025) preceded the normal merge at 01:53:33 UTC. [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/52428635239) and all protection checks passed. The resulting main `84555c12720269fa0267dc9dfc3c158d5ef70679` has the same two parents and tree `6fb8e8323978a52bc8d182d563a77780682a4350` as the candidate.

See [ERR-236](modules/desktop.md#err-236), [237](modules/desktop.md#err-237), [239](modules/desktop.md#err-239) and [241](modules/desktop.md#err-241) for initial failures and retests. The extra [one-hour trace](https://github.com/zemeng5208/winstrata/actions/runs/52282706013) completed 3,601 observations. Handles for all 22 external plugins still represented live processes at the final check. Each run is accounted separately.

### Merge candidate · 114/114

`ec42c0e99952b1dd04bd0e940d3235f54e235d0d` · Tree `6fb8e8323978a52bc8d182d563a77780682a4350`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52278831947) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52279095956) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52279102297) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52279055913) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52279128352) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52279086939) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52279054066) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52279015336) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52279070853) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52279025719) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52279030424) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52279138796) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52278985013) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52279001542) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52278937472)

Windows 493 · Ubuntu 452 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52279003446) verified 47 changed files, 97 plan IDs, 40 linked error records and 222 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 223–965 ms, median 403 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52278979054) · 4 logical processors · 17174.36 MB RAM · 300.015 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 4.3594 | 0.0145 | 21.0238 | 8.3795 | 4.7895 | 0.9379 |
| WebView2 | 181.4062 | 0.6047 | 303.5458 | 154.1736 | 91.7394 | 92.1433 |
| Plugins and runtime | 130.5938 | 0.4353 | 103.5827 | 29.8441 | 2.0506 | 3.0588 |
| Total | 316.359 | 1.054 | 428.152 | 192.397 | 98.579 | 96.14 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.373826 / 0.991269 | 0.363104 / 1.084233 | 0.099552 |
| Live | 0.235531 / 0.518694 | 1.020303 / 0.661781 | 0 |
| Exit | 0.00273 / 0.029791 | 0.008778 / 0.049503 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.229599 / 1.500699. System disk reads and writes were 10.842 / 28.602 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.182525 / 0.047056 / 0.000308 / 0.005082 / 0.00056 MB.

[Network page](https://github.com/zemeng5208/winstrata/actions/runs/52279001974) in WebView2 and Chromium, English and Simplified Chinese, all three themes and six widths. The 72 layout checks and 12 save-failure and recovery checks passed.

### One-hour retest and daily estimates

114 hosted jobs passed, including 106 regressions, [two dashboard jobs](https://github.com/zemeng5208/winstrata/actions/runs/52279002852) (72 combinations of platform, language, theme and width), bilingual review and two Net jobs, three 25-plugin live GUI measurements. Maximum host read in any measured 15 s window was 258372 B against the unchanged 5,242,880 B limit.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52278938969) · 4 logical processors · 17174.36 MB RAM · 3600 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 34.0156 | 0.0094 | 17.2232 | 8.7721 | 57.8968 | 11.311 |
| WebView2 | 2140.8438 | 0.5947 | 206.7912 | 170.1341 | 1450.2607 | 1450.6746 |
| Plugins and runtime | 1235.7812 | 0.3433 | 104.4817 | 30.5123 | 14.0956 | 36.9914 |
| Total | 3410.641 | 0.947 | 328.496 | 209.419 | 1522.253 | 1498.977 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374183 / 0.991777 | 0.341382 / 0.896855 | 0.099545 |
| Live | 2.820449 / 0.518185 | 12.427443 / 1.029554 | 0 |
| Exit | 0.002668 / 0.029792 | 0.010921 / 0.049504 | 0.013584 |

Workspace and browser directory growth during observation in MB was 2.803847 / 1.500699. System disk reads and writes were 386.643 / 383.928 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 2.228241 / 0.575578 / 0.003435 / 0.003994 / 0.009201 MB.

With one startup and exit and the full 3600 s observation rate, direct writes to the two directories project to 81.526 MB/day, or 81.639 MB/day including other process paths. Counting the first two minutes just once gives 69.514 MB/day for the two directories. Estimates do not subtract overwrites or deletions.

### Two scheduled saves, shutdown and reopen

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52279005120) · 4 logical processors · 17174.36 MB RAM · 660.016 s · 661 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 9.4688 | 0.0143 | 18.7126 | 8.5816 | 10.5774 | 2.0662 |
| WebView2 | 391.3906 | 0.593 | 249.6015 | 160.862 | 242.5468 | 242.9607 |
| Plugins and runtime | 281.2969 | 0.4262 | 104.0536 | 29.7399 | 2.0667 | 6.7575 |
| Total | 682.156 | 1.034 | 372.368 | 199.184 | 255.191 | 251.784 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374234 / 0.991265 | 0.363156 / 0.938064 | 0.099548 |
| Live | 0.515087 / 0.518699 | 2.258196 / 0.588058 | 0 |
| Exit | 0.002531 / 0.029792 | 0.010366 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.509818 / 1.500698. System disk reads and writes were 7.431 / 47.192 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.40535 / 0.104448 / 0.000618 / 0.003267 / 0.001404 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.691648 / 4.763648 / 0.08192 MB. Metrics and journal during observation accounted for 3.653632 MB. All virtual disks completed 47.192 MB during observation, including 0.131072 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 136.726 | 68.97 |
| VM disk completions for both directories | 625.363 | 502.742 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.004304 / 0.273016 MB (including possible replacements). Removals visible to the one-second sampler 0.005269 / 0.023905 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.548668 / 0 MB.

Network observations on disk before close 302 and in memory 332, reopened after exit 332 with the joined marker. Status for the old process was rejected.

### Merged main · 114/114

`84555c12720269fa0267dc9dfc3c158d5ef70679` · Tree `6fb8e8323978a52bc8d182d563a77780682a4350`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52428718493) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52428892785) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52428908089) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52428864886) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52428914777) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52428896460) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52428870925) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52428848320) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52428880775) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52428834615) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52428850616) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52428934840) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52428803257) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52428817294) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52428816630)

Windows 493 · Ubuntu 452 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52428827497) verified 47 changed files, 97 plan IDs, 40 linked error records and 222 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 216–871 ms, median 510 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52428819379) · 4 logical processors · 17174.36 MB RAM · 300 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 3.2812 | 0.0109 | 21.1921 | 8.5191 | 4.7923 | 0.9372 |
| WebView2 | 182.3438 | 0.6078 | 312.6097 | 166.9271 | 124.5865 | 124.9905 |
| Plugins and runtime | 98.6719 | 0.3289 | 102.9605 | 29.3754 | 2.0499 | 3.0629 |
| Total | 284.297 | 0.948 | 436.762 | 204.822 | 131.429 | 128.991 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.3742 / 0.991279 | 0.341406 / 0.881957 | 0.09955 |
| Live | 0.240622 / 0.518697 | 1.079901 / 0.808896 | 0 |
| Exit | 0.001513 / 0.027199 | 0.014033 / 0.046766 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.235396 / 1.500699. System disk reads and writes were 10.858 / 36.851 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.186962 / 0.048416 / 0.000308 / 0.004356 / 0.00058 MB.

[Network page](https://github.com/zemeng5208/winstrata/actions/runs/52428812151) in WebView2 and Chromium, English and Simplified Chinese, all three themes and six widths. The 72 layout checks and 12 save-failure and recovery checks passed.

### One-hour retest and daily estimates

114 hosted jobs passed, including 106 regressions, [two dashboard jobs](https://github.com/zemeng5208/winstrata/actions/runs/52428813444) (72 combinations of platform, language, theme and width), bilingual review and two Net jobs, three 25-plugin live GUI measurements. Maximum host read in any measured 15 s window was 258691 B against the unchanged 5,242,880 B limit.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52428798254) · 4 logical processors · 17174.36 MB RAM · 3600 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 31.6875 | 0.0088 | 17.2037 | 8.567 | 57.9727 | 11.3452 |
| WebView2 | 2137.5938 | 0.5938 | 206.6324 | 170.5809 | 1455.6265 | 1456.0305 |
| Plugins and runtime | 1224.5781 | 0.3402 | 104.6705 | 30.7154 | 14.1298 | 37.0431 |
| Total | 3393.859 | 0.943 | 328.507 | 209.863 | 1527.729 | 1504.419 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374226 / 0.991277 | 0.341432 / 0.899339 | 0.099551 |
| Live | 2.811606 / 0.518697 | 12.364693 / 1.09152 | 0 |
| Exit | 0.00261 / 0.029792 | 0.01539 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 2.791071 / 1.5007. System disk reads and writes were 378.797 / 379.488 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 2.218729 / 0.572314 / 0.003435 / 0.007987 / 0.009141 MB.

With one startup and exit and the full 3600 s observation rate, direct writes to the two directories project to 81.325 MB/day, or 81.436 MB/day including other process paths. Counting the first two minutes just once gives 69.298 MB/day for the two directories. Estimates do not subtract overwrites or deletions.

### Two scheduled saves, shutdown and reopen

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52428823078) · 4 logical processors · 17174.36 MB RAM · 660.031 s · 661 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 5.4219 | 0.0082 | 18.7235 | 8.5378 | 10.5874 | 2.0727 |
| WebView2 | 397.9062 | 0.6029 | 248.9028 | 163.3771 | 273.6734 | 274.0873 |
| Plugins and runtime | 213.1094 | 0.3229 | 103.792 | 29.7205 | 3.1858 | 6.7618 |
| Total | 616.438 | 0.934 | 371.418 | 201.635 | 287.447 | 282.922 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374229 / 0.996417 | 0.341447 / 0.926891 | 0.099553 |
| Live | 0.51974 / 0.51356 | 2.319854 / 0.757697 | 0.197744 |
| Exit | 0.002664 / 0.029794 | 0.005551 / 0.049506 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.515536 / 1.500188. System disk reads and writes were 14.397 / 87.196 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.409436 / 0.10608 / 0.000618 / 0.002178 / 0.001428 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.55648 / 4.964352 / 0.08192 MB. Metrics and journal during observation accounted for 3.710976 MB. All virtual disks completed 87.196 MB during observation, including 0.393216 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 136.665 | 69.742 |
| VM disk completions for both directories | 651.487 | 511.248 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.003239 / 0.267872 MB (including possible replacements). Removals visible to the one-second sampler 0.004204 / 0.023908 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.554506 / 0 MB.

Network observations on disk before close 302 and in memory 332, reopened after exit 332 with the joined marker. Status for the old process was rejected.

<a id="pr-096"></a>

## 2026-12-28 · 096 · Network observation, counters and cold reads

Based on [095 main](#post-095) `c03f73e36be91db7e99b15503f9b78e3645b4504`. Reread [platform isolation](../standards/PLATFORM_ISOLATION.md) at `abeee47503477988401cbea805eae9d610def9e4`. Reuse the [U04](../roadmap/UPGRADE.md#collection) collectors and the ordinary summary deadline from section 6 for authorized network totals. Keep the existing storage format, compression and sample frequency.

### Implementation and review

Use normal navigation to open [Network](../architecture/NET.md#net-counters), check adapter grants, totals, oldest pending time and save status. Save now and refresh cause no new observation. Reuse the existing page and three themes. Windows reads process details for endpoint owners only. Linux keeps its collector. The host validates scope and the running PID. Unmarked traffic and topology stay in memory.

The first pending observation starts a 300 s deadline that subsequent traffic cannot extend. Pause, stop and normal exit drain the tail. An interruption can lose pending totals. On failure, keep totals in memory and stop automatic retries. Reject damaged or conflicting input. A zero-byte lock serializes runtime writers in each workspace. [Windows 51 and Linux 48 tests](https://github.com/zemeng5208/winstrata/actions/runs/52200209609) covered separate workspaces, conflicts, reload, live connections, shutdown and reopening. See [ERR-219](ERRORS.md#err-219), [220](ERRORS.md#err-220), [223](ERRORS.md#err-223), [224](ERRORS.md#err-224) and [231](ERRORS.md#err-231).

Fixed narrow layouts for network actions and shared JSON details. [Real UI checks](https://github.com/zemeng5208/winstrata/actions/runs/52194900308) covered 72 combinations of WebView2 and Chrome, both languages, all themes and 390/480/720/834/1024/1340 px. Recheck the actual total after saving and parse expanded text. See [ERR-226](ERRORS.md#err-226) and [227](ERRORS.md#err-227).

[Additional failure checks](https://github.com/zemeng5208/winstrata/actions/runs/52232248830) moved the original file aside in the disposable workspace. Save now reported failure in 12 platform, language and theme combinations. The count and oldest pending time survived, with no temporary files left behind. Restoring the file, retrying through the same button and refreshing confirmed the same count on disk.

### 096 navigation review

Re-read AG-65 at `19b96529f92437f06fe8040e36c77dd18f86756c`. Original file pairing and first shared reads are recorded under [ERR-233](modules/desktop.md#err-233) and [ERR-234](modules/desktop.md#err-234). Unchanged repeats passed. The first failures remain recorded with unknown causes.

Review of [ERR-235](modules/desktop.md#err-235) reproduced a disappearing count on Network. Across two languages and three themes in WebView2 and Chromium, 12 visits sent 24 observation requests in the [control](https://github.com/zemeng5208/winstrata/actions/runs/52277651976). Keying the same shared entrance to the rendered route reduced this to 12 requests in [12 visits](https://github.com/zemeng5208/winstrata/actions/runs/52277759220). Both versions passed 72 layout and 12 failure recovery checks. [Separate tracing](https://github.com/zemeng5208/winstrata/actions/runs/52277743169) showed one Network mount with a stable badge until pause. Pausing, locking or stopping cleared it. No interval, counter format or timeout changed.

For [ERR-221](modules/desktop.md#err-221), launch authorized Services and Startup ahead of consumers. Keep the 2 s per-provider and 3 s group limits. Two groups of four Windows hosts completed the initial open and paging. Keep the ordering-only variant with the original worker and prefetch limits. Sources outside grants stay off. A slow cold host may still report unavailable.

### 095 main disk control

Each run used a separate GitHub Windows Server 2022 VM with active production WebView2 polling, 24 regular plugins and isolated idle Rescue. Rescue was off in the product. Check all 13 original gates, teardown and file accounting. VM completion events and system counters can differ by a few blocks at the observation boundaries.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52195072568) · 4 logical processors · 17174.36 MB RAM · 3600.016 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 38.2344 | 0.0106 | 17.21 | 8.5546 | 58.4523 | 11.3455 |
| WebView2 | 2128.5312 | 0.5913 | 206.6623 | 160.3356 | 1178.3428 | 1178.7273 |
| Plugins and runtime | 1917.875 | 0.5327 | 105.0849 | 30.8189 | 14.1267 | 38.0602 |
| Total | 4084.641 | 1.135 | 328.957 | 199.709 | 1250.922 | 1228.133 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374825 / 1.030759 | 0.342035 / 0.988351 | 0.099553 |
| Live | 3.325307 / 0.479216 | 12.746726 / 1.118123 | 0.002278 |
| Exit | 0.002399 / 0.029793 | 0.020184 / 0.049505 | 0.011306 |

Workspace and browser directory growth during observation in MB was 2.75102 / 1.478676. System disk reads and writes were 274.975 / 405.274 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 2.186843 / 0.564154 / 0.561679 / 0.00364 / 0.008991 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.593344 / 21.946368 / 0.090112 MB. Metrics and journal during observation accounted for 19.730432 MB. All virtual disks completed 405.282 MB during observation, including 1.288192 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 92.746 | 81.638 |
| VM disk completions for both directories | 528.394 | 504.868 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.573625 / 0.250436 MB (including possible replacements). Removals visible to the one-second sampler 0.012628 / 0.023904 MB are a lower bound because transient files can disappear between checks. Sizes after exit 2.790042 / 0 MB.

### 096 network tail check

Two timed saves wrote 619 B followed by 316 B at exit. The [earlier network baseline](https://github.com/zemeng5208/winstrata/actions/runs/52125629106) had 300 writes totaling 92,310 B in 600 s. Machines, windows and background activity differ. Retain initial probe errors and retests under [ERR-222](ERRORS.md#err-222), [225](ERRORS.md#err-225) and [228](ERRORS.md#err-228).

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52196304994) · 4 logical processors · 17174.36 MB RAM · 660.047 s · 661 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 10.1094 | 0.0153 | 18.7024 | 8.4761 | 10.5811 | 2.0724 |
| WebView2 | 382.0625 | 0.5788 | 251.2237 | 168.0986 | 238.69 | 239.0939 |
| Plugins and runtime | 274.6719 | 0.4161 | 103.6056 | 29.9208 | 3.1855 | 6.7584 |
| Total | 666.844 | 1.01 | 373.532 | 206.496 | 252.457 | 247.925 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374215 / 0.991273 | 0.363131 / 1.039181 | 0.099551 |
| Live | 0.516676 / 0.5187 | 2.263301 / 0.706843 | 0 |
| Exit | 0.00315 / 0.029793 | 0.011718 / 0.049505 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.510676 / 1.5007. System disk reads and writes were 14.028 / 75.402 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.405936 / 0.10472 / 0.000619 / 0.003993 / 0.001408 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.691648 / 4.784128 / 0.08192 MB. Metrics and journal during observation accounted for 3.661824 MB. All virtual disks completed 75.402 MB during observation, including 0.180224 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 136.929 | 69.167 |
| VM disk completions for both directories | 628.015 | 504.035 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.005034 / 0.273016 MB (including possible replacements). Removals visible to the one-second sampler 0.006 / 0.023904 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.549755 / 0 MB.

Network observations on disk before close 302 and in memory 332, reopened after exit 332 with the joined marker. Status for the old process was rejected.

### Separate Pulse pilot outside 096

A separate branch combined the network changes with the scalar batching in sections 6.1 and 6.2. Use the existing time series and zstd encoders. Commit at 8,192 points, 30 minutes, memory pressure or controlled shutdown. Cached temperatures produce no history points. The experiment does not change production defaults.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52199689155) · 4 logical processors · 17174.36 MB RAM · 3600.062 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 52.2188 | 0.0145 | 17.2243 | 8.3225 | 57.1486 | 11.3108 |
| WebView2 | 2111 | 0.5864 | 205.3614 | 165.8457 | 1284.2573 | 1284.6613 |
| Plugins and runtime | 1521.2344 | 0.4226 | 108.9015 | 40.2241 | 11.6628 | 34.9708 |
| Total | 3684.453 | 1.023 | 331.487 | 214.392 | 1353.069 | 1330.943 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.370837 / 0.991259 | 0.35844 / 0.977727 | 0.099548 |
| Live | 0.841386 / 0.518699 | 0.916155 / 1.059098 | 0.01109 |
| Exit | 0.020233 / 0.029792 | 0.031288 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.837609 / 1.500699. System disk reads and writes were 42.154 / 123.462 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.836673 / 0.000544 / 0.003434 / 0.000726 / 0.000009 MB.

Both control writes passed with zero ETW event loss. Disk completions attributed to the workspace and WebView2 directories during startup, observation and exit were 1.683456 / 2.183168 / 0.106496 MB. Metrics and journal during observation accounted for 0.843776 MB. All virtual disks completed 123.462 MB during observation, including 0.223232 MB without a file mapping. These bytes are left unattributed.

| 24-hour estimate, decimal MB | Whole-window rate | First 120 s only once |
|---|---:|---:|
| Process writes to both directories | 34.054 | 22.791 |
| VM disk completions for both directories | 54.185 | 32.917 |

Both columns include one startup and one exit. The last column extends the rate after two minutes over the remaining time. The rows overlap and must not be added. Deletions are not subtracted. Caching, deferred writes and block granularity affect attribution. Neither SSD internal writes nor wear was measured.

Workspace / browser directory during observation, repeated writes at the same path and offset 0.000367 / 0.273016 MB (including possible replacements). Removals visible to the one-second sampler 0.003777 / 0.023904 MB are a lower bound because transient files can disappear between checks. Sizes after exit 0.891121 / 0 MB.

Network observations on disk before close 1661 and in memory 1802, reopened after exit 1802 with the joined marker. Status for the old process was rejected.

Saved Pulse sequence before closing 16384, live sequence 16709, saved sequence after exit 16709, reopened total-memory series 16709 points, including the last observed timestamp and value.

A separate [10,043-point test](https://github.com/zemeng5208/winstrata/actions/runs/52196792818) compared each point, including equal timestamps and 201 temperature readings. Retain [ERR-229](ERRORS.md#err-229). [Commit boundary tests](https://github.com/zemeng5208/winstrata/actions/runs/52199633100) checked that failures before commit and after publication did not duplicate history. The long run verified the total-memory series count and a matching final observation. Power-loss recovery for every series remains unverified. The owner approved 1 and 5 minute comparisons and reserved the default choice. Keep [OI-067](OPEN_ITEMS.md#oi-067) shared sources and [OI-068](OPEN_ITEMS.md#oi-068) long-run client validation open.

<a id="post-095"></a>

## 2026-12-28 · 095 merge and main verification

[#105](https://github.com/zemeng5208/winstrata/pull/105) · base `907394fc7d8d6086a4ba56712a85cef44c96b769` · head `abeee47503477988401cbea805eae9d610def9e4`. The owner authorized normal merges under AG-24. Self-review, [head confirmation](https://github.com/zemeng5208/winstrata/pull/105#issuecomment-8134241475) and [policy checks](https://github.com/zemeng5208/winstrata/actions/runs/52194546077) preceded the normal merge at 00:24:49 UTC. Both parents and the tree were checked without bypassing protections.

GitHub hosted runners checked candidate and main separately with 485 Windows and 445 Linux tests per tree. The production WebView2 polled with 24 desktop plugins and idle Rescue in its own fixture. Rescue stayed off in the product. Process and private profile cleanup were checked on exit. Each table represents a separate run.

Initial failures remain under [ERR-147](ERRORS.md#err-147), [ERR-218](ERRORS.md#err-218) and [ERR-221](ERRORS.md#err-221). The original retries passed. Separate cold-read checks for Services and Startup continue in 096. Windows 10/11 clients, long-duration operation and device evidence remain under [OI-068](OPEN_ITEMS.md#oi-068).

### Merge candidate · 106/106 + 2/2

`47f1057b820e27ad19ce3e70a6967c3a6be7cb67` · Tree `e1c913986e2f83f894bad96469af93b6087e789e`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52122542260) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52122783759) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52122822826) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52122750203) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52122835152) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52122831174) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52122780507) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52122736455) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52122775817) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52122715277) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52122731454) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52122858885) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52122684882) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52122695677) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52122691996)

Windows 485 · Ubuntu 445 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52122694202) verified 41 changed files, 96 plan IDs, 23 linked error records and 194 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 218–594 ms, median 429 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52122698575) · 4 logical processors · 17174.36 MB RAM · 300.016 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 2.7188 | 0.0091 | 20.9619 | 8.3595 | 4.8346 | 0.9371 |
| WebView2 | 190.3594 | 0.6345 | 308.3194 | 163.4645 | 129.4357 | 129.8397 |
| Plugins and runtime | 114.2344 | 0.3808 | 103.3542 | 29.3233 | 0.937 | 3.1534 |
| Total | 307.313 | 1.024 | 432.636 | 201.147 | 135.207 | 133.93 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374815 / 0.991275 | 0.33654 / 0.945327 | 0.099553 |
| Live | 0.284855 / 0.518709 | 1.053278 / 0.886724 | 0 |
| Exit | 0.00222 / 0.029796 | 0.006728 / 0.049508 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.234853 / 1.500701. System disk reads and writes were 3.898 / 37.987 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.186422 / 0.048416 / 0.045803 / 0.003634 / 0.00058 MB.

#### One-hour retest and daily estimates

111 hosted jobs passed, including 106 regressions, [two dashboard jobs](https://github.com/zemeng5208/winstrata/actions/runs/52122687375) (72 combinations of platform, language, theme and width), bilingual review and two 25-plugin live GUI measurements. Maximum host read in any measured 15 s window was 261175 B against the unchanged 5,242,880 B limit.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52122688167) · 4 logical processors · 17174.36 MB RAM · 3600 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 33.625 | 0.0093 | 17.1557 | 8.647 | 58.5538 | 11.3451 |
| WebView2 | 2195.3125 | 0.6098 | 207.858 | 173.2628 | 1473.2752 | 1473.6843 |
| Plugins and runtime | 1463.2656 | 0.4065 | 105.4203 | 31.0984 | 13.0138 | 38.1918 |
| Total | 3692.203 | 1.026 | 330.434 | 213.008 | 1544.843 | 1523.221 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374791 / 0.991281 | 0.326297 / 0.642221 | 0.099552 |
| Live | 3.379568 / 0.5187 | 12.977733 / 1.161155 | 0 |
| Exit | 0.002517 / 0.029793 | 0.012263 / 0.049505 | 0.013584 |

Workspace and browser directory growth during observation in MB was 2.804816 / 1.500699. System disk reads and writes were 49.397 / 292.862 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 2.22867 / 0.576122 / 0.56156 / 0.004005 / 0.009211 MB.

With one startup and exit and the full 3600 s observation rate, direct writes to the two directories project to 94.957 MB/day, or 95.070 MB/day including other process paths. Counting the first two minutes just once gives 82.965 MB/day for the two directories. Estimates do not subtract overwrites or deletions.

### Merged main · 106/106 + 2/2

`c03f73e36be91db7e99b15503f9b78e3645b4504` · Tree `e1c913986e2f83f894bad96469af93b6087e789e`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52194681517) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52194863465) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52194857281) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52194838157) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52194884339) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52194848944) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52194825297) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52194801937) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52194831712) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52194813216) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52194811744) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52194888838) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52194783256) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52194782621) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52194777593)

Windows 485 · Ubuntu 445 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52194781654) verified 41 changed files, 96 plan IDs, 23 linked error records and 194 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 220–516 ms, median 395 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52194779853) · 4 logical processors · 17174.36 MB RAM · 300.015 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 4.9844 | 0.0166 | 20.9685 | 8.4148 | 4.8337 | 0.9369 |
| WebView2 | 177.7344 | 0.5924 | 311.5795 | 167.2243 | 111.7858 | 112.2022 |
| Plugins and runtime | 146.0469 | 0.4868 | 103.5354 | 29.065 | 1.4931 | 3.1509 |
| Total | 328.766 | 1.096 | 436.083 | 204.704 | 118.113 | 116.29 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374842 / 0.991779 | 0.34205 / 0.941735 | 0.099553 |
| Live | 0.281736 / 0.518185 | 1.105236 / 0.816568 | 0 |
| Exit | 0.002283 / 0.029792 | 0.011451 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.232114 / 1.5007. System disk reads and writes were 10.808 / 36.555 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.1845 / 0.0476 / 0.045801 / 0.003267 / 0.000568 MB.

#### One-hour retest and daily estimates

111 hosted jobs passed, including 106 regressions, [two dashboard jobs](https://github.com/zemeng5208/winstrata/actions/runs/52194780110) (72 combinations of platform, language, theme and width), bilingual review and two 25-plugin live GUI measurements. Maximum host read in any measured 15 s window was 260467 B against the unchanged 5,242,880 B limit.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52194771276) · 4 logical processors · 17174.36 MB RAM · 3600 s · 3601 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 34.25 | 0.0095 | 17.2116 | 8.6537 | 58.4689 | 11.3445 |
| WebView2 | 2086.5938 | 0.5796 | 205.2423 | 163.7424 | 1188.3266 | 1188.6456 |
| Plugins and runtime | 1876.6719 | 0.5213 | 104.9819 | 30.8919 | 14.5076 | 38.0775 |
| Total | 3997.516 | 1.11 | 327.436 | 203.288 | 1261.303 | 1238.068 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374801 / 1.100409 | 0.366024 / 1.161073 | 0.099552 |
| Live | 3.329935 / 0.409563 | 9.651674 / 0.8429 | 0.002278 |
| Exit | 0.002158 / 0.029791 | 0.004356 / 0.049588 | 0.011306 |

Workspace and browser directory growth during observation in MB was 2.754945 / 1.458186. System disk reads and writes were 145.484 / 378.833 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 2.18968 / 0.565242 / 0.561646 / 0.004356 / 0.009011 MB.

With one startup and exit and the full 3600 s observation rate, direct writes to the two directories project to 91.255 MB/day, or 91.421 MB/day including other process paths. Counting the first two minutes just once gives 81.713 MB/day for the two directories. Estimates do not subtract overwrites or deletions.

<a id="pr-095"></a>

## 2026-12-27 · 095 · Native plugins, Startup, Overview and status reads

Incremental [U04](../roadmap/UPGRADE.md#collection) work on [094 main](#post-094). Reread [AG-65](../standards/PLATFORM_ISOLATION.md) revision `603452260a99e6f36aa8759e0b59933069f9e0f9`. Tests run only on GitHub-hosted machines. The approved journal, compression, commit timing and recovery semantics are unchanged.

Native Windows plugins use explicit pipes and the same job isolation without extra console processes. Shortcut reads stop at the required fields. Each Startup scope allows 1,024 entries and 512 KiB of charged content, subject to current read access, identity, notification and metadata checks. Unverified entries use the source file. Linux collection is unchanged. [Startup retest](https://github.com/zemeng5208/winstrata/actions/runs/52090277556) · Windows 25 · Ubuntu 18.

Overview uses the shared cards and themes, shows loaders while busy and stops idle or hidden motion. Stopped monitoring shows fallback bars from actual usage and alert thresholds. [Overview to Storage and Performance](https://github.com/zemeng5208/winstrata/actions/runs/52089907075) · Windows / Ubuntu × 2 languages × 3 themes × 6 widths.

### 25-plugin trials before the status read fix

Same production GUI workload with 24 desktop plugins and a separate idle Rescue host receiving no calls. Against the 300-second 094 candidate, average logical cores fell from 1.822 to 1.002, working set from 788.160 to 440.544 MB and private memory from 393.611 to 207.884 MB. Additional console processes fell from 22 to zero.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52090460602) · 4 logical processors · 17174.36 MB RAM · 300.016 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 4.0156 | 0.0134 | 20.9458 | 8.2716 | 22.6737 | 0.9369 |
| WebView2 | 184.1406 | 0.6138 | 316.2554 | 170.256 | 125.1695 | 125.5736 |
| Plugins and runtime | 112.3906 | 0.3746 | 103.3431 | 29.3563 | 3.1619 | 3.1522 |
| Total | 300.547 | 1.002 | 440.544 | 207.884 | 151.005 | 129.663 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374791 / 0.991275 | 0.336534 / 0.74791 | 0.099552 |
| Live | 0.284302 / 0.5187 | 1.118861 / 0.808895 | 0 |
| Exit | 0.002539 / 0.029793 | 0.013661 / 0.029025 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.233572 / 1.5007. System disk reads and writes were 344.987 / 128.398 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.185412 / 0.048144 / 0.045808 / 0.004362 / 0.000576 MB.

[Earlier one-hour run · failed](https://github.com/zemeng5208/winstrata/actions/runs/52087868109) · 4 logical cores, 17174.36 MB RAM, 3600.015 s, 4183.75 CPU seconds, 1.162 cores on average, 328.120 MB working set, 212.518 MB private. Logical read/write 3629.684 / 1288.820 MB, machine disk read/write 44.393 / 288.461 MB. Workspace and browser direct writes 3.313981 / 0.345473 MB, paging writes 12.687063 / 0.698016 MB, growth 2.739087 / 1.381395 MB. Repeating this hour projects 87.83 MB/day of direct writes to those directories, plus 0.055 MB/day to other destinations. One start and exit add about 1.57 MB. Short tests with repeated cold starts project higher values. These estimates cannot establish SSD wear.

[ERR-218](ERRORS.md#err-218) reached 18.75 MiB read in seconds 3370–3385. Journal growth could trigger full replay on each status read. The fix reuses [history commit validation](../architecture/CORE-STORAGE.md#marker-refresh). [15 onboarding and 8 shared-index tests passed on each OS](https://github.com/zemeng5208/winstrata/actions/runs/52121779929), including point equality after reopening plain and encrypted stores and recovery from a torn tail. [Read attribution before fix](https://github.com/zemeng5208/winstrata/actions/runs/52121092254) · [One-hour retest](https://github.com/zemeng5208/winstrata/actions/runs/52122008801). Candidate, main and [OI-067](OPEN_ITEMS.md#oi-067) / [OI-068](OPEN_ITEMS.md#oi-068) are tracked separately.

### Separate U07-A tray trial and decision

[Five minutes](https://github.com/zemeng5208/winstrata/actions/runs/52090436089) · [Immediate](https://github.com/zemeng5208/winstrata/actions/runs/52090411424). Each ran on Windows Server 2022 with 4 logical processors, 17174.36 MB RAM, 25 plugins and production WebView2 for 600 seconds. The window stayed hidden for 55 and 360 seconds. No new GUI requests appeared in the quiet intervals.

| Release | CPU s / cores | Mean RSS / private MB | Logical R / W MB | Workspace / browser writes MB | Machine R / W MB | Short / long hidden RSS MB | Reopen to fresh data ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| 300 s | 305.844 / 0.510 | 352.232 / 159.647 | 110.758 / 87.249 | 0.504476 / 2.048120 | 15.408 / 85.679 | 440.119 / 121.763 | 289 / 473 |
| 0 s | 350.172 / 0.584 | 242.119 / 87.857 | 96.277 / 72.445 | 0.509100 / 3.541869 | 13.870 / 85.646 | 126.996 / 121.115 | 596 / 622 |

On 2026-12-27 the owner selected a five-minute default with immediate release as an option. Stop rendering and polling on hide, and protect unsaved state and authorization flows. Implementation belongs to U07-A. [ERR-216](ERRORS.md#err-216) remains open for its candidate and main.

<a id="post-094"></a>

## 2026-12-27 · 094 merge verification

[#104](https://github.com/zemeng5208/winstrata/pull/104) · `cdf76fb179c067d782262007ae0904c3d6faec0f` · [Merge policy passed](https://github.com/zemeng5208/winstrata/actions/runs/52090492793) · Normal merge with identical candidate and main trees.

### Merge candidate · 106/106 + 2/2

`8d9120adfe9b272ca38d3ba1fbd7f4ad3086b05b` · Tree `5b0c3e35c5ca211d9a82a2174ccaeb1be26a38b9`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52087284770) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52087463822) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52087456382) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52087438186) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52087492796) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52087476522) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52087446244) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52087416238) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52087436267) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52087414346) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52087404015) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52087484708) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52087370466) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52087371253) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52087378899)

Windows 476 · Ubuntu 441 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52087660190) verified 15 changed files, 95 plan IDs, 18 linked error records and 142 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 215–790 ms, median 412 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52087379179) · 4 logical processors · 17174.36 MB RAM · 300 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 4.0781 | 0.0136 | 20.6315 | 8.3461 | 22.2534 | 0.9369 |
| WebView2 | 395.2031 | 1.3173 | 317.829 | 172.7437 | 440.721 | 441.125 |
| Plugins and runtime | 147.2031 | 0.4907 | 449.6999 | 212.5213 | 752.2675 | 3.1509 |
| Total | 546.484 | 1.822 | 788.16 | 393.611 | 1215.242 | 445.213 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374815 / 0.991267 | 0.331056 / 0.468307 | 0.099552 |
| Live | 0.283425 / 0.518692 | 1.101724 / 0.849845 | 0 |
| Exit | 0.002155 / 0.02979 | 0.018719 / 0.029022 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.231606 / 1.500699. System disk reads and writes were 33.482 / 350.469 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.184262 / 0.047328 / 0.045814 / 0.005457 / 0.000564 MB.

### Merged main · 106/106 + 2/2

`907394fc7d8d6086a4ba56712a85cef44c96b769` · Tree `5b0c3e35c5ca211d9a82a2174ccaeb1be26a38b9`

[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52090580459) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52090773512) · [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/52090765353) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/52090747296) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52090793493) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/52090765165) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52090735094) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52090689853) · [Resources](https://github.com/zemeng5208/winstrata/actions/runs/52090739900) · [Disk](https://github.com/zemeng5208/winstrata/actions/runs/52090690549) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52090706693) · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52090792032) · [Window](https://github.com/zemeng5208/winstrata/actions/runs/52090671509) · [25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52090675143) · [Market](https://github.com/zemeng5208/winstrata/actions/runs/52090665570)

Windows 476 · Ubuntu 441 · [Bilingual review](https://github.com/zemeng5208/winstrata/actions/runs/52090673250) verified 15 changed files, 95 plan IDs, 18 linked error records and 142 added links. All 9 policy tests passed.

Three hosted runners each completed six tray restores and one live polling test. 21 browser exits confirmed release in 216–776 ms, median 378 ms.

Both window checks and the file run below passed all 13 gates. Production WebView2 polled with 24 desktop monitors and an isolated idle Rescue host. The fixture verified 22 external PIDs and three in-process collectors. Rescue remained disabled in the product.

[Windows Server 2022 run](https://github.com/zemeng5208/winstrata/actions/runs/52090670146) · 4 logical processors · 17174.36 MB RAM · 300 s · 301 samples

| Process group | CPU s | Mean cores | Mean RSS MB | Mean private MB | Logical read MB | Logical write MB |
|---|---:|---:|---:|---:|---:|---:|
| Host | 4.1875 | 0.014 | 20.7885 | 8.604 | 22.2833 | 0.9344 |
| WebView2 | 395.5156 | 1.3184 | 317.0152 | 172.1125 | 529.1223 | 529.4181 |
| Plugins and runtime | 135.1094 | 0.4504 | 350.9136 | 171.9922 | 759.5339 | 3.1475 |
| Total | 534.813 | 1.783 | 688.717 | 352.709 | 1310.939 | 533.5 |

| Phase | Direct MB, workspace / browser | Paging MB to the same directories, workspace / browser | Process writes elsewhere MB |
|---|---:|---:|---:|
| Start | 0.374826 / 1.127049 | 0.342036 / 0.859879 | 0.099548 |
| Live | 0.279055 / 0.382901 | 1.095289 / 0.681322 | 0 |
| Exit | 0.002282 / 0.029792 | 0.008577 / 0.049504 | 0.011306 |

Workspace and browser directory growth during observation in MB was 0.229794 / 1.393172. System disk reads and writes were 10.931 / 62.594 MB. Logical counters include IPC. Paging can overlap application writes. Machine counters include other activity. These cannot be summed or converted into SSD wear.

The single Kernel-File session measured 18 completed writes totaling 69,755 B to a 4,096 B control file. Unknown destinations and system writes are separate. The fixture checked process and profile cleanup at exit.

Direct metric, journal, network statistics, peak and sample counter writes during observation were 0.182722 / 0.047056 / 0.045809 / 0.002908 / 0.00056 MB.

<a id="pr-094"></a>

## 2026-12-27 · Plan 094 · Measure the active Windows GUI and file I/O

[AG-60](../../AGENTS.md#ag-60) decision approved on 2026-12-27 UTC for a dedicated standards PR after [093](#post-093). Base `eb20cb3f6012b4932006031027b058b12d5cf52f`. Reread [AG-65](../standards/PLATFORM_ISOLATION.md) revision `603452260a99e6f36aa8759e0b59933069f9e0f9`.

[AG-18](../standards/TESTING.md#ag-18) already required comparable resource tests and [AG-37](../standards/TESTING.md#ag-37) required real Windows interaction. The previous rules did not connect the two workloads. A headless run missed WebView2 cache activity in [ERR-196](ERRORS.md#err-196) and [ERR-200](ERRORS.md#err-200). A repeated write can keep a file at its original size.

For release candidates and changes to the runtime, I/O or GUI, the amended rules require production WebView2 polling, all 25 plugins with isolated idle Rescue, separate CPU, memory and I/O measurements, and clean exit. The original measurement and error rules still apply. Additional hosted Windows time is the main cost. Only the roadmap order fixture changes with the rule. No product change, dependency, privilege, storage policy or codec change.

Builds, tests and performance experiments for this upgrade run on GitHub-hosted workers. No workload runs on the development PC. Hosted Windows Server checks leave the Windows 10/11 client matrix and long-duration checks open under [OI-068](OPEN_ITEMS.md#oi-068).

<a id="post-093"></a>

### 093 candidate and merged main · 2026-12-27 UTC

[PR #103](https://github.com/zemeng5208/winstrata/pull/103) had the same two parents and tree on the candidate and merged main. `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` + `634a987b0cf520714f91f8c7d173c33102dac64f` · `4599d357bab19bfa2e73f552d3aee87883ce0865`

#### Merge candidate · 106/106

`d42a2661251c7a1c8e5bc6c4efdffdd1e71ffe9e` · [Net](https://github.com/zemeng5208/winstrata/actions/runs/51970536709) · [Plugin GUI](https://github.com/zemeng5208/winstrata/actions/runs/51970306517) · [Original window checks](https://github.com/zemeng5208/winstrata/actions/runs/51970241334) · [Window with 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51970281772)

The three polling tests released their browsers in 246, 240, 231 ms. Both live window runs passed 13/13. Steady HTTP cache size was 0 B. The desktop ran 24 monitors with Rescue disabled. An idle Rescue host ran concurrently in an isolated test workspace without rescue operations. 46 samples verified 22 external PIDs alongside three in-process collectors. Windows Server 2022, 4 logical processors, 17174.36 MB RAM, 45 s. CPU 81.672 s, mean 1.815 cores, summed mean RSS 879.94 MB, private commit 391.742 MB, process logical read/write 164.44 / 50.651 MB, VM disk read/write 0.225 / 5.575 MB. End-of-window workspace size 72162 B, temporary profile removed at exit.

**Merge candidate · regression subset 100/100** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51970159870) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51970443174) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51970252215) · [Concurrent readers](https://github.com/zemeng5208/winstrata/actions/runs/51970294334) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51970514304) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51970325633) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51970350045) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/51970380412) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51970490074) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51970466503) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/51970415124). Windows passed 476 tests and Ubuntu passed 441. Three Windows machines verified 18 WebView2 launches, shutdowns, tray recovery and temporary profile cleanup. Browser release took 330–1024 ms, median 466 ms.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51970415124/job/160683797384) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.125 | 22.156 | 0.369 | 9.213 | 0.483 | 0.514 | 357.689 | 358.978 | 174.351 | 151.496 | 0.048 | 0.116 | 4.089 | 0.047 |
| one | 60.119 | 24.094 | 0.401 | 10.019 | 0.515 | 0.593 | 360.659 | 361.845 | 177.067 | 182.299 | 26.916 | 0.324 | 3.547 | 0.047 |
| two | 60.121 | 23.281 | 0.387 | 9.681 | 0.484 | 0.499 | 361.649 | 362.742 | 178.554 | 167.704 | 13.948 | 8.482 | 9.688 | 0.047 |
| six | 60.120 | 23.359 | 0.389 | 9.714 | 0.499 | 0.546 | 362.080 | 363.241 | 179.289 | 157.618 | 4.988 | 1.033 | 6.404 | 0.047 |
| six2 | 60.124 | 22.375 | 0.372 | 9.304 | 0.515 | 0.561 | 363.282 | 364.442 | 180.671 | 157.620 | 4.988 | 0.401 | 3.342 | 0.047 |
| two2 | 60.134 | 24.375 | 0.405 | 10.134 | 0.546 | 0.577 | 364.433 | 365.261 | 182.081 | 167.775 | 13.948 | 0.033 | 3.416 | 0.046 |
| one2 | 60.121 | 25.906 | 0.431 | 10.772 | 0.546 | 0.593 | 364.240 | 365.052 | 181.235 | 181.743 | 26.915 | 0.000 | 3.297 | 0.046 |
| burst | 60.127 | 27.688 | 0.460 | 11.512 | 0.577 | 0.640 | 364.836 | 365.707 | 181.908 | 187.101 | 29.687 | 3.163 | 7.414 | 0.046 |
| paired | 60.136 | 26.859 | 0.447 | 11.166 | 0.577 | 0.577 | 366.426 | 367.268 | 183.150 | 194.190 | 38.607 | 0.061 | 4.022 | 0.046 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=450613 p95_us=651567 max_us=702580`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=58337 all_us=1198560 verified 2802 actual memory points and reopened settings`

#### Merged main · 106/106

`eb20cb3f6012b4932006031027b058b12d5cf52f` · [Net](https://github.com/zemeng5208/winstrata/actions/runs/52049156475) · [Plugin GUI](https://github.com/zemeng5208/winstrata/actions/runs/52049074249) · [Original window checks](https://github.com/zemeng5208/winstrata/actions/runs/52049074948) · [Window with 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/52049071784)

The three polling tests released their browsers in 222, 212, 216 ms. Both live window runs passed 13/13. Steady HTTP cache size was 0 B. The desktop ran 24 monitors with Rescue disabled. An idle Rescue host ran concurrently in an isolated test workspace without rescue operations. 46 samples verified 22 external PIDs alongside three in-process collectors. Windows Server 2022, 4 logical processors, 17174.36 MB RAM, 45.016 s. CPU 83.563 s, mean 1.856 cores, summed mean RSS 778.901 MB, private commit 351.36 MB, process logical read/write 173.373 / 58.921 MB, VM disk read/write 3.576 / 15.589 MB. End-of-window workspace size 72142 B, temporary profile removed at exit.

**Merged main · regression subset 100/100** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/52048993719) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/52049145684) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/52049140702) · [Concurrent readers](https://github.com/zemeng5208/winstrata/actions/runs/52049126115) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52049164103) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/52049154366) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/52049131221) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/52049101263) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/52049116081) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/52049099587) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/52049089243). Windows passed 476 tests and Ubuntu passed 441. Three Windows machines verified 18 WebView2 launches, shutdowns, tray recovery and temporary profile cleanup. Browser release took 333–860 ms, median 409 ms.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/52049089243/job/160935599920) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.095 | 18.188 | 0.303 | 7.566 | 0.359 | 0.406 | 356.960 | 358.167 | 174.675 | 153.173 | 0.048 | 10.547 | 30.301 | 0.046 |
| one | 60.093 | 19.516 | 0.325 | 8.119 | 0.406 | 0.468 | 360.050 | 361.038 | 177.330 | 184.011 | 26.949 | 0.377 | 5.112 | 0.046 |
| two | 60.094 | 18.422 | 0.307 | 7.664 | 0.374 | 0.437 | 361.048 | 362.164 | 178.377 | 169.399 | 13.965 | 0.172 | 3.260 | 0.047 |
| six | 60.096 | 18.391 | 0.306 | 7.651 | 0.390 | 0.468 | 361.370 | 362.750 | 178.857 | 160.419 | 4.993 | 334.432 | 94.209 | 0.044 |
| six2 | 60.094 | 17.594 | 0.293 | 7.319 | 0.359 | 0.390 | 362.849 | 364.163 | 180.773 | 159.301 | 4.992 | 8.569 | 10.348 | 0.046 |
| two2 | 60.087 | 18.875 | 0.314 | 7.853 | 0.406 | 0.421 | 363.437 | 364.827 | 181.538 | 169.399 | 13.966 | 1.126 | 4.035 | 0.047 |
| one2 | 60.086 | 19.266 | 0.321 | 8.016 | 0.421 | 0.452 | 362.898 | 363.667 | 180.351 | 184.014 | 26.950 | 0.274 | 3.949 | 0.046 |
| burst | 60.088 | 19.375 | 0.322 | 8.061 | 0.453 | 0.499 | 363.170 | 364.331 | 180.781 | 188.268 | 29.724 | 0.000 | 3.138 | 0.047 |
| paired | 60.092 | 19.453 | 0.324 | 8.093 | 0.468 | 0.499 | 365.029 | 365.937 | 182.999 | 195.353 | 38.656 | 0.356 | 3.244 | 0.047 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=318244 p95_us=467306 max_us=539000`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=42551 all_us=693999 verified 2823 actual memory points and reopened settings`

Both runs covered scope guidance, enable, reload and disable on the plugin page. Windows checked 24 entries and Linux 21, in two languages, three themes and six widths from 390 to 1340 px. Rescue reload returned 403. Other instances and grants stayed unchanged. Neither legacy Pulse file was created. Only the two cached temperatures accept prior observation times. Historical measurements remain fresh. See [ERR-196 through ERR-207](ERRORS.md#err-196). Logical writes include IPC. VM counters include system activity. End size cannot establish overwrite volume or physical wear. Client and long-duration attribution remain in [OI-068](OPEN_ITEMS.md#oi-068).

<a id="pr-093"></a>

## 2026-12-26 · Plan 093 · GUI disk-write storm remediation, Pulse/Core I/O cleanup, all-24 plugins and hot-reload

Develop `pr/093-gui-write-storm-and-all-plugins` from merged and verified PR #102 / Plan 092 `main` `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` (head `4e9fb7748b21cc52bebda25fec01fc9b768f7472`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at revision `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` before edits.

Local Windows 11 profiling (`session_092`: Windows 11 Home Build 26200, i7-13650HX 20 logical cores, 15.6 GB RAM, WD PC SN560 1 TB, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` run `51931341454`, `156.27 s` / 150 samples @ 1 Hz) exposed five defects tracked in [ERR-196 through ERR-200](ERRORS.md#err-196):

- **[ERR-196](modules/desktop.md#err-196)**: WebView2 C-drive HTTP & GPU disk cache storm (`msedgewebview2.exe`, 6 instances: `650.449 MB` logical writes, `151,263` ops, `99.3%` of total `654.887 MB`, `101.172 s` CPU / `73.9%`, peak `630.95 MB` RSS / `750.47 MB` Private, `481.22 MB` concurrent C-drive writes / `502.746 MB` whole-machine). Fix: `Cache-Control: no-store, no-cache, max-age=0` + `Pragma: no-cache` in `apps/desktop/src/bridge.rs` and Windows-only COM `ICoreWebView2EnvironmentOptions` in `apps/desktop/src/host.rs` (`--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache --disable-background-networking --disable-component-update`).
- **[ERR-197](modules/core.md#err-197)**: `strata.pulse` redundant plaintext `history.jsonl` (`+2.49 MB`, `13.22 -> 15.71 MB`, 27/27 flushes, ~`1.46 GB/day`) + `latest.json` (27/27 rewrites) vs compressed `Hybrid` `s00000003.wsg` (`+101 KB`, 25× smaller). Fix: stop appending `history.jsonl` and rewriting `latest.json`; write `peaks.json` only on change; keep compressed `Hybrid` authoritative.
- **[ERR-198](modules/core.md#err-198)**: `Core::markers()` replayed `journal.wsj` (`1.07 MB`+) on every 2 s `/state` poll (`258.713 MB` logical reads, `14.578 s` CPU). Fix: metadata-keyed `Core::markers_cache` (always checks locked state first).
- **[ERR-199](modules/desktop.md#err-199)**: Only 13/25 official plugins wired in `MONITORS`/`monitor_candidate` (11 non-rescue locked out; only 7 running without extra scope) and no GUI hot-reload action. Fix: wire all 24 non-rescue official plugins (including 3 in-process collectors), add reviewed `reload-plugin` + `PluginHost::reload` + GUI Reload button, keep `strata.rescue` strictly excluded and all 403 raw permission blocks intact.
- **[ERR-200](modules/desktop.md#err-200)**: Headless-only benchmark blind spot (`all_live.rs` without WebView2 in Plan 067) and missing `official_gui.rs` assertions. Fix: automated assertions in `official_gui.rs` and updated [ACCEPTANCE.md](../roadmap/ACCEPTANCE.md).

**Governance notes**:
- **AG-60 compliance**: `docs/standards/TESTING.md` and `docs/zh-CN/standards/TESTING.md` are NOT edited in PR 093. A follow-up standalone AG-60 standards PR will codify mandatory full-GUI + disk-write verification into [`AG-18`](../standards/TESTING.md#ag-18) and [`AG-37`](../standards/TESTING.md#ag-37).
- **Merge-policy approval required**: Because PR 093 updates `docs/roadmap/PLAN.md` and `.github/scripts/merge-policy.test.mjs` (plan count `93 -> 94`), the owner must post `Approve gate policy at <head_sha>` before merging.
### 093 development retest

Reread AG-65 at `91df18b0411ade04842ea3e2e488c44631613329`. [Both workspaces](https://github.com/zemeng5208/winstrata/actions/runs/51960403533) passed on `74d08f0d` with 476 Windows and 441 Ubuntu tests. The [live window](https://github.com/zemeng5208/winstrata/actions/runs/51962987063) passed only 12/13. At 15–45 s the sizes of data_0 and data_1 stayed constant but each modification time changed six times against a limit of two. Use a WebView2 InPrivate controller with dedicated temporary storage and exit cleanup. Restore the original 512 KiB bound, retain growth and mutation checks and fail on directory read errors.

[Production window retest](https://github.com/zemeng5208/winstrata/actions/runs/51965928457) passed 13/13. All seven steady snapshots had zero HTTP cache files. Maximum 15 s host reads were 520,895 B. All 24 non-rescue plugins ran and exit left no processes or profiles. Pulse created neither legacy file. The [Plugins page](https://github.com/zemeng5208/winstrata/actions/runs/51966914528) enabled and reloaded 24 plugins on Windows and 21 external plugins on Linux through normal navigation. It checked stable sibling PIDs and grants, Rescue off and denied reload, both languages, all three themes and six widths.

[All 25 with the real window](https://github.com/zemeng5208/winstrata/actions/runs/51967089223) ran concurrently. The desktop managed 24, with the idle Rescue host in an independent test workspace and no rescue operations. Windows Server 2022, four logical CPUs and 17,174.36 MB RAM. Over 45.016 s, 46 samples verified 22 external PIDs alongside three in-process collectors. The sum of group mean RSS was 773.373 MB, average CPU 1.876 cores, process logical reads/writes 161.199 / 49.079 MB and system disk reads/writes 0.209 / 11.583 MB. Logical counts include IPC and system counts include other VM activity. SSD wear is unknown. The separate [25-plugin single-host test](https://github.com/zemeng5208/winstrata/actions/runs/51965993804) ran nine phases of 60 full intervals each. Paired phase mean CPU 0.448 cores, RSS 365.469 MB, logical reads/writes 193.621 / 38.596 MB and system reads/writes 0 / 2.900 MB.

Reread AG-65 at `603452260a99e6f36aa8759e0b59933069f9e0f9`. The first candidate `175a0a97` exposed [cached temperature validation](ERRORS.md#err-206) and [scope navigation](ERRORS.md#err-207) failures. Check the original timestamp under the 075 live contract and restore the bilingual process monitoring link. Preserve the UI probes, write limits and deadlines.

These are development runs. Verify the final candidate and merged main separately. See [OI-068](OPEN_ITEMS.md#oi-068) for client and long-duration checks.

<a id="post-092"></a>

### 092 merge candidate and main recheck · 2026-12-26 UTC

[#102](https://github.com/zemeng5208/winstrata/pull/102) candidate `d8c01e0b25502b33b3d6b412e08496646cdd2bb5` and merged main `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` have the same parents `a35be39a663b76b67c394d9ff653d130cc2b7cb6` and `4e9fb7748b21cc52bebda25fec01fc9b768f7472` and tree `c18866a199e8cffa98c3f90ff14010dc4073ce05`. Read AG-65 at `44b164a40d2c2cbe2f526f36793a1202bb7397ac`.

**Merge candidate · 102/102** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51929597139) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51929799330) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51929821018) · [Concurrent readers](https://github.com/zemeng5208/winstrata/actions/runs/51929847238) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51929778652) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51929758951) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51929741099) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/51929719160) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51929688658) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51929669992) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/51929647121) · [Network privacy](https://github.com/zemeng5208/winstrata/actions/runs/51929666657). Windows passed 470 tests and Ubuntu passed 437. Three Windows machines verified 18 WebView2 launches, shutdowns, tray recovery and temporary profile cleanup. Browser release took 253–361 ms, median 289 ms.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51929647121/job/160555512891) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.119 | 23.438 | 0.390 | 9.746 | 0.452 | 0.561 | 356.775 | 358.289 | 173.897 | 151.497 | 1.259 | 0.000 | 6.746 | 1.113 |
| one | 60.127 | 25.469 | 0.424 | 10.590 | 0.561 | 0.624 | 360.123 | 361.075 | 177.041 | 181.743 | 28.131 | 0.000 | 5.714 | 1.116 |
| two | 60.132 | 23.641 | 0.393 | 9.829 | 0.499 | 0.546 | 361.246 | 362.336 | 178.333 | 167.395 | 15.161 | 0.000 | 6.947 | 1.114 |
| six | 60.164 | 22.141 | 0.368 | 9.200 | 0.483 | 0.545 | 361.322 | 361.935 | 178.135 | 158.178 | 6.200 | 0.000 | 6.242 | 1.114 |
| six2 | 60.144 | 22.328 | 0.371 | 9.281 | 0.499 | 0.546 | 362.380 | 363.688 | 179.383 | 157.235 | 6.200 | 0.000 | 5.693 | 1.114 |
| two2 | 60.137 | 23.719 | 0.394 | 9.860 | 0.484 | 0.577 | 363.407 | 364.470 | 180.883 | 167.705 | 15.161 | 0.000 | 5.804 | 1.115 |
| one2 | 60.170 | 25.188 | 0.419 | 10.465 | 0.530 | 0.608 | 363.081 | 364.261 | 180.169 | 181.742 | 28.130 | 3.154 | 9.196 | 1.115 |
| burst | 60.209 | 27.938 | 0.464 | 11.600 | 0.701 | 0.732 | 363.828 | 365.085 | 180.927 | 186.553 | 30.866 | 0.000 | 5.771 | 1.084 |
| paired | 60.182 | 27.703 | 0.460 | 11.508 | 0.623 | 0.685 | 365.881 | 367.243 | 182.827 | 194.189 | 39.788 | 0.000 | 5.804 | 1.085 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=578436 p95_us=759691 max_us=774738`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=39738 all_us=733251 verified 2750 actual memory points and reopened settings`

**Merged main · 102/102** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51932763079) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51932971089) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51932991029) · [Concurrent readers](https://github.com/zemeng5208/winstrata/actions/runs/51933015525) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51932949146) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51932928272) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51932908402) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/51932887013) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51932862988) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51932840531) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/51932819240) · [Network privacy](https://github.com/zemeng5208/winstrata/actions/runs/51932825660). Windows passed 470 tests and Ubuntu passed 437. Three Windows machines verified 18 WebView2 launches, shutdowns, tray recovery and temporary profile cleanup. Browser release took 273–376 ms, median 301 ms.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51932819240/job/160565485247) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.087 | 18.063 | 0.301 | 7.515 | 0.375 | 0.406 | 355.662 | 356.991 | 174.172 | 153.732 | 1.243 | 5.368 | 36.671 | 1.099 |
| one | 60.091 | 19.766 | 0.329 | 8.223 | 0.406 | 0.453 | 358.968 | 360.337 | 177.374 | 183.452 | 28.150 | 0.336 | 6.504 | 1.102 |
| two | 60.141 | 17.781 | 0.296 | 7.391 | 0.390 | 0.421 | 359.621 | 360.432 | 178.197 | 169.958 | 15.165 | 0.033 | 6.160 | 1.102 |
| six | 60.093 | 17.563 | 0.292 | 7.306 | 0.375 | 0.406 | 359.921 | 360.554 | 178.392 | 159.301 | 6.195 | 0.000 | 5.865 | 1.104 |
| six2 | 60.103 | 19.859 | 0.330 | 8.261 | 0.436 | 0.466 | 361.164 | 362.615 | 180.090 | 160.419 | 6.196 | 343.557 | 104.179 | 1.105 |
| two2 | 60.351 | 18.094 | 0.300 | 7.495 | 0.390 | 0.421 | 361.968 | 362.721 | 180.973 | 170.517 | 15.167 | 1.280 | 8.347 | 1.103 |
| one2 | 60.089 | 18.266 | 0.304 | 7.599 | 0.437 | 0.484 | 361.844 | 362.807 | 180.115 | 184.014 | 28.154 | 0.274 | 6.734 | 1.105 |
| burst | 60.095 | 19.516 | 0.325 | 8.119 | 0.406 | 0.484 | 362.714 | 363.688 | 180.895 | 188.827 | 30.928 | 0.000 | 6.320 | 1.105 |
| paired | 60.092 | 20.281 | 0.338 | 8.438 | 0.437 | 0.515 | 364.533 | 365.416 | 182.620 | 195.912 | 39.858 | 0.352 | 5.951 | 1.106 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=386987 p95_us=479246 max_us=483763`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=39435 all_us=714658 verified 2827 actual memory points and reopened settings`

Both runs checked Security, Dependency and plugin details on Windows and Linux in two languages, three themes, 14 widths and both sidebar states. They covered pause, withdrawal, auto-lock, unlock and individual exits with recovery. With all 25 plugins running, each comparison delivered 576 results from 208 batches. Both source sequences matched for all 48 pairs of cross-page requests. Paging triggered no additional samples. Previews wrote no Services or Startup state files.

[Error records](ERRORS.md#err-185) retain the original failures, fixes and retests. The individual cause of ERR-190 remains unknown. Client Windows, elevated SMART and sustained workloads remain in [OI-067](OPEN_ITEMS.md#oi-067).

<a id="pr-092"></a>

## 2026-12-26 · Plan 092 · Share services, drivers, startup items and tasks across Security and Dependency

Integrated the native, GUI and bilingual changes incrementally on [091 merged main](#post-091) `a35be39a663b76b67c394d9ff653d130cc2b7cb6`. Reread the handover, progress, all open items, errors, architecture, protocols, tests, acceptance and AG-65 revision `df9ca8a5b0381ebdb63a91a7a143351f186ef5df`. Builds and tests ran on GitHub-hosted machines.

Open Security status or Program dependencies from Activity or from Services and Startup plugin details. The [shared views](../architecture/PLUGINS.md#shared-persistence) reuse existing samplers, host registration, permission checks and shared components. Security filters, flags and pages 24 rows at a time without resampling. Dependency offers source selection. Intermediate groups cannot forward earlier measurements to later registrants. Pause, revocation, lock and exit invalidate affected data.

[Native development checks](https://github.com/zemeng5208/winstrata/actions/runs/51894071994) passed 290 tests on Linux and 317 on Windows after the first fix. [UI build](https://github.com/zemeng5208/winstrata/actions/runs/51897999400) passed 27/27 with eight matching file hashes. Real pages and privacy recovery passed [10/10](https://github.com/zemeng5208/winstrata/actions/runs/51895147044). Follow-up candidate checks passed Security Suite `f` [7/7](https://github.com/zemeng5208/winstrata/actions/runs/51914502773), exposed [ERR-189](modules/core.md#err-189) (`51914620280`), [ERR-195](modules/desktop.md#err-195) (`51915204930`) and the [ERR-186](modules/strata-apps.md#err-186) recurrence (`51916702782` `views_windows` `160514186264`, while `views_linux` `160514186478` passed). After rereading AG-65 at `efc3b0aa64302b9017665a5334030ef0bb6bd67f`, targeted retests passed: 4-worker Startup lookahead [4/4](https://github.com/zemeng5208/winstrata/actions/runs/51916681635), access-bound Network privacy with matching 8-file `dist` SHA-256 [2/2](https://github.com/zemeng5208/winstrata/actions/runs/51916446640), and Process cold-sample/checkpoint delivery fix [5/5](https://github.com/zemeng5208/winstrata/actions/runs/51922376031) (`views_linux` 297, `views_windows` 324, 3 × 4 Windows stress rounds + `plugin_activation` 324/324). See [ERR-185 through ERR-195](ERRORS.md#err-185). The table covers the independent performance job on development revision `a6dfec0e`. Final candidate, main and [OI-067](OPEN_ITEMS.md#oi-067) client acceptance remain open.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107416) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.102 | 21.141 | 0.352 | 8.794 | 0.406 | 0.421 | 356.275 | 357.511 | 174.180 | 152.614 | 1.284 | 0.643 | 23.491 | 1.135 |
| one | 60.150 | 22.141 | 0.368 | 9.202 | 0.452 | 0.512 | 359.808 | 361.165 | 177.570 | 184.011 | 28.158 | 334.936 | 97.293 | 1.110 |
| two | 60.099 | 21.063 | 0.350 | 8.762 | 0.406 | 0.483 | 360.696 | 361.697 | 178.657 | 168.839 | 15.208 | 0.147 | 6.980 | 1.141 |
| six | 60.100 | 19.359 | 0.322 | 8.053 | 0.390 | 0.406 | 361.080 | 362.615 | 178.975 | 159.301 | 6.163 | 0.213 | 6.263 | 1.076 |
| six2 | 61.202 | 21.109 | 0.345 | 8.623 | 0.406 | 0.468 | 362.054 | 363.114 | 180.273 | 162.096 | 6.199 | 9.395 | 13.464 | 1.108 |
| two2 | 60.102 | 20.266 | 0.337 | 8.430 | 0.421 | 0.452 | 363.124 | 364.298 | 181.641 | 168.871 | 15.208 | 0.583 | 7.277 | 1.140 |
| one2 | 63.015 | 21.922 | 0.348 | 8.697 | 0.484 | 0.624 | 362.631 | 363.811 | 180.517 | 191.281 | 28.194 | 0.033 | 6.218 | 1.141 |
| burst | 60.106 | 22.328 | 0.371 | 9.287 | 0.484 | 0.593 | 363.101 | 364.044 | 180.992 | 188.266 | 30.966 | 0.000 | 5.964 | 1.141 |
| paired | 60.116 | 23.328 | 0.388 | 9.701 | 0.499 | 0.515 | 364.731 | 365.707 | 182.570 | 195.912 | 39.897 | 3.154 | 10.318 | 1.142 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=382170 p95_us=516537 max_us=558282`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=44312 all_us=736364 verified 2797 actual memory points and reopened settings`

<a id="pr-091"></a>

## 2026-12-26 · Plan 091 · Shared disk, Pulse and storage preview

Develop `pr/091-shared-disk-view` ([#101](https://github.com/zemeng5208/winstrata/pull/101)) from merged 090 main `827a5b54d6ced8cf466211c4e6ab376ac5ab2799` ([#100](https://github.com/zemeng5208/winstrata/pull/100)). Reread handover, status, errors, open items, architecture, protocols, acceptance and AG-65 at `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`. Use GitHub-hosted runners exclusively for compilation, UI asset builds, tests and 25-plugin load checks.

Add [Disk preview](../architecture/PLUGINS.md#disk-preview) (`packages/ui/compose/disk-reading.tsx` and `disk-query.ts`) mounted on `/disks` and `/storage` using the shared shadcn-admin Card, Badge and Button primitives, all three themes and `providerStep` guidance. Register `strata.disk` and `strata.pulse` by PID on the existing 16-request, 3 s host queue via `disk-preview` ([PROTOCOLS.md](../architecture/PROTOCOLS.md#disk-preview)). `strata.disk` serves read-only `preview-v1` via host-only `invoke_raw` (`collect_volumes(false)` + `collect_physical_drives` on Windows; `collect_volumes()` + `collect_block_drives` on Linux reserve; skips `collect_processes()`, reuses SMART cooldown cache, `<= 940 B`, zero disk writes); Core `storage_policy::preview` reads threshold state without writing `storage-alerts.json`, consuming `decline.json` or exposing proposal IDs/filenames. Keep `/storage` free of automatic commands and `enable`/`grant` literals, and reject public `PluginHost::call("strata.disk", "disk.observe", "preview-v1")` with `invalid_input`. No new dependency, background thread, platform API or packaged doc. Update bilingual architecture, protocols, GUI sources, platform isolation record, roadmap (`000`–`091`, 92 entries in `.github/scripts/merge-policy.test.mjs`), requirements, acceptance, errors, open items and handover.

Initial `WinStrata CI` [51804225740](https://github.com/zemeng5208/winstrata/actions/runs/51804225740) exposed [ERR-183](modules/core.md#err-183) (`activity.rs` `disk` module collision); fixed in `b2ff5679` and passed `WinStrata CI` on `b2ff5679` ([51805364770](https://github.com/zemeng5208/winstrata/actions/runs/51805364770)), `be3acca5` ([51884087979](https://github.com/zemeng5208/winstrata/actions/runs/51884087979)) and `d73a7ddb` ([51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)). Hosted Linux + Windows UI builds ([51803474135](https://github.com/zemeng5208/winstrata/actions/runs/51803474135), [51883570866](https://github.com/zemeng5208/winstrata/actions/runs/51883570866), [51885893164](https://github.com/zemeng5208/winstrata/actions/runs/51885893164)) verified 23/23 UI tests and bit-for-bit identical SHA-256 across all eight `packages/ui/dist/*` files. Isolated Suite `i` runs ([51806421743](https://github.com/zemeng5208/winstrata/actions/runs/51806421743), [51884283476](https://github.com/zemeng5208/winstrata/actions/runs/51884283476), [51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380)) exposed [ERR-184](modules/desktop.md#err-184) (narrow-width CSS grid overflow, long Linux mount titles, Recharts initial-render warnings and `MotionEntrance` route-leave remount); after fixing all four, final 89-job candidate validation (`a..i`) runs against the rebuilt PR #101 candidate. Keep [OI-067](OPEN_ITEMS.md#oi-067) open.

### 091 · Development measurements

For 48 `disk-preview` requests per phase across all 25 running plugins, underlying `strata.disk` evaluations converged from 48 (width 1) to 24 (width 2) and 8 (width 6), with zero plugin writes (`self_written=0`) and zero `storage-alerts.json` mutations across 576 delivered requests (208 evaluations, 184 SMART cooldown cache hits). In forward and reverse phases, mean CPU averaged 0.373 logical cores at width 1 (`one`/`one2`) and 0.382 logical cores at width 6 (`six`/`six2`), with mean summed RSS 360.366 and 361.070 MB respectively. Grouping reduces duplicate disk evaluations; it does not establish lower whole-machine load or physical SSD wear.

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51806421743/job/160161171233) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB (45 tracked processes, Rescue unprivileged, 9 × 60 s phases).

| Phase | Readers | Evaluations | Requests | SMART queries | Cache hits | Self write B | Median us | P95 us | Max us |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 4 | 44 | 0 | 6631 | 8764 | 9832 |
| two | 2 | 24 | 48 | 7 | 65 | 0 | 7981 | 12191 | 12524 |
| six | 6 | 8 | 48 | 10 | 70 | 0 | 12419 | 15652 | 15652 |
| six2 | 6 | 8 | 48 | 13 | 75 | 0 | 12914 | 21073 | 21073 |
| two2 | 2 | 24 | 48 | 16 | 96 | 0 | 7556 | 8910 | 11466 |
| one2 | 1 | 48 | 48 | 20 | 140 | 0 | 6178 | 9468 | 9792 |
| burst | 6 | 48 | 288 | 24 | 184 | 0 | 12399 | 20158 | 31847 |

Decimal MB (10⁶ bytes) throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.500 | 0.392 | 9.792 | 0.453 | 0.469 | 358.337 | 359.506 | 175.277 | 150.937 | 1.250 | 0.688 | 7.762 | 1.135 |
| one | 60.000 | 23.484 | 0.391 | 9.785 | 0.469 | 0.523 | 359.531 | 360.071 | 174.820 | 151.831 | 1.327 | 0.205 | 6.427 | 1.106 |
| two | 60.000 | 23.016 | 0.384 | 9.590 | 0.469 | 0.500 | 360.331 | 360.731 | 176.000 | 151.170 | 1.288 | 0.033 | 6.210 | 1.105 |
| six | 60.000 | 22.844 | 0.381 | 9.518 | 0.500 | 0.516 | 360.624 | 361.247 | 176.185 | 151.660 | 1.266 | 3.568 | 11.899 | 1.108 |
| six2 | 60.000 | 22.938 | 0.382 | 9.557 | 0.453 | 0.469 | 361.516 | 362.500 | 177.565 | 151.660 | 1.300 | 3.286 | 8.020 | 1.138 |
| two2 | 60.000 | 22.688 | 0.378 | 9.453 | 0.469 | 0.563 | 362.329 | 362.742 | 178.759 | 151.730 | 1.290 | 0.078 | 6.185 | 1.138 |
| one2 | 60.000 | 21.328 | 0.355 | 8.887 | 0.469 | 0.469 | 361.201 | 361.595 | 176.746 | 151.833 | 1.328 | 0.033 | 6.095 | 1.107 |
| burst | 60.000 | 21.844 | 0.364 | 9.102 | 0.469 | 0.531 | 361.400 | 361.939 | 177.190 | 153.042 | 1.329 | 0.033 | 6.156 | 1.107 |
| frame | 60.000 | 21.875 | 0.365 | 9.115 | 0.438 | 0.484 | 361.695 | 362.185 | 177.325 | 151.557 | 1.297 | 3.154 | 10.036 | 1.107 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=804 p95_us=1114 max_us=1209`

`U04_PROVEN 208 identified disk-preview pulse frames match reopened memory readings, 208 underlying disk evaluations across 576 delivered requests, zero disk writes`

`U04_MATCHED 48 real frames match reopened memory points exactly once`

`U04_DRAIN pulse_us=43406 all_us=730278 verified 2812 actual memory points and reopened settings`

<a id="review-092"></a>

### 092 second candidate review

Reread AG-65 at `44b164a40d2c2cbe2f526f36793a1202bb7397ac`. Both parents and the tree of candidate `306d011b146818c4b365373a0e3a4a1bf28d0a8e` matched [#102](https://github.com/zemeng5208/winstrata/pull/102). Verified every job log. All 48 pairs agreed across Security and Dependency. Paging added no samples over 784 page reads. Reopening confirmed 2,800 measured memory points. Four-worker cold directory order, process serialization and cleanup regressions passed. Review corrected the process buffer and Startup lookahead descriptions. The next candidate and main require their own verification.

**Merge candidate · 100/100** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51923324141) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51923773946) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51923758770) · [Concurrent readers](https://github.com/zemeng5208/winstrata/actions/runs/51923742455) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51923725568) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51923710062) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51923694714) · [Apps](https://github.com/zemeng5208/winstrata/actions/runs/51923679292) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51923663305) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51923646650) · [Services and Startup](https://github.com/zemeng5208/winstrata/actions/runs/51923627858). Windows passed 470 tests and Ubuntu passed 437. Three Windows machines verified 18 WebView2 launches, shutdowns, tray recovery and temporary profile cleanup. Browser release took 246–1891 ms, median 304 ms.

[25-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51923627858/job/160536495739) · Windows Server 2022 · 4 logical processors, 17174.36 MB. Nine phases with 60 full intervals each. At least 66 checks per phase confirmed 25 running plugins, tracking 45 processes. Memory and I/O are decimal MB. Logical I/O includes IPC. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.118 | 21.969 | 0.365 | 9.136 | 0.437 | 0.468 | 357.522 | 358.826 | 174.185 | 152.055 | 1.284 | 0.328 | 32.104 | 1.135 |
| one | 60.125 | 25.234 | 0.420 | 10.492 | 0.546 | 0.608 | 360.769 | 362.308 | 177.259 | 182.227 | 28.157 | 0.000 | 6.341 | 1.140 |
| two | 60.131 | 23.281 | 0.387 | 9.679 | 0.483 | 0.546 | 361.538 | 362.963 | 178.087 | 167.704 | 15.189 | 0.000 | 6.001 | 1.139 |
| six | 60.131 | 23.094 | 0.384 | 9.601 | 0.452 | 0.499 | 361.715 | 362.504 | 178.147 | 157.618 | 6.229 | 9.764 | 12.309 | 1.140 |
| six2 | 60.127 | 22.641 | 0.377 | 9.414 | 0.468 | 0.515 | 362.731 | 363.782 | 179.604 | 157.619 | 6.229 | 0.234 | 8.518 | 1.140 |
| two2 | 60.129 | 24.188 | 0.402 | 10.056 | 0.546 | 0.562 | 363.652 | 365.257 | 180.930 | 167.706 | 15.155 | 0.078 | 5.845 | 1.109 |
| one2 | 60.126 | 24.516 | 0.408 | 10.193 | 0.561 | 0.608 | 363.373 | 364.663 | 180.294 | 181.743 | 28.125 | 0.000 | 5.874 | 1.110 |
| burst | 60.154 | 27.344 | 0.455 | 11.364 | 0.623 | 0.670 | 364.614 | 365.597 | 181.262 | 187.114 | 30.899 | 3.154 | 7.762 | 1.112 |
| paired | 60.144 | 27.547 | 0.458 | 11.450 | 0.593 | 0.654 | 366.378 | 367.743 | 183.252 | 193.631 | 39.819 | 0.008 | 7.221 | 1.112 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=459317 p95_us=658877 max_us=668843`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=36248 all_us=905638 verified 2800 actual memory points and reopened settings`

<a id="post-091"></a>

### Plan 091 verification after merge · 2026-12-26 UTC

In [#101](https://github.com/zemeng5208/winstrata/pull/101), candidate `36be83134961475de06f7a18b2923a4c7cd0677f` and merged main `a35be39a663b76b67c394d9ff653d130cc2b7cb6` share parents `827a5b54d6ced8cf466211c4e6ab376ac5ab2799` and `94dd55577b5df8a426f0cff17eeedea4af3eefa0` and tree `fc2778a47573af932eacf05f2fffbbb4d100393b`.

**Merge candidate · 89/89** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51888662954) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51889062070) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51889075601) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51889092649) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51889007109) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51888966657) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51888931088) · [Programs](https://github.com/zemeng5208/winstrata/actions/runs/51888907688) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51888882454) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51888860445). Windows passed 451 tests and Ubuntu passed 418. All 18 windows across three hosts released WebView2 on exit. Waits ranged from 256 to 432 ms with a median of 287 ms.

**Merged main · 89/89** [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51892598687) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/51893235097) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51893291630) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51893284652) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51892887922) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51892870397) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51892840057) · [Programs](https://github.com/zemeng5208/winstrata/actions/runs/51892813910) · [Resource preview](https://github.com/zemeng5208/winstrata/actions/runs/51892795050) · [Disk and Storage](https://github.com/zemeng5208/winstrata/actions/runs/51892772777). Windows passed 451 tests and Ubuntu passed 418. All 18 windows across three hosts released WebView2 on exit. Waits ranged from 255 to 681 ms with a median of 285 ms.

Both targets verified the Disk and Storage pages in two languages and three themes, narrow layouts with long mount names, pause, deselection, automatic lock and provider exit on both revisions. The 576 preview requests used 208 disk evaluations. The preview wrote 0 B. A separate comparison matched 48 real Pulse frames exactly once each after reopening. Client Windows, elevated SMART and sustained load coverage remain open.

ERR-147 · [Candidate launch](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160425999377) did not observe the controller callback within 10 seconds. The [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160431619757) passed 6/6. ERR-186 · [Initial main job](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160439475993) returned unavailable on the first Apps read. Its [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160444565249) passed. An [isolated trace](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884341) reproduced the timeout. Plan 092 tracks the fix and verification. The initial failures and original deadlines are preserved.

#### Disk and Storage on merged main

[25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51892772777/job/160437832152) · Windows Server 2022 · 4 logical processors and 17174.36 MB of RAM. All 25 plugins ran in 66 checks per 60-second phase across nine phases, with 45 processes tracked. Memory and I/O use decimal MB. Process counters include pipes. VM disk counters include other workloads. Physical SSD wear is unknown.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.016 | 0.384 | 9.590 | 0.469 | 0.547 | 357.880 | 359.203 | 176.296 | 151.496 | 1.288 | 243.068 | 8.971 | 1.139 |
| one | 60.000 | 22.063 | 0.368 | 9.193 | 0.469 | 0.516 | 359.260 | 359.895 | 176.014 | 151.831 | 1.329 | 14.370 | 32.937 | 1.108 |
| two | 60.000 | 22.938 | 0.382 | 9.557 | 0.453 | 0.500 | 360.110 | 360.583 | 177.008 | 151.729 | 1.290 | 8.814 | 13.153 | 1.107 |
| six | 60.000 | 22.547 | 0.376 | 9.395 | 0.438 | 0.516 | 360.136 | 360.690 | 176.953 | 151.661 | 1.358 | 0.488 | 7.526 | 1.140 |
| six2 | 60.000 | 22.578 | 0.376 | 9.408 | 0.469 | 0.484 | 361.262 | 362.353 | 178.659 | 151.724 | 1.300 | 0.283 | 6.447 | 1.138 |
| two2 | 60.000 | 21.688 | 0.361 | 9.036 | 0.469 | 0.500 | 361.909 | 362.443 | 179.513 | 151.730 | 1.326 | 0.000 | 5.902 | 1.138 |
| one2 | 60.000 | 21.672 | 0.361 | 9.030 | 0.453 | 0.484 | 360.908 | 361.558 | 177.643 | 151.833 | 1.327 | 0.066 | 6.140 | 1.106 |
| burst | 60.000 | 23.313 | 0.389 | 9.714 | 0.500 | 0.547 | 361.148 | 361.624 | 178.314 | 151.924 | 1.329 | 0.041 | 7.553 | 1.107 |
| frame | 60.000 | 22.656 | 0.378 | 9.440 | 0.484 | 0.516 | 361.345 | 361.828 | 178.549 | 151.557 | 1.298 | 0.090 | 6.955 | 1.107 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=774 p95_us=1012 max_us=1124`

`U04_PROVEN 208 identified disk-preview pulse frames match reopened memory readings, 208 underlying disk evaluations across 576 delivered requests, zero disk writes`

`U04_MATCHED 48 real frames match reopened memory points exactly once`

`U04_DRAIN pulse_us=40095 all_us=872075 verified 2815 actual memory points and reopened settings`

<a id="pr-090"></a>

## 2026-12-25 · Plan 090 · Shared resource preview across Pulse, Health and Budget

Develop `pr/090-shared-resource-view` from merged 089 main `046ade268ed0e20d9bcc750be54399de4e708449` ([#99](https://github.com/zemeng5208/winstrata/pull/99)). Reread handover, status, errors, all tracked open items, architecture, protocols, acceptance and AG-65 at `233d98b602073caa1634fc4d18456d9bac1750c5`. Use GitHub-hosted runners for compilation, testing and load.

Add [Resource preview](../architecture/PLUGINS.md#resource-preview) to the official Telemetry page (`packages/ui/compose/resource-reading.tsx`) using the shared shadcn-admin card, badge and button components, theme resources and `providerStep` guidance. Register Pulse, Health and Budget by PID on the existing 16-request, 3 s host queue via `resource-preview` ([PROTOCOLS.md](../architecture/PROTOCOLS.md#resource-preview)). Read the latest published Pulse frame, attached host counters, host CPU and RSS once per matching pending group. `strata.health` `preview-v1/` reports measured, cached and unavailable sensor counts without appending private reports; `strata.budget` `preview-v1/` evaluates a cloned regulator without mutating throttling state or consuming loss counters. Keep sample time distinct from diagnostic check time, keep cached temperatures out of measured counts, invalidate the preview CPU baseline on authorization change, pause or exit, and preserve existing independent diagnostic actions. No new dependency, background sampler, privilege, storage format or historical measurement. Update bilingual architecture, protocols, GUI sources, platform isolation record, requirements, roadmap (`000`–`090`, 91 entries in `.github/scripts/merge-policy.test.mjs`), acceptance, errors, open items and handover.

Initial native check [51791176870](https://github.com/zemeng5208/winstrata/actions/runs/51791176870) exposed [ERR-181](modules/desktop.md#err-181) (test skipped desktop activation); corrected run [51791774962](https://github.com/zemeng5208/winstrata/actions/runs/51791774962) passed 264 Windows and 249 Ubuntu tests. Concurrency and revocation run [51793100774](https://github.com/zemeng5208/winstrata/actions/runs/51793100774) exposed [ERR-182](modules/desktop.md#err-182) (encryption enabled after baseline creation); corrected run [51793510167](https://github.com/zemeng5208/winstrata/actions/runs/51793510167) passed 265 Windows and 250 Ubuntu tests covering the 16-request cap, cancellation, shared delivery, late readers, cross-host denial, per-provider pause/resume, scope change, deselection, lock and release. [UI build](https://github.com/zemeng5208/winstrata/actions/runs/51792615570) passed 21 tests and verified eight artifact hashes. [Real desktop flows](https://github.com/zemeng5208/winstrata/actions/runs/51792809390) (2/2) and [privacy and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51792836787) (6/6) passed 8/8 across English and Chinese, three themes, 14 widths, both sidebar states, auto-lock with refresh off, and separate exits of Pulse, Health and Budget. Keep [OI-067](OPEN_ITEMS.md#oi-067) open.

### 090 · Development measurements

For 48 resource preview requests per phase, host preview evaluations dropped from 48 (width 1) to 24 (width 2) and 8 (width 6). In forward and reverse runs, mean CPU averaged 0.369 logical cores at width 1 (`one`/`one2`) and 0.365 logical cores at width 6 (`six`/`six2`), with mean summed RSS 359.097 and 359.587 MB respectively. Grouping reduces duplicate preview evaluations; it does not establish lower whole-machine load or SSD wear.

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51793542926/job/160120219333) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

Nine 60 s phases checked all 25 running plugins with 45 tracked processes and Rescue unprivileged. Groups of 1, 2 and 6 delivered 48 previews per phase forward and reverse, followed by a 288-request `burst` (48 × 6) and a `frame` phase. Reopening the workspace verified every identified preview frame against persisted memory measurements (one point per metric per timestamp, unchanged reports).

| Phase | Readers | Evaluations | Requests | Median us | P95 us | Max us |
|---|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 4457 | 6815 | 6937 |
| two | 2 | 24 | 48 | 6437 | 8913 | 9653 |
| six | 6 | 8 | 48 | 12685 | 19648 | 19648 |
| six2 | 6 | 8 | 48 | 12679 | 20748 | 20748 |
| two2 | 2 | 24 | 48 | 6073 | 9693 | 9857 |
| one2 | 1 | 48 | 48 | 4246 | 6765 | 7346 |
| burst | 6 | 48 | 288 | 12807 | 20955 | 21255 |

Decimal MB (10⁶ bytes) throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.734 | 0.379 | 9.473 | 0.453 | 0.484 | 357.709 | 359.231 | 175.010 | 150.938 | 1.260 | 0.000 | 6.586 | 1.113 |
| one | 60.000 | 22.016 | 0.367 | 9.173 | 0.453 | 0.484 | 358.077 | 358.732 | 174.575 | 151.875 | 1.364 | 0.033 | 5.767 | 1.114 |
| two | 60.000 | 22.625 | 0.377 | 9.427 | 0.484 | 0.500 | 358.858 | 359.477 | 175.550 | 151.196 | 1.312 | 0.000 | 5.902 | 1.114 |
| six | 60.015 | 21.828 | 0.364 | 9.093 | 0.469 | 0.531 | 359.137 | 359.899 | 175.845 | 151.116 | 1.242 | 0.000 | 5.644 | 1.082 |
| six2 | 60.000 | 22.000 | 0.367 | 9.167 | 0.500 | 0.554 | 360.037 | 361.165 | 177.143 | 151.675 | 1.241 | 0.000 | 7.111 | 1.082 |
| two2 | 60.000 | 21.766 | 0.363 | 9.069 | 0.469 | 0.547 | 361.134 | 361.640 | 178.590 | 151.755 | 1.310 | 0.000 | 9.200 | 1.112 |
| one2 | 60.000 | 22.234 | 0.371 | 9.264 | 0.484 | 0.570 | 360.117 | 360.800 | 176.805 | 151.316 | 1.364 | 0.033 | 6.189 | 1.114 |
| burst | 60.000 | 23.312 | 0.389 | 9.714 | 0.531 | 0.538 | 360.504 | 361.071 | 177.379 | 152.002 | 1.364 | 0.000 | 5.984 | 1.114 |
| frame | 60.000 | 22.516 | 0.375 | 9.382 | 0.484 | 0.578 | 360.731 | 361.464 | 177.682 | 150.439 | 1.305 | 3.723 | 10.397 | 1.115 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=770 p95_us=1093 max_us=1128`

`U04_PROVEN 208 identified preview frames match reopened memory readings, one point per metric per timestamp, unchanged reports`

`U04_DRAIN pulse_us=30114 all_us=946255 verified 2768 actual memory points and reopened settings`

<a id="post-090"></a>

### 090 candidate and merged main · 2026-12-25 UTC

Reviewed all 54 files in [#100](https://github.com/zemeng5208/winstrata/pull/100) and merged normally under protected policy (`Approve gate policy at 2536bd912a75b7caefd9614f981271716766ffda`, policy run [51800719115](https://github.com/zemeng5208/winstrata/actions/runs/51800719115)). Candidate `c9b761451432eff6d59384b285f2491e56876dd1` and merged main `827a5b54d6ced8cf466211c4e6ab376ac5ab2799` share both parents (`046ade268ed0e20d9bcc750be54399de4e708449`, `2536bd912a75b7caefd9614f981271716766ffda`) and tree `c2677e2bf70dc384572c891f96caab6c709a30e0`.

- **Candidate · 80/80**: [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51797235509) · [Artifacts & history](https://github.com/zemeng5208/winstrata/actions/runs/51797618507) · [Native & GUI](https://github.com/zemeng5208/winstrata/actions/runs/51797634567) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51797648777) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51797602810) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51797582412) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51797546203) · [Program views](https://github.com/zemeng5208/winstrata/actions/runs/51797518884) · [Resource preview & 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51797491190). Windows passed 441 tests and Ubuntu passed 408. All 18 window exits passed (browser wait 248.3–347.5 ms, median 283.5 ms). Suite `h` verified 48→24→8 convergence, 208 preview frames matched reopened memory points, and `U04_DRAIN` verified 2843 actual memory points.
- **Merged main · 80/80**: [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51801116282) · [Artifacts & history](https://github.com/zemeng5208/winstrata/actions/runs/51803080730) · [Native & GUI](https://github.com/zemeng5208/winstrata/actions/runs/51803095724) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51803113789) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51803062702) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51803033927) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51802986371) · [Program views](https://github.com/zemeng5208/winstrata/actions/runs/51802959401) · [Resource preview & 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51802932431). Windows passed 441 tests and Ubuntu passed 408. First launch of `official_gui_windows (3)` ([job 160150617575](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160150617575)) reproduced [ERR-147](modules/desktop.md#err-147) (10 s cold attachment timeout; launches #2–#6 on the same host passed); same-commit `--failed` rerun ([job 160154183687](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160154183687)) passed 6/6 with unchanged deadlines (18/18 exits, browser wait 253.5–355.3 ms, median 283.9 ms). [Suite `h` 25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51802932431/job/160150105267) passed all 9 phases (48→24→8, burst 288, mean 0.350–0.380 cores, RSS 357.1–360.3 MB, `U04_FRAMES` median 785 us, 208 preview frames matched, `U04_DRAIN` 2806 points); [Suite `g` 25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51802959401/job/160150191299) passed (`U04_FRAMES` median 793 us, `U04_DRAIN` 3119 points).

<a id="pr-089"></a>

## 2026-12-25 · Plan 089 · Program lists and Activity share a Process sample

Resume saved work from `3b45ae73` and `c4f82576` on `pr/089-shared-program-sample`. Preserve 088 shutdown, service and fixture repairs and the old stash. Reread handover, status, errors, all 84 tracked entries, architecture, protocols, acceptance and AG-65 at `2369b6fdd1f5c8cdb4644ceedc2c01658e383540`. Use GitHub-hosted machines for compilation and testing.

[088 main](#post-088) `120146bf` matched the candidate tree. Advanced by fast-forward and rechecked native, end-to-end and open items. Preserve protected ordering under the upgrade delegation.

Open [Program dependencies](../architecture/DEPENDENCY.md#program-details) from Activity or plugin details. The ordinary list and manual selection need only Process and Dependency. Enable Apps from the prompt and choose **Show sizes and PIDs**. Match file size, allocation and PIDs by full path. Select, inspect, filter and clear. Provider changes, hiding and locking remove private data. Losing only Apps preserves the still-authorized ordinary list and graph.

Reuse the 081 and 086 registry, Process sampling, Apps file checks and existing controls. Details use two slots. Reject both when 15 are occupied. Seal the two groups, transfer the raw frame once and check permission generations, sequence, time and request count. Keep the 16-reader and 3 s limits. No new dependency, privilege, background task, storage or historical measurement. Platform readers, plugin protocols, external SDK and packaging policy are unchanged. Update architecture, interfaces, GUI sources, isolation record, requirements, plan, acceptance and handover. Plan order tests require 90 entries from 000 to 089 with no change in gate rules.

[Earlier native checks](https://github.com/zemeng5208/winstrata/actions/runs/51577452256) passed 227 on Windows and 209 on Ubuntu. [With the 088 fixtures](https://github.com/zemeng5208/winstrata/actions/runs/51787347447) Windows passed 228 and Ubuntu 209. Covered both orders, an excluded same-named program, revoke and reselect, full queues, late requests and instance mismatch. [UI build](https://github.com/zemeng5208/winstrata/actions/runs/51577964378) recorded 20 tests and eight artifact hashes. [Real desktops](https://github.com/zemeng5208/winstrata/actions/runs/51787327140) verified an independent list and graph, then four registrations with the same time and sequence, 21 on Windows and 19 on Ubuntu. Both checked English and Chinese, three themes, 14 widths and both sidebar states. [Six privacy cases](https://github.com/zemeng5208/winstrata/actions/runs/51578956536) covered lock with auto-refresh off, unlock, individual exits, recovery and cleanup on both systems. Keep [OI-067](OPEN_ITEMS.md#oi-067) open.

### 089 · Development measurements

For 48 deliveries the Process observation count fell from 48 to 8. The forward and reverse phases averaged 0.302 logical cores in both cases with 359.375 and 359.701 MB RSS respectively. This shows fewer duplicate samples. It cannot establish lower whole-machine load or SSD wear.

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51578469851/job/159414281239) · AMD EPYC 9V74 80-Core Processor · 4 logical processors, 17174.36 MB.

Each of ten 60 s phases checked all 25 running plugins in 66 rounds including warm-up and shutdown. Tracked 45 processes. Rescue stayed unprivileged. Use groups of one, two and six to deliver 24 lists and 24 Apps projections per phase. Run the phases again in reverse. Alternate which view is delivered first. Check a single Process sequence and timestamp per group, paths, file sizes and projection boundaries. Each Apps result must include the four expected processes and exclude the identically named fifth. Burst uses six individual registrations. Pick uses three paired requests. Both cover 48 groups. Pulse runs last. Batch times span concurrent registration through delivery before assertions. For eight groups p95 equals the maximum.

| Phase | Readers | Observations | Deliveries | Lists | Apps views | Group median ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 24 | 24 | 424.58 | 603.21 | 618.04 |
| two | 2 | 24 | 48 | 24 | 24 | 412.75 | 597.04 | 599.63 |
| six | 6 | 8 | 48 | 24 | 24 | 384.75 | 589.64 | 589.64 |
| six2 | 6 | 8 | 48 | 24 | 24 | 492.48 | 646.71 | 646.71 |
| two2 | 2 | 24 | 48 | 24 | 24 | 529.61 | 748.91 | 751.21 |
| one2 | 1 | 48 | 48 | 24 | 24 | 397.60 | 583.44 | 591.04 |
| burst | 6 | 48 | 288 | 144 | 144 | 481.20 | 706.36 | 747.37 |
| pick | 6 | 48 | 288 | 144 | 144 | 691.28 | 754.92 | 788.38 |

Decimal MB throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 17.391 | 0.290 | 7.246 | 0.359 | 0.391 | 357.814 | 359.133 | 175.826 | 153.174 | 1.290 | 0.000 | 6.676 | 1.140 |
| one | 60.000 | 18.391 | 0.307 | 7.663 | 0.391 | 0.438 | 358.497 | 359.014 | 175.484 | 153.675 | 1.345 | 3.154 | 10.036 | 1.109 |
| two | 60.000 | 18.297 | 0.305 | 7.624 | 0.391 | 0.446 | 358.906 | 359.412 | 175.838 | 153.704 | 1.306 | 0.123 | 6.595 | 1.110 |
| six | 60.000 | 18.016 | 0.300 | 7.507 | 0.391 | 0.500 | 359.201 | 359.825 | 176.460 | 153.442 | 1.271 | 0.004 | 6.042 | 1.109 |
| six2 | 60.000 | 18.172 | 0.303 | 7.572 | 0.375 | 0.406 | 360.201 | 361.267 | 177.683 | 154.001 | 1.271 | 0.000 | 6.050 | 1.109 |
| two2 | 60.000 | 17.969 | 0.299 | 7.487 | 0.391 | 0.445 | 360.989 | 361.447 | 178.724 | 153.704 | 1.340 | 0.000 | 6.066 | 1.140 |
| one2 | 60.000 | 17.813 | 0.297 | 7.422 | 0.391 | 0.438 | 360.254 | 360.907 | 177.305 | 153.675 | 1.345 | 0.201 | 7.451 | 1.109 |
| burst | 60.000 | 18.547 | 0.309 | 7.728 | 0.406 | 0.453 | 360.727 | 361.173 | 177.814 | 155.339 | 1.356 | 0.000 | 7.066 | 1.110 |
| pick | 60.000 | 18.547 | 0.309 | 7.728 | 0.406 | 0.453 | 360.761 | 361.488 | 178.074 | 156.426 | 1.391 | 0.000 | 6.119 | 1.141 |
| frame | 60.000 | 17.797 | 0.297 | 7.415 | 0.391 | 0.422 | 361.728 | 362.226 | 179.626 | 153.793 | 1.299 | 0.000 | 6.603 | 1.109 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=667 p95_us=836 max_us=889`

`U04_DRAIN pulse_us=43489 all_us=1101778 verified 3129 actual memory points and reopened settings`

<a id="post-089"></a>

### 089 candidate and merged main · 2026-12-25 UTC

Reviewed all 52 files in [#99](https://github.com/zemeng5208/winstrata/pull/99) and merged normally under AG-24 delegation after protected policy checks passed. Candidate `d7c1ddfdeeec313a389369f3569380fe3dbd0b0f` and merged main `046ade268ed0e20d9bcc750be54399de4e708449` share both parents (`120146bfcb934821e74bdeaa20b4aeefc18ab03c`, `233d98b602073caa1634fc4d18456d9bac1750c5`) and tree `57e4d2adcd4dc0825df026786b4e1fd756900178`.

- **Candidate · 71/71**: [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51790567919) · [Artifacts & history](https://github.com/zemeng5208/winstrata/actions/runs/51790759372) · [Native & GUI](https://github.com/zemeng5208/winstrata/actions/runs/51790788050) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51790815195) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51790734202) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51790696978) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51790668062) · [Program views & 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51790638821). Windows passed 436 tests and Ubuntu passed 403. All 18 window exits passed (first attachments 4.688, 5.590, 4.630 s; browser wait 257–333 ms, median 271 ms). [25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51790638821/job/160110948935) (AMD EPYC 9V74, 4 CPUs, 17174.36 MB, 45 processes): `one`/`one2` mean 0.279/0.300 cores, RSS 359.407/361.099 MB; `six`/`six2` mean 0.307/0.275 cores, RSS 360.143/361.173 MB; `U04_DRAIN` verified 3141 actual memory points.
- **Merged main · 71/71**: [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51793504393) · [Artifacts & history](https://github.com/zemeng5208/winstrata/actions/runs/51793670641) · [Native & GUI](https://github.com/zemeng5208/winstrata/actions/runs/51793698343) · [Readers](https://github.com/zemeng5208/winstrata/actions/runs/51793721552) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51793644782) · [Dependency](https://github.com/zemeng5208/winstrata/actions/runs/51793618636) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51793593518) · [Program views & 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51793564263). Windows passed 436 tests and Ubuntu passed 403. All 18 window exits passed (first attachments 5.286, 5.140, 5.290 s; browser wait 251–576 ms, median 307 ms). [25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51793564263/job/160120287882) (AMD EPYC 7763, 4 CPUs, 17174.36 MB, 45 processes): `regular` 0.386 cores / 358.087 MB RSS; `one`/`one2` 0.365/0.373 cores, RSS 358.667/360.844 MB, logical read/write 151.998/1.383 and 151.441/1.348 MB, VM disk read/write 0.111/7.045 and 0.033/6.406 MB; `six`/`six2` 0.352/0.365 cores, RSS 359.415/360.873 MB, logical read/write 151.765/1.275 and 151.206/1.274 MB, VM disk read/write 0.000/6.103 and 3.154/10.302 MB; `U04_DRAIN` verified 3106 actual memory points.

<a id="pr-088"></a>

## 2026-12-24 · Plan 088 · WebView2 cleanup at exit

Address [ERR-174](modules/desktop.md#err-174) first on `pr/088-webview-profile-exit` from `8b15ab5c` after [#97](https://github.com/zemeng5208/winstrata/pull/97). Reread AG-65 at `5245aa303c5aa96fcdf1b43f91502caf20ef7f4f`, handover, progress, standards, architecture, acceptance and all 84 entries. Block later merges. Keep the unpublished shared program work separate until the repair passes on main. Use GitHub-hosted machines for builds and tests.

[Microsoft header check](https://github.com/zemeng5208/winstrata/actions/runs/51580176409/job/159420028953) read version 1.0.2903.40 from NuGet in an isolated job. The SHA-256 of `WebView2.h` was `8d298691104964129bd6bd8fc3119608607d794135752dc02217f72f7bddedb1`. Verified browser process ID slot 37 and UINT32 output plus controller close and view slots 24 and 25. Reuse existing Windows dependencies and test the real tray, restore and full exit controls.

The [original cleanup order](https://github.com/zemeng5208/winstrata/actions/runs/51580176409) recorded busy files on all 18 exits. First repair 35/36 under [ERR-174](modules/desktop.md#err-174). Track the Ubuntu font download and cancelled lock job under [ERR-175](modules/desktop.md#err-175).

Keep the STA responsive until the current browser exits. Waiting and retries share 2,275 ms. Request synchronization only. No lookup by process name, termination or old profile scans. Keep the 10 s limits for attachment and first authenticated read, plus the directory assertion on exit. The second version encountered [ERR-147](modules/desktop.md#err-147) on first launch. All 36 passed after the [Original job retest](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345). [Four additional hosts](https://github.com/zemeng5208/winstrata/actions/runs/51582242569) passed 96/96 with median 282 ms, p95 385 ms and max 437 ms browser wait. [Final verification](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) at `2533bc12` added a message queue assertion and passed 12/12 on each of three hosts. Verified real UI, resize, tray hide and restore, full exit and reopen. No new UI, dependencies or delivery resources. Repeat all-plugin, cross-target build and isolation checks.

The [first candidate](https://github.com/zemeng5208/winstrata/pull/98) `987f0a71` passed Windows, Ubuntu and aggregate CI. Supplemental checks found [ERR-176](modules/core.md#err-176) and [ERR-177](modules/strata-apps.md#err-177). Keep the draft blocked while investigating with the original requirements.

The first candidate passed 60/62. [First candidate shutdown checks](https://github.com/zemeng5208/winstrata/actions/runs/51584104234) ran six times on each of three hosts. First attachments took 6.402, 5.741 and 5.894 s. Browser release took 267–341 ms over 18 exits, median 284 ms. One concurrent graph returned unavailable. The rerun counted five readers in the preceding list under [ERR-176](modules/core.md#err-176) and [ERR-180](modules/desktop.md#err-180). Rechecked the [diagnostic button](modules/desktop.md#err-178). Preserve all failures. Reread AG-65 `d7027d8cae9cd5dcf6c123d21acd19949be0110a`, platform reads, fixtures, permissions and both builds.

[ERR-177](modules/strata-apps.md#err-177) passed 120 targeted and 44 full module checks. For [ERR-179](modules/strata-services.md#err-179), use kernel growth rules and a single bounded configuration read per service. No new dependencies or privileges. [Native checks](https://github.com/zemeng5208/winstrata/actions/runs/51587707370) including the exit fix passed 54 tests per Windows host on three machines and 47 on Ubuntu. Open dependencies from Plugins and Processes & Activity, verify same-name exclusions, filters, revocation and recovery. [Corrected script](https://github.com/zemeng5208/winstrata/actions/runs/51587410695) and [After the SCM fix](https://github.com/zemeng5208/winstrata/actions/runs/51587935871) each covered four hosts, two languages, three themes, 14 widths and both sidebar states. See [Additional repeated lookup](https://github.com/zemeng5208/winstrata/actions/runs/51588317448) for 21 more groups.

First candidate [All-plugin comparison](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159432630561) used Windows Server 2022, AMD EPYC 7763, 4 logical processors and 17,174.36 MB. Each 60 s phase tracked 45 processes and checked all 25 plugins 66 times. First shared phase averaged 0.437 CPU cores, 360.478 MB RSS, 151.977 / 1.613 MB process logical reads and writes including pipes and 1.077 / 32.776 MB whole-VM disk reads and writes. Disk counters include other activity. SSD wear unknown. Two alternating phases gave medians of 388 ms direct and 253 ms shared. Retain the comparison and repeat on the changed version.

<a id="post-088"></a>

### 088 revised candidate and merged main · 2026-12-25 UTC

Reviewed all 36 files and conversations on [#98](https://github.com/zemeng5208/winstrata/pull/98). Under the AG-24 delegation, recorded [head confirmation](https://github.com/zemeng5208/winstrata/pull/98#issuecomment-8066809708) and merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/51788282739) and all protected checks passed. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/51788352422) passed. Candidate `2e440d62b1d88175f454aaa446148132d8a2a97b` and main `120146bfcb934821e74bdeaa20b4aeefc18ab03c` have the same parents `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9`, `2369b6fdd1f5c8cdb4644ceedc2c01658e383540` and tree `d69aad78231497074b280874e1db9ffbeee6fc0a`.

Memory and I/O below use decimal MB. Logical I/O includes pipes. VM disk counters include unrelated workloads. Physical SSD wear is unknown. Retain initial failures in [ERR-174](modules/desktop.md#err-174), [ERR-177](modules/strata-apps.md#err-177), [ERR-179](modules/strata-services.md#err-179) and [ERR-180](modules/desktop.md#err-180). Both systems passed the cold four-reader graph, independent release and replay denial. [ERR-176](modules/core.md#err-176) remains unattributed with Windows 10/11 client acceptance open.

#### Revised candidate · 62/62

[CI](https://github.com/zemeng5208/winstrata/actions/runs/51589101223) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51787050308) · [Native windows](https://github.com/zemeng5208/winstrata/actions/runs/51787086528) · [Readers and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51787107343) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51787028030) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/51589241791) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51589181361)

Windows passed 434 tests and Ubuntu 401. Three Windows hosts first attached after 7.656, 8.466, 5.692 s. All 18 exits passed. Browser release took 284–920 ms with median 309 ms.

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51589241791/job/159450209287) · INTEL(R) XEON(R) PLATINUM 8573C · 4 logical processors, 17174.36 MB. Each 60 s phase tracked 45 processes and checked all 25 plugins running in 66 rounds. Each comparison phase completed 48 dependency queries with 144 pages and 288 module rows. Average the forward and reverse phases, including their respective median completion times.

| Mode | ms | Mean cores | Mean RSS | Logical read | Logical write | VM disk read | VM disk write | Net growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Direct | 232.145 | 0.516 | 361.373 | 153.424 | 1.437 | 2.349 | 8.178 | 1.123 |
| Shared | 151.971 | 0.429 | 361.059 | 154.495 | 1.603 | 0.039 | 7.522 | 1.106 |

#### Merged main · 62/62

[CI](https://github.com/zemeng5208/winstrata/actions/runs/51788352466) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51788463524) · [Native windows](https://github.com/zemeng5208/winstrata/actions/runs/51788485697) · [Readers and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51788504209) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51788440039) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/51788418257) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51788397288)

Windows passed 434 tests and Ubuntu 401. Three Windows hosts first attached after 4.985, 6.198, 5.693 s. All 18 exits passed. Browser release took 278–353 ms with median 290 ms.

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51788418257/job/160103860469) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB. Each 60 s phase tracked 45 processes and checked all 25 plugins running in 66 rounds. Each comparison phase completed 48 dependency queries with 144 pages and 288 module rows. Average the forward and reverse phases, including their respective median completion times.

| Mode | ms | Mean cores | Mean RSS | Logical read | Logical write | VM disk read | VM disk write | Net growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Direct | 273.818 | 0.517 | 360.237 | 150.481 | 1.427 | 46.517 | 66.245 | 1.115 |
| Shared | 186.749 | 0.418 | 360.051 | 153.096 | 1.639 | 0.687 | 7.202 | 1.114 |

<a id="pr-087"></a>

## 2026-12-24 · Plan 087 · Security observations

Develop independently on `pr/087-security-observations` at `bbe68321` from 086. Reread AG-65 at `bbe683211aa86209b12e9a0afb976af84a35f2de`, handover, status, errors, open items and acceptance. The desktop widget catalog lacked an enable and inspect path. Reuse 037 read-only platform queries, actual Process samples, the 081 and 086 registry and the Activity page. Keep modules off by default. Live inspections stay in memory and skip folder manifest contents. Preserve native calls.

After verifying the [#96](https://github.com/zemeng5208/winstrata/pull/96) candidate and main tree and parents, advanced to `25ab95a4`. Reread all 84 entries and platform records. First native run passed 223 Windows and 206 Ubuntu tests. [Desktop bridge](https://github.com/zemeng5208/winstrata/actions/runs/51520682182) passed 224 on Windows and 207 on Ubuntu, including independent system observation, two same-name processes, folder scope, invalid PIDs, pause, revocation and reselection, cleanup and preservation of native cursors. Found [ERR-171](modules/strata-security.md#err-171) before shipping the new page.

The [first regression](https://github.com/zemeng5208/winstrata/actions/runs/51521804136) for [ERR-171](modules/strata-security.md#err-171), [desktop checks](https://github.com/zemeng5208/winstrata/actions/runs/51523607787) and [lock and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51524229212) passed. Additional tests found [ERR-172](modules/core.md#err-172). Changing Process selection cancelled unrelated system reads. Limit cancellation to groups using the affected provider. `5559a2bb` passed [225 Windows](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188) and [207 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672) tests. The [UI rebuild](https://github.com/zemeng5208/winstrata/actions/runs/51525066874) passed 18 tests. All eight SHA-256 hashes match the hosted assets.

[Revised desktop workflow](https://github.com/zemeng5208/winstrata/actions/runs/51526864224) and [privacy regressions](https://github.com/zemeng5208/winstrata/actions/runs/51526913361) passed six jobs. Used the real desktop WebView2 on Windows Server 2022 and Chrome against the local desktop service on the Ubuntu 24.04 reserve. Both plugin details and Activity led through consent, activation, reading, comparison and clear. Covered both languages, all three themes, 14 widths from 480 to 1,590 and both sidebar states. A real read-only flag change identified the test file. Two authorized processes were distinguished from an out-of-scope namesake. Process pause and resume cleared linked readings and preserved independent results. With dashboard refresh off, verified vault lock and recovery. Terminated each test plugin separately and recovered through Settings, Service and Plugins while preserving the other instance.

All compilation, UI runs and tests used GitHub-hosted machines. Matched 19 native files and eight UI sources to the respective runs. All 30 product and test files including three changed generated assets matched the two GUI suites. Keep the [first 25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/51524336491/job/159235289711) as a comparison before ERR-172 was fixed.

The [four-reader test](https://github.com/zemeng5208/winstrata/actions/runs/51528471485) combined one real window action with three concurrent requests. Both targets verified one shared sequence, current PIDs, original times and selected file. A preceding request with different targets took its own sample. Checked the reader count at narrow width and independent reads after navigation. See [ERR-173](modules/desktop.md#err-173).

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51526834220/job/159243500423) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

Each of ten 60 s phases checked all 25 running plugins in 66 rounds including warm-up and shutdown. Tracked 45 processes. Rescue stayed unprivileged. After regular load, deliver 48 checks each for groups of one, two and six, then reverse. Verify one observation per group, one file attribute per delivery, four in-scope instances and exclusion of a fifth with the same name. Burst and pick each use 48 groups of six, with and without Process respectively. Pulse runs last. Times include concurrent registration through final delivery and verification. For eight groups p95 equals the maximum.

| Phase | Readers | Observations | Deliveries | Attributes | Module rows | Group median ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 48 | 192 | 177.12 | 195.38 | 200.40 |
| two | 2 | 24 | 48 | 48 | 192 | 174.25 | 227.18 | 236.65 |
| six | 6 | 8 | 48 | 48 | 192 | 213.88 | 241.56 | 241.56 |
| six2 | 6 | 8 | 48 | 48 | 192 | 199.96 | 281.48 | 281.48 |
| two2 | 2 | 24 | 48 | 48 | 192 | 251.50 | 262.93 | 263.32 |
| one2 | 1 | 48 | 48 | 48 | 192 | 158.91 | 284.11 | 284.38 |
| burst | 6 | 48 | 288 | 288 | 1152 | 206.93 | 315.00 | 323.34 |
| pick | 6 | 48 | 288 | 288 | 0 | 17.25 | 27.59 | 29.39 |

Decimal MB throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.000 | 0.367 | 9.167 | 0.453 | 0.500 | 357.879 | 359.231 | 175.933 | 150.937 | 1.286 | 0.356 | 7.324 | 1.137 |
| one | 60.000 | 24.656 | 0.411 | 10.273 | 0.484 | 0.609 | 358.602 | 359.342 | 175.490 | 151.781 | 1.708 | 0.000 | 6.021 | 1.140 |
| two | 60.000 | 23.844 | 0.397 | 9.935 | 0.484 | 0.547 | 359.229 | 359.707 | 176.183 | 152.060 | 1.499 | 9.375 | 13.251 | 1.140 |
| six | 60.000 | 22.516 | 0.375 | 9.382 | 0.469 | 0.547 | 359.467 | 360.088 | 176.718 | 151.874 | 1.381 | 0.234 | 31.144 | 1.109 |
| six2 | 60.000 | 22.781 | 0.380 | 9.492 | 0.484 | 0.578 | 360.348 | 361.374 | 178.000 | 151.682 | 1.323 | 0.045 | 6.324 | 1.108 |
| two2 | 60.000 | 23.375 | 0.390 | 9.740 | 0.484 | 0.547 | 361.577 | 362.054 | 179.249 | 152.061 | 1.463 | 0.000 | 6.054 | 1.109 |
| one2 | 60.000 | 23.609 | 0.393 | 9.837 | 0.516 | 0.547 | 360.831 | 361.222 | 177.817 | 151.785 | 1.673 | 3.187 | 9.241 | 1.109 |
| burst | 60.000 | 26.250 | 0.438 | 10.938 | 0.516 | 0.578 | 360.976 | 361.447 | 177.941 | 153.761 | 1.674 | 0.008 | 6.279 | 1.110 |
| pick | 60.000 | 23.766 | 0.396 | 9.902 | 0.516 | 0.531 | 361.084 | 361.587 | 178.447 | 151.998 | 1.440 | 0.057 | 7.156 | 1.110 |
| frame | 60.000 | 22.094 | 0.368 | 9.206 | 0.445 | 0.484 | 362.354 | 362.758 | 180.340 | 150.998 | 1.299 | 0.000 | 6.390 | 1.109 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=784 p95_us=1057 max_us=1158`

`U04_DRAIN pulse_us=69219 all_us=1220548 verified 3108 actual memory points and reopened settings`

Mean of forward and reverse phases at equal delivery counts. The first run measured 1.655 and 1.323 MB of logical writes per minute with groups of one and six. The revised version measured 1.690 and 1.352 MB, 0.402 and 0.377 cores and summed mean RSS of 359.717 and 359.907 MB. Background sampling continued. Grouping cut security checks for 48 deliveries from 48 to eight. VM writes were 7.631 and 18.734 MB, increasing despite lower logical writes. SSD wear is unknown. Runner and background load can vary and summed RSS may double-count shared pages. Client budgets remain unverified.

Reviewed all 65 files, order, the Process projection, instances, scope, revocation, transfer limits, existing callers and three themes. The test now expects the exact plan list through 087. Protection, existing assertions, deadlines and dependencies are unchanged. Rechecked all 84 register entries. Windows 10/11 clients, authorized certificate changes, long runs and whole-device verification remain in [E2E-14](OPEN_ITEMS.md#e2e-14), [OI-066](OPEN_ITEMS.md#oi-066) and [OI-067](OPEN_ITEMS.md#oi-067). Next in U04, share the next observation between compatible Apps and Dependency program lists.

<a id="post-086"></a>

### 086 candidate and merged main · 2026-12-24 UTC

[#96](https://github.com/zemeng5208/winstrata/pull/96) used base `2a6d7db4867ee12284a28c10ad65c674902ced7f` and head `bbe683211aa86209b12e9a0afb976af84a35f2de`. Reviewed all 49 files and discussions. Under delegated AG-24 upgrade authority [confirmed this head](https://github.com/zemeng5208/winstrata/pull/96#issuecomment-8022554302) and merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/51521112286) and all protection checks passed. Candidate `20c439a8083d3ff30c1da5545650195504518651` and main `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3` have the same parents and tree `d250cb5b1ea8698b8e3ef07ba9e1074005530968`. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/51521249006) passed.

- Candidate 55/55 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51518348650) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51518575232) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51518611804) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/51518645648) · [Pulse and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51518536122) · [Dependencies and 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51518486958)
- Main 55/55 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51521248951) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51521432723) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51521461883) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/51521488515) · [Pulse and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51521388039) · [Dependencies and 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51521362934)

Each suite passed 427 Windows tests and 398 Ubuntu tests. Covered 18 WebView2 launches, two languages, three themes, 14 widths, four readers, release order, lock, recovery, disable and exit. Both targets verified 403 for equal PIDs, invalidation across reselection and independent offsets in [ERR-168](modules/desktop.md#err-168), [ERR-169](modules/core.md#err-169) and [ERR-170](modules/core.md#err-170). Rechecked alternating encrypted writes, archive reopening and artifact isolation. Each reopened history contained exactly one point for each of 48 frames. Keep [OI-066](OPEN_ITEMS.md#oi-066) and [OI-067](OPEN_ITEMS.md#oi-067) open.

**Candidate · Individual and grouped deliveries**

[Single reader](https://github.com/zemeng5208/winstrata/actions/runs/51518486958/job/159216407299) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 323.158 | 328.057 | 398.033 | 402.532 | 0.518 |
| modules | 144 | 288 | 318.777 | 325.849 | 374.992 | 381.240 | 0.431 |
| modules2 | 144 | 288 | 369.010 | 376.140 | 403.448 | 410.533 | 0.458 |
| direct2 | 144 | 288 | 504.767 | 508.341 | 560.097 | 573.030 | 0.590 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.297 | 0.372 | 9.290 | 0.477 | 0.609 | 357.656 | 359.186 | 175.808 | 150.938 | 1.254 | 0.000 | 6.824 | 1.109 |
| direct | 60.000 | 31.109 | 0.518 | 12.962 | 0.688 | 0.719 | 359.683 | 360.489 | 176.829 | 149.792 | 1.426 | 0.033 | 7.225 | 1.114 |
| modules | 60.000 | 25.875 | 0.431 | 10.781 | 0.578 | 0.641 | 360.522 | 361.046 | 177.338 | 151.981 | 1.611 | 0.000 | 5.689 | 1.113 |
| modules2 | 60.000 | 27.484 | 0.458 | 11.452 | 0.578 | 0.609 | 360.831 | 361.419 | 177.821 | 151.981 | 1.612 | 0.000 | 5.829 | 1.114 |
| direct2 | 60.000 | 35.391 | 0.590 | 14.746 | 0.813 | 0.875 | 361.953 | 363.131 | 179.613 | 149.152 | 1.429 | 0.000 | 5.988 | 1.117 |
| legacy | 60.000 | 22.484 | 0.375 | 9.368 | 0.469 | 0.500 | 362.947 | 363.487 | 181.147 | 151.582 | 1.349 | 3.154 | 9.278 | 1.143 |
| frame | 60.000 | 22.609 | 0.377 | 9.421 | 0.477 | 0.554 | 361.795 | 362.504 | 179.265 | 150.998 | 1.267 | 0.033 | 8.868 | 1.080 |
| mix | 60.000 | 31.234 | 0.521 | 13.014 | 0.738 | 0.844 | 362.228 | 363.012 | 179.708 | 149.768 | 1.485 | 0.000 | 5.870 | 1.084 |
| mix2 | 60.000 | 29.703 | 0.495 | 12.376 | 0.641 | 0.730 | 362.397 | 363.184 | 179.601 | 149.769 | 1.485 | 0.000 | 5.800 | 1.084 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 503 / 540 ms direct and 249 / 423 ms shared. From process completion to the first page it was 105 / 148 and 4 / 68 ms respectively. Each interval is summarized independently.

`U04_DRAIN pulse_us=37966 all_us=702326 verified 2769 actual memory points and reopened settings`

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51518486958/job/159216407595) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

Ten 60 s phases each checked all 25 plugins running in 66 rounds and tracked 45 processes. Rescue stayed unprivileged. After regular load, deliver 48 complete graphs in each phase with 1, 2 and 6 readers and repeat in reverse. Each reader paged and released independently. Each graph selected four processes and excluded a fifth. Burst and pick each issued 48 groups of six for graphs and program lists respectively. Time covers a whole group through final delivery. With eight groups, p95 equals the maximum. Pulse ran last.

| Phase | Readers | Observations | Deliveries | Pages | Module rows | Group median ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 183.82 | 205.97 | 210.62 |
| two | 2 | 24 | 48 | 144 | 288 | 161.35 | 224.47 | 232.56 |
| six | 6 | 8 | 48 | 144 | 288 | 214.68 | 249.23 | 249.23 |
| six2 | 6 | 8 | 48 | 144 | 288 | 199.97 | 309.10 | 309.10 |
| two2 | 2 | 24 | 48 | 144 | 288 | 253.71 | 284.54 | 286.28 |
| one2 | 1 | 48 | 48 | 144 | 288 | 170.06 | 286.80 | 297.71 |
| burst | 6 | 48 | 288 | 864 | 1728 | 262.15 | 358.90 | 375.52 |
| pick | 6 | 48 | 288 | 0 | 0 | 509.24 | 742.31 | 767.93 |

Decimal MB throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.266 | 0.388 | 9.694 | 0.477 | 0.523 | 357.436 | 358.707 | 175.850 | 150.786 | 1.286 | 0.475 | 7.094 | 1.137 |
| one | 60.000 | 25.906 | 0.432 | 10.794 | 0.539 | 0.641 | 359.161 | 359.924 | 176.060 | 151.434 | 1.621 | 0.188 | 6.021 | 1.110 |
| two | 60.015 | 26.000 | 0.433 | 10.831 | 0.563 | 0.746 | 359.993 | 360.526 | 177.085 | 152.132 | 1.521 | 333.925 | 100.427 | 1.113 |
| six | 60.000 | 24.781 | 0.413 | 10.326 | 0.547 | 0.563 | 360.254 | 360.817 | 177.452 | 152.183 | 1.483 | 6.533 | 8.578 | 1.140 |
| six2 | 60.016 | 23.641 | 0.394 | 9.848 | 0.508 | 0.578 | 361.354 | 362.283 | 179.034 | 152.272 | 1.505 | 0.181 | 7.338 | 1.110 |
| two2 | 60.000 | 24.891 | 0.415 | 10.371 | 0.578 | 0.625 | 362.151 | 362.594 | 180.426 | 151.826 | 1.518 | 0.000 | 5.923 | 1.110 |
| one2 | 60.000 | 26.094 | 0.435 | 10.872 | 0.563 | 0.625 | 361.241 | 361.824 | 178.763 | 152.554 | 1.622 | 0.033 | 5.980 | 1.111 |
| burst | 60.016 | 28.438 | 0.474 | 11.846 | 0.578 | 0.656 | 361.561 | 362.090 | 179.219 | 158.380 | 2.385 | 3.154 | 10.302 | 1.081 |
| pick | 60.000 | 24.047 | 0.401 | 10.020 | 0.484 | 0.563 | 361.820 | 362.439 | 179.569 | 152.076 | 1.300 | 0.066 | 6.713 | 1.079 |
| frame | 60.000 | 22.063 | 0.368 | 9.193 | 0.469 | 0.516 | 362.915 | 363.504 | 181.236 | 150.998 | 1.298 | 0.000 | 6.443 | 1.108 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=809 p95_us=1081 max_us=1148`

`U04_DRAIN pulse_us=48309 all_us=857332 verified 3094 actual memory points and reopened settings`

**Main · Individual and grouped deliveries**

[Single reader](https://github.com/zemeng5208/winstrata/actions/runs/51521362934/job/159225719509) · AMD EPYC 9V45 96-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 195.658 | 197.969 | 215.042 | 222.974 | 0.421 |
| modules | 144 | 288 | 110.978 | 114.873 | 199.791 | 208.018 | 0.316 |
| modules2 | 144 | 288 | 146.829 | 150.890 | 159.845 | 229.807 | 0.324 |
| direct2 | 144 | 288 | 235.724 | 238.166 | 258.051 | 279.456 | 0.410 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.016 | 18.781 | 0.313 | 7.823 | 0.422 | 0.453 | 357.816 | 358.892 | 175.528 | 154.850 | 1.258 | 334.214 | 97.838 | 1.112 |
| direct | 60.000 | 25.266 | 0.421 | 10.527 | 0.516 | 0.578 | 360.125 | 360.804 | 176.610 | 154.317 | 1.459 | 0.243 | 6.956 | 1.143 |
| modules | 60.000 | 18.969 | 0.316 | 7.904 | 0.391 | 0.422 | 360.706 | 361.226 | 177.229 | 156.452 | 1.645 | 9.653 | 13.100 | 1.143 |
| modules2 | 60.000 | 19.469 | 0.324 | 8.112 | 0.406 | 0.453 | 361.066 | 361.718 | 177.619 | 155.894 | 1.702 | 0.239 | 8.845 | 1.144 |
| direct2 | 60.000 | 24.609 | 0.410 | 10.254 | 0.516 | 0.578 | 362.260 | 363.303 | 179.371 | 154.824 | 1.424 | 0.045 | 6.128 | 1.112 |
| legacy | 60.000 | 18.094 | 0.302 | 7.539 | 0.391 | 0.453 | 363.105 | 363.626 | 180.489 | 154.936 | 1.347 | 0.000 | 6.042 | 1.142 |
| frame | 60.000 | 17.906 | 0.298 | 7.461 | 0.375 | 0.406 | 362.355 | 362.824 | 179.156 | 154.914 | 1.336 | 3.154 | 7.865 | 1.141 |
| mix | 60.000 | 23.031 | 0.384 | 9.596 | 0.500 | 0.554 | 362.569 | 363.119 | 179.282 | 154.800 | 1.516 | 0.041 | 7.336 | 1.111 |
| mix2 | 60.000 | 23.484 | 0.391 | 9.785 | 0.500 | 0.547 | 362.848 | 363.561 | 179.649 | 155.359 | 1.553 | 0.057 | 11.096 | 1.144 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 286 / 310 ms direct and 224 / 240 ms shared. From process completion to the first page it was 59 / 74 and 3 / 37 ms respectively. Each interval is summarized independently.

`U04_DRAIN pulse_us=34741 all_us=723358 verified 2840 actual memory points and reopened settings`

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51521362934/job/159225719445) · AMD EPYC 9V74 80-Core Processor · 4 logical processors, 17174.36 MB.

Ten 60 s phases each checked all 25 plugins running in 66 rounds and tracked 45 processes. Rescue stayed unprivileged. After regular load, deliver 48 complete graphs in each phase with 1, 2 and 6 readers and repeat in reverse. Each reader paged and released independently. Each graph selected four processes and excluded a fifth. Burst and pick each issued 48 groups of six for graphs and program lists respectively. Time covers a whole group through final delivery. With eight groups, p95 equals the maximum. Pulse ran last.

| Phase | Readers | Observations | Deliveries | Pages | Module rows | Group median ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 128.67 | 195.87 | 236.93 |
| two | 2 | 24 | 48 | 144 | 288 | 150.61 | 167.65 | 211.08 |
| six | 6 | 8 | 48 | 144 | 288 | 128.00 | 224.90 | 224.90 |
| six2 | 6 | 8 | 48 | 144 | 288 | 164.32 | 191.41 | 191.41 |
| two2 | 2 | 24 | 48 | 144 | 288 | 152.43 | 218.04 | 233.68 |
| one2 | 1 | 48 | 48 | 144 | 288 | 158.85 | 174.11 | 178.50 |
| burst | 6 | 48 | 288 | 864 | 1728 | 210.63 | 226.01 | 232.53 |
| pick | 6 | 48 | 288 | 0 | 0 | 395.09 | 576.52 | 610.58 |

Decimal MB throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 18.609 | 0.310 | 7.754 | 0.385 | 0.438 | 357.627 | 358.994 | 175.511 | 152.614 | 1.280 | 9.759 | 35.795 | 1.131 |
| one | 60.000 | 20.750 | 0.346 | 8.646 | 0.446 | 0.500 | 359.200 | 359.801 | 175.750 | 155.347 | 1.651 | 98.425 | 99.067 | 1.136 |
| two | 60.000 | 19.313 | 0.322 | 8.047 | 0.391 | 0.438 | 359.908 | 360.325 | 176.891 | 154.619 | 1.549 | 0.356 | 6.992 | 1.137 |
| six | 60.000 | 16.953 | 0.283 | 7.064 | 0.391 | 0.453 | 360.109 | 360.645 | 177.062 | 154.506 | 1.479 | 0.000 | 6.496 | 1.136 |
| six2 | 60.000 | 18.672 | 0.311 | 7.780 | 0.391 | 0.406 | 361.250 | 362.377 | 178.362 | 155.065 | 1.409 | 8.453 | 12.424 | 1.105 |
| two2 | 60.000 | 18.609 | 0.310 | 7.754 | 0.400 | 0.453 | 361.997 | 362.500 | 179.651 | 154.060 | 1.628 | 1.570 | 9.378 | 1.107 |
| one2 | 60.000 | 20.188 | 0.336 | 8.411 | 0.431 | 0.453 | 361.189 | 361.771 | 178.041 | 154.790 | 1.616 | 0.078 | 6.435 | 1.106 |
| burst | 60.000 | 21.813 | 0.364 | 9.089 | 0.453 | 0.531 | 361.407 | 361.738 | 178.245 | 161.174 | 2.448 | 0.000 | 6.218 | 1.137 |
| pick | 60.000 | 18.047 | 0.301 | 7.520 | 0.391 | 0.406 | 361.486 | 362.086 | 178.384 | 154.313 | 1.364 | 0.127 | 6.914 | 1.136 |
| frame | 60.000 | 17.969 | 0.299 | 7.487 | 0.406 | 0.500 | 362.540 | 362.959 | 180.213 | 152.675 | 1.294 | 3.154 | 8.565 | 1.104 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=627 p95_us=836 max_us=917`

`U04_DRAIN pulse_us=165561 all_us=1442079 verified 3131 actual memory points and reopened settings`

<a id="post-087"></a>

### 087 candidate and merged main · 2026-12-24 UTC

Reviewed all 65 files and review threads on [#97](https://github.com/zemeng5208/winstrata/pull/97). Recorded the [exact head confirmation](https://github.com/zemeng5208/winstrata/pull/97#issuecomment-8031807887) under the AG-24 delegation. Merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/51578323762) and all protected checks passed. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/51578472056) passed. Candidate `10a628f999629f6e202d117135be091c76dc4601` and main `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9` share parents `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3`, `5245aa303c5aa96fcdf1b43f91502caf20ef7f4f` and tree `1ba38f46ec15ac4929420661108e869c4c5534fb`.

- Candidate 62/62 · [CI](https://github.com/zemeng5208/winstrata/actions/runs/51575541349) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51575761448) · [Native windows](https://github.com/zemeng5208/winstrata/actions/runs/51575799875) · [Readers and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51575838616) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51575717964) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/51575674397) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51575635986)
- Main 60/62 · [CI](https://github.com/zemeng5208/winstrata/actions/runs/51578472054) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51578722746) · [Native windows](https://github.com/zemeng5208/winstrata/actions/runs/51578761582) · [Readers and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51578797154) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51578683386) · [Dependencies](https://github.com/zemeng5208/winstrata/actions/runs/51578650800) · [Security](https://github.com/zemeng5208/winstrata/actions/runs/51578604937)

Windows passed 431 tests and Ubuntu 401 in each run. All seven Security jobs passed. Verified unavailable settings, independent checks across Process changes, four readers, clearing and recovery for [ERR-171](modules/strata-security.md#err-171), [ERR-172](modules/core.md#err-172) and [ERR-173](modules/desktop.md#err-173). First main run had 59 passes, two failures and one cancellation. The [Ubuntu rerun](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159424757232) under the same deadline brought this to 60/62. Preserve [ERR-175](modules/desktop.md#err-175). Two of 18 Windows launches left a temporary profile on normal exit under [ERR-174](modules/desktop.md#err-174). Plan 088 takes priority. Block further features until verified.

[Main Security workload](https://github.com/zemeng5208/winstrata/actions/runs/51578604937/job/159414733739) on Windows Server 2022, INTEL(R) XEON(R) PLATINUM 8573C, 4 logical processors and 17174.36 MB. Ten 60 s phases with 25 plugins running throughout. For 48 deliveries per minute, groups of one and six averaged 0.384 and 0.362 CPU cores, 360.654 and 361.031 MB RSS, 153.739/1.653 and 153.831/1.303 MB logical read/write, 0.047/6.423 and 1.577/7.635 MB VM disk read/write across both orders. Logical I/O includes pipes. System-wide I/O includes unrelated activity. SSD wear is unknown.

<a id="pr-086"></a>

## 2026-12-23 · Plan 086 · Group simultaneous dependency requests

Continue [085](#pr-085) on `pr/086-dependency-readers` from `b33437ab`. Reread handover, progress, open items and errors, interface, testing and acceptance documents and AG-65 at `15d74ebe4ee47640aa2958a78652fd80ecf677cd`. Reuse the 081 registry and 085 provider graph. Only matching hosts, permission generations, instances, operations and ordered selections can share a measurement. Verify every page and release each reader separately. All builds and tests use GitHub hosts. See [ERR-168](modules/desktop.md#err-168).

[UI rebuild](https://github.com/zemeng5208/winstrata/actions/runs/51271139385) passed 16 tests. All eight asset hashes matched. [Targeted regression](https://github.com/zemeng5208/winstrata/actions/runs/51271703284) passed 118 tests on Windows and 116 on Ubuntu. Checked three readers sharing a batch, early release before the others collect their pages, duplicate release, reordering, stale tickets and permission restoration.

[Additional coverage](modules/core.md#err-169) reproduced a stale graph on both targets on 085 main. Deselecting and reselecting a provider must invalidate the graph even if both processes survive. 086 must also [isolate invalid offsets](modules/core.md#err-170). Verify both corrections before the next merge.

Rechecked against `2a6d7db4`. [Native regressions](https://github.com/zemeng5208/winstrata/actions/runs/51275860642) on `97952054` passed 118 Windows tests and 116 Ubuntu tests. Graphs follow the Process and Dependency authorization generation. Reselection cannot revive old pages. Unrelated selections preserve the graph and invalid offsets fail just that request. Matched all 14 product files in each of four validation runs.

[Live UI](https://github.com/zemeng5208/winstrata/actions/runs/51276485623) on Windows and Ubuntu shared one list and graph across four requests with independent pages, release and replay denial. Both languages, all three themes, 14 widths and sidebar checks passed. Reviewed 480 px screenshots. [Four privacy checks](https://github.com/zemeng5208/winstrata/actions/runs/51276541893) cover automatic lock with refresh off, unlock in Settings, resume in Service and clearing results on either provider exit. Windows 10/11 client testing remains open.

### 086 · Equal deliveries and bursts

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51276432776/job/158393330129) · Intel(R) Xeon(R) 6973P-C · 4 logical processors, 17174.36 MB.

Ten 60 s phases each checked all 25 plugins running in 66 rounds and tracked 45 processes. Rescue stayed unprivileged. After regular load, deliver 48 complete graphs in each phase with 1, 2 and 6 readers and repeat in reverse. Each reader paged and released independently. Each graph selected four processes and excluded a fifth. Burst and pick each issued 48 groups of six for graphs and program lists respectively. Time covers a whole group through final delivery. With eight groups, p95 equals the maximum. Pulse ran last.

| Phase | Readers | Observations | Deliveries | Pages | Module rows | Group median ms | P95 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 186.29 | 199.49 | 201.67 |
| two | 2 | 24 | 48 | 144 | 288 | 162.81 | 234.75 | 236.82 |
| six | 6 | 8 | 48 | 144 | 288 | 160.88 | 259.29 | 259.29 |
| six2 | 6 | 8 | 48 | 144 | 288 | 254.76 | 279.40 | 279.40 |
| two2 | 2 | 24 | 48 | 144 | 288 | 240.95 | 267.51 | 273.12 |
| one2 | 1 | 48 | 48 | 144 | 288 | 306.11 | 325.62 | 339.93 |
| burst | 6 | 48 | 288 | 864 | 1728 | 338.04 | 370.65 | 381.46 |
| pick | 6 | 48 | 288 | 0 | 0 | 646.21 | 919.70 | 969.60 |

Decimal MB throughout. Logical I/O includes pipes. VM disk counters include unrelated activity. Growth measures the workspace. Physical SSD wear is unknown. GUI checks run separately from the host workload.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 20.531 | 0.342 | 8.555 | 0.406 | 0.412 | 357.819 | 359.100 | 175.550 | 153.698 | 1.280 | 0.370 | 24.237 | 1.131 |
| one | 60.000 | 22.563 | 0.376 | 9.401 | 0.453 | 0.484 | 359.536 | 360.268 | 176.186 | 154.196 | 1.612 | 0.004 | 5.911 | 1.103 |
| two | 60.000 | 22.641 | 0.377 | 9.434 | 0.500 | 0.563 | 360.368 | 360.792 | 177.004 | 154.026 | 1.517 | 301.212 | 1029.555 | 1.110 |
| six | 60.000 | 20.484 | 0.341 | 8.535 | 0.422 | 0.531 | 360.670 | 361.218 | 177.263 | 155.031 | 1.478 | 0.000 | 7.374 | 1.136 |
| six2 | 60.000 | 20.000 | 0.333 | 8.333 | 0.438 | 0.531 | 361.618 | 362.525 | 178.562 | 154.860 | 1.443 | 0.668 | 6.435 | 1.105 |
| two2 | 60.000 | 21.156 | 0.353 | 8.815 | 0.453 | 0.484 | 362.173 | 362.676 | 179.435 | 155.144 | 1.512 | 0.094 | 5.943 | 1.105 |
| one2 | 60.000 | 21.500 | 0.358 | 8.958 | 0.469 | 0.516 | 361.548 | 362.025 | 178.145 | 155.314 | 1.653 | 3.286 | 9.020 | 1.138 |
| burst | 60.000 | 23.828 | 0.397 | 9.928 | 0.516 | 0.531 | 361.634 | 362.058 | 178.258 | 161.139 | 2.412 | 0.000 | 7.143 | 1.106 |
| pick | 60.000 | 20.109 | 0.335 | 8.379 | 0.438 | 0.500 | 361.967 | 362.598 | 178.544 | 154.836 | 1.329 | 0.000 | 6.210 | 1.104 |
| frame | 60.000 | 18.875 | 0.315 | 7.865 | 0.406 | 0.469 | 362.905 | 363.471 | 180.208 | 153.758 | 1.329 | 0.008 | 6.275 | 1.135 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=673 p95_us=810 max_us=865`

`U04_DRAIN pulse_us=33307 all_us=753663 verified 3128 actual memory points and reopened settings`

Average the two orders at equal deliveries per minute. Groups of one, two and six made 48, 24 and 8 observations per phase respectively. Mean use was 0.367, 0.365 and 0.337 logical cores with 360.542, 361.271 and 361.144 MB resident. Logical reads were 154.755, 154.585 and 154.945 MB per minute, writes 1.632, 1.515 and 1.461 MB per minute. In `two`, VM disk writes reached 1,029.555 MB against 1.517 MB of logical writes. The origin of that spike is unknown. Timing varied with order and cannot establish faster individual requests.

On 2026-12-24 UTC reread AG-65 at `15d74ebe4ee47640aa2958a78652fd80ecf677cd`, checked remote main, the workspace and all open items and errors. Reviewed the authorization generation, work outside the registration lock, expiry, release, file and sample identity, desktop revocation, shared components and target isolation. Keep the 16 registrations and three-second cap. The roadmap test adds 086 and strictly requires 87 entries. No policy, timeout or dependency changes. Under AG-24 the owner delegated development, review and normal protected merges for this upgrade. Isolated probes stay off the product branch. Verify the actual candidate and main separately.

<a id="post-085"></a>

### 085 candidate and merged main · 2026-12-23 UTC

[#95](https://github.com/zemeng5208/winstrata/pull/95) used base `b5f403ae` and head `b33437ab960a74c9b7ef43d5aceee8eed5881d4a`. Reviewed all 65 files and discussions. Under delegated AG-24 upgrade authority [confirmed the head](https://github.com/zemeng5208/winstrata/pull/95#issuecomment-7983413336) and merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/51273431601) and all protection checks passed. Candidate `70831f72daf25b7a8d08f2d3e406e5d364fa089a` and main `2a6d7db4867ee12284a28c10ad65c674902ced7f` have the same parents and tree `aaaf05db692bef75d1cb0633039502ac5906cfd7`. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/51273673759) passed. Closed superseded draft [#94](https://github.com/zemeng5208/winstrata/pull/94) while retaining the original branch and evidence.

- Candidate 54/54 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51270020956) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51270244142) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51270299822) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/51270339901) · [Pulse and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51270210019) · [Dependencies and 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51270162304)
- Main 54/54 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51273673744) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51273876438) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51273915035) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/51273963242) · [Pulse and recovery](https://github.com/zemeng5208/winstrata/actions/runs/51273824847) · [Dependencies and 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/51273782054)

Both planned suites passed 426 Windows tests and 397 Ubuntu tests. Each included 18 WebView2 launches, two languages, three themes, 14 widths, pause, revocation, lock, recovery and either provider exiting. Rechecked alternating encrypted writes, history reopening, artifact isolation and [ERR-162 to ERR-167](ERRORS.md#err-162). In both runs all 48 Pulse frames occurred exactly once in reopened history. Retain [ERR-147](modules/desktop.md#err-147) for client cold starts.

**Additional post-merge finding.** [ERR-169](modules/core.md#err-169) reproduced on the unchanged main product with the host and both providers still running. A graph remained readable after deselection and reselection. [086](#pr-086) owns correction and retest. The original 54 jobs do not establish acceptance of this path.

The release comparisons used Windows Server 2022. Each 60 s phase checked 25 running plugins 66 times including warm-up and shutdown, tracked 45 processes and used no elevated Rescue action. GUI tests were separate. Each run completed 288 queries. Use decimal MB. Summed RSS can count shared pages twice. Logical process I/O includes pipes. Whole-VM disk counters include unrelated work. Physical SSD wear is unknown.

[Candidate](https://github.com/zemeng5208/winstrata/actions/runs/51270162304/job/158372774907) · AMD EPYC 9V74 80-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 195.009 | 197.676 | 217.609 | 227.843 | 0.412 |
| modules | 144 | 288 | 141.224 | 146.554 | 174.834 | 206.199 | 0.364 |
| modules2 | 144 | 288 | 111.537 | 116.402 | 208.731 | 215.649 | 0.346 |
| direct2 | 144 | 288 | 209.960 | 212.770 | 253.068 | 266.966 | 0.416 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.125 | 0.319 | 7.969 | 0.391 | 0.406 | 357.636 | 359.055 | 176.258 | 152.614 | 1.248 | 0.496 | 7.418 | 1.103 |
| direct | 60.016 | 24.734 | 0.412 | 10.303 | 0.516 | 0.531 | 359.598 | 360.370 | 177.053 | 153.145 | 1.456 | 0.000 | 6.275 | 1.140 |
| modules | 60.000 | 21.828 | 0.364 | 9.095 | 0.493 | 0.635 | 360.515 | 361.308 | 178.068 | 154.777 | 1.608 | 343.094 | 103.127 | 1.111 |
| modules2 | 60.000 | 20.750 | 0.346 | 8.646 | 0.422 | 0.484 | 360.951 | 361.665 | 178.421 | 154.775 | 1.603 | 1.320 | 33.084 | 1.106 |
| direct2 | 60.000 | 24.984 | 0.416 | 10.410 | 0.531 | 0.594 | 362.184 | 363.360 | 179.986 | 153.705 | 1.573 | 19.852 | 304.136 | 1.144 |
| legacy | 60.000 | 18.203 | 0.303 | 7.585 | 0.391 | 0.484 | 362.764 | 363.180 | 180.733 | 153.259 | 1.343 | 0.000 | 6.943 | 1.137 |
| frame | 60.000 | 19.141 | 0.319 | 7.975 | 0.406 | 0.422 | 361.880 | 362.172 | 179.124 | 153.793 | 1.297 | 0.033 | 6.332 | 1.107 |
| mix | 60.000 | 22.016 | 0.367 | 9.173 | 0.508 | 0.578 | 362.542 | 363.086 | 179.991 | 154.241 | 1.513 | 3.154 | 10.060 | 1.108 |
| mix2 | 60.000 | 22.109 | 0.368 | 9.212 | 0.469 | 0.500 | 362.620 | 363.295 | 180.355 | 154.241 | 1.514 | 0.066 | 7.848 | 1.109 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 260 / 283 ms direct and 141 / 212 ms shared. From process completion to the first page it was 68 / 90 and 3 / 40 ms respectively. Each interval is summarized independently.

`U04_DRAIN pulse_us=129974 all_us=1065777 verified 2811 actual memory points and reopened settings`

[Main](https://github.com/zemeng5208/winstrata/actions/runs/51273782054/job/158384632210) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 368.527 | 372.168 | 409.346 | 412.177 | 0.564 |
| modules | 144 | 288 | 174.178 | 181.399 | 286.339 | 307.758 | 0.426 |
| modules2 | 144 | 288 | 302.908 | 309.930 | 334.367 | 345.624 | 0.413 |
| direct2 | 144 | 288 | 435.644 | 440.780 | 479.240 | 498.289 | 0.581 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.438 | 0.374 | 9.349 | 0.453 | 0.516 | 357.725 | 359.043 | 175.719 | 150.938 | 1.288 | 3.154 | 11.138 | 1.139 |
| direct | 60.000 | 33.828 | 0.564 | 14.095 | 0.734 | 0.857 | 359.899 | 360.546 | 176.691 | 149.792 | 1.425 | 0.094 | 6.844 | 1.113 |
| modules | 60.000 | 25.531 | 0.426 | 10.638 | 0.547 | 0.563 | 360.587 | 361.210 | 177.307 | 153.099 | 1.607 | 0.000 | 6.246 | 1.110 |
| modules2 | 60.000 | 24.797 | 0.413 | 10.332 | 0.484 | 0.563 | 360.955 | 361.554 | 177.828 | 152.540 | 1.571 | 0.000 | 10.002 | 1.078 |
| direct2 | 60.000 | 34.859 | 0.581 | 14.525 | 0.750 | 0.810 | 362.237 | 363.401 | 179.417 | 149.233 | 1.390 | 3.154 | 8.791 | 1.081 |
| legacy | 60.000 | 22.641 | 0.377 | 9.434 | 0.453 | 0.500 | 362.763 | 363.299 | 180.159 | 150.464 | 1.309 | 0.016 | 7.184 | 1.107 |
| frame | 60.000 | 23.500 | 0.392 | 9.792 | 0.500 | 0.563 | 361.917 | 362.488 | 178.442 | 151.557 | 1.263 | 0.033 | 6.070 | 1.077 |
| mix | 60.000 | 29.797 | 0.497 | 12.415 | 0.672 | 0.734 | 362.780 | 363.352 | 179.954 | 150.887 | 1.481 | 0.000 | 5.816 | 1.080 |
| mix2 | 60.000 | 30.734 | 0.512 | 12.806 | 0.734 | 0.815 | 362.872 | 363.368 | 180.131 | 150.887 | 1.517 | 0.000 | 5.845 | 1.112 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 508 / 546 ms direct and 301 / 440 ms shared. From process completion to the first page it was 98 / 140 and 4 / 8 ms respectively. Each interval is summarized independently.

`U04_DRAIN pulse_us=36084 all_us=824510 verified 2768 actual memory points and reopened settings`

<a id="pr-085"></a>

## 2026-12-22 · Plan 085 · Reuse Process samples for program dependencies

Base [084](#post-084) `b5f403ae28d902e50c3d3957c5dc0e4aace320c2`. Reread the handover, all open items and errors, architecture, interfaces, acceptance and AG-65 at `912e4091b3ed75a8d037e77b069198542519a30a`. Continue U04 under the delegated AG-24 upgrade. The order assertion retains all previous plans and requires 86 entries. Preserve the Windows 10/11 x64 target, native calls, grants, storage and target isolation. GitHub hosted checks remain outside the product.

- Reuse the [034 graph](../architecture/DEPENDENCY.md#shared-modules), [Process worker](../architecture/PROCESS.md#module-projection) and access checks. Deliver only selected programs and associated modules and services on request. Windows reads service configuration separately. Check paths, identity, providers, lock, sequence and page position. Each graph uses one process scan with its own completion time. Page reads do not extend the unlocked session. No new history writes, permanent threads or grants.
- Enable Process and Dependency in Plugins Market, choose a folder and process scope and start monitoring. Open Program dependencies from Processes & Activity or either plugin detail. List programs in scope or supply a local path. Compare two programs with identical names, search libraries, filter shared ones, check again and verify time and instances. An in-flight scan can miss a change immediately after start or exit. Reuse the [shared UI components](GUI_SOURCES.md) and three themes. The [hosted rebuild](https://github.com/zemeng5208/winstrata/actions/runs/51004750146) passed 15 tests and verified eight asset hashes.
- [Windows Server 2022 and Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51004967894) covered all three entry points, both languages, three themes, 14 widths and two sidebar states. Checked two files with matching names, two PIDs, an excluded third process, paging, filters, new samples, stopped programs, incorrect paths, pause and scope restriction. Reviewed narrow and wide screenshots. [Four recovery cases](https://github.com/zemeng5208/winstrata/actions/runs/51005014339) verified automatic lock with manual dashboard refresh, clearing results and stopping both providers. Unlock in Settings, resume in Service, terminate each provider in turn and verify the other survives.
- [ERR-162](modules/desktop.md#err-162) retained the authorized path spelling and verified its expanded target. [ERR-164](modules/strata-dependency.md#err-164) prevents a late page after a changed selection from clearing the new graph. [ERR-165](modules/strata-dependency.md#err-165) preserves denial on scope restriction. [ERR-166](modules/strata-dependency.md#err-166) checks real NTFS short names in one folder in both orders. The [focused suites](https://github.com/zemeng5208/winstrata/actions/runs/51007008371) passed 117 tests on Windows and 115 on Ubuntu, including Process, Services, Startup, invalidation, pause priority and repeated requests.

### 085 · Graph performance

[ERR-163](modules/core.md#err-163) · Each run uses one Windows Server 2022 host and a locked release build. Each 60-second phase verifies all 25 plugins enabled and running in 66 rounds including warm-up and completion. Rescue performs no privileged action. Measurements track 45 host and plugin processes. The GUI runs separately. Each query phase reads 48 complete graphs. Check four selected PIDs, exclude a fifth and compare module names, sequences, sample times and pages. Direct uses independent capture. Modules uses the shared source. Regular measures background sampling. Legacy and frame compare Pulse. Compare phases only within the same host.

Memory, I/O and growth are decimal MB. RSS sums can count shared pages more than once. Private commitment is separate. Process logical I/O includes pipes. VM disk counters include unrelated tasks. Neither measures physical SSD wear.

[Original requests](https://github.com/zemeng5208/winstrata/actions/runs/50996325927/job/157438581982) · Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 409.546 | 414.357 | 461.284 | 466.485 | 0.580 |
| modules | 144 | 288 | 670.590 | 677.961 | 930.681 | 959.428 | 0.386 |
| modules2 | 144 | 288 | 677.881 | 684.061 | 956.524 | 997.759 | 0.406 |
| direct2 | 144 | 288 | 450.546 | 454.009 | 504.867 | 508.435 | 0.570 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.734 | 0.379 | 9.473 | 0.453 | 0.469 | 357.210 | 358.380 | 175.216 | 152.056 | 1.260 | 0.020 | 6.619 | 1.114 |
| direct | 60.000 | 34.797 | 0.580 | 14.499 | 0.766 | 0.844 | 359.269 | 359.981 | 176.204 | 152.028 | 1.429 | 3.154 | 9.569 | 1.116 |
| modules | 60.000 | 23.188 | 0.386 | 9.661 | 0.500 | 0.516 | 360.373 | 360.866 | 177.325 | 153.630 | 1.547 | 0.061 | 6.488 | 1.082 |
| modules2 | 60.000 | 24.375 | 0.406 | 10.156 | 0.500 | 0.531 | 360.516 | 361.333 | 177.467 | 154.189 | 1.549 | 0.000 | 5.964 | 1.083 |
| direct2 | 60.000 | 34.219 | 0.570 | 14.258 | 0.719 | 0.781 | 361.651 | 362.914 | 179.074 | 150.910 | 1.397 | 0.000 | 5.779 | 1.088 |
| legacy | 60.000 | 24.125 | 0.402 | 10.052 | 0.547 | 0.578 | 362.327 | 362.713 | 180.021 | 152.144 | 1.318 | 0.000 | 5.726 | 1.116 |
| frame | 60.015 | 22.656 | 0.378 | 9.438 | 0.438 | 0.469 | 361.579 | 362.279 | 178.658 | 152.350 | 1.306 | 3.187 | 9.016 | 1.115 |

[Join an ongoing scan](https://github.com/zemeng5208/winstrata/actions/runs/51001623214/job/157455860137) · AMD EPYC 9V45 96-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 176.159 | 178.407 | 205.754 | 219.435 | 0.413 |
| modules | 144 | 288 | 268.155 | 271.707 | 380.517 | 432.405 | 0.305 |
| modules2 | 144 | 288 | 252.299 | 256.041 | 360.451 | 390.103 | 0.328 |
| direct2 | 144 | 288 | 189.662 | 191.827 | 231.961 | 278.187 | 0.393 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.000 | 0.317 | 7.917 | 0.391 | 0.444 | 358.233 | 359.612 | 176.043 | 155.376 | 1.281 | 336.032 | 98.936 | 1.133 |
| direct | 60.000 | 24.781 | 0.413 | 10.326 | 0.516 | 0.531 | 360.294 | 360.935 | 176.472 | 155.906 | 1.455 | 0.148 | 7.394 | 1.139 |
| modules | 60.000 | 18.297 | 0.305 | 7.624 | 0.391 | 0.438 | 361.019 | 361.484 | 177.077 | 156.949 | 1.609 | 0.287 | 9.683 | 1.137 |
| modules2 | 60.000 | 19.703 | 0.328 | 8.210 | 0.431 | 0.469 | 361.224 | 361.775 | 177.210 | 155.272 | 1.514 | 297.740 | 1622.154 | 1.053 |
| direct2 | 60.000 | 23.578 | 0.393 | 9.824 | 0.484 | 0.516 | 362.329 | 363.569 | 178.763 | 155.348 | 1.453 | 1.122 | 9.025 | 1.137 |
| legacy | 60.000 | 16.219 | 0.270 | 6.758 | 0.344 | 0.375 | 363.406 | 363.868 | 180.606 | 156.578 | 1.340 | 0.336 | 6.566 | 1.135 |
| frame | 60.000 | 15.609 | 0.260 | 6.504 | 0.328 | 0.359 | 362.634 | 363.459 | 178.913 | 158.229 | 1.328 | 0.000 | 6.427 | 1.134 |

[Advance the next scan](https://github.com/zemeng5208/winstrata/actions/runs/51004350889/job/157464800921) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 267.462 | 272.178 | 312.206 | 330.685 | 0.516 |
| modules | 144 | 288 | 249.186 | 256.354 | 273.195 | 279.684 | 0.416 |
| modules2 | 144 | 288 | 228.567 | 235.794 | 256.180 | 269.105 | 0.407 |
| direct2 | 144 | 288 | 283.341 | 287.702 | 334.597 | 338.295 | 0.517 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.594 | 0.393 | 9.831 | 0.500 | 0.672 | 357.575 | 358.769 | 175.600 | 150.937 | 1.216 | 334.584 | 121.333 | 1.075 |
| direct | 60.000 | 30.984 | 0.516 | 12.910 | 0.641 | 0.672 | 359.888 | 360.509 | 176.696 | 150.909 | 1.423 | 0.148 | 6.092 | 1.110 |
| modules | 60.000 | 24.938 | 0.416 | 10.391 | 0.516 | 0.563 | 360.634 | 361.136 | 177.199 | 152.510 | 1.578 | 0.319 | 5.779 | 1.109 |
| modules2 | 60.000 | 24.391 | 0.407 | 10.163 | 0.500 | 0.516 | 360.879 | 361.312 | 177.759 | 152.887 | 1.577 | 9.371 | 13.173 | 1.108 |
| direct2 | 60.000 | 31.047 | 0.517 | 12.936 | 0.672 | 0.738 | 362.319 | 363.680 | 179.401 | 150.910 | 1.482 | 0.230 | 8.862 | 1.113 |
| legacy | 60.000 | 22.844 | 0.381 | 9.518 | 0.516 | 0.547 | 362.770 | 363.266 | 180.251 | 151.023 | 1.308 | 0.356 | 6.304 | 1.107 |
| frame | 60.000 | 22.344 | 0.372 | 9.310 | 0.492 | 0.531 | 361.848 | 362.414 | 178.635 | 150.998 | 1.296 | 0.033 | 5.829 | 1.106 |

[Repeat on another host](https://github.com/zemeng5208/winstrata/actions/runs/51005376830/job/157468212997) · INTEL(R) XEON(R) PLATINUM 8573C · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 459.372 | 462.078 | 518.155 | 542.949 | 0.570 |
| modules | 144 | 288 | 329.135 | 335.223 | 581.935 | 589.427 | 0.403 |
| modules2 | 144 | 288 | 449.802 | 454.621 | 578.258 | 594.480 | 0.437 |
| direct2 | 144 | 288 | 389.658 | 392.340 | 471.044 | 502.235 | 0.519 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.688 | 0.378 | 9.453 | 0.500 | 0.516 | 357.673 | 359.035 | 176.018 | 152.615 | 1.256 | 0.000 | 7.041 | 1.110 |
| direct | 60.000 | 34.188 | 0.570 | 14.245 | 0.719 | 0.800 | 359.550 | 360.559 | 176.573 | 152.587 | 1.391 | 0.000 | 5.845 | 1.083 |
| modules | 60.000 | 24.188 | 0.403 | 10.078 | 0.531 | 0.563 | 360.493 | 361.103 | 177.489 | 154.189 | 1.545 | 0.000 | 5.812 | 1.080 |
| modules2 | 60.000 | 26.219 | 0.437 | 10.924 | 0.563 | 0.625 | 360.636 | 361.402 | 177.591 | 154.748 | 1.545 | 3.154 | 9.307 | 1.080 |
| direct2 | 60.000 | 31.156 | 0.519 | 12.982 | 0.641 | 0.719 | 361.846 | 363.282 | 179.239 | 153.146 | 1.425 | 0.000 | 5.730 | 1.113 |
| legacy | 60.000 | 21.203 | 0.353 | 8.835 | 0.469 | 0.531 | 362.771 | 363.192 | 180.933 | 153.259 | 1.311 | 0.000 | 5.673 | 1.110 |
| frame | 60.000 | 22.453 | 0.374 | 9.355 | 0.484 | 0.578 | 362.104 | 362.963 | 179.374 | 153.793 | 1.264 | 0.008 | 6.001 | 1.078 |

### 2026-12-23 · 085 · Verification after overlapping configuration reads

On Windows the existing dependency worker checks service configuration for the selected programs while Process samples. Keep both observation times. Clear the selection even when preparation fails. Linux excludes the Windows command. [Targeted suites](https://github.com/zemeng5208/winstrata/actions/runs/51011553574) passed 117 tests on Windows and 115 on Ubuntu, including real services and drivers, mismatched selection and cancellation. All 28 product files matched the [desktop runs](https://github.com/zemeng5208/winstrata/actions/runs/51263773203), [four lock and recovery cases](https://github.com/zemeng5208/winstrata/actions/runs/51263818894) and the final performance run below. Reviewed the Chinese 480 px Windows window and English 1340 px Ubuntu window again. Both systems exercised the Activity and plugin detail routes, selection, pages, comparison, recheck and revocation.

Each run compared direct, shared, shared and direct phases followed by two alternating phases in opposite orders. Each run covered 288 complete graphs. The same measurement scope and decimal MB units apply.

[First concurrent configuration run](https://github.com/zemeng5208/winstrata/actions/runs/51011206478/job/157487709293) · AMD EPYC 9V74 80-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 170.938 | 173.546 | 191.515 | 208.401 | 0.402 |
| modules | 144 | 288 | 132.853 | 137.776 | 164.185 | 231.610 | 0.353 |
| modules2 | 144 | 288 | 124.819 | 129.762 | 145.465 | 148.273 | 0.311 |
| direct2 | 144 | 288 | 194.530 | 197.120 | 224.001 | 226.759 | 0.394 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.063 | 0.318 | 7.943 | 0.375 | 0.406 | 357.951 | 359.342 | 176.374 | 152.891 | 1.284 | 10.396 | 31.603 | 1.135 |
| direct | 60.000 | 24.141 | 0.402 | 10.059 | 0.500 | 0.516 | 359.915 | 360.620 | 177.310 | 153.704 | 1.419 | 0.426 | 7.873 | 1.108 |
| modules | 60.000 | 21.188 | 0.353 | 8.828 | 0.484 | 0.516 | 360.732 | 361.320 | 178.015 | 155.333 | 1.607 | 211.422 | 97.224 | 1.110 |
| modules2 | 60.000 | 18.688 | 0.311 | 7.786 | 0.375 | 0.446 | 361.057 | 361.873 | 178.218 | 154.774 | 1.643 | 0.324 | 6.439 | 1.142 |
| direct2 | 60.000 | 23.625 | 0.394 | 9.844 | 0.531 | 0.578 | 362.334 | 363.258 | 179.954 | 153.704 | 1.459 | 0.057 | 10.031 | 1.143 |
| legacy | 60.000 | 19.125 | 0.319 | 7.969 | 0.391 | 0.406 | 362.832 | 363.217 | 180.761 | 153.258 | 1.346 | 4.142 | 10.310 | 1.140 |
| frame | 60.016 | 16.922 | 0.282 | 7.049 | 0.359 | 0.391 | 362.107 | 362.697 | 179.287 | 153.233 | 1.357 | 0.546 | 7.387 | 1.110 |
| mix | 60.000 | 23.063 | 0.384 | 9.609 | 0.484 | 0.531 | 362.649 | 363.180 | 180.127 | 154.241 | 1.514 | 0.000 | 6.328 | 1.109 |
| mix2 | 60.000 | 21.484 | 0.358 | 8.952 | 0.469 | 0.572 | 363.043 | 363.782 | 180.294 | 154.522 | 1.514 | 0.000 | 6.164 | 1.109 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 242 / 274 ms direct and 161 / 217 ms shared. From process completion to the first page it was 64 / 92 and 3 / 52 ms respectively. Each interval is summarized independently.

[Retest after preparation cleanup](https://github.com/zemeng5208/winstrata/actions/runs/51263722696/job/158351669678) · AMD EPYC 7763 64-Core Processor · 4 logical processors, 17174.36 MB.

| Phase | Pages | Module rows | Median first page ms | Median complete ms | P95 ms | Max ms | Mean cores |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 266.188 | 269.799 | 303.447 | 312.202 | 0.508 |
| modules | 144 | 288 | 182.138 | 189.173 | 215.752 | 235.461 | 0.476 |
| modules2 | 144 | 288 | 163.153 | 170.185 | 219.560 | 226.525 | 0.436 |
| direct2 | 144 | 288 | 293.698 | 297.539 | 320.228 | 338.010 | 0.498 |

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.891 | 0.365 | 9.121 | 0.469 | 0.493 | 357.446 | 358.814 | 175.640 | 150.937 | 1.284 | 0.356 | 7.369 | 1.135 |
| direct | 60.000 | 30.500 | 0.508 | 12.708 | 0.650 | 0.734 | 359.582 | 360.215 | 176.637 | 150.661 | 1.420 | 0.000 | 5.820 | 1.139 |
| modules | 60.000 | 28.563 | 0.476 | 11.901 | 0.625 | 0.672 | 360.322 | 360.919 | 177.136 | 151.979 | 1.574 | 342.558 | 103.544 | 1.081 |
| modules2 | 60.000 | 26.141 | 0.436 | 10.892 | 0.538 | 0.578 | 360.542 | 361.226 | 177.754 | 152.539 | 1.664 | 1.284 | 8.547 | 1.110 |
| direct2 | 60.000 | 29.906 | 0.498 | 12.461 | 0.641 | 0.672 | 361.761 | 362.848 | 179.385 | 151.469 | 1.422 | 0.242 | 6.832 | 1.110 |
| legacy | 60.000 | 21.875 | 0.365 | 9.115 | 0.453 | 0.516 | 362.687 | 363.057 | 180.592 | 151.582 | 1.342 | 0.000 | 6.218 | 1.137 |
| frame | 60.000 | 22.172 | 0.370 | 9.238 | 0.453 | 0.500 | 361.652 | 362.115 | 178.513 | 151.557 | 1.296 | 0.033 | 6.152 | 1.106 |
| mix | 60.000 | 29.172 | 0.486 | 12.155 | 0.609 | 0.754 | 362.408 | 362.996 | 179.358 | 151.446 | 1.479 | 3.163 | 10.363 | 1.078 |
| mix2 | 60.000 | 28.484 | 0.475 | 11.868 | 0.641 | 0.656 | 362.346 | 362.848 | 179.585 | 151.446 | 1.515 | 0.057 | 7.160 | 1.110 |

The two alternating phases (mix and mix2) each used 24 direct and 24 shared requests, with the starting order reversed. Each phase returned 144 pages, 288 module rows and 192 selected process instances, with 48 exclusions and no partial results. Across 48 requests per path, median / p95 for complete graphs was 364 / 410 ms direct and 204 / 286 ms shared. From process completion to the first page it was 97 / 157 and 4 / 70 ms respectively. Each interval is summarized independently.

In the last run, each separate path used two 60 s phases. Phase means changed from 0.503 to 0.456 CPU cores and 360.671 to 360.432 MB RSS for direct and shared respectively. Logical reads rose from 151.065 to 152.259 MB and logical writes from 1.421 to 1.619 MB. The two shared phases recorded 103.544 and 8.547 MB of VM disk writes. Other processes contribute, so attribution to the application and physical SSD wear remain unknown. Pulse stopped in 44.180 ms and all processes in 1056.171 ms. Reopened settings and verified 2,800 real memory observations. Remaining coverage is tracked in [OI-066](OPEN_ITEMS.md#oi-066) and [OI-067](OPEN_ITEMS.md#oi-067).

### 085 · First candidate and corrected branch

[#94](https://github.com/zemeng5208/winstrata/pull/94) · `15d74ebe4ee47640aa2958a78652fd80ecf677cd` · `e3a784f7af3e1b0f05f5a127bfd3bee63ef4eb8c` · 54/54 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/51266670564) · [Isolation and history](https://github.com/zemeng5208/winstrata/actions/runs/51266868423) · [Native and GUI](https://github.com/zemeng5208/winstrata/actions/runs/51266907088) · [Shared readers](https://github.com/zemeng5208/winstrata/actions/runs/51266943769) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51266825359) · [Program dependencies](https://github.com/zemeng5208/winstrata/actions/runs/51266779510).

Windows passed 426 tests and Ubuntu passed 397. Alternating complete reads improved from 267 to 176 ms median and 293 to 223 ms p95. Returned the PR to draft under [ERR-167](ERRORS.md#err-167). Reread AG-65 at `15d74ebe4ee47640aa2958a78652fd80ecf677cd`. Continue from that commit on `pr/085-process-modules` with identical product and tests. Independently verify the new parents, tree and all checks.

<a id="post-084"></a>

### 084 candidate and merged main · 2026-12-22 UTC

[#93](https://github.com/zemeng5208/winstrata/pull/93) used base `a10b3c06` and head `936c2d8c717ba6e70799ff0e1515ce4dab6e9bd2`. Reviewed all 29 files and discussion. Under delegated AG-24 upgrade authority [confirmed the head](https://github.com/zemeng5208/winstrata/pull/93#issuecomment-7939508178) and merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/50988816680) and protected checks passed. Candidate `f9572e70dc04d31f25819e78ccc59b182f5f3461` and main `b5f403ae28d902e50c3d3957c5dc0e4aace320c2` have the same parents and tree `291b939eace06a2f07502d2a100848ec694e7d0a`. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/50989023355) passed.

- Candidate 46/46 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/50752608359) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/50752757589) · [Native views](https://github.com/zemeng5208/winstrata/actions/runs/50752790374) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/50752822461) · [Live frames and recovery](https://github.com/zemeng5208/winstrata/actions/runs/50752721968).
- Main 46/46 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/50989023343) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/50989172341) · [Native views](https://github.com/zemeng5208/winstrata/actions/runs/50989208310) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/50989247935) · [Live frames and recovery](https://github.com/zemeng5208/winstrata/actions/runs/50989135083).
- Each passed 416 Windows and 388 Ubuntu tests, 18 WebView2 launches, recovery on both manual views, privacy, history and isolation. [ERR-160](modules/desktop.md#err-160) was fixed and the 083 main regression retested. [ERR-161](modules/desktop.md#err-161) did not recur. Track real client cold start under [ERR-147](modules/desktop.md#err-147).
- Each Windows Server 2022 host used an AMD EPYC 7763 with 4 logical processors and 17,174.36 MB. Each phase checked 25 running plugins 66 times and tracked 45 processes. Memory, I/O and growth use decimal MB. Process counters include pipes. VM disk traffic includes other workloads. Physical SSD wear is unknown. Native measurements cannot quantify UI polling.

[Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50752721968/job/156613095872) used 96 then 48 calls for 48 requests. Median went from 1.440 to 0.799 ms and P95 from 2.083 to 1.137 ms. Each of 48 frames matched once among 1558 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.313 | 0.389 | 9.714 | 0.500 | 0.594 | 358.137 | 359.481 | 175.845 | 150.783 | 1.293 | 0.050 | 8.155 | 1.143 |
| shared | 60.000 | 22.094 | 0.368 | 9.206 | 0.484 | 0.523 | 358.803 | 359.481 | 175.918 | 151.463 | 1.356 | 0.000 | 5.984 | 1.110 |
| readers | 60.000 | 23.172 | 0.386 | 9.655 | 0.516 | 0.516 | 359.368 | 359.784 | 176.569 | 152.477 | 1.357 | 0.000 | 6.062 | 1.111 |
| legacy | 60.000 | 21.734 | 0.362 | 9.056 | 0.438 | 0.469 | 359.615 | 360.194 | 176.790 | 151.023 | 1.312 | 3.163 | 9.794 | 1.110 |
| frame | 60.000 | 22.531 | 0.376 | 9.388 | 0.516 | 0.531 | 360.733 | 361.869 | 178.412 | 150.998 | 1.301 | 0.057 | 7.590 | 1.111 |

[Main](https://github.com/zemeng5208/winstrata/actions/runs/50989135083/job/157415239194) used 96 then 48 calls for 48 requests. Median went from 1.520 to 0.796 ms and P95 from 1.908 to 1.063 ms. Each of 48 frames matched once among 1560 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.141 | 0.386 | 9.642 | 0.493 | 0.547 | 357.734 | 358.777 | 175.458 | 150.938 | 1.258 | 0.045 | 6.623 | 1.112 |
| shared | 60.000 | 22.453 | 0.374 | 9.355 | 0.469 | 0.500 | 358.260 | 358.838 | 175.097 | 151.463 | 1.358 | 0.033 | 5.734 | 1.112 |
| readers | 60.000 | 22.750 | 0.379 | 9.479 | 0.484 | 0.547 | 358.894 | 359.326 | 175.899 | 152.172 | 1.359 | 0.000 | 5.767 | 1.113 |
| legacy | 60.000 | 23.203 | 0.387 | 9.668 | 0.516 | 0.547 | 359.205 | 359.854 | 176.130 | 151.023 | 1.315 | 3.163 | 9.872 | 1.113 |
| frame | 60.000 | 22.125 | 0.369 | 9.219 | 0.453 | 0.469 | 360.236 | 361.107 | 177.852 | 151.041 | 1.304 | 0.057 | 6.873 | 1.113 |

<a id="pr-084"></a>

## 2026-12-21 · Plan 084 · The first reading after resume in manual mode

Base [083](#post-083) `a10b3c06f26f09d29d2671c973bff853396495e1`. Reread handover, all open items, errors, architecture, interfaces, acceptance and AG-65 at `912e4091b3ed75a8d037e77b069198542519a30a`. Under the delegated AG-24 upgrade, follow 083 with a focused fix for [ERR-160](modules/desktop.md#err-160). The order test retains every previous entry and requires exactly 85 plans. Platform implementations, interfaces, dependencies and build boundaries are unchanged.

- On [three of four original main hosts](https://github.com/zemeng5208/winstrata/actions/runs/50749270677), the new process answered successfully before the first measurement. Manual mode checked only status afterwards. Reuse the [shared query and timer](../architecture/PULSE.md#live-frame). Allow at most four more reads for a successful empty frame from the same instance. Stop on the first sample. Open Telemetry from Overview to refresh. Reviewed manual and timed refresh, baseline, older replies, errors, locking, navigation and process replacement. No sampling, saving, new grants or history appends.
- [Hosted rebuild](https://github.com/zemeng5208/winstrata/actions/runs/50750106046) passed 13 frontend tests and verified eight asset hashes. Reused [existing components](GUI_SOURCES.md). [Ten Windows Server 2022 and Ubuntu 24.04 checks](https://github.com/zemeng5208/winstrata/actions/runs/50750240647) covered both languages, three themes, 14 widths, both sidebar states, automatic lock and recovery on both views. Three Windows cases saw the first frame on the second read and one saw it immediately. No further polls in 1.4 s. One missing page at startup passed with the original deadline on repeat. See [ERR-161](modules/desktop.md#err-161).
- [Independent checks](https://github.com/zemeng5208/winstrata/actions/runs/50751795966) covered both views on a normal Windows return and a rapid Ubuntu return. Test page discovery took 4863 to 7517 ms. All four confirmed a new instance, real samples, no further manual polling and saving off. Discovery timing cannot establish client startup acceptance.
- [All 25 plugins](https://github.com/zemeng5208/winstrata/actions/runs/50751215105/job/156608363599) ran separately on Windows Server 2022, INTEL(R) XEON(R) PLATINUM 8573C, 4 logical processors and 17174.36 MB. Each phase checked all plugins 66 times and tracked 45 processes. For 48 requests, calls went from 96 to 48, median from 1.085 to 0.647 ms and P95 from 1.582 to 0.823 ms. Shutdown took 879.958 ms. Each of 48 frames matched once among 1578 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.000 | 0.350 | 8.750 | 0.422 | 0.446 | 358.563 | 359.735 | 176.492 | 153.173 | 1.344 | 20.978 | 55.304 | 1.138 |
| shared | 60.000 | 20.938 | 0.349 | 8.724 | 0.438 | 0.484 | 359.145 | 359.862 | 175.988 | 153.699 | 1.351 | 0.062 | 87.114 | 1.105 |
| readers | 60.000 | 20.797 | 0.347 | 8.665 | 0.422 | 0.469 | 359.799 | 360.301 | 176.990 | 153.846 | 1.350 | 0.033 | 5.808 | 1.105 |
| legacy | 60.000 | 21.109 | 0.352 | 8.796 | 0.438 | 0.531 | 359.958 | 360.554 | 176.973 | 153.259 | 1.305 | 0.000 | 5.968 | 1.104 |
| frame | 60.000 | 21.375 | 0.356 | 8.906 | 0.462 | 0.500 | 360.966 | 361.931 | 178.428 | 152.675 | 1.295 | 3.163 | 10.183 | 1.105 |

Memory, I/O and growth use decimal MB. Process logical I/O includes pipes. VM disk I/O includes other workloads. Physical SSD wear is unknown. The native comparison cannot quantify UI retry costs. Windows 10/11 clients and all eight families remain under [OI-067](OPEN_ITEMS.md#oi-067).

<a id="post-083"></a>

### 083 candidate and merged main · 2026-12-21 UTC

[#92](https://github.com/zemeng5208/winstrata/pull/92) used base `f95ee21c` and head `912e4091b3ed75a8d037e77b069198542519a30a`. Reviewed all 39 paths, [confirmed the head](https://github.com/zemeng5208/winstrata/pull/92#issuecomment-7904152595) under delegated AG-24 authority and merged normally after [policy approval](https://github.com/zemeng5208/winstrata/actions/runs/50746000616). Candidate `23fe87af60db306987130cc4223d3f4b048fe7b6` and main `a10b3c06f26f09d29d2671c973bff853396495e1` have matching parents and tree `d44467700cef24ef645bfb3f77dca705e01064c8`. [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/50746117572) passed.

- Candidate 40/40 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/50744108934) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/50744249322) · [Native views](https://github.com/zemeng5208/winstrata/actions/runs/50744279171) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/50744305976) · [Live frames](https://github.com/zemeng5208/winstrata/actions/runs/50744211460). Windows passed 416 tests and Ubuntu 388. Compared 10,043 exact values in both directions in 1.406 s. Encrypted and mixed-write checks reopened 6,864 and 6,776 points across 21 series respectively.
- Main 39/40 · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/50746117603) · [Artifacts and history](https://github.com/zemeng5208/winstrata/actions/runs/50748017832) · [Native views](https://github.com/zemeng5208/winstrata/actions/runs/50747989441) · [Shared reads](https://github.com/zemeng5208/winstrata/actions/runs/50748045164) · [Live frames](https://github.com/zemeng5208/winstrata/actions/runs/50747946279). Workspace totals remained 416 and 388. The original deadline passed after two first-attachment timeouts. Retain the [four independent workspace comparisons](modules/desktop.md#err-147). Both revisions completed 18 WebView2 launches each. Windows Telemetry failed manual recovery twice after unlock under [ERR-160](modules/desktop.md#err-160). Verify the 084 fix before the next merge.
- Both Windows Server 2022 hosts used a Xeon Platinum 8573C, 4 logical processors and 17,174.36 MB. Each phase checked all 25 plugins 66 times and tracked 45 processes. Memory, I/O and growth use decimal MB. Process counters include pipes and VM disk traffic includes other workloads. Physical SSD wear is unknown. Measurements are separate from GUI checks.

[Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50744211460/job/156586160096) used 96 then 48 calls for 48 requests. Median and P95 went from 1.235 and 1.656 ms to 0.719 and 0.936 ms. Each of 48 frames matched once among 1,578 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.359 | 0.373 | 9.316 | 0.453 | 0.469 | 356.779 | 358.031 | 175.376 | 152.055 | 1.285 | 0.336 | 29.913 | 1.136 |
| shared | 60.000 | 21.578 | 0.360 | 8.991 | 0.453 | 0.469 | 357.399 | 358.064 | 174.983 | 152.579 | 1.352 | 0.389 | 6.193 | 1.106 |
| readers | 60.000 | 23.313 | 0.389 | 9.714 | 0.508 | 0.547 | 358.035 | 358.355 | 175.825 | 154.404 | 1.358 | 334.391 | 97.035 | 1.112 |
| legacy | 60.000 | 22.078 | 0.368 | 9.199 | 0.453 | 0.500 | 358.371 | 359.203 | 176.144 | 153.258 | 1.347 | 8.696 | 13.268 | 1.141 |
| frame | 60.000 | 21.875 | 0.365 | 9.115 | 0.446 | 0.493 | 359.596 | 360.718 | 177.917 | 153.232 | 1.397 | 1.025 | 7.404 | 1.146 |

[Main](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156597971656) with the same call counts went from 1.238 and 1.675 ms to 0.742 and 0.953 ms. Each of 48 frames matched once among 1,558 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.281 | 0.371 | 9.284 | 0.438 | 0.547 | 357.607 | 358.896 | 174.836 | 152.615 | 1.349 | 0.181 | 7.879 | 1.143 |
| shared | 60.000 | 21.750 | 0.363 | 9.063 | 0.453 | 0.500 | 358.196 | 358.826 | 174.685 | 153.140 | 1.355 | 0.008 | 6.418 | 1.109 |
| readers | 60.000 | 22.234 | 0.371 | 9.264 | 0.453 | 0.469 | 358.912 | 359.297 | 175.467 | 153.846 | 1.355 | 0.000 | 5.988 | 1.110 |
| legacy | 60.000 | 21.109 | 0.352 | 8.796 | 0.438 | 0.484 | 359.482 | 360.088 | 176.225 | 153.259 | 1.310 | 3.154 | 9.450 | 1.109 |
| frame | 60.000 | 22.266 | 0.371 | 9.277 | 0.484 | 0.531 | 360.441 | 361.255 | 177.459 | 152.675 | 1.264 | 0.057 | 7.594 | 1.078 |

<a id="pr-083"></a>

## 2026-12-21 · Plan 083 · Identify one Pulse sample across two views

Base [082](../roadmap/PLAN.md#pr-082) `f95ee21ce9c15ea2271d1b6334798ca3e9b90b43`. Reread handover, progress, all open items and errors, architecture, interfaces, testing, acceptance and AG-65 at `57abd3e82305f0660b225df2da72c3f85cc1f4a4`. Early diagnostics used 081. Plan 082 covered first-party licensing. Continue the delegated upgrade under AG-24 at 083 with 84 ordered entries. Preserve isolation, Windows behavior, protection and deadlines.

- The [live frame](../architecture/PULSE.md#live-frame) uses the existing worker, counter, permission and 1,024-byte limit. One host call retrieves the sequence, sample time, up to eight readings and current save progress. Preserve compatibility for old collectors and oversized frames. Keep history, sensor cadence and cache rules, and dependencies. Review covered repeated reads, equal values from new frames, integer precision, allowed fields, pause, instance changes and clearing on lock. Health and Budget retain host process accounting.
- [Validation on the updated base](https://github.com/zemeng5208/winstrata/actions/runs/50742126736) passed 49 focused tests on Windows Server 2022 and 55 on Ubuntu 24.04 including the pause denial in [ERR-155](modules/core.md#err-155). Both hosts automatically locked each view with manual refresh. Saving required a separate restart after unlock. Eight of nine jobs passed. Linux detected overflow. The [rebuild](https://github.com/zemeng5208/winstrata/actions/runs/50742656168) passed 12 UI tests and all eight asset hashes matched. Reused [existing components and layout](GUI_SOURCES.md) to wrap tables and actions.
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878968) and [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878586) opened Telemetry from Overview and passed both languages, three themes, 14 widths, both sidebar states, Health, Budget, pause, resume and deselection. Each made 24 rapid requests and matched rows and timestamps by sequence. See [ERR-157](modules/desktop.md#err-157), [ERR-158](modules/desktop.md#err-158) and [ERR-159](modules/desktop.md#err-159).
- [Five phases](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551081) ran on Windows Server 2022, Xeon Platinum 8573C, four logical processors and 17,174.36 MB. Each phase tracked 45 processes and verified all 25 plugins 66 times. After regular, single-reader and grouped-reader phases, compare 48 legacy queries with 48 frame queries. Host calls fell from 96 to 48. Median fell from 1.119 to 0.681 ms and P95 from 1.561 to 0.916 ms. Exit took 953.455 ms. Each of the 48 observed frames matched exactly once among 1,582 reopened memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.375 | 0.356 | 8.906 | 0.422 | 0.422 | 357.546 | 358.846 | 175.457 | 152.614 | 1.286 | 5.323 | 23.634 | 1.137 |
| shared | 60.000 | 19.078 | 0.318 | 7.949 | 0.391 | 0.422 | 358.175 | 358.883 | 175.054 | 153.697 | 1.348 | 0.336 | 6.722 | 1.103 |
| readers | 60.000 | 21.172 | 0.353 | 8.822 | 0.460 | 0.508 | 358.797 | 359.444 | 175.650 | 154.963 | 1.352 | 334.177 | 97.310 | 1.106 |
| legacy | 60.000 | 20.328 | 0.339 | 8.470 | 0.438 | 0.531 | 359.254 | 359.944 | 176.351 | 153.258 | 1.304 | 0.116 | 7.206 | 1.103 |
| frame | 60.000 | 20.516 | 0.342 | 8.548 | 0.406 | 0.469 | 360.187 | 361.267 | 177.718 | 153.232 | 1.329 | 8.785 | 13.349 | 1.135 |

Memory and I/O use decimal MB. Summed RSS may count shared pages more than once. Process logical I/O includes pipes. VM disk counters include other programs. Load varied and the run does not establish a reduction in machine writes. Physical SSD wear is unknown. [OI-067](OPEN_ITEMS.md#oi-067) retains Windows 10/11 hardware and the remaining consumers.

<a id="post-081"></a>

### 081 candidate and merged main · 2026-12-21 UTC

[#89](https://github.com/zemeng5208/winstrata/pull/89) on `9ecc0d8e` with head `57abd3e82305f0660b225df2da72c3f85cc1f4a4`. Candidate `a0d78c09f0ec613dbafc2ea1396aefc93d8da179` and main `c5303f35396d41591f6df23fb831538c97755ec5` share both parents and tree `c80a612904a248ed69a77614e8e72ca95c1314bc`. Reviewed 40 paths and discussions. The owner delegated [confirmation](https://github.com/zemeng5208/winstrata/pull/89#issuecomment-7898241459) under AG-24 and specifically authorized retrying the ordinary protected merge after [policy](https://github.com/zemeng5208/winstrata/actions/runs/50704971114) passed. All protections remained active.

- [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50703724424) · [10 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50703785672) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50703813814) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50703834138)
- [Main](https://github.com/zemeng5208/winstrata/actions/runs/50705229320) · [10 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50705288397) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50705310859) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50705336408)
- Each 31-job set passed, including 414 tests on Windows Server 2022 and 386 on Ubuntu 24.04. Main covered 18 WebView2 launches. Both hosts served 36 requests from six real samples each. All 10,043 history points matched in both directions. Encrypted history covered 7,007 and 6,765 points across 21 series with lock and reopen.
- [Windows main](https://github.com/zemeng5208/winstrata/actions/runs/50705336408/job/156463445280) used EPYC 9V74, four logical processors and 17,174.36 MB. Each 60 s phase tracked 45 processes and checked all 25 plugins running 66 times. The 288 readers shared 48 samples with 1,152 deliveries, 288 exclusions, no partial results and no remaining readers. Grouped request median was 260.325 ms and P95 was 403.093 ms. Exit took 751 ms. Reopened 961 memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.422 | 0.324 | 8.092 | 0.375 | 0.453 | 358.846 | 360.239 | 175.586 | 152.614 | 1.278 | 4.789 | 33.645 | 1.130 |
| shared | 60.000 | 18.250 | 0.304 | 7.604 | 0.359 | 0.391 | 359.232 | 359.916 | 175.302 | 153.207 | 1.383 | 0.061 | 6.353 | 1.134 |
| readers | 60.000 | 19.188 | 0.320 | 7.995 | 0.375 | 0.391 | 359.986 | 360.436 | 176.183 | 154.404 | 1.382 | 0.057 | 5.800 | 1.133 |

Memory and I/O use decimal MB. Process counts include pipes and VM disk counters include other processes. Physical SSD wear is unknown. Separate policy validation of concurrent #90 failed under [ERR-156](ERRORS.md#err-156). [082 / #91](https://github.com/zemeng5208/winstrata/pull/91) then updated first-party licensing. [Main](https://github.com/zemeng5208/winstrata/actions/runs/50714650724) `f95ee21c` and [policy](https://github.com/zemeng5208/winstrata/actions/runs/50714650733) passed. After #90 ended, the [original policy rerun](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156578560644) passed against current main.

<a id="pr-081"></a>

## 2026-12-21 · Plan 081 · Group views pending the next sample

Base [080 main](#post-080) `9ecc0d8e`. AG-24 delegation covers development, review and normal protected merges. Reread handover, progress, errors, all open items, architecture, interfaces, tests, acceptance and AG-65 at `7eaab02877a75aa336bbf3d231f5e9f592425415`. Append 081 to the exact roadmap order and raise the asserted count to 82. Keep all gates, test conditions and deadlines intact.

- Reviewed [registration and delivery](../architecture/PLUGINS.md#activity-readers). The original desktop session lock serialized requests. Check the local session and command shape first. Register up to 16 requests per host with the same two provider instances and fixed projection. Registration grants no read access. Recheck each delivery under the original session lock. Seal the group before Process receives `take`. Later requests need another measurement. The original 3 s begins at first registration. Cancellation, revocation and last delivery release associated data. No additional service, dependency, history point or platform branch.
- [Build and assets](https://github.com/zemeng5208/winstrata/actions/runs/50701067556) covered 11 UI checks and eight asset hashes. The [first seven jobs](https://github.com/zemeng5208/winstrata/actions/runs/50701410266) and [final nine jobs](https://github.com/zemeng5208/winstrata/actions/runs/50701833780) passed. Windows Server 2022 and Ubuntu 24.04 passed 29 and 31 targeted native tests respectively. Checked different workspaces, incorrect PIDs, limits, cancellation, regrant, registrations during pause, shutdown and release.
- Open Running apps in scope from plugin details or Activity using the [shared UI](GUI_SOURCES.md). [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264031) and [Linux](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264312) covered two languages, three themes, 14 widths, sidebar states and 4→1→0→1 instances. Six rounds of six requests per platform took six and nine actual samples respectively. Requests arriving after the sampling boundary received a new sequence. Four privacy jobs covered automatic lock with dashboard refresh off, unlock, recovery and each provider exiting separately. Old results cleared and the peer survived.
- [All-plugin measurements](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264511) on Windows Server 2022, EPYC 7763, 4 logical CPUs, 17,174.36 MB and Microsoft Virtual Disk. Each phase tracked 45 processes and checked all 25 plugins running 66 times. Compare no view, 48 single views and 48 batches of six registrations. Single and grouped median batch times were 567.583 and 624.492 ms with P95 of 825.777 and 885.751 ms. Across 288 requests, 48 samples served 1,152 authorized row deliveries with 288 exclusions, no outstanding requests and no partial results. Full exit took 893.428 ms. Reopen verified 930 memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.422 | 0.390 | 9.759 | 0.492 | 0.531 | 357.512 | 358.769 | 175.829 | 150.379 | 1.255 | 0.000 | 7.950 | 1.110 |
| shared | 60.000 | 22.719 | 0.379 | 9.466 | 0.453 | 0.516 | 357.932 | 358.593 | 175.336 | 150.903 | 1.355 | 0.000 | 6.013 | 1.109 |
| readers | 60.000 | 23.516 | 0.392 | 9.798 | 0.484 | 0.539 | 358.871 | 359.420 | 176.263 | 152.169 | 1.320 | 0.000 | 5.591 | 1.078 |

Memory and I/O use decimal MB. Summed RSS may count shared pages more than once. Logical I/O includes pipes. VM disk counters include other processes. Physical SSD wear is unavailable. Only simultaneous requests with the same projection were verified here. [OI-067](OPEN_ITEMS.md#oi-067) tracks additional fields, precision, consumers, eight source families and client environments.

<a id="post-080"></a>

### 080 candidate and merged main · 2026-12-21 UTC

[#88](https://github.com/zemeng5208/winstrata/pull/88) on `7110095b` with head `0f7558463518fab3a4ffe29c1d76c4a5af0134be`. Candidate `2b043ca0f334401615919840bb9f2efe5ded5077` and main `9ecc0d8e3fd94f9bf4a6f9b05d174dc70f852fea` share the same parents and tree `c08a5d39d1be7ff1746c9fd4d3e9745841710775`. Reviewed 63 paths, dependencies and threads. Under AG-24 the owner delegated [confirmation of the reviewed head](https://github.com/zemeng5208/winstrata/pull/88#issuecomment-7897513145) and [policy](https://github.com/zemeng5208/winstrata/actions/runs/50700313554) passed before a normal protected merge.

- [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50214158090) · [10 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50214262366) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50214289006) · [9 sharing jobs](https://github.com/zemeng5208/winstrata/actions/runs/50214272157).
- [Main](https://github.com/zemeng5208/winstrata/actions/runs/50700415430) · [10 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50700506994) · [9 jobs](https://github.com/zemeng5208/winstrata/actions/runs/50700530446) · [9 sharing jobs](https://github.com/zemeng5208/winstrata/actions/runs/50700559689).

Both sets of 31 jobs passed, including 413 Windows tests, 385 Linux tests and the aggregate. First WebView2 attachments on main took 5.996, 5.442 and 5.594 s. Keep the earlier [ERR-147](modules/desktop.md#err-147) failure and pending client coverage. Ubuntu font downloads took 523 s within the existing limit. A separate [timing check](https://github.com/zemeng5208/winstrata/actions/runs/50701710967) passed. Main verified 10,043 history values in each direction and two mixed runs across 21 series after reopening and unlocking.

[Main measurements](https://github.com/zemeng5208/winstrata/actions/runs/50700559689/job/156448188101) on Windows Server 2022, EPYC 9V74, 4 logical CPUs and 17,174.36 MB. Each 60 s phase tracked 45 processes and checked all 25 plugins running 66 times. Across 48 requests, 192 rows, 48 out-of-scope exclusions and zero partial results. Median 252.028 ms and P95 371.496 ms. Exit took 771.693 ms. Reopen verified 604 memory samples.

| Phase | Mean cores | Mean RSS | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|
| regular | 0.316 | 357.222 | 152.614 | 1.138 | 0.172 | 6.930 | 1.006 |
| shared | 0.307 | 357.783 | 154.256 | 1.317 | 339.126 | 122.410 | 1.076 |

Sizes use decimal MB. Logical I/O includes pipes. VM disk counters include unrelated work. In second 26 of shared sampling, the VM wrote 84.558 MB while tracked logical writes were 0.00209 MB. The spike cannot be attributed to WinStrata. Physical SSD wear is unknown.

<a id="pr-080"></a>

## 2026-12-18 · Plan 080 · Process and Apps share one sample

Base [079 main](#post-079) `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1`. Apply the AG-24 delegation for development, self-review and normal protected merges. Reread handover, progress, errors, open items, applicable standards, architecture, interfaces, tests, acceptance and AG-65 at `fbd6ba69efcfc36d400e57c97ca8aca1d837f57f`. Append 080 in order and increase the exact roadmap assertion to 81. Preserve policy, deadlines, assertions and the 079 failure count and marker diagnostics.

- [U04](../roadmap/UPGRADE.md#collection) starts with [Process and Apps](../architecture/PLUGINS.md#shared-activity). Select a program folder and process observation in Settings, enable both plugins in Plugins and start live monitoring. Open Running apps in scope from the plugin details or Activity. Take the next real sample, check each row and group by program path. Reuse the existing worker, market, themes and [shared UI](GUI_SOURCES.md). Preserve background events and history. Exclude diagnostic scripts from the product.
- [Ten integrated jobs](https://github.com/zemeng5208/winstrata/actions/runs/50210830905) passed. Windows Server 2022 and Ubuntu 24.04 built with `-Dwarnings`, then ran two focused sharing tests, 14 desktop activation cases and complete Process and Apps tests on each. Covered multiframe UTF-8, real processes, namesakes outside scope, filtering, path injection and stale PID denial, pause, failure recovery, revocation and absence of plaintext inventories. See [ERR-151–153](modules/strata-apps.md#err-151).
- [Seven final GUI jobs](https://github.com/zemeng5208/winstrata/actions/runs/50211408258) passed, including a build, 11 UI checks and verification of eight asset hashes. Use normal navigation on both targets. Exercise two languages, three themes, 14 widths, sidebar states, clearing, resampling, empty results and four, one, zero then one instance. With dashboard refresh disabled, verify automatic lock, clearing, unlock and guided recovery. Exit Apps and Process separately and restart only the faulted provider. See [ERR-154](modules/desktop.md#err-154).
- [All-plugin control](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636625) ran on Windows Server 2022, EPYC 7763, 4 logical CPUs, 17,174.36 MB and Microsoft Virtual Disk. All 25 plugins ran for 66 checks per phase. Track 45 processes excluding the measurement process, four instances and a namesake outside scope. Compare no requests with 48 shared requests. Verified 192 rows, 48 exclusions, 48 program groups and zero partial results. Latency was 334.537 ms median, 495.232 ms P95 and 504.163 ms maximum. A fresh sample was empty after the fixtures exited. Pulse and all plugins exited in 41.007 and 830.488 ms. Reopening verified 641 real memory points.

| Phase | Seconds | CPU s | Mean cores | Host % | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Data growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.031 | 0.384 | 9.596 | 0.453 | 0.516 | 358.312 | 359.309 | 176.018 | 150.937 | 1.282 | 0.366 | 7.394 | 1.133 |
| shared | 60.000 | 23.031 | 0.384 | 9.596 | 0.453 | 0.516 | 358.907 | 359.662 | 175.717 | 152.020 | 1.385 | 0.262 | 6.795 | 1.136 |

Sizes are decimal MB. Summed RSS can count shared pages more than once. Private commit is separate. Process logical I/O includes pipes. VM disk counters include all processes. Physical SSD writes and wear are unknown. On-demand plugins can be idle. Rescue authorization remains off. GUI measured separately. Short runs cannot establish client or sustained acceptance. See [OI-067](OPEN_ITEMS.md#oi-067) for eight sources, concurrency and remaining verification. Actual merge candidate, protected checks and main pending.

Initial candidate `582da4a6` has parents `7110095b` and `7eaab028`, tree `f87e1628`. Reread AG-65 at `7eaab02877a75aa336bbf3d231f5e9f592425415`. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/50212545885) passed 413 Windows and 385 Linux tests plus aggregation. All ten [isolation, encryption and query checks](https://github.com/zemeng5208/winstrata/actions/runs/50212621479) passed. Verified 10,043 large values in each direction and reopened 7,007 and 6,996 measured points in separate runs. One first window timed out in the [native GUI and sampler checks](https://github.com/zemeng5208/winstrata/actions/runs/50212646038). All nine passed after the [ERR-147](modules/desktop.md#err-147) retest. All nine [sharing and privacy jobs](https://github.com/zemeng5208/winstrata/actions/runs/50212680402) passed.

[Initial candidate](https://github.com/zemeng5208/winstrata/actions/runs/50212680402/job/154860790879) with all 25 plugins, four EPYC 9V45 logical CPUs and 17,174.36 MB. Tracked 45 processes across 66 checks in each 60 s phase. Regular and shared averages were 0.290 and 0.302 cores, RSS 357.985 and 358.457 MB, logical reads/writes 154.852/1.283 and 155.375/1.385 MB, VM disk reads/writes 0.000/6.648 and 3.154/8.979 MB under the definitions above. The 48 requests had a 441.849 ms median and 644.348 ms P95. Returned 192 rows with 48 exclusions and no partial results.

<a id="pr-079"></a>

## 2026-12-16 · Plan 079 · Sampler pause, resume and desktop status

Base `41cdf998` after 078. Apply the owner's delegation for development, review and normal protected merges under AG-24. Reread the handover, progress, open items, errors, standards, architecture, interfaces, acceptance and AG-65 at `914247bb8afdc1077c5e293bba1d3691fa63dcc3`. Keep the U04 Process and Apps pilot separate. Append 079 to the order test and its exact count. No gate or timeout changes.

Self-review covered Core, all three samplers, the desktop bridge, market, generated assets and existing assertions. Ordinary host shutdown could skip the final checkpoint. Reuse bounded Pulse shutdown and keep forced cleanup on timeout. See [ERR-144 through 146](modules/core.md#err-144). After correcting the borrowed ID and test root collision, run `cargo build --locked --workspace`, `cargo test --locked -p winstrata-desktop --test plugin_activation` and the three `--test observe` suites on [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450131697) and [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450132271). All 13 desktop integrations passed per host, including three simultaneous samplers, shutdown, reopen and count, marker and process release checks. Four rounds of individual drops and failed write controls passed on both hosts. Only isolated validation branches contain the probes.

On the first [#87](https://github.com/zemeng5208/winstrata/pull/87) candidate `584e4f25`, Linux passed 381 tests. Windows hit [ERR-147](modules/desktop.md#err-147) during WebView2 controller attachment and passed 409 tests on the same commit on rerun. [Three hosts](https://github.com/zemeng5208/winstrata/actions/runs/49808139901) passed 18 window, tray and exit checks. [Ten build, history and all-plugin checks](https://github.com/zemeng5208/winstrata/actions/runs/49807196553) and [six sampler checks](https://github.com/zemeng5208/winstrata/actions/runs/49807247896) passed. Reread AG-65 at `2755036221e84f6160708f6dcd9fb559622aba35`. Add Windows debug and test diagnostics with the same 10 s limit. Revalidate the revised candidate and actual main independently.

2026-12-17 · Reread the handover, progress, open items, errors, standards and AG-65 at `3e70881f51adc7a35a9e1e27444b192622d0e898`. The [second candidate](https://github.com/zemeng5208/winstrata/actions/runs/49809170403) `479896a4` reproduced [ERR-147](modules/desktop.md#err-147). The [GUI and sampler jobs](https://github.com/zemeng5208/winstrata/actions/runs/49809322023) also identified [ERR-148](modules/desktop.md#err-148) and passed all nine jobs on retest. The [other ten checks](https://github.com/zemeng5208/winstrata/actions/runs/49809276520) passed. The Windows rerun passed the window and exposed [ERR-149](modules/core.md#err-149). Reuse the existing atomic directory sequence in Budget and Script tests. Retain all timing bounds, window interactions and concurrency. [Both hosts](https://github.com/zemeng5208/winstrata/actions/runs/49938459912) passed four rounds and a separate fixed-tick comparison. Repeat both platforms, the actual gate and main.

2026-12-18 · Reread the handover, progress, open items, errors and AG-65 at `3e70881f51adc7a35a9e1e27444b192622d0e898`. [Candidate three](https://github.com/zemeng5208/winstrata/actions/runs/49939252886) `3391ef75` passed 381 Linux checks, [ten supplements](https://github.com/zemeng5208/winstrata/actions/runs/49939420362) and [nine more](https://github.com/zemeng5208/winstrata/actions/runs/49939469603). Regular Windows CI found [ERR-150](modules/strata-startup.md#err-150). Batch the first scheduled task reads and keep order, gaps and the 8 s limit. [Three Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/50199408753) passed 195 checks after the fix. Verify the next candidate, gates and main.

See [main regressions](https://github.com/zemeng5208/winstrata/actions/runs/49684125554), [#86](https://github.com/zemeng5208/winstrata/issues/86) and [ERR-138 through 141](ERRORS.md#err-138). Follow Pulse's worker acknowledgment pattern. Process, Services and Startup share bounded control code. The worker completes pending publication before confirming pause. Reject checkpoint failures and unavailable workers. The host checks peer identity and positive replies before phase or subscription changes. Retain the 200 ms interval, events, compatibility files, 30 second checkpoints, resume, disable and existing assertions. Paused workers no longer poll every 20 ms. Closing the sender avoids queue waits on shutdown.

[Negative control](https://github.com/zemeng5208/winstrata/actions/runs/49716093041) and [retests](https://github.com/zemeng5208/winstrata/actions/runs/49735731898) used isolated GitHub hosts. Four rounds of native integrations per host with added checks at acknowledgment, failed first publication, abandoned requests and shutdown with a full queue. With a test-only 580 ms delay after the second capture, pause took 583.124, 579.117 and 579.838 ms on Linux and 624.840, 581.107 and 579.937 ms on Windows. All six returned two at acknowledgment, 450 and 900 ms. [Desktop integrations](https://github.com/zemeng5208/winstrata/actions/runs/49736115278) passed 12 activation tests and five collector integrations on each host. Check extra fields, stale PIDs, scope loss, disable and absence of plaintext inventories.

The [market](../architecture/FRONTEND.md#sampler-controls) uses existing selection and permission checks. The desktop keeps only real counts and source state with compatibility file publication off. Preserve the original seven toggles, rescue authorization and background services. Windows Server 2022 WebView2 131 and Ubuntu Chrome 158 [first use](https://github.com/zemeng5208/winstrata/actions/runs/49738380215) started from empty directories with Quick Start. Check the three defaults. Select Process in the market, enable process monitoring in Settings, save, enable all three samplers, pause each, reload, resume, disable and stop. Default PIDs remained stable. [Existing workspaces](https://github.com/zemeng5208/winstrata/actions/runs/49738217997) also covered Service & Modes, individual and global pause, disable and status. Both hosts ran two languages and three themes. Each combination paused and resumed all three and rotated one through 14 widths from 480 to 1590 pixels and both sidebar states. Compare [registered components](GUI_SOURCES.md) against the market Net details and text-only error guidance. Narrow and wide screenshot review led to [ERR-142 and 143](modules/desktop.md#err-142). Recheck 24 tiles, Rescue title spacing and focus on both systems. [GUI build](https://github.com/zemeng5208/winstrata/actions/runs/49737990432) passed ten tests. SHA-256 matched for eight assets.

[All-plugin control](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) · Windows Server 2022, EPYC 7763, four logical cores and 17,174.36 MB. Release, five seconds of warm-up and about 60 seconds per phase. Each checked all 25 running 66 times at one-second intervals and tracked 45 processes. Process, Startup, Services and Pulse counts advanced by 180/292/218/309 and 173/291/217/307. The 240 selection saves and readbacks measured 15.980 ms median, 27.221 ms P95 and 37.963 ms maximum. After timing, sequential pause confirmations took 153.043, 1.446 and 73.933 ms. Counts of 359, 590 and 448 each held for 900 ms. Same PIDs resumed with 24 peers running. Reopened settings and 644 memory points matched.

Units are logical cores and decimal MB. Regular and saving phases used 10.98% and 11.54% of VM CPU capacity. Summed RSS can count shared pages more than once. Process logical I/O includes pipes. VM disk counters include other services, caching and delayed writes. Physical SSD writes and wear are unknown. GUI was separate and on-demand plugins had idle time. Short runs exceeded reference resource targets. Windows 10/11 clients, sustained runs and full [U02 and E2E-06](OPEN_ITEMS.md#e2e-06) acceptance remain open.

| Phase | Seconds | CPU s | Mean cores | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [Regular](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) | 60.000 | 26.344 | 0.439 | 0.547 | 0.569 | 360.146 | 361.308 | 179.919 | 148.142 | 2.347 | 0.106 | 9.175 | 1.292 |
| [Save selection](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) | 60.000 | 27.703 | 0.462 | 0.563 | 0.609 | 360.302 | 361.071 | 179.943 | 148.676 | 2.493 | 0.033 | 18.555 | 1.240 |

<a id="post-079"></a>

### 079 candidate and main · 2026-12-18 UTC

[#87](https://github.com/zemeng5208/winstrata/pull/87) at `fbd6ba69efcfc36d400e57c97ca8aca1d837f57f` followed `41cdf998`. Candidate `a499916e` and merged main `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1` matched by both parents and tree `ef1879d6a8559744acb3d03dff32adf03e724756`. Reviewed 65 files, no unresolved threads, order and regressions. [Candidate checks](https://github.com/zemeng5208/winstrata/actions/runs/50201178342), [ten](https://github.com/zemeng5208/winstrata/actions/runs/50201304234) and [nine more](https://github.com/zemeng5208/winstrata/actions/runs/50201343035) passed. Closed [#86](https://github.com/zemeng5208/winstrata/issues/86) with evidence, preserving its label. Under the AG-24 delegation, [confirmed this commit](https://github.com/zemeng5208/winstrata/pull/87#issuecomment-7827900514) and merged normally after [policy](https://github.com/zemeng5208/winstrata/actions/runs/50208154611) passed.

[Main](https://github.com/zemeng5208/winstrata/actions/runs/50208288082), [ten](https://github.com/zemeng5208/winstrata/actions/runs/50208491287) and [nine more](https://github.com/zemeng5208/winstrata/actions/runs/50208522133) passed. Both candidate and main reported 410 Windows and 381 Linux passes. Linux includes a targeted child invocation that filtered its other 12 cases. No failed or ignored tests. Isolation passed with 49 Windows and 48 Linux crates, 25 built-ins and 65 rules. Three Windows hosts passed 18 window and tray launches on main. Original deadlines retained. See [module records](ERRORS.md#err-138) for ERR-138–150. Cold-start variation and Windows 10/11 hardware remain in U01.

[Main control](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447) used Windows Server 2022, EPYC 9V74, 4 logical CPUs and 17,174.36 MB. All 25 plugins ran. Track 45 processes for 60 s per phase, with 66 checks including warmup. Regular and 240-save phases averaged 0.320 and 0.313 cores and 362.611 and 362.674 MB RSS. Process logical read/write was 153.173/2.329 and 153.707/2.460 MB. Whole VM disk read/write was 0/9.019 and 0/18.854 MB. Process counts include pipes. VM counters include unrelated processes. Physical SSD writes and wear are unknown. All plugins exited in 1.010 s. Reopen verified 655 memory points. [Mixed](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834411) and [encrypted history](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834543) reopened 7,018 and 6,985 points. 078 and 079 each completed 10/10 incremental steps.

<a id="pr-078"></a>

## 2026-12-15 · Plan 078 · Concurrent Windows monitor selection and writes

2026-12-16 UTC · [#85](https://github.com/zemeng5208/winstrata/pull/85) at `6cabe54c` passed [candidate checks](https://github.com/zemeng5208/winstrata/actions/runs/49682388352) (400 Windows and 372 Linux tests), [ten supplements](https://github.com/zemeng5208/winstrata/actions/runs/49682459343) and [merge policy](https://github.com/zemeng5208/winstrata/actions/runs/49683944509). Merged normally under delegated authority. Candidate `935af742` and main `41cdf9980e04315899cd14a925e66b81a55714ad` share the exact tree `ae070315` and both parents. Closed [#84](https://github.com/zemeng5208/winstrata/issues/84) with its label intact.

[All ten main supplements](https://github.com/zemeng5208/winstrata/actions/runs/49684192960) passed. Both hosts covered native release isolation, first use, market recovery and encrypted history. Windows repeated four rounds of 30 Net toggles. The 240 saves and readbacks took 13.636 ms median, 17.394 ms P95 and 51.726 ms maximum. Reopened settings and 634 memory points matched. Both directions verified 10,043 exact values. Locking, decrypting and reopening verified 6,820 points across 21 series and 6,908 with 100,000 objects and 20 competing commits. The separate [main workflow](https://github.com/zemeng5208/winstrata/actions/runs/49684125554) exposed [ERR-138](modules/core.md#err-138) then [ERR-139](modules/strata-services.md#err-139) on Windows. Linux passed 372 tests. [#86](https://github.com/zemeng5208/winstrata/issues/86) blocks the next merge.

Three hosted Windows Server 2022 VMs each had four logical cores and 17,174.36 MB. Each phase used a five-second warm-up, 66 once-per-second checks of 25 running plugins and 45 tracked processes. Units are logical cores and decimal MB. Summed RSS can double count shared pages. Process logical I/O includes pipes. VM disk counters include other services and delayed writes. Physical SSD writes and wear remain unknown. GUI and on-demand workloads were separate.

| Phase | Seconds | CPU s | Mean cores | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [Paging · Live](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 25.469 | 0.424 | 0.516 | 0.578 | 360.538 | 361.775 | 179.579 | 150.938 | 1.029 | 0.000 | 4.096 | 0.142 |
| [Paging · Encrypted](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 26.109 | 0.435 | 0.531 | 0.594 | 360.545 | 361.169 | 178.891 | 151.193 | 1.216 | 0.033 | 4.706 | 0.142 |
| [Paging · History](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 27.141 | 0.452 | 0.578 | 1.344 | 361.277 | 361.660 | 179.764 | 153.099 | 1.209 | 0.000 | 4.592 | 0.138 |
| [Paging · Live again](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 25.656 | 0.428 | 0.500 | 0.578 | 361.797 | 362.365 | 180.225 | 151.076 | 0.948 | 0.000 | 4.235 | 0.074 |
| [Writers · Encrypted](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120232) | 60.000 | 26.375 | 0.440 | 0.531 | 0.594 | 392.084 | 393.486 | 215.521 | 151.755 | 1.301 | 0.000 | 5.738 | 0.218 |
| [Writers · Mixed](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120232) | 60.000 | 27.703 | 0.462 | 0.547 | 1.563 | 390.622 | 405.045 | 212.767 | 165.927 | 1.233 | 3.154 | 9.282 | 0.156 |
| [Opt-in · Regular](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120278) | 60.000 | 22.141 | 0.369 | 0.453 | 0.500 | 361.176 | 362.922 | 180.893 | 155.886 | 7.836 | 331.911 | 128.095 | 1.879 |
| [Opt-in · Save selection](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120278) | 60.000 | 22.016 | 0.367 | 0.438 | 0.484 | 361.781 | 362.607 | 181.450 | 158.738 | 3.000 | 0.210 | 20.424 | 1.208 |

2026-12-16 UTC · The first [#85](https://github.com/zemeng5208/winstrata/pull/85) candidate `3e6f2133` passed [ten additional jobs](https://github.com/zemeng5208/winstrata/actions/runs/49680905517) covering native isolation, GUI, settings and paging with all 25 plugins, alternating encrypted writes and reopen. [Workspace checks](https://github.com/zemeng5208/winstrata/actions/runs/49680608209) passed 399 Windows tests. Linux hit [ERR-137](modules/core.md#err-137) on the first read. Reread AG-65 at `914247bb8afdc1077c5e293bba1d3691fa63dcc3`. Corrected only shared Core tests and strengthened coverage of writes after expiry. Both Core suites passed. Keep [#84](https://github.com/zemeng5208/winstrata/issues/84) blocking until full validation of the next candidate.

Apply the owner's delegation for development, review and normal protected merges under AG-24. Repair the [077 postmerge failure](modules/core.md#err-131) separately on `4f144e30`. Preserve U04 prerequisites. Reread the handover, all open items, errors, standards, architecture, interfaces, acceptance and AG-65 at `04717871d5fd2eaeecccb63d8488884d6d23cdeb`. Append 078 to the plan and the exact order test. No change to gate logic or mandatory rules.

The [diagnostic script](ERRORS.md#err-132) and [contention controls](modules/core.md#err-131) ran on isolated GitHub hosts. Reuse [Core directory access](../architecture/CORE-STORAGE.md#plugin-metric-writer), atomic publication and bounded retries. Keep Linux collection, disk format, plugin protocol, dependencies and permissions unchanged. Use the existing Plugin Market and Service & Modes pages and [registered sources](GUI_SOURCES.md).

[GUI and asset retest](https://github.com/zemeng5208/winstrata/actions/runs/49570465928) · Windows Server 2022 WebView2 131 and Linux Chrome. Plugin Market → enable Pulse, Health, Budget, Filter and Script individually → Service & Modes → Live → enable Net in the market → deselect → reopen → Stop. Each Windows combination held `onboarding.json` during opt-out. Checked the retained choice, six PIDs and visible recovery text, then released the file and retried. The other five PIDs never changed. Each target covered English and Chinese, three themes and 14 widths from 480 to 1590 px. Checked reload, selection, bounds and long labels. Compared wide and narrow screenshots against the previous market and the shell's unavailable-workspace alert. Eight first-use tests passed. Verified SHA-256 for all eight GUI files. See [ERR-116](modules/desktop.md#err-116), [ERR-133 to 136](modules/desktop.md#err-133) and the [GUI contract](../architecture/FRONTEND.md). Windows clients and complete installation and rollback remain in [E2E-06](OPEN_ITEMS.md#e2e-06).

[All-plugin measurement](https://github.com/zemeng5208/winstrata/actions/runs/49567557599/job/152623850745) · Repair build `b570991c`, Windows Server 2022, EPYC 9V45, 4 logical cores, 17,174.36 MB RAM and two virtual disks. Release, 5 s warmup and about 60 s per phase. Checked all 25 plugins running once per second, 66 checks per phase across 45 related processes. Process, Startup, Services and Pulse sample counters increased. Repeated the same selection 240 times at 200 ms intervals, reading and verifying each save. Rescue is separate from batch selection. Median save 11.257 ms, P95 14.971 ms, worst 92.975 ms. Reopened Core and verified the selection and 641 measured memory points. GUI and on-demand tasks are separate checks.

Units are logical cores and decimal MB. Summed RSS can double count shared pages. Process logical I/O includes pipes. VM disk I/O includes unrelated services and delayed writes. In second 51 of the regular run, the VM wrote 12.667 MB and the processes reported 0.010 MB of logical writes. The difference between phases cannot establish optimization gains or physical SSD wear.

| Phase | Seconds | CPU s | Mean cores | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Regular | 60.016 | 20.719 | 0.345 | 0.413 | 0.453 | 362.331 | 363.573 | 180.601 | 158.170 | 4.594 | 12.972 | 54.998 | 1.511 |
| Repeated saves | 60.000 | 22.125 | 0.369 | 0.453 | 0.484 | 362.782 | 363.626 | 181.169 | 158.704 | 3.570 | 1.036 | 24.740 | 1.305 |

<a id="pr-077"></a>

## 2026-12-14 · Plan 077 · Encrypted Pulse history

[#83](https://github.com/zemeng5208/winstrata/pull/83) merged as `4f144e30e582c4f6370ce47e740407e50796967c`. Its tree `9ccce3ebfaa12f052d5622eb2c581e7130cd9bbb` and parents `4b9fd675`, `04717871` match [candidate](https://github.com/zemeng5208/winstrata/actions/runs/49529568902) `9a837dbad57616f8ef8e6e6789c9f00c537c74ed`. Reread AG-65 at `04717871d5fd2eaeecccb63d8488884d6d23cdeb`. Reviewed 63 paths. [Head confirmation](https://github.com/zemeng5208/winstrata/pull/83#issuecomment-7734224026) and [policy](https://github.com/zemeng5208/winstrata/actions/runs/49535488162) passed. Linux passed 371 tests, Windows 397 and the aggregate passed. [Candidate supplements](https://github.com/zemeng5208/winstrata/actions/runs/49529665131) verified both GUIs, release isolation, paging and alternating writes with all plugins running. Reopened and confirmed 7,007 and 6,985 measured points respectively. The [first Windows postmerge run](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152511084541) failed on Net opt-out. A [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152610882127) passed. Hold merges under [ERR-131](modules/core.md#err-131).

[Six postmerge supplements](https://github.com/zemeng5208/winstrata/actions/runs/49535725539) passed. Rechecked both GUIs, dependencies, imports and manifests. Windows Server 2022 Release, two hosts with 4 logical cores and 17,174.36 MB each. Xeon Platinum 8573C for rows 1–4 and EPYC 9V74 for rows 5–6. Each 60-second phase tracked 45 processes and checked all 25 plugins running 66 times at one-second intervals including warmup. Exercise on-demand operations separately. Verified 10,043 exact values in each direction in 975.535 ms, reopening 6,897 measured points. The 100,000-object run alternated 20 other commits and reopened 7,029 measured points. Neither drain left an unconfirmed time. Units are logical cores and decimal MB. Summed RSS can count shared pages more than once. Logical process I/O includes pipes. VM disk I/O includes other processes, the OS and delayed writes. Physical SSD wear is unknown.

| Phase | Mean cores | P95 cores | Peak cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM disk read | VM disk write | Directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Live | 0.419 | 0.516 | 0.578 | 360.738 | 361.972 | 179.734 | 154.654 | 1.616 | 0.116 | 5.649 | 0.193 |
| Encrypted | 0.418 | 0.508 | 0.578 | 361.111 | 361.697 | 179.781 | 155.665 | 1.749 | 0.254 | 5.841 | 0.163 |
| Paging | 0.430 | 0.500 | 1.609 | 362.076 | 362.598 | 181.131 | 157.012 | 1.804 | 8.347 | 12.485 | 0.255 |
| After drain | 0.416 | 0.516 | 0.547 | 362.150 | 362.590 | 180.741 | 154.291 | 2.594 | 20.732 | 308.548 | 0.248 |
| Large solo | 0.356 | 0.438 | 0.453 | 388.862 | 390.103 | 211.622 | 156.508 | 1.393 | 0.106 | 6.750 | 0.263 |
| Large mixed | 0.376 | 0.438 | 1.172 | 389.800 | 391.930 | 213.593 | 170.681 | 2.215 | 0.356 | 6.570 | 0.189 |

Reviewed main `4b9fd6750e3af96c331408d0af80c1b5a754e715`, the handover, errors, open items, relevant architecture, interfaces, test standards and AG-65 revision `b44e97a5a47dec607960abe317da074742950cfb`. The owner's delegation under AG-24 covers development, review and normal protected merges for this incremental upgrade. Append 077 to the ordered plan and its exact-list test. Keep all checks. Builds and tests run on GitHub-hosted machines.

2026-12-15 · Reread the standards, records and open items. Follow the [implementation checklist](HANDOVER_075.md). See below for merges and main checks for 075 and 076. The initial review read AG-65 at `b44e97a5a47dec607960abe317da074742950cfb`. The Linux reserve exposes only whether a scan is pending. Windows retains the original sampler sources. No added dependency, service, permission, storage format or installation content.

- [Consent and recovery](https://github.com/zemeng5208/winstrata/actions/runs/49321611240) · Explicit opt-in, byte-preserved old files, failure, stopping, unlock, revocation and fresh selection. No replay of uncertain commits or private plaintext fallback. Only Core holds the key.
- [Encrypted paging](https://github.com/zemeng5208/winstrata/actions/runs/49322423136) · 4,227 controlled points with unordered batches, equal times and 64-bit extremes. Appends leave an open view stable. Reuse the span index and bounded selection. Show exact values and a page peak. [Desktop commands](https://github.com/zemeng5208/winstrata/actions/runs/49323012703) check process and lock boundaries.
- [First GUI run](https://github.com/zemeng5208/winstrata/actions/runs/49324488844) and [two-host retest](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · Settings unlock → plugin market → Pulse → live monitoring → Telemetry & Budget → Save for this session → View performance history → Search and refresh → stop saving, stop monitoring and lock. Also enter from Saved history. Verify three themes, both languages, keyboard use, 14 widths, exact timestamps and interruption recovery. Reuse [registered sources](GUI_SOURCES.md). The [UI build](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272798988) passed eight tests. Verified generated files by SHA-256.
- [Review retest](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · Reviewed the 59 paths, exclusion of local runtime state, native checks, GUI, encryption, permissions, lock, deselection, failure and recovery. The sampler now acknowledges consent between frames. Both platforms passed the original stop assertion and twelve additional concurrent stops each. See [ERR-123 through 128](ERRORS.md#err-123) and [E2E-15](OPEN_ITEMS.md#e2e-15). Verify the candidate and merged main separately. Record candidate results on the PR.
- [Short Windows Release measurement](https://github.com/zemeng5208/winstrata/actions/runs/49464103175) · Pre-review build `b0dda0a3`, Server 2022 Datacenter 10.0.20348, AMD EPYC 7763, four logical cores, 17,174.36 MB RAM and two Microsoft Virtual Disks. Five seconds of warm-up then 60 measured seconds per phase. Checked all 25 running once per second, 66 checks per phase. Followed the host, 22 plugin processes and 22 console hosts. Sample counts grew for Process, Startup, Services and Pulse in every phase. On-demand operations need separate tests. No GUI.

| Phase | Mean cores | P95 cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM read | VM write | Net directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Live only | 0.471 | 0.547 | 360.246 | 361.243 | 179.240 | 150.121 | 1.610 | 9.540 | 10.147 | 0.205 |
| Encrypted saving | 0.449 | 0.547 | 360.849 | 361.488 | 179.429 | 150.706 | 2.403 | 0.488 | 8.178 | 0.315 |
| Saving and paging | 0.477 | 0.578 | 361.094 | 361.501 | 179.620 | 151.980 | 1.251 | 0.000 | 4.829 | 0.166 |
| Live after stopping | 0.428 | 0.516 | 361.395 | 362.058 | 180.130 | 151.497 | 0.957 | 0.000 | 3.101 | 0.070 |

All quantities except cores are decimal MB. Summed process RSS can count shared pages repeatedly. Logical process I/O includes pipes. Whole-VM disk counters include system activity, caching and delayed writes. They cannot identify one plugin’s writes or SSD NAND wear. Client budget acceptance remains open.

Compared 10,043 encrypted fixture points in both directions, including duplicate timestamps and integers beyond JavaScript’s safe range. Opening took 16.705 ms and both traversals together took 1.415 s. Over 100 page moves each way, backward median / P95 were 6.108 / 11.805 ms and forward were 6.021 / 10.706 ms. Stopping took 14.678 ms. The receipt covered 621 frames and 6,831 actual points. Reopened locked, unlocked and compared complete and paged reads across 21 series. No unconfirmed times or new private plaintext files. Track [clients, endurance and unexpected exits](OPEN_ITEMS.md#e2e-10).

### 2026-12-15 · Concurrent encrypted writers and recovery

The [first candidate](https://github.com/zemeng5208/winstrata/actions/runs/49466861526) and [GUI, isolation and paging checks](https://github.com/zemeng5208/winstrata/actions/runs/49466983400) passed. An [additional concurrent case](https://github.com/zemeng5208/winstrata/actions/runs/49467236824/job/152278569611) exposed [ERR-129](modules/core.md#err-129). Kept #83 in draft and reread AG-65 at `4d727addc883a6285b43a51a64e947a89474f87a`. The [storage contract](../architecture/CORE-STORAGE.md#plugin-metric-writer) permits incremental replay only for byte-matched contiguous metric appends in one vault session. Other sessions, uncovered and invalid commits require full recovery.

The [same-script retest](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484896871) and failing run used Windows Server 2022 Release, 4 logical cores, 17,174.36 MB RAM and two Microsoft Virtual Disks. CPUs differed, EPYC 7763 then Xeon Platinum 8370C. Report each machine and its background activity separately. Each 60-second phase tracked 45 processes and confirmed 25 simultaneously running plugins 66 times. Seed 100,000 encrypted objects and 10,043 points, then add a second writer with 20 commits 2.6 seconds apart in phase two. Same units as above. On-demand workloads need separate coverage.

| Phase | Mean cores | P95 cores | Mean RSS | Peak RSS | Mean private commit | Logical read | Logical write | VM read | VM write | Net directory growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Original solo | 0.433 | 0.547 | 387.495 | 388.526 | 210.417 | 150.634 | 1.278 | 2.106 | 8.315 | 0.211 |
| Original mixed (loss) | 1.312 | 1.625 | 395.961 | 419.693 | 218.872 | 712.113 | 1.173 | 0.033 | 5.108 | 0.131 |
| Fixed solo | 0.460 | 0.578 | 389.054 | 390.185 | 210.248 | 151.547 | 6.583 | 332.112 | 123.766 | 0.751 |
| Fixed mixed | 0.482 | 0.547 | 390.682 | 394.170 | 212.601 | 167.042 | 2.276 | 3.430 | 10.270 | 0.199 |

Taking the mean of the middle two of 20 sorted durations, median latency fell from 1,207.983 to 43.180 ms. P95 was 2,342.133 and 51.003 ms, worst 5,389.749 and 991.797 ms. The first retest append was outside the 16-frame window. Mixed CPU totals were 78.719 and 28.906 core seconds. Retest drain took 12.316 ms, with 620 frames and 6,820 actual points and no unconfirmed time. Verified all measured points, the 20 commits, seed points and last object after locked reopen and unlock. Process logical writes and whole-VM disk counters cannot quantify SSD media writes or wear.

After fixing the [test locator](modules/core.md#err-130), [targeted regression](https://github.com/zemeng5208/winstrata/actions/runs/49528424051) passed 40 cases on Linux and 38 on Windows. [Disposable instrumented builds](https://github.com/zemeng5208/winstrata/actions/runs/49528848404) killed a test child at seven boundaries. Both hosts recovered the first two commits after partial, complete and synced segment writes and a partial journal write. Both recovered all three commits after the complete journal write, sync and acknowledgment. Appending and reopening again produced no duplicates. Observing the unsynced complete journal here only describes this process exit. Track power loss, sustained concurrency, clients and upgrade rollback in [open items](OPEN_ITEMS.md#e2e-10).

<a id="pr-076"></a>

## 2026-12-14 · Plan 076 · Browsing saved history

[PR #82](https://github.com/zemeng5208/winstrata/pull/82) merged as `4b9fd6750e3af96c331408d0af80c1b5a754e715`. Verified tree `19a55a8fae661cd24ac8af32a54b7ffaaa0490ae` and both parents (`26ec7314`, `b44e97a5`) against [candidate d7a989b0](https://github.com/zemeng5208/winstrata/actions/runs/49316504922). [Policy](https://github.com/zemeng5208/winstrata/actions/runs/49319675005) ran after the delegated [commit confirmation](https://github.com/zemeng5208/winstrata/pull/82#issuecomment-7703848371). [Candidate GUI and isolation](https://github.com/zemeng5208/winstrata/actions/runs/49316738449) repeated the two-host workflows below and checked dependencies, imports and Release manifests. Windows contained 32 files (24,327,490 bytes) and Linux 33 (35,563,090 bytes). [Postmerge main](https://github.com/zemeng5208/winstrata/actions/runs/49319860260) and the candidate each passed 357 Linux and 384 Windows Rust tests with none ignored. Each Windows Server 2022 runner had 4 logical CPUs, 17,174.36 MB and two virtual disks. Tracked 45 processes per 60 s Release phase. Verified all 25 plugins running each second, 66 and 65 checks on the first host and 66 per phase on the second. On-demand actions need separate coverage.

| Runner | Phase | Mean cores | Mean RSS MB | Process logical read / write MB | VM disk read / write MB | Net growth MB |
|---|---|---:|---:|---:|---:|---:|
| [EPYC 9V45](https://github.com/zemeng5208/winstrata/actions/runs/49316738449/job/151748710806) | idle | 0.341 | 361.08 | 157.645 / 3.412 | 17.405 / 65.788 | 1.423 |
| [EPYC 9V45](https://github.com/zemeng5208/winstrata/actions/runs/49316738449/job/151748710806) | history | 0.461 | 365.15 | 201.586 / 3.260 | 33.324 / 949.837 | 1.227 |
| [Xeon 8370C](https://github.com/zemeng5208/winstrata/actions/runs/49318073786/job/151753429756) | idle | 0.443 | 361.03 | 152.899 / 3.290 | 0.000 / 24.015 | 1.332 |
| [Xeon 8370C](https://github.com/zemeng5208/winstrata/actions/runs/49318073786/job/151753429756) | history | 0.556 | 365.30 | 196.840 / 2.699 | 0.369 / 8.757 | 1.220 |

Each run verified 100,000 objects and 10,043 observations in 6.402 and 7.701 s including refresh. Opening took 487.670 and 646.836 ms. Further object pages took 5.372 and 7.645 ms p95, event pages 4.861 and 8.030 ms p95. Reopen checks covered 6,884 and 6,961 measured points. The high VM write count on the first runner did not recur. The second peaked at 0.987 MB in one second during browsing. VM counters include system activity and delayed writes. Attribution of the spike is unknown. Decimal MB cannot establish physical SSD wear.

Rechecked main `26ec73148a9184e23bfd86923882db8dbc6a504a`, open items, errors, applicable standards and [AG-65](../standards/PLATFORM_ISOLATION.md) revision `d9f851db15142914d4af39be5236ee97a8eb6ea2`. The owner's explicit upgrade delegation covers development, review and normal protected PR merges under AG-24. The existing checks and ordering remain mandatory. Builds, GUI runs and resource measurements use GitHub-hosted machines.

The [history page](../architecture/FRONTEND.md#saved-history) uses one scope-checked snapshot. Object and event limits are per call. Active reads retain only the relevant indexes, with one open segment at a time per category. Status polls reuse current object locations without renewing unlock or idle time. No file format, dependency, background service, collection permission or platform adapter changes. The next ordered plan entry and its exact test fixture extend the expected list from 76 to 77. The policy implementation and protected workflow are unchanged.

[Native checks](https://github.com/zemeng5208/winstrata/actions/runs/49311319579) on Windows Server 2022 and Ubuntu 24.04 used `cargo test --locked -p winstrata-core --test shared_index --test security_regressions`, onboarding tests and the authenticated desktop test. Covered 4,113 objects, 4,106 reordered observations with equal times and extreme signed nanoseconds, concurrent appends, dropped segments, torn journal, replaced directory, locked and malformed scopes and device conflicts. See [ERR-118](ERRORS.md#err-118), [ERR-119](ERRORS.md#err-119) and [ERR-122](ERRORS.md#err-122).

[Scope review](https://github.com/zemeng5208/winstrata/actions/runs/49312663712) passed seven shared-index, twelve onboarding, one security and one authenticated command test per host. Explicit process, software, registry and interface selections use the existing rules. The desktop omits unused event user and process identifiers. Nine roadmap and seven first-use tests and exact asset regeneration passed. Check artifact manifests, required gates and all-running performance separately on the real merge candidate.

[GUI verification](https://github.com/zemeng5208/winstrata/actions/runs/49311620621) used the built-in sidebar, Settings unlock and the compact menu on Windows WebView2 and Ubuntu Chrome. Compared with Telemetry’s page header, cards and tables at 14 widths from 480 to 1,590 px, English and Simplified Chinese, White Acrylic, Black Acrylic and Liquid Glass. Tested 56 visible application objects with 67 related events on one object, two actual pause/stop gaps, an excluded path and conflicting devices. Verified filters, invalid dates, empty results, both page directions, exact sequence beyond 2^53, original attributes, two-level links, reopening and lock. [ERR-120](ERRORS.md#err-120) and [ERR-121](ERRORS.md#err-121) have both been retested. Seven Node tests and asset rebuilds passed. The controlled application records do not close [E2E-09](OPEN_ITEMS.md#e2e-09).

[Large history trial](https://github.com/zemeng5208/winstrata/actions/runs/49306486859) at `f3a54897` preceded the final scope and UI changes. Windows Server 2022 Release, AMD EPYC 9V74, four logical CPUs, 17,174.36 MB, two virtual NVMe devices. All 25 plugins reported enabled and running in 66 checks per phase. The host, plugin processes and descendants totalled 45 processes. On-demand tasks were not all exercised. Each phase measured 60 s after warmup. MB denotes 1,000,000 bytes. Summed RSS may count shared pages twice.

| Phase | CPU s / mean cores / P95 cores | RSS mean / peak MB | Process logical read / write MB | Whole VM disk read / write MB | Data growth MB |
|---|---|---|---|---|---|
| Idle | 22.484 / 0.375 / 0.453 | 362.47 / 363.73 | 156.248 / 2.933 | 6.020 / 17.697 | 1.367 |
| History | 28.141 / 0.469 / 1.422 | 365.98 / 384.29 | 199.631 / 2.333 | 0.299 / 23.900 | 1.256 |

All 100,000 IDs and 10,043 events were checked in order. Opening took 543.008 ms. Median and P95 were 4.039 and 6.688 ms over 999 additional object pages, 4.352 and 7.053 ms over 101 event pages. Total 6.446 s including detail and a new text search. Reopening after stop verified 7,016 measured points. Whole-VM counters include other programs and caching. Host-device counters and SSD NAND wear are unknown. This short probe leaves [OI-026](OPEN_ITEMS.md#oi-026) and sustained Windows 10/11 runs open.

Rollback the Core search, desktop bridge and UI source and assets together. Existing committed files stay readable. Retain scope and vault fixes when reverting performance changes. Old readers lose deep paging. Continue encrypted Pulse archival, preservation of existing files and client verification under [U03](../roadmap/UPGRADE.md#delivery).

<a id="pr-075"></a>

## 2026-12-14 · Plan 075 · Bound temporary history data

**[#81 review](https://github.com/zemeng5208/winstrata/pull/81).** Checked `01703800`, `129a5f16`, diagnostic `11cfb7e4`, open items and errors. The owner delegated development, review and protected merge for the upgrade. Reread [AG-65](../standards/PLATFORM_ISOLATION.md) at `129a5f163f035379dbd1350e3153a7357cb47e1c`. Keep the original deadlines and assertions. See [ERR-110](modules/core.md#err-110), [ERR-111](modules/core.md#err-111) and [ERR-112](modules/core.md#err-112).

[Linux sensor cadence](../architecture/PULSE.md#sensor-cadence) reuses the existing temperature and battery readers. The live view keeps the last temperature and frame time separately. Only new measurements reach history, series and peaks. No operation, privilege, dependency, service or storage format changed. Windows counters are unchanged. Overview and Telemetry reuse the [registered components](GUI_SOURCES.md). Retested [first setup and layout](modules/desktop.md#err-113) on real hosts. Revert the collection, desktop and GUI changes together, preserving history and vault protection. Synchronous Linux reads could block again after rollback.

[Hosted concurrent checks](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) passed 36 case executions. The extra real two-scan test covers all four sensor and battery fields, cache times, absence and reopened point counts and values. Passed [bridge checks](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370456), [both languages, three themes and first setup](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489) and [Windows WebView2 before the last wrapping fix](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817581). Keep `codex/u03-hosted-checks` separate.

[075](https://github.com/zemeng5208/winstrata/actions/runs/49262904443) and [main](https://github.com/zemeng5208/winstrata/actions/runs/49266688732) passed Linux, Windows and aggregate checks on the same tree `2b9da2edf86a134ea6797cf4cec706f46e4a3e68`. Checked both parents of `26ec73148a9184e23bfd86923882db8dbc6a504a` against 01703800 and d9f851db, the [owner confirmation](https://github.com/zemeng5208/winstrata/pull/81#issuecomment-7695685874), [policy](https://github.com/zemeng5208/winstrata/actions/runs/49266488728), actual rules, all open items and errors. Read AG-65 at `d9f851db15142914d4af39be5236ee97a8eb6ea2`. [48 concurrent Release cases](https://github.com/zemeng5208/winstrata/actions/runs/49265767696) passed on three Linux NVMe hosts. [Final GUI tests](https://github.com/zemeng5208/winstrata/actions/runs/49263201266) passed in WebView2 and Chrome in both languages and three themes. Verified six Overview and five Telemetry widths, refresh, reopening and protected stop. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49264774177) and [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49264288069/job/151565884984) staging checks covered native imports, 25 executables, seven matching UI files, the Linux-only shim and 32 / 33 runtime files respectively. See [all-25 results](HANDOVER_075.md#comparison-075), [ERR-116](modules/desktop.md#err-116) and [ERR-117](modules/core.md#err-117).

[#80](https://github.com/zemeng5208/winstrata/pull/80) merged at `01703800f80fd4ded99fec20d083cc61434099a9`. Verified both parents, candidate tree, open items, errors and [main checks](https://github.com/zemeng5208/winstrata/actions/runs/49251562506). The [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49201271639) passed after an unexplained network test failure. See [ERR-109](modules/strata-net.md#err-109). Reread [AG-65](../standards/PLATFORM_ISOLATION.md) at `9335d20ebf8465ff04ffa1dbaa406a309a4bab05`.

The [all-25 Windows trial](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) compared 072 and revised Pulse on one runner. It predates the 075 query change. Revised Pulse recorded 0 MB of logical reads and 1.273 MB of logical writes per idle minute. Reopening after explicit disable matched all 27,657 points across four rounds. The [handover](HANDOVER_075.md) includes process totals and the increase in whole-VM writes.

[Handover](HANDOVER_075.md) committed first at `a27106c`, followed by product changes at `65929cc`. [U03](OPEN_ITEMS.md#pr-067) · REQ-08/11/14/18 · E2E-08/10/15. Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `8c08301ca230e5a842c88aac44078f6b1c10e62e`. Keep the existing [Hybrid](../architecture/CORE-STORAGE.md#plugin-metric-writer) journal, validation, encryption, range and ordering contracts. Revert the query and candidate-index code and their tests together. No migration or new UI operation. Queries still scan the index. The per-call cap is unchanged.

Linux x86_64 passed 104 Core library tests, real shared-index scope and vault integration and nine policy tests. Tests compare cross-source ties with an independent full sort before and after reopening. A late invalid payload after a valid object cannot publish the partial index. The [isolated history probe](https://github.com/zemeng5208/winstrata/tree/bench/u03-history-probe) used 10,043 events in descending time order, 20 appends and 15 queries of 64 rows. It checked every returned timestamp. Index copies 40 → 20, peak temporary candidate count 10,043 → 64. The first heap and partition implementations cost more on reversed input, so start at the earlier endpoint while inspecting every entry. The final single debug runs measured 100.241 → 55.224 ms for appends and 71.876 → 76.770 ms for queries. The smaller working set came with a small observed query slowdown in this debug run. Production latency remains unverified. Keep [writer measurements](https://github.com/zemeng5208/winstrata/tree/bench/u03-writer-probe) outside release branches.

The first main run hit a [short-batch assertion](modules/core.md#err-110) and a [protected start timeout](modules/core.md#err-111) on Linux. The [same commit passed on rerun](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2). Plan 075 verifies recovery against committed metrics and preserves the timeout.

All nine Pulse unit tests passed locally, as did four rounds of three concurrent integration tests. An isolated main checkout reproduced the early assertion with 180 ms added per sample. Replacing only the test passed all three cases under the same delay. Workspace `cargo fmt --all --check` still reports differences in 84 files. After normalizing paths and line numbers the diff matches the 074 baseline exactly.

<a id="pr-074"></a>

## 2026-12-14 · Plan 074 · Protect Pulse history and drain on desktop shutdown

[#79](https://github.com/zemeng5208/winstrata/pull/79) merged at `df8fbf55bbdff34037a9cbd8f7604922086c1e7c`. Rechecked parent commits, exact tree, earlier failures, pending work and [main checks](https://github.com/zemeng5208/winstrata/actions/runs/49200710343).

[U03](OPEN_ITEMS.md#pr-067) · REQ-08/11/14/19.17 · E2E-08/10/15/19. Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `097d2f64a30d8b428af3f3c67b62904170246af3` and `65afeb9a82dd9a586860d44f4e8f380a7a5b811e`. [Pulse](../architecture/PULSE.md) no longer opens or updates its compatibility history on vault refusal. No silent fallback on errors. [ERR-105](modules/core.md#err-105) tracks the specific risk. Existing files stay in place. For rollback retain the vault guard or stop Pulse in protected workspaces. This change does not migrate data or introduce encrypted archival. [ERR-107](modules/desktop.md#err-107) adds the existing bounded stop exchange when the desktop drops a live Pulse host. A timeout or forced termination can still lose the last batch.

Linux x86_64 passed `cargo dev build`, 102 Core library tests, nine Pulse unit and three collector integration tests, 22 official GUI and eight desktop activation tests. Covered encrypted and ordinary sessions, no plaintext after two starts, a blocked append with continued collection and visible recovery, no duplicate points, and an immediate pause, resume and stop through the actual bridge. Nine merge-policy tests passed. Rebuilt the official UI from the pinned sources. No new visual system, crate, runtime or network dependency.

AG-64 · Telemetry & Budget → Pulse → Refresh. The [existing page](GUI_SOURCES.md) uses its own badges, alerts and Settings link for storage status. Verified ordinary and protected storage with the actual Linux desktop and Chromium. [Windows Server 2022, WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) exercised the protected page, eight readings, Settings, reopen, stop, the release marker and absence of new private history. Verified the existing page header and alert layout without horizontal overflow at 1340, 1024, 920, 780 and 640 px, both languages and all three themes. [All-25 Windows trial](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) is a separate benchmark without the GUI. Windows client checks, long runs and history paging remain open.

<a id="pr-073"></a>

## 2026-12-14 · Plan 073 · Reuse the Pulse metric writer

[#78](https://github.com/zemeng5208/winstrata/pull/78) merged at `ba596b0f8b5ac6cfe8f32bfd1ca9511cb3a75f78`. Rechecked parents, tree, links, open work and [main CI](https://github.com/zemeng5208/winstrata/actions/runs/49198213891). Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `40e042ea2e743472a56bcfd9c4b2ce6a5fc8ceda`. [U03](OPEN_ITEMS.md#pr-067), REQ-08/11/14, E2E-08/10/15. [Pulse](../architecture/PULSE.md) uses the [metric-only writer](../architecture/CORE-STORAGE.md#plugin-metric-writer) until pause or shutdown. Existing desktop telemetry, counter timing, vault restrictions and Disk's one-shot API remain unchanged. Reverting the writer and Pulse call together restores per-batch opens with no migration.

Local Linux debug experiment in two temporary instrumented trees, 120 batches of 12 series × 8 points, one writer, initially empty journal. Both reopened and verified all 11,520 points. Hybrid opens 120 → 1, journal frames decoded during writes 7,140 → 0, lock acquisitions 240 → 120, measured acquisition time including initialization 10,719 → 2,123 µs. The two index copies per append remain, but carry no historical query maps in the new path. Elapsed 956 → 116 ms and process read characters 5,976,177 → 112 in these single runs. Timing includes instrumentation. No product benchmark or device claim. A different writer changing the revision still triggers recovery.

Linux passed 102 Core library tests, nine Pulse unit tests, the live pause/disable and reopen test and nine policy checks. Tested rollover, an independent mixed writer, the legacy API, a vault appearing, invalid state, unexpected operations and a replaced metric directory on Linux. [Windows comparison](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) uses an isolated branch and checks shutdown and reopened values. U03 client, privacy, paging and long-window work remains open.

[ERR-104](modules/desktop.md#err-104) · The first Windows candidate encountered two sharing violations. Read AG-65 again at `097d2f64a30d8b428af3f3c67b62904170246af3`. The revised writer retains directory IDs without any open handles. Repeating the debug probe returned one open, no historical frames, 240 index copies, 120 locks, 2,273 µs in lock acquisition, 139 ms elapsed and 111 process read characters. All points verified. The earlier Windows probe measures the initial candidate only.

[Windows paired trial](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) compared 072 and the initial `e5c9069` implementation with all 25 running. Idle Pulse logical reads averaged 988,597 → 0 bytes per minute, writes 1,290,210 → 1,289,395 bytes, CPU 0.01654 → 0.01419 cores and RSS 12.039 → 11.691 MB. Each of four explicit disables saved a partial batch and verified all committed points. No GUI. These figures predate the handle and [pause](modules/core.md#err-106) corrections. Read AG-65 at `65afeb9a82dd9a586860d44f4e8f380a7a5b811e`.

<a id="pr-072"></a>

## 2026-12-14 · Plan 072 · Bounded Pulse batches

[#77](https://github.com/zemeng5208/winstrata/pull/77) merged at `994a6fc75af30d20510c9ef5416a36fe9576f8b7`. Verified its tree, parents and documentation. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/49197279971). Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `d4da1b5a8f249ea48a565bd517fbb6e565dc1d62`. [U03](OPEN_ITEMS.md#pr-067), REQ-08/11/14, E2E-08/10/15. Rechecked live reads, file readers, rotation, existing vault rules, error records and open work. [Pulse](../architecture/PULSE.md) keeps 200 ms sampling, in-memory desktop readings, original file schemas and the existing Hybrid transaction. Only the timing of writes changes. Revert the writer and tests together. Both versions read all committed points. A forced exit can lose uncommitted samples.

[Same-runner comparison of U02](https://github.com/zemeng5208/winstrata/actions/runs/49161617692/job/151231608057) swapped only Process, Startup and Services executables in old/new/new/old order. All 25 reported running each second and counters advanced in all three changed plugins. Two 60 s idle windows per version after warm-up. Average cores 0.434375 → 0.357162, summed RSS 364.279 → 353.257 MB, logical writes 97.797 → 3.432 MB (−96.49%), logical reads 194.162 → 195.647 MB. Whole VM writes 63.303 → 31.468 MB. Observed tree replacements averaged 168 → 2, Startup inventory 281 → 0. New idle service summaries had no observed replacements. Single light and heavy windows measured 107.062 → 3.259 and 103.101 → 4.657 MB of logical writes. New heavy whole-VM writes reached 1,118.393 MB including other activity. No device wear inference.

[Separate Windows Server 2022 Release probe](https://github.com/zemeng5208/winstrata/actions/runs/49162616596) at `06391df` included Pulse `8ffc9b3`. All 25 reporting running. Idle, light and heavy 60 s logical writes were 2.471, 7.152 and 2.394 MB overall, 1.277, 1.248 and 1.288 MB in Pulse. Observed 36, 35 and 36 latest snapshot replacements. Idle mean 0.38490 cores and summed RSS 360.85 MB. No GUI, separate VM and no shutdown measurement. No direct comparison to the paired run.

Linux passed nine unit tests and one live collector integration test. The tests cover a deadline anchored to the first sample, equal and reordered timestamps, one commit, partial tail on disable, pause, peaks per frame and every measured value after reopening. The desktop telemetry page still uses the live summary. Full client testing, the existing private JSON history policy and remaining U03 work stay open.

<a id="pr-071"></a>

## 2026-12-13 · Plan 071 · Service and driver summaries

[#76](https://github.com/zemeng5208/winstrata/pull/76) merged at `4d6f8c70f7ac9cc7c04b0501c6dfb96c5c73f698`. Checked parents, content and references. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/49162429852). Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `fdca0470462163665be30e8fc907e6cc29f185c3` and its plan 070 addition at `d4c9b896831beebec5ee8ec3b9fd7619f6b1030e`. [U02](OPEN_ITEMS.md#pr-067), REQ-05–07 and 13, E2E-02/03/14. Rechecked the tracker, service and driver events, summary readers, release path, open work and error records. [Services](../architecture/SERVICES.md) always appends changes before deciding whether to rewrite the summary. Counters are live through the existing call. No new user action, permission, dependency or schema. Revert the session writer and corresponding tests together.

Linux passed 13 library, one summary and one real integration case after [ERR-103](modules/strata-services.md#err-103), plus nine policy tests. Verified 300 identical snapshots did not update the file, failure flags changed it and deletion caused recreation. Missing module data produced a gap, distinct from an empty successful enumeration. No service or driver was installed or changed. The [paired Windows workload](https://github.com/zemeng5208/winstrata/actions/runs/49161617692) swaps three collector executables on the same host and verifies that sampling progresses. Record the measured results before accepting the performance comparison. Client coverage and long runs remain open.

<a id="pr-070"></a>

## 2026-12-13 · Plan 070 · Startup inventory

[#75](https://github.com/zemeng5208/winstrata/pull/75) merged as `29519e301467b05e658c51d952490a9eacea3688`. Verified parent commits, candidate tree and documents. [Postmerge CI](https://github.com/zemeng5208/winstrata/actions/runs/49161947561). Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `fdca0470462163665be30e8fc907e6cc29f185c3`. [U02](OPEN_ITEMS.md#pr-067), REQ-05–07 and 13, E2E-02/03/14. Reviewed existing capture, tracker, inventory, summary, live call, errors and prior scenarios. [Startup](../architecture/STARTUP.md) keeps the same 200 ms delay and files. No new user operation. Revert the plugin writer and its tests together. Preserve valid version 1 history.

Linux passed six library cases, one real-session future-version case, two integration cases and nine policy checks. A disposable autostart fixture initially hit a read-only home in the sandbox. Both integration tests passed on the cloud host, including changes made while disabled. Verified 300 reordered observations, resumed history, partial metadata changes, denied reads, replacement retry, missing inventory and actual removal. Future versions stay untouched and emit a gap.

[Release probe](https://github.com/zemeng5208/winstrata/actions/runs/49161183243) used the [same harness](#pr-068) with Process and Startup at `39f851a` in `ac68183`. Each second all 25 reported running. Idle, light and heavy logical writes were 3.44, 7.89 and 4.13 MB per window. Startup wrote 6 bytes in each window. Zero inventory or summary replacements observed after warm-up. Idle mean 0.40182 cores, summed RSS 360.27 MB, VM-wide writes 43.54 MB. Startup still read 156.25 MB logically. Different VM, no GUI, shutdown or NAND coverage. U02 remains open.

<a id="pr-069"></a>

## 2026-12-13 · Plan 069 · Process checkpoints

[#74](https://github.com/zemeng5208/winstrata/pull/74) merged at `aabb3da64d53ac0979ca6f384c088e54ef9e2af3`. Verified both parents, tree, documents and [main CI](https://github.com/zemeng5208/winstrata/actions/runs/49160693252). Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `b9d3a0c09c8c3657729142a31cdf3af2756c2be3`. [U02](OPEN_ITEMS.md#pr-067), REQ-05–07 and 13, E2E-02/03/14. Reviewed the tracker, [private files](../architecture/PROCESS.md), call sites, flags, UI, prior findings and handoff. The desktop Processes & Activity page reads directly. No new settings or UI. Revert the session writer and its tests together. Both versions read the same files.

Linux passed two Process tests, five Core tracker tests and nine policy tests. Verified 150 identical samples and restart without rewriting the tree, clock boundaries, immediate events, changed threads, reused PIDs, missing and invalid destinations, real child and parent, pause, resume and release. Test live counters via the actual plugin rather than treating a saved count as a heartbeat. Pause and stop still verify persisted counts.

[Windows Server 2022 Release](https://github.com/zemeng5208/winstrata/actions/runs/49160565244), product `fef7b4a` in harness `c4d4739`, followed only by testing and formatting in plugin source. All 25 reporting running each second. Idle, light and heavy 60 s logical writes were 18.53, 18.35 and 19.53 MB overall and 1.07, 0.96 and 2.61 MB in Process. Observed 2, 2 and 5 tree replacements. [Before](#pr-068) there were 102, 128 and 102. Idle mean cores increased from 0.39453 to 0.51693, summed RSS changed from 362.49 to 360.87 MB and whole-VM writes were 41.02 MB. Separate VMs, short windows, no GUI, exit or NAND measurement. Do not infer CPU improvement or SSD life. Same-machine comparisons and actual client verification remain open.

<a id="pr-068"></a>

## 2026-12-13 · Plan 068 · Live desktop self-monitoring

[067](#pr-067) merged as [#73](https://github.com/zemeng5208/winstrata/pull/73) at `1c80a733d92ba6ae2aa70cd6ed79be503c725509`. The merge tree matched the approved candidate. Rechecked main and the existing registers. Read [AG-65](../standards/PLATFORM_ISOLATION.md) revision `05261b904f6d18eced5f25da8556c7766244fd27`. Owner authorized continued implementation and delegated PR review and merge under AG-24. No permanent authority change or protection bypass.

[U01](OPEN_ITEMS.md#pr-067) · REQ-08, 13, 19.17, 27 · E2E-08, 15. [Settings → Self-monitoring](../architecture/FRONTEND.md) uses the existing bridge and process tree with one previous sample per PID and start time, bounded by the existing 512-process limit. No extra log, background worker or arbitrary PID argument. Revert the route, bridge reader and visitor together. No data migration.

[Windows Server 2022 Release baseline](https://github.com/zemeng5208/winstrata/actions/runs/49158843235) on `0670930`, product at 067. All 25 enabled and reporting running every second, 22 plugin processes, 3 in Core, no GUI. Three 60 s windows with 5 s warm-up. Mean cores / summed RSS MB / process logical write MB for idle, 2 and 100 writes of 4096 bytes per second respectively were 0.39453 / 362.49 / 62.97, 0.42604 / 369.73 / 74.27 and 0.45260 / 371.93 / 62.81. VM-wide write MB were 48.25, 42.62 and 65.80. Polling metadata every 50 ms observed 102 idle tree replacements totalling 44.57 MB and 280 startup inventory replacements totalling 15.86 MB. Observed file lengths can miss changes. These are neither SSD media counters nor proof of every on-demand operation.

Linux development host passed desktop tests, six UI tests, nine policy tests and the GUI and workspace builds. Local `cargo dev verify` stopped at the runtime language isolation test because this kernel lacks Landlock, including on retry outside the sandbox. Keep the Linux CI gate. In Chromium on the real desktop bridge both languages and all three themes passed at widths 640, 780, 920, 1024 and 1340. Checked Settings and telemetry layout reuse, pause, forced read error, retry, sorting, resume, unmount and reopen. [WebView2 on Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49159989730) ran the same product code at 1044 × 788, read two samples, paused, refreshed, resumed, sorted and reopened after [ERR-102](ERRORS.md#err-102). Windows 10/11, independent services and long periods remain open under U01.

<a id="pr-067"></a>

## 2026-12-13 · Plan 067 · Incremental upgrade plan

[PR #72](https://github.com/zemeng5208/winstrata/pull/72) merged at `18bbc7acf05b2d6180fed62d6990311c2076e662` after the [Linux and Windows checks](https://github.com/zemeng5208/winstrata/actions/runs/49156239257) and the owner-comment gate passed. Fetched main matched the reviewed tree of `95ae327`. Both parents, all 42 added local references and the roadmap order were verified on the merge. Plan 067 uses this merge as its base.

[Design and proposed checks](../roadmap/UPGRADE.md) · [Open work](OPEN_ITEMS.md#pr-067). [Plan 067](../roadmap/PLAN.md#pr-067) follows [066](#pr-066). Product baseline `b5ddbde5e37cf2fa2f312e6ddd7dc69d04251d46`. Read [AG-65 platform standard](../standards/PLATFORM_ISOLATION.md) revision `05261b904f6d18eced5f25da8556c7766244fd27`. Reviewed the working diff, current readers and writers, open items, errors and preceding plans 064–066. The plan applies the updated GUI standard without changing acceptance results.

Rechecked the Windows [baseline](../roadmap/UPGRADE.md#baseline) using `git show` on the benchmark harness and Python CSV totals for 8,280 existing sample rows, including per-second totals. Idle Process and Startup accounted for 87.784429 MB of 90.115625 MB logical writes in 60 seconds. No device wear estimate. Changes are limited to the bilingual plan, indexes and tracking. The baseline was not rerun. No product changes, dependency approvals or implementation order decisions. First proposed verification is U01 on equivalent inputs.

Document checks on the Linux workspace. `git diff --check` passed. Python checked added local links and anchors, the 25 official plugin IDs and the bilingual section and work package IDs. Pandoc parsed ten tables in each language. `node --test .github/scripts/merge-policy.test.mjs` passed 9/9. Product and GUI acceptance remain open.

<a id="pr-066"></a>

## 066 · Official feature delivery standard

[Plan 066](../roadmap/PLAN.md#pr-066) extends [AG-64](../../AGENTS.md#ui-completion) on top of 065. The previous rule already required designated component reuse. The extension requires per-feature evidence from normal navigation through real results, failure recovery and layout comparison. [E2E-11](OPEN_ITEMS.md#e2e-11) still requires full runtime testing. Scope covers bilingual standards, indexes, requirements, acceptance, workflow and PR template. Linux workspace checks cover links, plan order and merge policy tests. Platform standard read at `05261b904f6d18eced5f25da8556c7766244fd27`. Product behavior, authorization and existing acceptance states stay unchanged.

<a id="baseline"></a>

## Repository baseline

On 2026-11-27, the owner created the public repository [zemeng5208/winstrata](https://github.com/zemeng5208/winstrata). Git and the GitHub API verified default branch `main`, commit `fafe461abadfdee477ffef14f8bae549bddd5872`, and the initial README and Apache-2.0 license.

The owner saved [Protect main](https://github.com/zemeng5208/winstrata/rules/28217627). The GitHub branch and effective rules endpoints confirmed protection is active, PRs and resolved review conversations are required, and force pushes and branch deletion are blocked. There is no required status check at the documentation-only baseline. The owner performs review and merge in the single-maintainer phase. PR 002 will validate and add the relevant CI and ordering checks.

## Progress

2026-12-12 update. The owner merged [#47](https://github.com/zemeng5208/winstrata/pull/47) into main. [#50](https://github.com/zemeng5208/winstrata/pull/50) updates the earlier draft entry for 033 below. Of plans 034–050, [034](#pr-034) is in draft and follows 061 in merge order.

| Work | State | Evidence and next action |
|---|---|---|
| PR 000 | Accepted | Owner merged [GitHub PR #1](https://github.com/zemeng5208/winstrata/pull/1) as `c3e8abf07895edbdd1f84792dbab5c48b00c25e8`. Verified main has the reviewed tree and active PR protection. |
| PR 001 | Accepted | Owner merged [GitHub PR #2](https://github.com/zemeng5208/winstrata/pull/2) as `e0a3bbf2ec8c6b3f322d3f0379e47618fd129c3c`. The merged tree matched the reviewed head. Linux doctor, build and verify passed on that tree. |
| PR 002 | Accepted | Both GitHub Actions checks are required on an up-to-date branch. Effective rules and PR 004 results verified. See ERR-004. |
| PR 003 | Merged with open acceptance items | The owner merged [GitHub PR #4](https://github.com/zemeng5208/winstrata/pull/4) as `f8809cc68c97ea841ca02ebe5e8c7a17a6287994`. Its tree matched the submitted tree. Linux workspace and both x64 link probes passed on that baseline. Packaging, signing and actual driver loading remain open. |
| PR 004 | Accepted for platform feasibility | The owner merged [GitHub PR #5](https://github.com/zemeng5208/winstrata/pull/5) as `36c12ddf45b6f2eb3b0f3ec401e0942f3fce14ee`. The file tree matched the reviewed head. Postmerge Linux, Windows and policy checks passed. |
| PR 005 | Accepted | The owner merged [protocols PR #6](https://github.com/zemeng5208/winstrata/pull/6). Main commit `14a8ec6` has the same tree as reviewed head `e446453`. |
| PR 006 | Accepted | Owner merged [GitHub PR #7](https://github.com/zemeng5208/winstrata/pull/7) as `6e601ed6dc8bec5769b3f28cc6790be57a58b78d`. The merge tree `9cd3c33c49919c7e82f73824f9e5581148d5ff62` matches the reviewed head. Main CI and merge policy succeeded. Windows 10/11 client and ReFS remain unverified. Plan 013 later exercised encrypted migration on Linux and on a Windows Server 2022 review head. That does not close the client or ReFS gaps. |
| PR 007 | Accepted | Owner merged [GitHub PR #9](https://github.com/zemeng5208/winstrata/pull/9) as `3e0097a44f54d552662b39ab3621002ebce59505`. Parents `6e601ed6dc8bec5769b3f28cc6790be57a58b78d` and `a95bb7005d014cc4872b56c78fc869a3e0705540`. Tree `faf3878360e09dd679e0f2ebe9aacb019ae37d72`. |
| PR 008 | Merged, acceptance still open | Owner merged [GitHub PR #12](https://github.com/zemeng5208/winstrata/pull/12) as `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` at 2026-11-27T13:03:10Z. Parents are `3e0097a44f54d552662b39ab3621002ebce59505` and `8eff3a84901eb430728b8d6d744a40d3d7e66155`. Tree `e745b6af56936bfc0971218cb9c692542122d940`. Reviewed head `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795` passed Linux, Windows, and merge policy. Main Linux, Windows, and Workspace checks succeeded, and the merge-policy workflow succeeded. Signed load and unload were not run. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46003769444) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46003769631) |
| PR 009 | Merged, acceptance still open | Owner merged [GitHub PR #15](https://github.com/zemeng5208/winstrata/pull/15) as `8fe3014846605a726249f64d58eaca9362eaacd4` at 2026-11-27T14:01:49Z. Parents are `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` and review head `e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0`. The recorded Windows evidence is head `565599ed4f6125fdfa737d4e83087027211879c2`. Main Linux, Windows, and Workspace checks succeeded, and the merge-policy workflow succeeded. Windows 10/11, a signed driver, a forced overflow, and E2E-02 were not run. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46012223713) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46012223697) |
| PR 010 | Merged, acceptance still open | Owner merged [GitHub PR #13](https://github.com/zemeng5208/winstrata/pull/13) as `145617f466fbb446085ec237a0593da50422e5d7` at 2026-11-27T14:16:11Z. Parents are `8fe3014846605a726249f64d58eaca9362eaacd4` and review head `788440e421a78a95424a8d828cc914111cd985b4`. The recorded checks are for `84e8d7b09360d118ce4e3b798a765540c7668eee`. Main Linux, Windows, and Workspace checks succeeded, and the merge-policy workflow succeeded. When plan 011's record was written, the commit-status API for `145617f466fbb446085ec237a0593da50422e5d7` returned no contexts, so no published description is claimed for that SHA. Signed `strata-proc` load, ETW, command lines, service stop records, Windows 10/11, E2E-02 and E2E-03 were not run. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46014395187) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46014395234) |
| PR 011 | Merged, acceptance still open | Owner merged [GitHub PR #14](https://github.com/zemeng5208/winstrata/pull/14) as `8c3ff461885360ed3450760ecd616615d6d3e77a`. Parents are `145617f466fbb446085ec237a0593da50422e5d7` and review head `88ced75049be795e05b7b2d9da815428921164d3`. Main Linux, Windows, and Workspace checks succeeded at 22:55:43, 22:56:18, and 22:56:24 Asia/Shanghai, and the merge-policy workflow succeeded. Signed `strata-net.sys` load, topology, discovery, PCAPNG export, untagged metadata retention, and E2E-04 were not run. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46020232461) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46020232474) |
| PR 012 | Accepted | Owner merged [GitHub PR #10](https://github.com/zemeng5208/winstrata/pull/10) as `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` at 2026-11-27T23:11:33+0800. Parents are `8c3ff461885360ed3450760ecd616615d6d3e77a` and `457e3fb6da9dd1bbc88ad32c4bd38a650f63e0d2`. Tree `f2178864f4417a496f70da8111ccc15d3e868e95`. |
| PR 013 | Merged, acceptance still open | Owner merged [GitHub PR #16](https://github.com/zemeng5208/winstrata/pull/16) as `a2471d5fc13f0a307ee39d2629c454aea4537809` at 2026-11-27T15:48:53Z. Parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`. Tree `68a5db4598a9659a437368289d368ce60dd5b7d2` matches that second parent. Main Linux passed. Main Windows failed `real_process_tree_pid_lifecycle_and_dedup`, and Workspace failed because Windows failed. See [ERR-005](modules/core.md#err-005). Key rotation is not crash-safe. Windows 10/11, ReFS, a second device, a second account, the GUI lock and E2E-10 were not run. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46028223956) |
| PR 052 | Merged, acceptance still open | Owner merged [GitHub PR #17](https://github.com/zemeng5208/winstrata/pull/17) as `004974215e239f96160b47d3eef40a84c316e802`. Parents are `a2471d5fc13f0a307ee39d2629c454aea4537809` and `a6a22c200eca6d67f5cffff6f370d0537567850e`. The process-tree test still requires one real exit, and it waits until a complete sample can report that exit. Windows workspace checks on this merge passed. Plan 051 does not implement this fix. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46036724064) |
| PR 051 | Merged, acceptance still open | Owner merged [GitHub PR #18](https://github.com/zemeng5208/winstrata/pull/18) as `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637` at 2026-11-27T17:19:35Z. The merged head is `b855c188c85bb9916bc388232f1469e9b849fcad`. Standards and records only. UI Moments is designated and unverified. This row is not acceptance of UI Moments. This record does not attach a CI URL to that merge. |
| PR 014 | Merged, acceptance still open | Owner merged GitHub PR #20 as `0accacbaa2dac43db3845cc8c08f23b4e831c413`. Parents are `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637` and `6744e0e0fbdc222fbea19851db5f5e2ed5e8cf25`. This standards record does not attach a CI URL and does not close E2E-06. The earlier review head `8778b09a853b18816517186e94aeb33e7b272869` passed Linux and the published `winstrata/merge-policy` status, then failed Windows plugin lifecycle tests with a sharing violation. The merged tree keeps the pinned plugin directory. |
| PR 053 | Merged | Owner merged [GitHub PR #24](https://github.com/zemeng5208/winstrata/pull/24) as `90601459c3662a586cc335c234315d54b20422be`. Standards only. It sits immediately after 014, and its direct prerequisite is 014. The dependency cells of 015 and 016 are unchanged. |
| PR 015 | Merged, acceptance still open | Owner merged [GitHub PR #22](https://github.com/zemeng5208/winstrata/pull/22) as `58b7d4fb13f5084222bb985c5c4a81a8b82692de` at 2026-11-27T18:50:26Z. Parents are `90601459c3662a586cc335c234315d54b20422be` and `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`. Review head `13483c1eb7750795bf042a1d12e00cdb51f34d8c` passed Linux, Windows, Workspace, and the published `winstrata/merge-policy` status. E2E-06, E2E-07, and E2E-12 remain open. |
| PR 016 | Merged, acceptance still open | Owner merged [GitHub PR #25](https://github.com/zemeng5208/winstrata/pull/25) as `ad10523d81870d106eeef553a426beeb250e94ff`. Parents are `58b7d4fb13f5084222bb985c5c4a81a8b82692de` and `e028aa0af006a777a8080afbe8cf15e88ebb37ad`. Closed PR #21 and `pr/016-desktop-gui` are not that branch. E2E-11, E2E-17, E2E-18, and E2E-19 are not closed. |
| PR 017 | Merged, acceptance still open | Owner merged [GitHub PR #28](https://github.com/zemeng5208/winstrata/pull/28) as `88249119943516437819d93eb7f7bcd50c3b45b8`. Parents are `ad10523d81870d106eeef553a426beeb250e94ff` and `cf7e7067ebcb248de3b1191852c84ace1236a36d`. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-01 and E2E-11 are not closed. |
| PR 018 | Merged, acceptance still open | Owner merged [GitHub PR #26](https://github.com/zemeng5208/winstrata/pull/26) as `857115ebbdc364358e6487609b59c56be80b2e3c` at 2026-11-27T20:02:11Z. Parents are `88249119943516437819d93eb7f7bcd50c3b45b8` and `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`. Tree `e3504f162f67459ddfed19ffa0e17ed71186f551`. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-02 and E2E-03 are not closed. |
| PR 019 | Merged, acceptance still open | Owner merged [GitHub PR #27](https://github.com/zemeng5208/winstrata/pull/27) as `2b4912a715a957b48e5451514a3a6d8393203545` at 2026-11-27T20:14:12Z. Parents are `857115ebbdc364358e6487609b59c56be80b2e3c` and `6b07f3f1240622a38f39f11f79abe60a9855a005`. Tree `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`. This record does not attach a CI URL to that merge. E2E-02 is not complete. |
| PR 020 | Merged, acceptance still open | Owner merged [GitHub PR #31](https://github.com/zemeng5208/winstrata/pull/31) as `ac37d400c338fe4364260db76a43eeea6226f792` at 2026-11-27T20:44:17Z. Parents are `2b4912a715a957b48e5451514a3a6d8393203545` and `579f85d63b338e4502f95abdbd122c3a815e2902`. Tree `eaf2cb961158b3cf0c76fc7c7685f8339e8817b8`. [OI-039](OPEN_ITEMS.md#oi-039) later closed on Windows Server 2022 (`main` job `141358973597` / PR #43 job `141382471227`); Windows 10/11 client remains [OI-001](OPEN_ITEMS.md#oi-001) and E2E-02 is not complete. |
| PR 021 | Merged, acceptance still open | Owner merged [GitHub PR #29](https://github.com/zemeng5208/winstrata/pull/29) as `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` at 2026-11-27T20:59:05Z. Parents are `ac37d400c338fe4364260db76a43eeea6226f792` and `8a1a2483dfa148645469eceeee055d2a01e2a878`. Tree `9b7b5a0d6288a36052ad294b8e92507b1606ebe1`. This record does not attach a CI URL to that merge. OI-016 and OI-018 stay closed. [ERR-019](ERRORS.md#err-019) is the plan 021 `OVERLAPPED` defect, resolved by the Windows retest on restacked head `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386`, not by `dc9d9e3`. E2E-02 is not complete. |
| PR 022 | Merged, acceptance still open | Owner merged [GitHub PR #30](https://github.com/zemeng5208/winstrata/pull/30) as `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` at 2026-11-27T21:20:12Z. Parents are `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` and `4b2d8bde503dbc1080def8bb74cad0de23dce8cb`. Tree `c5325e78a4c88bad49bb0fa62730ab5568d5af99`. [ERR-020](modules/strata-services.md#err-020) stays resolved; [ERR-021](modules/strata-services.md#err-021) is now resolved and [OI-043](OPEN_ITEMS.md#oi-043) closed on Windows Server 2022 (`main` job `141358973597` / PR #43 job `141382471227`). Windows 10/11 client remains [OI-001](OPEN_ITEMS.md#oi-001); E2E-03 and E2E-14 stay open. |
| PR 023 | Merged, acceptance still open | Owner merged [GitHub PR #35](https://github.com/zemeng5208/winstrata/pull/35) as `99ee221c74f22da63268462d8373c70b2047145f` at 2026-11-28T06:06:17+0800. Parents are `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` and `791258b5374e84c20e420c12c4a3ac972e93ac4a`. [OI-049](OPEN_ITEMS.md#oi-049) records the Windows Server 2022 probe on `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`. Windows 10 and Windows 11 stay [OI-001](OPEN_ITEMS.md#oi-001). E2E-03 and E2E-14 stay open. |
| PR 024 | Merged, acceptance still open | Owner merged [GitHub PR #33](https://github.com/zemeng5208/winstrata/pull/33) as `d34d8cadb052270a2db9c3b299847f5e6d591d9b` at 2026-11-28T06:18:07+0800. Parents are `99ee221c74f22da63268462d8373c70b2047145f` and `7c84ef909ae811aedcf78bb75cf8a426d4e3bfc7`. This record does not attach a CI URL to that merge. [OI-046](OPEN_ITEMS.md#oi-046) stays open. [ERR-023](modules/core.md#err-023) stays resolved. This restack does not retest them. E2E-08 stays open. |
| PR 025 | Merged, acceptance still open | Owner merged [GitHub PR #32](https://github.com/zemeng5208/winstrata/pull/32) as `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07` at 2026-11-28T06:26:27+08:00. Parents are `d34d8cadb052270a2db9c3b299847f5e6d591d9b` and `21aed39dcbf4f59dc91929485d4a9b0591e9ec87`. Tree `15515fe599215c000649b8cf193c63fff4c7b832`. Author zemeng5208. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-08 and E2E-15 stay open. |
| PR 026 | Merged | Owner merged [GitHub PR #36](https://github.com/zemeng5208/winstrata/pull/36) as `5ec88a15db88c3f323445123d60733b89103cddc` at `2026-11-28T06:57:17+08:00` (`plugins/strata-budget`). [OI-050](OPEN_ITEMS.md#oi-050) closed on `windows-2022` & local Windows 11; storage cleanup throttling and GUI refresh budgets remain [OI-051](OPEN_ITEMS.md#oi-051); E2E-08 and E2E-15 remain open. |
| PR 027 | Merged | Owner merged [GitHub PR #34](https://github.com/zemeng5208/winstrata/pull/34) as `4ed6298d4e6eb927d564472ff3122d4f12bd8f05` at `2026-11-28T07:06:59+08:00` (`plugins/strata-script`). [OI-044](OPEN_ITEMS.md#oi-044), [OI-045](OPEN_ITEMS.md#oi-045), E2E-07, and E2E-12 stay open. |
| PR 028 | Merged | Owner merged [GitHub PR #37](https://github.com/zemeng5208/winstrata/pull/37) as `f63fcb887898b1c8d409c1ab442b7f99439b900f` at `2026-11-28T07:36:26+08:00` (`plugins/strata-filter`). [OI-052](OPEN_ITEMS.md#oi-052) closed on Server 2022; [OI-053](OPEN_ITEMS.md#oi-053) remains partially tested; E2E-04/05/07/08 remain open. |
| PR 029 | Merged | Owner merged [GitHub PR #38](https://github.com/zemeng5208/winstrata/pull/38) as `cce7f6d1ed6b58cfd6ab12fb28e778a2782a2f6b` at `2026-11-28T07:57:44+08:00` (`plugins/strata-tag`). [OI-054](OPEN_ITEMS.md#oi-054) closed on Windows 11 idle page, [OI-055](OPEN_ITEMS.md#oi-055) & [ERR-024](modules/strata-script.md#err-024) closed/resolved on Server 2022; [OI-056](OPEN_ITEMS.md#oi-056), E2E-04, and E2E-05 stay open. |
| PR 030 | Merged | Owner merged [GitHub PR #39](https://github.com/zemeng5208/winstrata/pull/39) as `4f257aee948d10af41e7fbddb96d8cfaa46697af` at `2026-11-28T09:51:08+08:00` (`plugins/strata-storage`). [OI-057](OPEN_ITEMS.md#oi-057) closed in PR 054; [ERR-025](modules/strata-storage.md#err-025) & [OI-058](OPEN_ITEMS.md#oi-058) resolved/closed; [OI-024](OPEN_ITEMS.md#oi-024), [OI-059](OPEN_ITEMS.md#oi-059), [OI-060](OPEN_ITEMS.md#oi-060), E2E-05, and E2E-15 stay open. |
| PR 055 | Merged | Standards only: [AG-65](../../AGENTS.md#ag-65), bilingual [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) (baseline `4f257aee948d10af41e7fbddb96d8cfaa46697af`), mandatory active reading gate, and [OI-061](OPEN_ITEMS.md#oi-061). Owner merged [GitHub PR #40](https://github.com/zemeng5208/winstrata/pull/40) as `27585604b198e663ee8fd542dac3db0cf7036e26`. |
| PR 054 | Merged | Windows 11 local verification, AppContainer/WebView2/tray fixes, external PCAPNG check, `ERR-029` fix, and prerequisite dispositions on `pr/054-windows11-remediation`. Owner merged [GitHub PR #41](https://github.com/zemeng5208/winstrata/pull/41) as `9fa7f5c1d92ff03c52bbd8343b86c26317779da9`. Cites and updates [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) ([AG-65](../../AGENTS.md#ag-65)). Closes [ERR-026](modules/core.md#err-026), [ERR-027](modules/desktop.md#err-027), [ERR-029](modules/core.md#err-029), [OI-006](OPEN_ITEMS.md#oi-006), [OI-013](OPEN_ITEMS.md#oi-013), [OI-021](OPEN_ITEMS.md#oi-021), and [OI-057](OPEN_ITEMS.md#oi-057); registers [ERR-028](modules/core.md#err-028) / [OI-062](OPEN_ITEMS.md#oi-062); records local deferrals ([OI-001](OPEN_ITEMS.md#oi-001)..[OI-004](OPEN_ITEMS.md#oi-004), [OI-007](OPEN_ITEMS.md#oi-007), [OI-012](OPEN_ITEMS.md#oi-012), [OI-014](OPEN_ITEMS.md#oi-014)). |
| PR 031 | Merged | Owner merged [GitHub PR #42](https://github.com/zemeng5208/winstrata/pull/42) as `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` at `2026-11-29T13:20:45Z`; post-merge `main` [WinStrata CI 46266963465](https://github.com/zemeng5208/winstrata/actions/runs/46266963465) and [WinStrata merge policy 46266963552](https://github.com/zemeng5208/winstrata/actions/runs/46266963552) passed completely (`ERR-030` resolved; [OI-025](OPEN_ITEMS.md#oi-025), [OI-034](OPEN_ITEMS.md#oi-034), [E2E-04](OPEN_ITEMS.md#e2e-04) remain open). |
| PR 032 | Merged | Owner merged [GitHub PR #43](https://github.com/zemeng5208/winstrata/pull/43) as `1cea6963225f72a93056bdb78758ac637d80a44c`; post-merge `main` [WinStrata CI 46655414356](https://github.com/zemeng5208/winstrata/actions/runs/46655414356) and [WinStrata merge policy 46655414422](https://github.com/zemeng5208/winstrata/actions/runs/46655414422) passed completely (`ERR-021`, `ERR-031` resolved; `OI-039`, `OI-043`, `OI-050` closed on Server 2022). |
| PR 056 | Merged | Owner merged [GitHub PR #44](https://github.com/zemeng5208/winstrata/pull/44) (`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9`) into `main` as `7be379a8245d77e448cc6e2b0f1304e602e9e254`; post-merge `main` [WinStrata CI 46851485654](https://github.com/zemeng5208/winstrata/actions/runs/46851485654) and [WinStrata merge policy 46851485651](https://github.com/zemeng5208/winstrata/actions/runs/46851485651) passed completely (`OI-023` closed; `ERR-032` resolved). |
| PR 057 | Merged | The owner merged [#45](https://github.com/zemeng5208/winstrata/pull/45) on 2026-12-08 (`8bdba929481beb9e7f90d1221e7cc4e825292373`). The merge tree matches the reviewed head `7ba65de`. Linux, Windows and Workspace checks passed, as did the merge-policy workflow. [CI](https://github.com/zemeng5208/winstrata/actions/runs/48062237841) · [Policy](https://github.com/zemeng5208/winstrata/actions/runs/48062237988) |
| PR 058 | Merged | Owner merged [#46](https://github.com/zemeng5208/winstrata/pull/46) as 7652bdf. Both platform jobs passed on main. [Automatic policy verified](OPEN_ITEMS.md#oi-064). |
| PR 059 | [Merged #48](https://github.com/zemeng5208/winstrata/pull/48) | `c40e1bf` · [Review and measurements](#pr-059) · [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) |
| PR 060 | [Merged #49](https://github.com/zemeng5208/winstrata/pull/49) | `552b3dc` · [Review](#pr-060) · [Post-merge verification](#pr-033-after-060) · [Driver acceptance open](OPEN_ITEMS.md#oi-007) |
| PR 033 | [Merged #47](https://github.com/zemeng5208/winstrata/pull/47) | [StrataTrust and shared storage](#pr-033-implementation) · [Integration with 060](#pr-033-after-060) · [Client coverage](OPEN_ITEMS.md#oi-065) |
| PR 061 | [Merged #50](https://github.com/zemeng5208/winstrata/pull/50) | `7eaa198` · [Acceptance gaps and measurements](#pr-061) |
| PR 034 | [Merged #51](https://github.com/zemeng5208/winstrata/pull/51) | `d20f3af` · [StrataDependency](#pr-034) · [Windows client checks](OPEN_ITEMS.md#oi-066) · [Separate client measurements](CLIENT_061.md) |
| PR 062 | [Merged #52](https://github.com/zemeng5208/winstrata/pull/52) | `a151f99` · [V1 Official GUI Adoption](#pr-062) |
| PR 063 | [Merged #53](https://github.com/zemeng5208/winstrata/pull/53) | `ef46aa2` · [Live Process & Software Grouping Monitor](#pr-063) |
| PR 035 | Draft (`pr/035-strata-apps`) | [StrataApps](#pr-035) · `plugins/strata-apps` & `core/src/plugins/apps.rs` (`4/4` Windows 11 host integration tests passed). |
| PR 036 | Draft (`pr/036-strata-update`) | [StrataUpdate](#pr-036) · `plugins/strata-update` & `core/src/plugins/update.rs` (`3/3` Windows 11 host integration tests passed). |
| PR 037 | Draft ([PR #56](https://github.com/zemeng5208/winstrata/pull/56)) | [StrataSecurity](#pr-037) · `plugins/strata-security` & `core/src/plugins/security.rs` (Linux + Windows CI GREEN). |
| PR 038 | Draft ([PR #57](https://github.com/zemeng5208/winstrata/pull/57)) | [StrataSnapshot](#pr-038) · `plugins/strata-snapshot` & `core/src/plugins/snapshot.rs` (`4/4` snapshot + `6/6` lifecycle tests passed). |
| PR 039 | Draft ([PR #58](https://github.com/zemeng5208/winstrata/pull/58)) | [StrataRules](#pr-039) · `plugins/strata-rules` & `core/src/plugins/rules.rs` (`2/2` rules + `6/6` lifecycle tests passed). |
| PR 040 | Draft ([PR #59](https://github.com/zemeng5208/winstrata/pull/59)) | [Shared index, profiles, search and relations](#pr-040) · `core/src/index.rs` & `apps/desktop/src/bridge.rs`. |
| PR 041 | Draft ([PR #60](https://github.com/zemeng5208/winstrata/pull/60)) | [StrataTimeline](#pr-041) · `plugins/strata-timeline` & `core/src/plugins/timeline.rs` (`host.rs` + `6/6` lifecycle tests passed). |
| PR 042 | Draft ([PR #61](https://github.com/zemeng5208/winstrata/pull/61)) | [Dashboard dynamic widgets & JSON/CSV/HTML exports](#pr-042) · `core/src/export.rs` & `apps/desktop/src/bridge.rs`. |
| PR 043 | Draft ([PR #62](https://github.com/zemeng5208/winstrata/pull/62)) | [Local-first shared market & composite packages](#pr-043) · `core/src/market.rs` & `apps/desktop/src/bridge.rs`. |
| PR 044 | Draft ([PR #63](https://github.com/zemeng5208/winstrata/pull/63)) | [Independent versioning, signed updates, pinning & transactional rollback](#pr-044) · `core/src/updates.rs`. |
| PR 045 | Draft ([PR #64](https://github.com/zemeng5208/winstrata/pull/64)) | [StrataMCP](#pr-045) · `plugins/strata-mcp` & `core/src/plugins/mcp.rs` (`host.rs` + `6/6` lifecycle tests passed). |
| PR 046 | Draft ([PR #65](https://github.com/zemeng5208/winstrata/pull/65)) | [MCP plugin/script dev, reload & publication workflows](#pr-046) · `core/src/mcp_dev.rs` (Linux + Windows CI GREEN). |
| PR 047 | Draft ([PR #66](https://github.com/zemeng5208/winstrata/pull/66)) | [StrataRescue](#pr-047) · `plugins/strata-rescue` & `core/src/plugins/rescue.rs` (25/25 built-in plugins complete; `host.rs` + `6/6` lifecycle tests passed). |
| PR 048 | Draft ([PR #67](https://github.com/zemeng5208/winstrata/pull/67)) | [Performance, I/O, storage & budget verification](#pr-048) · `core/src/bench.rs` & `core/tests/perf_budgets.rs`. |
| PR 049 | Draft ([PR #68](https://github.com/zemeng5208/winstrata/pull/68)) | [Cross-module security, compatibility & regression validation](#pr-049) · `core/tests/security_regressions.rs`. |
| PR 050 | Draft ([PR #69](https://github.com/zemeng5208/winstrata/pull/69)) | [Development build delivery, OI-061 automated platform isolation gate & final 25-plugin / 65-rule reconciliation](#pr-050) · `toolchains/dev/src/isolation.rs` & `isolation_gate.rs` (Linux + Windows CI GREEN). |
| PR 064 | Draft ([PR #70](https://github.com/zemeng5208/winstrata/pull/70)) | [Zstandard 1.6.0 + structured log dictionary automatic compression](#pr-064) · `core/src/hybrid/compress.rs` & `core/src/storage_policy.rs` (Linux + Windows CI GREEN). |
| PR 065 | Draft (`pr/065-dev-sec-audit-detail-ui`) | [Developer & security auditor forensic detail and Zstd telemetry UI](#pr-065) · `apps/desktop/src/{processes,bridge}.rs` & `packages/ui/compose/`. |
| Core and PL-01 through PL-25 | Core plus all 25 built-in plugin implementations in the workspace | Plan 007 verifies the in-process scheduler and bus on Linux. Plan 008 adds the service control plane without collection. Plan 009 adds user-mode file and registry watches. Plan 010 samples processes, threads and modules without loading a driver. Plan 011 adds user-mode network observation and selective packet retention. Plan 012 verifies hybrid writes, queries, segments, the index, capacity and corruption rollback on Linux. Plan 013 verifies passwords, locking, encryption, backup, restore and cross-location migration on Linux. Plan 052 waits for a complete process sample and still requires the exit. Plan 014 keeps the 25 official identities installed and runs native third-party packages in separate processes. Plan 017 records opt-in and does not start a collector. Plan 018 runs the process collector and leaves it disabled until enabled. Plan 019 runs `strata.registry` in process. Plan 020 runs `strata.env` in process. Plan 021 runs `strata.trace` in process. Plan 022 runs `strata.services` when `winstrata-strata-services` is beside the runtime, and it stays disabled until enabled. Plan 023 runs `strata.startup` when `winstrata-strata-startup` is beside the runtime, and it stays disabled until enabled. Plan 024 runs `strata.pulse` when `winstrata-strata-pulse` is beside the runtime, and it stays disabled until enabled. Plan 025 reads attached runtime faults, queues, latency and loss and leaves that entry disabled until enabled. Plan 026 runs `strata.budget` when `winstrata-strata-budget` is beside the runtime, and it stays disabled until enabled. Plan 027 registers `strata.script` only when `winstrata-strata-script` is beside the runtime and leaves it disabled until enabled. Plan 028 registers `strata.filter` only when `winstrata-strata-filter` is beside the runtime and leaves it disabled until enabled. Plan 029 registers `strata.tag` only when `winstrata-strata-tag` is beside the runtime and leaves it disabled until enabled. Plan 030 registers `strata.storage` only when `winstrata-strata-storage` is beside the runtime and leaves it disabled until enabled. Plan 031 registers `strata.net` only when `winstrata-strata-net` is beside the runtime and leaves it disabled until enabled. Plan 032 registers `strata.disk` only when `winstrata-strata-disk` is beside the runtime and leaves it disabled until enabled. Plan 033 registers StrataTrust. [PR 034](#pr-034) registers StrataDependency. [PR 035](#pr-035) registers StrataApps. The remaining collectors are plans 036–047. |

<a id="pr-065"></a>

## Plan 065 · Developer & security auditor forensic detail and Zstd telemetry UI

2026-12-13. Stacked on `pr/064-zstd-log-compression` (`f5c6c92`) per owner instruction to enrich software/process/network/storage telemetry for developers and cybersecurity auditors and continuously polish the UI. Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `f5c6c92` ([AG-65](../../AGENTS.md#ag-65)).

- **Read-only Process & Security Telemetry (`apps/desktop/src/processes.rs`, `apps/desktop/Cargo.toml`)**:
  - Reuses pinned `windows-sys = "=0.61.2"` (enabling `Win32_Security` under Windows-only dependencies) with a matching Linux `/proc` reserve — zero new crates, zero background polling threads, zero privilege elevation.
  - Collects per-process parent name (`PPID ← parentName`), session ID (`TokenSessionId`), architecture (`x64`/`wow64-x86`), token elevation (`TokenElevation`), mandatory integrity level (`system`/`high`/`medium`/`low`/`untrusted`/`restricted`), start time & uptime, kernel vs. user CPU ms, peak working set, page faults, total I/O ops, objective path trust zone (`system32`/`program_files`/`appdata_temp`/`user_profile`/`windows_other`/`other`), and objective non-verdict audit flags (`temp_or_downloads_exec`, `elevated`, `session0_non_system_path`, `wow64_32bit`, `high_handles`, `high_memory`, `restricted_handle`), plus software-group & snapshot rollups.
- **Forensic & Compression UI Upgrades (`apps/desktop/src/bridge.rs`, `packages/ui/compose/`)**:
  - Exposes live `winstrata_core::compression_stats()` in `GET /state` and renders a dedicated **Zstandard (RFC 8878) Automatic Log Compression** telemetry card on `/storage` plus a compact zero-scroll Zstd status pill on the `/` Overview Bento cockpit.
  - Upgrades `/activity` with a 6-card developer/auditor KPI strip, posture filter pills (`Flagged`, `Elevated`, `Temp Exec`, `WOW64`), `Handles` & `IOPS` sorting, expandable forensic inspectors with one-click **Copy Path** & **Copy Forensic JSON**, and a 28-column forensic CSV export.
  - Upgrades `/network` with security-auditor connection filters (`All` / `Public Egress` / `Outbound` / `Listening`), search input, objective `EXT`/`LAN`/`Local` endpoint classification, and one-click forensic network summary copy.
  - Strictly preserves `AG-64` (4 approved MIT sources only, `style-src 'self'`, 3 themes, zh-CN/EN parity, zero new frontend dependencies).

<a id="pr-064"></a>

## Plan 064 · Zstandard (RFC 8878) + structured log dictionary automatic storage compression

2026-12-13. Stacked on `pr/050-delivery-isolation` (`2a9890c`) per owner approval of Scheme A+ (`AG-08`/`AG-39`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `2a9890c` ([AG-65](../../AGENTS.md#ag-65)).

- **Approved dependency**: Pinned `zstd = "=0.14.5"` (`zstd-safe 8.4.0` / `zstd-sys 2.2.0+zstd.1.6.0`, BSD-3-Clause static C build; zero `libc`/`openssl` on Windows, zero `windows-sys` on Linux, verified by `isolation_gate.rs`).
- **Automatic transparent Hybrid compression (`core/src/hybrid/compress.rs`, `core/src/hybrid/mod.rs`)**:
  - `WSD1` dictionary-accelerated Zstd frames (built-in `LOG_DICT_V1` schema dictionary) for records `<= 8 KiB` and `WSZ1` standard Zstd frames (level 6) for larger payloads/snapshots/blocks.
  - Compresses BEFORE `WSE1` AES-256-GCM sealing so encrypted stores shrink identically while preserving key rotation (`change_password`) and 100% backward compatibility with legacy uncompressed records and plaintext Wireshark `.pcapng` capture segments.
  - Guaranteed never-inflate invariant (falls back to raw if compressed >= raw) and strict pre-allocation `max_len` zip-bomb defense (`AG-23`).
- **RFC 8878 multi-frame `.log.zst` logs (`core/src/storage_policy.rs`, `core/src/lib.rs`)**: Added `Core::append_compressed_log` and transparent `Core::read_saved_log` supporting concatenated Zstd frames alongside legacy `.log` files.
- **Measured verification**:
  - `core/tests/zstd_compression.rs` (`2/2` passed): individual structured Hybrid logs **67.66% saved** (`62,582 B -> 20,242 B`; 120 JSON events `45,612 B -> 13,648 B` plaintext / `17,488 B` AES-256-GCM encrypted including nonces+tags); multi-frame `.log.zst` **97.47% saved** (`30,930 B -> 783 B`, 39.5× ratio); key rotation, never-inflate, and zip-bomb checks passed.
  - `hybrid::tests` (`10/10`), `dashboard_export`, `perf_budgets`, `security_regressions`, `updates_rollback`, `isolation_gate` (`3/3`), and `merge-policy.test.mjs` (`9/9`) all passed.

<a id="pr-050"></a>

## Plan 050 · Development build delivery, platform isolation gate (OI-061) and final reconciliation

2026-12-13. Stacked on `pr/049-security-regressions` (`4980556`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `4980556` ([AG-65](../../AGENTS.md#ag-65)).

- **Machine-verifiable platform isolation & governance gate (`toolchains/dev/src/isolation.rs`, `toolchains/dev/tests/isolation_gate.rs`, `cargo dev check-isolation`, wired into `cargo dev verify`)**:
  - Verifies target-triple `cargo tree --locked --workspace --target <triple> -e normal` isolation: Windows (`x86_64-pc-windows-msvc`) contains zero `libc`/`openssl` crates; Linux (`x86_64-unknown-linux-gnu`) contains zero `windows-sys`/`windows-targets`/`windows-link` crates.
  - Audits staged runtime deliverables: blocks non-runtime engineering docs (`docs/`, `AGENTS.md`, `PLATFORM_ISOLATION.md`), foreign-platform binaries by magic bytes & extension (ELF/`.so`/`libwinstrata_shim` on Windows; MZ/`.exe`/`.dll`/`.sys`/`.inf`/`.cat` on Linux), symlinks, and packages exceeding `250 MiB` (`ACCEPTANCE.md §10`).
  - Reconciles all **25/25 built-in plugins** in workspace `Cargo.toml` and all **65/65 bilingual governance rules** (`AG-01`..`AG-65`) in `AGENTS.md` and `docs/zh-CN/AGENTS.md`.
- **Verification**:
  - `cargo test --locked -p winstrata-dev --test isolation_gate` (`3/3` passed, `0.46s`, 0 warnings).
  - Real Windows 11 x64 `--release` build & staged deliverable audit (`winstrata-dev check-isolation` + `winstrata-dev audit-deliverable windows`): `windows_crates=46` (zero `libc`/`openssl`), `linux_crates=45` (zero `windows-sys`), `builtin_plugins=25/25`, `governance_rules=65/65`, staged deliverable `files=33` (25 release `.exe` binaries covering all 25 built-ins + desktop + runtime + service + 8 `packages/ui/dist` assets), **`total_bytes=21,562,359` (`20.56 MiB` ≤ `250.00 MiB`)**, zero foreign binaries, zero `docs/`.
  - Real Windows 11 x64 `--release` `perf_budgets` benchmark: plaintext commit `62 ms` / search P95 `27 ms` / peak RSS `9,976 KiB` (`9.74 MiB`); AES-256-GCM encrypted commit `65 ms` / search P95 `53 ms` / peak RSS `10,384 KiB` (`10.14 MiB`), `untagged_disk_bytes=0`, `disabled_live_plugins=0`, `refresh_write_delta_bytes=0`.
- **Honest remaining open items for owner hardware & release acceptance**: Windows 10 x64 client host (`OI-001`), ReFS (`OI-002`), signed kernel drivers & Secure Boot/HVCI (`OI-007`), Windows service registration (`OI-014`), 3×10-minute reference-hardware GUI/background stability runs, and sequential owner review & merge of Draft PRs 035–050 (`#54–#69`).

<a id="pr-049"></a>

## Plan 049 · Security, compatibility and end-to-end regression validation

2026-12-13. Stacked on `pr/048-perf-benchmarks` (`50ef7e4`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `50ef7e4` ([AG-65](../../AGENTS.md#ag-65)).

- **Cross-module security regression suite (`core/tests/security_regressions.rs`)**: Validates in one integrated flow: AES-256-GCM vault lock fail-closed enforcement across `search_index`, `object_profile`, and `export_report`; wrong-passphrase rejection; plaintext export confirmation gate, path-traversal and outside-scope rejection, and HTML XSS escaping; HMAC/SHA-256 signed update tamper rejection + transactional rollback preserving encrypted history; local-only MCP dev remote & credential-leak rejection; third-party `rescue: true` escalation rejection (`rescue_isolated`), 25/25 built-ins default-off & `strata.rescue` `batch == false`; and `PacketLedger` memory-only untagged capture disk denial.
- **Verification**: `cargo test --locked -p winstrata-core --test security_regressions` passed with zero warnings. Honest limits: Windows 10 host (`OI-001`) and signed kernel drivers (`OI-007`) stay open.

<a id="pr-048"></a>

## Plan 048 · Approved performance, I/O, storage and sustained stability benchmarks

2026-12-13. Stacked on `pr/047-strata-rescue` (`166d1a9`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `166d1a9` ([AG-65](../../AGENTS.md#ag-65)).

- **Reproducible benchmark & budget suite (`core/src/bench.rs`, `core/tests/perf_budgets.rs`)**: Measures sustained `Hybrid` batch commits (60 objects + 240 events), 20 `search_index` queries, bounded `EventBus` burst backpressure loss accounting (`192` published → `64` delivered + `128` dropped), `PacketLedger` untagged capture zero-disk-write invariant (`0 B`), and disabled-plugin zero-process/zero-refresh-write invariant (`25/25` catalog, `0` live, `0 B` delta) under both plaintext and AES-256-GCM encrypted workspaces.
- **Measured Windows 11 x64 observations (`cargo test --locked -p winstrata-core --test perf_budgets -- --nocapture`)**:
  - Plaintext: commit `82 ms`, search median `41.7 ms` / P95 `45 ms`, peak RSS `11,448 KiB` (`11.2 MiB` ≤ `150 MiB`), untagged disk `0 B`, disabled live plugins `0`, refresh writes `0 B`.
  - Encrypted (CNG AES-256-GCM): commit `295 ms`, search median `82.6 ms` / P95 `131 ms`, peak RSS `11,948 KiB` (`11.7 MiB` ≤ `150 MiB`), untagged disk `0 B`, disabled live plugins `0`, refresh writes `0 B`.
  - Honest limit: 10-minute sustained reference-hardware GUI/background stability window and 5-reboot cold-start matrix remain open for final owner hardware acceptance.

<a id="pr-047"></a>

## Plan 047 · StrataRescue temporary restricted local channel (25/25 built-ins)

2026-12-13. Stacked on `pr/046-mcp-dev-workflows` (`412aa12`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `412aa12` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-rescue`, `core/src/plugins/rescue.rs`)**: Implemented the 25th and final built-in plugin `strata.rescue` (`winstrata-strata-rescue`, `batch: false`, `rescue: true`), disabled by default, excluded from `enable_batch`, with zero presets, zero malware database, and zero automatic repair. Enforces local-only `stdio`/loopback authorization (`remote_rejected`), strictly allowlisted named actions (`quarantine_file`, reversible `restore_file`, `terminate_process`, ownership-confirmed `cleanup_remnant`), host+plugin protected OS path and system/self PID rejection (`protected_target`), arbitrary shell/PowerShell/registry/service command denial (`action_denied`), immediate session revocation (`session_inactive`), full audit logging, and `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-rescue --test host` (`1/1`) and `cargo test --locked -p winstrata-runtime --test lifecycle` (`6/6`, verifying all 25/25 built-in plugins) passed with zero warnings.

<a id="pr-046"></a>

## Plan 046 · MCP plugin/script development, hot-reload and publication workflows

2026-12-13. Stacked on `pr/045-strata-mcp` (`e9164ca`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `e9164ca` ([AG-65](../../AGENTS.md#ag-65)).

- **Core MCP dev workflows (`core/src/mcp_dev.rs`)**: Implemented local-only external-agent workflows (`mcp_dev_scaffold`, `mcp_dev_edit`, `mcp_dev_build_and_test`, `mcp_dev_install_or_reload`, `mcp_dev_publish`) without recompiling Core, enforcing remote peer rejection, credential/API-key/monitoring-data isolation (`REQ-26.01`/`REQ-26.03`), and explicit `confirm_public_release` consent (`REQ-22.03`).
- **Verification**: `cargo test --locked -p winstrata-core --test mcp_dev_workflows` passed (zero warnings).

<a id="pr-045"></a>

## Plan 045 · StrataMCP local-only connection, dynamic tools and audited history queries

2026-12-13. Stacked on `pr/044-updates-rollback` (`19669e9`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `fc755d5` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-mcp`, `core/src/plugins/mcp.rs`)**: Added disabled-by-default `strata.mcp` (`winstrata-strata-mcp`) exposing `mcp.auth`, `mcp.tools`, and `mcp.call` with strict `stdio`/loopback locality enforcement (`remote_rejected` on LAN/WAN peers), prohibition of general admin/shell tools (`policy_rejected`), dynamic tool registration/revocation, per-agent budgets (`budget_exceeded`), full audit trail, Core encrypted `Hybrid` history summaries, vault lock gating, and `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-mcp --test host` and `cargo test --locked -p winstrata-runtime --test lifecycle` (`6/6`) passed (zero warnings). [MCP.md](../architecture/MCP.md) · [Module register](modules/strata-mcp.md).

<a id="pr-044"></a>

## Plan 044 · Independent component versioning, signed updates, pinning and transactional rollback

2026-12-13. Stacked on `pr/043-extension-market` (`4498127`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `4498127` ([AG-65](../../AGENTS.md#ag-65)).

- **Core signed updates & rollback (`core/src/updates.rs`)**: Implemented independent versioning and pinning for Core, Service, Driver, and Runtime components, OS-backed SHA-256 + HMAC-SHA256 envelope signing/verification (Windows CNG / Linux OpenSSL 3), automatic transactional rollback on apply failure and manual rollback preserving `Settings` & `Hybrid` history, and explicit driver restart prompts without silent reboot.
- **Verification**: `cargo test --locked -p winstrata-core --test updates_rollback` passed (zero warnings).

<a id="pr-043"></a>

## Plan 043 · Local-first shared extension market, composite packages and publication rules

2026-12-13. Stacked on `pr/042-dashboard-exports` (`949d8cc`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `949d8cc` ([AG-65](../../AGENTS.md#ag-65)).

- **Core shared market (`core/src/market.rs`)**: Implemented unified official/community/installed/updates market with local & custom sources, composite packages (forcing bundled scripts inactive on install), automatic validation (reserved official IDs, rescue isolation, forbidden private/monitoring files, dependency & capability conflicts, unsigned warnings), permission revocation, built-in uninstall protection, and explicit `confirm_public_release` publication consent.
- **Desktop bridge (`apps/desktop/src/bridge.rs`)**: Added read-only `market-query` command.
- **Verification**: `cargo test --locked -p winstrata-core --test market` and `cargo test --locked -p winstrata-desktop --lib` passed (zero warnings).

<a id="pr-042"></a>

## Plan 042 · Customizable dashboard dynamic widgets, history flows and JSON/CSV/HTML exports

2026-12-13. Stacked on `pr/041-strata-timeline` (`a3755ae`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `a3755ae` ([AG-65](../../AGENTS.md#ag-65)).

- **Core report exporter (`core/src/export.rs`)**: Added `Core::export_report` supporting real JSON, RFC-4180 CSV, and XSS-escaped standalone HTML5 reports with SHA-256 digests, authorized-scope & reparse-point path verification, encrypted-workspace `confirm_plaintext` gate, and history-mode operation.
- **Desktop bridge (`apps/desktop/src/bridge.rs`)**: Added `dashboard-widgets` (dynamic plugin widget discovery synced with persisted `DashboardLayout` and locale) and `export-report` commands.
- **Verification**: `cargo test --locked -p winstrata-core --test dashboard_export` and `cargo test --locked -p winstrata-desktop --lib` passed (zero warnings). Phase 3 implementation complete.

<a id="pr-041"></a>

## Plan 041 · StrataTimeline multi-track timeline, analysis-only playback and range export

2026-12-13. Stacked on `pr/040-shared-index-search` (`5d78301`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `5d78301` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-timeline`, `core/src/plugins/timeline.rs`)**: Added disabled-by-default `strata.timeline` (`winstrata-strata-timeline`) exposing `timeline.query`, `timeline.playback` (`analysis_only: true`, `system_side_effects: 0`), and `timeline.export` (`json`/`csv`) over encrypted `Hybrid` event windows with explicit gap & confidence markers, source jumps, out-of-scope export denial, vault lock gating, and `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-timeline --test host` and `cargo test --locked -p winstrata-runtime --test lifecycle` passed (`6/6`, zero warnings). [TIMELINE.md](../architecture/TIMELINE.md) · [Module register](modules/strata-timeline.md).

<a id="pr-040"></a>

## Plan 040 · Core & Desktop shared index, unified profiles, search and relation graph

2026-12-13. Stacked on `pr/039-strata-rules` (`1c4ca44`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `1c4ca44` ([AG-65](../../AGENTS.md#ag-65)).

- **Core shared index (`core/src/index.rs`, `core/src/hybrid/mod.rs`)**: Added `Hybrid::{list_objects, relations_involving, all_events_in_time}` and `Core::{search_index, object_profile, relation_graph}` enforcing encrypted vault locks, `CollectionScope` exclusion (`unauthorized_excluded`), explicit provenance/evidence/confidence, missing-source reporting (`REQ-26.02`), and wall-clock latency (`elapsed_us`).
- **Desktop bridge (`apps/desktop/src/bridge.rs`)**: Added bounded read-only `index-search` and `object-profile` commands.
- **Verification**: `cargo test --locked -p winstrata-core --test shared_index` and `cargo test --locked -p winstrata-desktop --lib` passed (zero warnings).

<a id="pr-039"></a>

## Plan 039 · StrataRules read-only visual rules, correlations and local notifications

2026-12-13. Stacked on `pr/038-strata-snapshot` (`a4d02be`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `a4d02be` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-rules`, `core/src/plugins/rules.rs`)**: Added disabled-by-default `strata.rules` (`winstrata-strata-rules`) exposing `rules.manage`, `rules.eval`, and `rules.notify` strictly read-only (`record`, `analyze`, `notify` only; non-read-only actions rejected with `read_only_violation`), with zero bundled presets (`presets: 0`), sliding-window multi-source correlation, numeric/string thresholds, cooldowns, authorized JSON export/import, vault/permission checks, and `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-rules` passed `2/2` and `cargo test --locked -p winstrata-runtime --test lifecycle` passed `6/6` (zero warnings). [RULES.md](../architecture/RULES.md) · [Module register](modules/strata-rules.md).

<a id="pr-038"></a>

## Plan 038 · StrataSnapshot manual full/incremental snapshots, diffs and authorized transfer

2026-12-13. Stacked on `pr/037-strata-security` (`e2dd774`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `e2dd774` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-snapshot`, `core/src/plugins/snapshot.rs`)**: Added disabled-by-default `strata.snapshot` (`winstrata-strata-snapshot`) exposing `snapshot.capture`, `snapshot.diff`, `snapshot.transfer`, and `snapshot.policy` within the 1,024-byte frame contract, with Core vault-lock enforcement, explicit `confirm_plaintext`/`confirm_import` authorization, reparse-point & traversal defense, FIPS 180-4 SHA-256 bundle integrity, default-off zero-preset automation, monotonic epoch-scoped event sequence across restarts, and `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-snapshot` passed `4/4` (`1/1` NIST SHA-256 unit test + `3/3` host integration tests) and `cargo test --locked -p winstrata-runtime --test lifecycle` passed `6/6` (zero warnings). [SNAPSHOT.md](../architecture/SNAPSHOT.md) · [Module register](modules/strata-snapshot.md).

<a id="pr-037"></a>

## Plan 037 · StrataSecurity read-only security posture, permissions and certificates

2026-12-13. Stacked on `pr/036-strata-update` (`f27a79c`). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `f27a79c` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-security`, `core/src/plugins/security.rs`)**: Added disabled-by-default `strata.security` (`winstrata-strata-security`) exposing bounded 1,024-byte paginated `security.observe`, `security.items`, and `security.audit` capabilities with host scope/vault/grant/pause enforcement and version-1 `EventBus` delta projection.
- **Verification**: `cargo test --locked -p winstrata-strata-security` passed `2/2` real Windows 11 x64 host integration tests (`0.52s`, zero warnings) covering Defender/Firewall/UAC/TokenElevation/LSA/SecureBoot/TPM/BitLocker/SystemCertificates observation, live ACL permission-change detection, non-system module observation, and locked-vault/out-of-scope/pause/revocation denial. [SECURITY_PLUGIN.md](../architecture/SECURITY_PLUGIN.md) · [Module register](modules/strata-security.md).

<a id="pr-036"></a>

## Plan 036 · StrataUpdate read-only updates, features, drivers, errors and cache

2026-12-13. Stacked on `pr/035-strata-apps`. Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `50912be` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-update`, `core/src/plugins/update.rs`)**: Added disabled-by-default `strata.update` (`winstrata-strata-update`) exposing bounded 1,024-byte paginated `update.observe`, `update.items`, and `update.cache` capabilities with host scope/vault/grant/pause enforcement and version-1 `EventBus` delta projection.
- **Verification**: `cargo test --locked -p winstrata-strata-update` passed `3/3` real Windows 11 x64 host integration tests (`0.60s`, zero warnings) covering KB/driver/feature/error/pending-reboot delta detection, all 5 bus events, real Windows 11 CBS/WU/driver/cache read-only inspection, and locked-vault/out-of-scope/pause/revocation denial. [UPDATE.md](../architecture/UPDATE.md) · [Module register](modules/strata-update.md).

<a id="pr-035"></a>

## Plan 035 · StrataApps software lifecycle, attribution, remnants and disk usage

2026-12-13. Built on `main` `ef46aa2e33407cfba1b29e05d417cd8afecf38e4`. Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `ef46aa2e33407cfba1b29e05d417cd8afecf38e4` ([AG-65](../../AGENTS.md#ag-65)).

- **Native plugin & Core host boundary (`plugins/strata-apps`, `core/src/plugins/apps.rs`)**: Added disabled-by-default `strata.apps` (`winstrata-strata-apps`) exposing bounded 1,024-byte paginated `apps.observe`, `apps.session`, and `apps.profile` capabilities with host scope/vault/grant/pause enforcement and version-1 `EventBus` projection.
- **Verification**: `cargo test --locked -p winstrata-strata-apps` passed `4/4` real Windows 11 x64 host integration tests covering reconstructed baseline, compiled executable install/run/update/uninstall, read-only remnant evidence, manual sessions with anti-timing-overlap (`ambiguous` / `timing_overlap_only`) attribution, hard-link deduplication, NTFS sparse-file logical vs actual disk usage across all 9 categories, cross-app shared ownership, real read-only OS Uninstall/MSIX inventory, and locked-vault/out-of-scope/pause/revocation denial. [APPS.md](../architecture/APPS.md) · [Module register](modules/strata-apps.md).

<a id="pr-063"></a>

## Plan 063 · Live per-process and software-grouped monitor

2026-12-13. Built on `main` `a151f99`. Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `a151f99052bd2e3c0181fcf78254bdd18284d24c` ([AG-65](../../AGENTS.md#ag-65)).

- **Read-only cross-platform process sampler (`apps/desktop/src/processes.rs`, `bridge.rs`)**: Added strict allowlisted `process-query` command (rejecting extra fields, zero background threads, zero disk writes). Windows uses existing pinned `windows-sys` (`CreateToolhelp32Snapshot`, `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, `K32GetProcessMemoryInfo`, `GetProcessTimes`, `GetProcessIoCounters`, `GetProcessHandleCount`, `QueryFullProcessImageNameW`); Linux keeps a `/proc` technical reserve. Protected system processes stay explicitly labeled `restricted`.
- **Software-grouped & per-process UI (`packages/ui/compose/{activity-page.tsx,bento-widgets.tsx,shell.tsx}`)**: `/activity` displays live 2s auto-refreshing software groups (expandable to child PIDs) and flat all-processes table with CPU%, working set/private RAM, live disk read/write rates, threads/handles, category filters, regex search, column sorting, and CSV export; `/` CPU card surfaces live Top processes and system thread/handle totals.

<a id="pr-062"></a>

## Plan 062 · Official V1 GUI clean-slate adoption

2026-12-13. Synced onto `main` `d20f3af` (after PR #50 / 061 and PR #51 / 034 merged). Actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `d20f3afb511d191fcc71fddca29a68e7bc9d5e91` ([AG-65](../../AGENTS.md#ag-65)) and kept strictly to the four approved MIT sources ([GUI_SOURCES.md](GUI_SOURCES.md), [AG-64](../../AGENTS.md#ag-64)) with zero new third-party dependencies and strict CSP (`style-src 'self'`).

- **Clean-slate official shell (`packages/ui/compose/{shell.css,shell.tsx,bento-widgets.tsx,data-viz.tsx,entry.tsx,api.ts}`)**: Replaced the legacy flat sidebar shell with the owner-approved floating 2C glass island sidebar, 1C floating full-capsule header (`Ctrl+K`, runtime `中文/EN`, 3-theme segmented control, backdrop switcher, frameless Win32 caption controls, zero design-workbench UI), authentic Glasswork Liquid Glass optical refraction + prism backdrop + specular bevels, and zero-scroll 5-card Bento Glass Cockpit overview with live auto-scaling CPU & Network sparklines bound strictly to live host & plugin queries.
- **Per-app 3D/2D network topology, unified single-page Disks & structured visualizations**: Added read-only paged flow aggregation (`enrich_net_snapshot`) in `apps/desktop/src/bridge.rs` reusing `strata.net` in-memory flows to render actual local computer applications in 3D/2D topology plus a per-app connection breakdown grid; unified `/disks` into one page showing volume hero cards, expandable volume table + bar chart, SMART health dashboard, process I/O attribution and disk budget together; replaced raw JSON dumps across pages with `StructuredDataView` (collapsed raw JSON only in `<details>`), and audited all 13 routes at `1320×840`.
- **Local Windows 11 x64 verification**: `node packages/ui/build.mjs` built `dist/shell.js` (1,260,341 bytes); `node --test packages/ui/tests/first-use.test.mjs` and `.github/scripts/merge-policy.test.mjs` passed 15/15; `cargo test --locked -p winstrata-desktop --test official_gui` passed 21/21 (including real WebView2 attach, strict CSP, `480×700` narrow resize, hide-to-tray, and clean exit); `cargo test --locked -p winstrata-desktop --test plugin_activation` passed 8/8; real `winstrata-desktop.exe` launched cleanly on Windows 11 x64 with active Win32 window and Edge WebView2 process tree. Windows 10 ([OI-001](OPEN_ITEMS.md#oi-001)), signed drivers ([OI-007](OPEN_ITEMS.md#oi-007)), and sustained performance matrix ([OI-009](OPEN_ITEMS.md#oi-009)) remain open.

<a id="pr-061"></a>

## Plan 061 · Verification of merged functionality

### Windows 11 follow-up on 2026-12-12

[Client report](CLIENT_061.md) · [Errors 091–100](ERRORS.md#err-091). The owner requested fixes to plugin activation, setup, confirmations, third-party compatibility, console windows and the right edge. The correction is based on the reviewed 061 branch at `4a449f2`. AG-65 read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`. Seven desktop monitors ran together. Encrypted pause, stop, history and safe restart were exercised on the official client. The original preferences were restored and all three hashes matched. The following baseline checks predate this work.

### Original candidate

2026-12-12 UTC. Owner-approved sequence 033 → 061 → 034. The owner merged #47 at `ad4a14f`. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48902836468) passed 265 Linux and 285 Windows Server tests. Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `7ffd7d9370da83e6773dfa56b54712047d3cf564` before implementation. Reviewed the roadmap, security rules, sources, errors and open items. The owner approved the internal Windows AppContainer launcher and SCM entry point. No new external libraries, registration, signing, driver load or startup changes.

- [Service and process work](../architecture/SERVICE-KERNEL.md) · [ERR-068–070](modules/services.md#err-068). Module selection stays bounded while scanning. A partial IPC request formerly delayed exit 1.9645 s. The new test interrupts it, closes and rebinds three times. The default endpoint lookup keeps the active socket. The Windows GUI uses a shorter missing-service retry budget.
- [Recovery](../architecture/CORE-STORAGE.md) · [OI-008](OPEN_ITEMS.md#oi-008). In real subprocesses, terminate during preparation, after the first replacement and before cleanup. A damaged staged vault blocks reopening. Restoring the valid image recovers access. Tests include index segments, journal, rotation, retention and migration. The staging area needs additional space.
- [Scripts](../architecture/SCRIPT.md) · [OI-045](OPEN_ITEMS.md#oi-045), [ERR-073](modules/strata-script.md#err-073). Verify a real sibling file outside the permitted workbench, denied preset edits, private-file creation and revocation. No fallback to direct execution. A 4 MiB output file yielded a bounded 4 KiB prefix.
- [Desktop](../architecture/FRONTEND.md) · [ERR-071–072](modules/desktop.md#err-071). On Linux, headless Chromium exercised 12 real routes in both languages, three themes, invalid settings, retention across restart, encryption, wrong password, auto-lock, scope edits, pause/history/stop and cleanup confirmation. No browser errors or horizontal overflow. With 16 implemented plugins disabled, no plugin started. In a separate temporary workspace Core enabled four built-ins before launch. Explicit live mode reused their PIDs across health, budget, disk, policy, discovery status and network queries. Discovery stayed disabled with zero scans. Each pause, history switch and stop removed all four PIDs. No driver controls or grants were exposed to the page.

[Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) · At `c71a97c`, 273 and 293 tests passed including interrupted rotation, script isolation and debugging. The WebView2 timeout did not repeat on the same revision. Its cause remains unknown. A separate fix releases the two initial callback references and removes two idle string clones every 200 ms. See [ERR-074–079](ERRORS.md) and [#50](https://github.com/zemeng5208/winstrata/pull/50) for final results.

### Local checks and resource cost

Debian 13 x64, Rust 1.100.0. Ran `cargo dev doctor`, `cargo dev cross-probe`, `cargo check --locked --offline --workspace --all-targets --target <target>` for x86_64 Linux GNU and Windows MSVC, and `node packages/ui/build.mjs`. Nine merge-policy tests passed. The locked kernel and service suites passed 45 tests in each profile. With Core and desktop the debug total was 159. Five script binary tests passed. The full `cargo test --locked --offline --workspace --no-fail-fast` run before the last script test had 266 passes and five failures also present on the local baseline. This host lacks Landlock for the runtime, filter and workbench, a physical drive for the disk test, and the module/service inventory required by the services plugin. No assertions were relaxed. See native results on the PR.

[Launch accounting](../architecture/BUDGET.md) uses one record per launch when storage is selected. Built release binaries from main and 061. For each, launch the loopback desktop eight times with the same installed plugin inventory, fetch assets and state and perform 20 refreshes. Excluding the first run, median host peak RSS changed from 4,884 to 5,076 KiB, asset and first-state time from 12.75 to 16.02 ms, per-refresh time from 0.91 to 0.85 ms, CPU per run from 17.55 to 17.37 ms. No writes during the refresh interval. The instrumented build costs 192 KiB more at this sampling point. These are local observations, without WebView2, outside-browser memory or a sustained-load claim.

Rechecked AG-65 at `849c46e03bb117de743b47016f517701a3fff86d`. An additional three-minute Linux release run at that revision kept the four pre-authorized monitors alive through 181 status reads and 724 queries. The five processes used 0.87 CPU seconds and wrote 76 KiB in the measured interval. All 19 snapshots showed 10 threads and 27 descriptors. Summed RSS started at 12,888 KiB, peaked at 13,004 and ended at 12,480. Shared pages may count twice. After six transitions through pause, history and stop the host returned to two threads and five descriptors. The external browser is excluded.

The desktop now serializes plugin and marker lists directly into the response, borrows request fields and leaves the monitor unallocated while idle. Core skips allocating the traversal queue on a childless launch. With 16 installed plugins disabled, alternate this release and `849c46e` twelve times each, with 120 status requests per launch. After the first pair, median anonymous memory at first state fell from 880 to 832 KiB, median CPU time per run from 52.03 to 45.54 ms, and median refresh from 0.91 to 0.79 ms. Both builds had zero refresh writes. See [#50](https://github.com/zemeng5208/winstrata/pull/50) for individual samples and repeat runs. This comparison isolates the refresh work from the additional launch accounting above.

For the [storage read path](../architecture/CORE-STORAGE.md), start live monitoring, pause and resume 60 times, then stop. Verify all 122 markers in order on every refresh. Alternate ten launches of each release against that same temporary profile, including 30 refreshes per launch. After the first pair, the median of per-launch refresh medians fell from 5.836 ms on `849c46e` to 2.852 ms. Median host CPU per launch fell from 152.70 to 58.33 ms. The 30 refreshes required 25,951 then 20,371 read calls with no physical writes. A separate encrypted test removed one segment, recorded 12 more markers, reopened, unlocked and verified the exact ordered result before relocking. The empty-history repeat showed timing variation. CPU per launch there increased from 39.93 to 46.44 ms even though median anonymous memory fell from 876 to 832 KiB.

[ERR-085](modules/desktop.md#err-085) · WebView2 uses an independently named temporary profile created for this launch. Full exit attempts removal after COM teardown. The owner handle guards against directory replacement. Forced exit, external locks or an identity mismatch may leave data. There is no scan or deletion of old profiles. The Windows lifecycle test keeps its 10 s attach limit, waits separately for a startup sample from the actual page and verifies cleanup. Diagnostics distinguish environment request, controller request and attachment in debug builds. The earlier intermittent timeout remains under observation.

The latest local full run after the history changes passed 269 tests with the same five environment failures. The separate 061 script and desktop changes did not alter any of those requirements. ERR-080 through ERR-084 are reserved by draft #51.

At `5914428` [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48916620178/job/150445093462) passed 274 tests and [Windows Server](https://github.com/zemeng5208/winstrata/actions/runs/48916620178/job/150445093694) passed 296 on the first attempt. WebView2 connected after roughly 4.94 seconds. The first page sample in this debug test process took 6.24 seconds with seven processes, no observed gaps and summed RSS of 288,304 KiB. The lifecycle test verified one log line and profile removal on exit. This is not Windows client performance acceptance. [ERR-086](modules/desktop.md#err-086) separately covers a pending sample lost on window handoff. Its seven-start Linux retest and both localized Chromium flows passed.

[Client matrix](OPEN_ITEMS.md#oi-001) · Only Windows 11 is available to the owner. Verify an ordinary user, signed WebView2 runtime, resize/tray/exit, restart and launch logs with the real process tree. Windows 10 stays pending. [Service installation](OPEN_ITEMS.md#oi-014), [signed drivers and Secure Boot/HVCI](OPEN_ITEMS.md#oi-007), [sustained pressure](OPEN_ITEMS.md#oi-051), hardware-specific coverage and the remaining end-to-end scenarios require separate evidence.

<a id="pr-060"></a>

## Plan 060 · Kernel and service review

**Scope and acceptance.** On 2026-12-11 the owner approved 060 after merged 059 and before draft 033. Base `c40e1bf5e8028dc5732184f5ffd501cdc05cda47` matches the tested #48 tree. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) passed 241 Linux and 257 Windows tests. [Policy](https://github.com/zemeng5208/winstrata/actions/runs/48894513562) passed. On [draft #47](https://github.com/zemeng5208/winstrata/pull/47), nine conflicts were resolved and [CI](https://github.com/zemeng5208/winstrata/actions/runs/48897428385) passed 253 and 271 tests on `004f496`. That draft retains its own changes and error IDs through ERR-060. The owner must merge 060 and verify the resulting main before 033 proceeds.

Reviewed the roadmap, error and open-item registers, security and platform boundaries. Read [PLATFORM_ISOLATION](../standards/PLATFORM_ISOLATION.md) at `87496a49268b2a408e77190d4364f83be08a4f8c` before changes. Reviewed all modules in `kernel/src`, service dispatch, the SCM fixture and the WDK probe. The owner-approved [order](../roadmap/PLAN.md#pr-060) changes the order test to 61 entries. No policy logic, dependency, desktop startup logging or privilege change. The concrete manager type now carries the same `DriverHost` constraint as its existing operations. All workspace users compile.

**Findings.** [ERR-061 through ERR-067](modules/kernel.md#err-061) cover teardown of [drivers](../architecture/SERVICE-KERNEL.md) and [collectors](../architecture/FILE-REGISTRY.md), [payloads and direction](../architecture/NETWORK-SOURCES.md), [process memory and enumeration](../architecture/PROCESS.md), Windows native ranges and SCM fixture isolation. Seven additional regression tests failed on the old implementation. Windows range and service-ownership risks were identified by code review. No damaged service or OS crash was observed.

### Local verification

Debian 13 x64, Rust and Cargo 1.100.0, Node 24.22.3 and pnpm 11.25.0. The locked commands used the project toolchain. The isolated test process logs only round, duration and handle counts.

- `cargo dev doctor` and `cargo dev cross-probe` passed. SDK and WDK hashes verified. Both PE32+ images linked. The native probe only imports `KeQueryTimeIncrement` and returns unsupported.
- `cargo test --locked --offline -p winstrata-kernel -p winstrata-service` and the same with `--release` each passed 33 kernel tests, one isolated lifecycle test and eight service tests. Live host tests required local IPC and interface access. No test was ignored.
- `cargo clippy --locked --offline -p winstrata-kernel -p winstrata-service --no-deps --all-targets --target TARGET -- -D warnings` and `cargo check --locked --workspace --all-targets --offline --target TARGET` passed for `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`. Checked normal dependency trees using `cargo tree --locked --offline --target TARGET -e normal`. No Windows system bindings in the Linux graph or Linux libc/OpenSSL in the Windows graph.
- `node --test .github/scripts/merge-policy.test.mjs packages/ui/tests/first-use.test.mjs` passed all 12. `cargo test --locked --workspace --offline --no-fail-fast` passed 248 and failed five with zero ignored. The same five local limitations affect languages, filters and scripts without Landlock, disk without a block device, and service inventory without representative module and service visibility. The PR records full hosted results separately.

### Startup and sampling measurements

Five launches per revision in alternating pairs, with the same `kernel/tests/lifecycle.rs` compiled using `rustc -O` and locked libc. Each process performs two warmups and 32 measured process and network snapshots with zero packet budget and zero wait. The parent polls `VmHWM` every 2 ms. Time covers launch through exit. The descriptor count includes its own directory reader. No captured bytes or endpoint identities are recorded.

| Run | Main peak KiB | 060 peak KiB | Main ms | 060 ms | Both revisions, initial / maximum / last descriptors |
|---|---:|---:|---:|---:|---|
| 1 | 2080 | 2032 | 192 | 175 | 4 / 4 / 4 |
| 2 | 2048 | 2048 | 178 | 165 | 4 / 4 / 4 |
| 3 | 2096 | 2008 | 168 | 166 | 4 / 4 / 4 |
| 4 | 2100 | 2032 | 311 | 175 | 4 / 4 / 4 |
| 5 | 2112 | 2048 | 190 | 168 | 4 / 4 / 4 |

Medians were 2,096 and 2,032 KiB, 190 and 168 ms. This small Linux sample cannot establish a durable speedup or predict desktop or kernel pool usage. All 320 measured rounds held four descriptors. The first sandbox attempt was denied interface enumeration before completing a sample. The comparison uses the ten completed launches with local interface access.

**Release decision.** Signed-driver acceptance remains blocked. `CatalogHost` refuses all four missing images. No product driver or signed INF/CAT is present. Require an authorized Windows 10/11 x64 matrix with protection state, signed package identity, actual load, demand subscriptions, unload, cleanup after failure, sustained and burst resource evidence and installed service recovery. [OI-007](OPEN_ITEMS.md#oi-007) · [OI-014](OPEN_ITEMS.md#oi-014) · [OI-017](OPEN_ITEMS.md#oi-017) · [E2E-02](OPEN_ITEMS.md#e2e-02) · [E2E-04](OPEN_ITEMS.md#e2e-04) · [E2E-14](OPEN_ITEMS.md#e2e-14) · [E2E-15](OPEN_ITEMS.md#e2e-15).

<a id="pr-059"></a>

## Plan 059 · Review of merged work and desktop resource use

On 2026-12-11 the owner approved [059](../roadmap/PLAN.md#pr-059) between merged 058 and 033, then requested per-launch resource records and lower overhead. Base `7652bdf8696008643188b537c5e159e8f86aa7f7` passed [Linux and Server 2022 CI](https://github.com/zemeng5208/winstrata/actions/runs/48737180928). Reviewed the open-item and error registers and read [platform isolation](../standards/PLATFORM_ISOLATION.md) at `fc2ee948d8517b72675596541c1a6c54dcabdf52` before building and optimizing. [ERR-037](ERRORS.md#err-037) has hosted notification and policy receipts for #47.

### Scope and regression evidence

Ordinary user on Debian 13 x86_64 with Rust/Cargo 1.100.0, Node 24.22.3, pnpm 11.25.0, Python 3.12.14 and Chromium 156. The [setup guide](../architecture/DEVELOPMENT_TOOLCHAIN.md) lists commands and prerequisites. `cargo dev doctor`, `init`, `build` and the Linux `cross-probe` passed. The last linked x64 console and kernel probes with SDK/WDK 10.0.26100.6584. No driver was loaded. `cargo check --locked --workspace --all-targets --offline` passed for the Linux host and with `--target x86_64-pc-windows-msvc`. Both normal dependency trees were platform-specific. Frozen pnpm resolution preserved both lockfiles.

| Area | Checks and results |
|---|---|
| Core, protocols, service and kernel | 87, 16, 7 and 23 Linux tests passed. Covered scope, event gaps, queue pressure, replay, backup integrity, permissions, service transport and ordinary-user observations. |
| Official desktop | 18 Rust tests passed. In disposable profiles the real host served both languages across all 12 pages, all three themes, separate storage and watched folders, 30 days with encryption or skip, restart, rejected keys, unlock, baseline, live, pause, resume, history and stop. Quick Search and cleanup kept the original CSP. No browser errors in the final run. |
| Runtime and 15 implemented plugins | 25 catalog identities, 15 ready and none enabled on a new configured profile. Exercised process, services, startup, registry, environment, trace, pulse, health, budget, scripts, filter, tag, storage, network and disk through workspace tests. Desktop navigation did not enable collectors. Active hardware and Windows-only cases remain separate. |
| Host limitations | `cargo dev verify` stopped at language isolation. `cargo test --locked --workspace --offline --no-fail-fast` progressed from 226 passed / 5 failed to 236 passed / 5 failed, zero ignored. Landlock ABI returned ENOSYS for languages, filter apply and script workbench. Disk saw no device-backed volume. The services test saw a source gap without module or service visibility. The five failures reproduce on the base. No checks were relaxed. |
| Frontend and policy | Rebuilt `node packages/ui/build.mjs` using pinned sources. All 9 policy and 3 UI tests passed with `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs packages/ui/tests/first-use.test.mjs`. Only the expected order and count changed in policy tests. |

Self-review found the first-run, data integrity, idle lock, misleading readings, confirmation and I/O issues in [ERR-047 through ERR-057](ERRORS.md). The [Core](modules/core.md#err-048) and [desktop](modules/desktop.md#err-047) records include the reproductions and reruns. Other IDs through 046 belong to draft #47. Reusing its denied-replay classification does not bring its trust plugin, key-generation or concurrency work into this change.

### Desktop host measurements

Same Linux debug build profile, same final UI assets and an isolated directory per series. The first launch used a new profile. The next seven reopened the same workspace with no enabled plugins. A loopback client fetched the page, three stylesheets, JavaScript and first state. Each cell shows the pre-optimization build → `24ebd10` → the early-close follow-up. Time runs from process spawn through response. Peak RSS is the process high-water reading at that point. CPU time covers the entire invocation including 20 repeated polls and a 500 ms idle window. These are host diagnostics. No OS cache flush, browser rendering, service or driver cost is included.

| Launch | Assets + first state (ms) | Peak RSS (KiB) | CPU (ms) |
|---|---:|---:|---:|
| 1 | 140.87 → 18.41 → 13.65 | 6524 → 6432 → 6436 | 68.98 → 32.14 → 40.69 |
| 2 | 132.64 → 14.88 → 17.29 | 6920 → 6852 → 6848 | 41.22 → 26.56 → 39.34 |
| 3 | 133.7 → 11.45 → 14.09 | 6980 → 6908 → 6840 | 39.31 → 26.97 → 24.32 |
| 4 | 133.21 → 11.25 → 19.67 | 6984 → 6860 → 6708 | 43.43 → 38.85 → 19.97 |
| 5 | 129.67 → 14.97 → 13.84 | 6924 → 6768 → 6728 | 36.59 → 43.63 → 34.25 |
| 6 | 129.95 → 12.08 → 13.83 | 7044 → 6872 → 6856 | 44.66 → 35.95 → 35.73 |
| 7 | 130.52 → 11.24 → 13.81 | 6988 → 6816 → 6864 | 45.61 → 35.07 → 25.23 |
| 8 | 133.46 → 15.72 → 20.54 | 6988 → 6876 → 6876 | 46.8 → 14.86 → 32.35 |

Repeat medians were 132.64 → 12.08 → 14.09 ms for assets and state, 6984 → 6860 → 6848 KiB peak RSS and 43.43 → 35.07 → 32.35 ms process CPU. Median state latency fell from 20.11 to 1.70 ms. The 20 unchanged polls dropped from 81920 to zero accounted write bytes. Idle voluntary context switches dropped from 25 to zero per 500 ms. The listener blocks between connections, assets stream from files, hidden pages pause polling, unchanged state avoids rendering and empty mode lists avoid replay. The [numeric startup log](../architecture/BUDGET.md#desktop-startup) contained eight entries after eight launches in each optimized series. No sample stores the session URL, password, user name or path.

First [PR #48](https://github.com/zemeng5208/winstrata/pull/48) candidate `cdda50d` for `24ebd10` passed [240 Linux tests](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150362109888). On Server 2022 the [first WebView2 attach](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150362109329) exceeded the existing 10-second limit before navigation. A [rerun of the same commit](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150363124596) passed all 256 tests including attach, resize, tray, restore and quit. The first timeout has no confirmed cause. The timeout and assertions are unchanged. [ERR-057](modules/desktop.md#err-057) covers the separate missing early-close sample. Results for subsequent commits are recorded on the PR.

### Handover

Branch `pr/059-onboarding-review`. The PR carries exact hosted candidate and job results. Keep owner confirmation of the policy-sensitive head and owner merge separate. After merge, verify actual main, the open registers and [draft #47](https://github.com/zemeng5208/winstrata/pull/47) against the new base. Reconcile shared storage, vault generations, order and records before 033. No dependency, collection permission, driver or acceptance rule changes. Tools and raw measurements stay outside tracked files. The native client, full process tree and release checks remain with [E2E-01](OPEN_ITEMS.md#e2e-01), [08](OPEN_ITEMS.md#e2e-08), [10](OPEN_ITEMS.md#e2e-10), [11](OPEN_ITEMS.md#e2e-11), [15](OPEN_ITEMS.md#e2e-15) and [16](OPEN_ITEMS.md#e2e-16).

## PR 000 verification

The Linux development environment rendered all 45 Markdown files using Pandoc GFM. The local reference check resolved 1,184 relative links and anchors. It matched 90 atomic requirement IDs and mappings, 25 plugin IDs and names, 61 agent rule IDs, 51 plan IDs and their direct prerequisites, and 16 scenario IDs across languages. Git checked the staged diff for whitespace and scope. Windows builds, driver loading, GUI runs and performance are tracked in the roadmap.

## PR 001 verification

On Linux x86_64, Rust and Cargo 1.100.0 with GCC 14.2, Node.js 24.22.3, and pnpm 11.25.0 ran `cargo dev doctor`, `cargo dev init`, `cargo dev build`, and `cargo dev verify` successfully. Cargo built the actual developer executable. The test harness reported zero unit tests in this phase. The executable and package-manager workflows were exercised directly.

With Node.js or pnpm removed separately from the command search path, the preflight exited with status 1 and identified the missing tool. In a clean source copy moved to a directory with a space in its name, the commands ran from the nested Rust crate and used the moved Cargo workspace, target directory, and pnpm store. The external host toolchain was reused. Windows host execution remains unverified. Git ignore checks passed for the generated Rust target, pnpm install directory, and workspace-local cache.

## PR 002 verification

On Linux x86_64, the CI bootstrap verified the official Node archive checksum, installed the pinned pnpm, and resolved the approved Rust toolchain. Seven Node tests cover plan order, defect blockers, owner confirmation bound to the exact head, and current test merge and base verification. The local status adapter test checks that the result is published to the same head commit as the GitHub Actions check. The workspace script ran the policy tests and the approved developer commands. The existing Protect main rules are active. Hosted status results and required-rule activation are recorded through the PR and the effective rules.

## PR 003 verification

On Linux x86_64 with Rust 1.100.0, bundled LLD 23.1.5 and Binutils 2.44, `cargo dev cross-probe` compiled COFF and linked the console and kernel PE32+ images twice. The binaries were byte-identical. Verified the expected imports, two subsystems and nonzero entry points, and inspected the driver checksum and empty signature directory. Checked both original package SHA-512 values and the extracted library digests. In a relocated checkout with a space in its path, verified missing-library and changed-checksum failures, restored the approved inputs, and successfully built from the nested tool directory. Images and Microsoft inputs stayed in ignored directories. No Windows program or driver was executed.

## PR 004 verification

Windows Server 2022 x64 exercised CIM and Event Log, Job Objects, an AppContainer file grant and revocation, local MCP and the three upstream components offline in WebView2. Those components are Amicro, Glasswork, and shadcn-admin. UI Moments was designated later and is not part of this verification. Linux regressions covered the workspace, both link probes, local transport, dependency resolution and upstream components. The selected UI dependencies were authorized for disposable trials. The [platform report](../architecture/PLATFORM_FEASIBILITY.md) records the measurements, controls, original runs and limits.

Phase 0 acceptance covers the tested toolchain, enforced merge gates and feasibility probes. The three workflows passed on the actual PR 004 merge commit. AS-001 and AS-002 track the production and client checks carried into later phases. [Linux CI](https://github.com/zemeng5208/winstrata/actions/runs/45969082288) · [Windows feasibility](https://github.com/zemeng5208/winstrata/actions/runs/45969082284) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45969082364)

## PR 005 verification

On the candidate for `995d148`, Linux passed 11 library tests and two integration tests. Windows Server 2022 x64 also passed a fourteenth test reading a real System event and querying it again by record ID to compare its provider and native timestamp. A live Node child verified its PID. Rust and Node exchanged events and errors with precision above the JavaScript safe-integer range. Review found that the default decoder accepted positional arrays or numeric enum tags. The named-object and string-tag checks rejected the original cases on both systems. All six JSON blocks across the two document languages passed typed decode, encode and decode again. Linux also type-checked the tests for the Windows MSVC x64 target. [Linux workspace](https://github.com/zemeng5208/winstrata/actions/runs/45971619572/job/140413162125) · [Windows protocols](https://github.com/zemeng5208/winstrata/actions/runs/45971619572/job/140413162795)

After merge, the workspace, Windows protocol and platform checks passed again. Both required status contexts and the strict latest-base rule remain active. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/45972348949) · [Windows platform](https://github.com/zemeng5208/winstrata/actions/runs/45972349084) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45972348858)

## PR 006 verification

On code candidate `b3f56ab`, Linux passed 21 Core tests and Windows Server 2022 x64 passed 20. Both platforms also passed the existing protocol suite. A restricted Windows token read its permitted control file and received access denied for private data. Windows tests exercised the process SID, NTFS permissions, junctions, case aliases and named streams. Both platforms covered lock release on process exit, preservation of corrupt or unsupported documents and rereading the migrated files while retaining the source. [Linux workspace](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947697) · [Windows workspace](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947209)

Earlier candidates hit a Windows sharing violation during config replacement. Long-lived pins on shared ancestors also interfered with sibling renames. The session now holds only its locator lock file between operations. Native NTFS regression confirmed that a private directory stays pinned while an ordinary sibling can be renamed. The missing-drive test selected a drive letter reported as unmounted. The capacity test exceeded the actual caller-available space with a write budget, without filling a physical disk. Both Linux cross-link probes and Core rustfmt passed locally. Workspace-wide rustfmt still reports legacy layout differences in unchanged developer-tool source. Windows 10/11 and ReFS behavior remain unverified.

After merge, local Git confirmed parents `14a8ec6b9fda65c8bea3fcaf9d8af1093c830d98` and `4fbf9d64bd15aa3236f4ffad0a987a035304b3d7` and tree `9cd3c33c49919c7e82f73824f9e5581148d5ff62`. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/45978807885) and [merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45978807889) completed successfully on that commit. Encrypted migration remains a later plan.

## PR 007 verification

On Linux x86_64 with Rust 1.100.0 and an Intel Xeon host, `cargo test --workspace --locked` passed 27 Core tests, 11 protocol library tests and 2 protocol integration tests. The new tests publish protocol events through the scheduler and bus. They check contiguous delivery, admission waiting, full-queue rejection, coalesced `lost` and `filtered` gaps, cross-batch holes, duplicates, priority, cooperative cancellation, timeout signaling, panic isolation, subscription limits and joined threads. On Linux the joined thread IDs no longer carry that scheduler's thread name. The check records each thread's start time, so a recycled thread id is not treated as a leak, and the test waits up to two seconds for the kernel to drop the task entry. A release run delivered 20,000 observations in 39.925 ms, about 501,000 events per second, with no losses. Debug runs of that test stayed inside the 10 second bound. `cargo build --locked -p winstrata-core` reported no warnings. The lockfile adds only the existing `winstrata-protocols` crate to Core. No new external crate was added.

GitHub Actions on `58452bd` failed the Linux workspace check in `unsubscribe_and_shutdown_release_queues_without_keeping_threads`. `live_threads` was already 0, and one thread id still matched the scheduler name immediately after join. Windows workspace checks on that commit succeeded, and the merge-policy evaluation succeeded. [Linux failure](https://github.com/zemeng5208/winstrata/actions/runs/45982561210/job/140450010980) After the correction, eight consecutive `cargo test --locked -p winstrata-core --lib -- --test-threads=16` runs passed on this host, including the thread-release test. On `0dceae00c8693cd84c6c061538206233622a27da`, GitHub Workspace, Linux workspace and Windows workspace checks succeeded, and `winstrata/merge-policy` reported “Merge order, blockers, and policy files checked”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/45983311774) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45983311774/job/140452443114) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45983311774/job/140452444036) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45983326195) The Windows check is the GitHub workspace job, not a Windows 10/11 client, ReFS, encrypted-migration or signed-driver test.

`cargo dev doctor` was not run here because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command used by verify was run directly. Windows execution of plan 007 is not yet available from this host. Windows 10/11 client behavior, GUI latency, sustained pressure, dynamic budgets, authenticated IPC, ReFS and encrypted migration were not run. E2E-08 and E2E-15 remain open.

The owner merged PR #9 as `3e0097a44f54d552662b39ab3621002ebce59505`, tree `faf3878360e09dd679e0f2ebe9aacb019ae37d72`. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/45994424551) and [merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45994424565) succeeded on that commit.

## PR 008 verification

On Linux x86_64 with Rust 1.100.0 and an Intel Xeon host, `cargo test --workspace --locked` passed 28 Core tests, 6 kernel manager tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. The service tests use a live Unix socket. They reject `gui`, `plugin` and `script` subscriptions, leave every module `idle` when the Linux process tries to subscribe, and check identity, version, duplicate keys, unknown drivers, extra fields, malformed JSON and a frame larger than 16 KiB. The service library run finished in 0.01 s, including 64 status round trips and the following audit call, inside that test's 5 second bound. The audit page reports one dropped record and does not keep the oldest id. The same kernel and service tests also passed with `RUSTFLAGS="-Dwarnings"`. `cargo check --locked --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-service` type-checked the Windows pipe, token and Service Control Manager tests. Those tests were not executed. `CatalogHost` returns `image_absent` and does not call the Service Control Manager. No signed driver was loaded or unloaded. The lockfile adds the two path packages and no new external crate version.

`cargo dev doctor` was not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly.

On `4f7dbf1254b647e92d1b06110cc3f4dfe86c8a8d`, Linux workspace checks passed and Windows workspace checks failed. Windows passed 27 Core tests, 9 kernel tests and the protocol suite. The 9 kernel tests include enumeration of existing driver services, refusal to start `WinStrata008MissingImage` for the absent file `C:\Windows\Temp\WinStrata008-missing.sys`, deletion of that probe, and denial of SCM create access to a restricted token. Four service pipe tests failed. Three clients observed Win32 error 2 because the pipe did not exist when `listen` returned. In the fourth test the restricted token was denied access, and the following ordinary client observed Win32 error 232 after the 200 ms wait closed the instance. [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140503975068) · [Linux success](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140503975617) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140504351262) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45998537937) The listener now creates the instance before returning and keeps it open while polling.

On `c056e32389f0e2a75ec0e1407d0e253a5cdde8ab`, Linux workspace checks passed again. The Windows pipe tests connected, then failed during the exchange. Three clients saw end of stream or a transport error without a native code. After the restricted token was denied, the ordinary client again saw Win32 error 232. The client had not requested impersonation, so the service closed the pipe instead of answering. The client now opens the pipe with `SECURITY_IMPERSONATION`. [Second Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506021647) · [Second Linux success](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506021252) · [Second workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506340654)

On `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795`, Linux, Windows, and merge policy succeeded. Linux passed 28 Core tests, 6 kernel tests, 11 protocol library tests, 2 protocol integration tests, and 7 service tests. Windows passed 27 Core tests, 9 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. The kernel tests again refused to start the missing image and denied SCM create access to a restricted token. The service tests exchanged frames on the named pipe, and the restricted token was denied access to that pipe. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140507919189) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140507919585) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140508248861) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45999704275) This Windows job is Windows Server 2022. It is not a Windows 10/11 client, an interactive unelevated GUI, or a signed-driver load with Secure Boot and HVCI. `winstrata-service` is not registered with the Service Control Manager. No signed driver was loaded or unloaded. E2E-14 and E2E-15 remain open. File and registry collection is PR 009. Process collection is PR 010. Both are on main. Acceptance is not complete.

The owner merged PR #12 as `9f70e62a01bbedcdcbb09af956945eef2e23dcd5`. Parents are `3e0097a44f54d552662b39ab3621002ebce59505` and `8eff3a84901eb430728b8d6d744a40d3d7e66155`. Tree `e745b6af56936bfc0971218cb9c692542122d940`. `8eff3a84901eb430728b8d6d744a40d3d7e66155` contains `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795`.

## PR 011 verification

On Linux x86_64 with Rust 1.100.0 and an Intel Xeon host, `RUSTFLAGS="-Dwarnings" cargo test --workspace --offline` passed 31 Core tests, 13 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. The new tests open a real loopback TCP connection, write a TLS record, and read the live interface list and connection tables. They require loopback and a different interface kind, a listener, and both an inferred outbound and an inferred inbound flow for this process. The private temporary directory stays empty. A separate test writes one tagged packet with `create_new` and shows that the default policy and an untagged call create no file. `cargo test --workspace --locked --offline` passed the same counts. The lockfile adds the already locked `libc` 0.2.191 edge to `winstrata-kernel` and the `winstrata-kernel` development edge to `winstrata-core`. No crate version changed.

The unprivileged live test records `capture_inaccessible` because `AF_PACKET` returns `EPERM`. A root run of that same committed test passed in 0.42 s, which is the capture wait. Before removing a temporary assertion, a root run that required the client frame to be classified as `tls-record-header` also passed in 0.42 s. That assertion is not in the committed test, so CI can record a capture gap instead of failing. The root result is local evidence. It is not a CI result.

`RUSTFLAGS="-Dwarnings" cargo check --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-core -p winstrata-service -p winstrata-protocols` type-checked the Windows table, adapter and raw-socket code. Those tests were not executed on this host. `cargo dev doctor` was not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3.

On `fcb7e3d61881a87e05d92f76846df86d6fdd7778`, GitHub Linux workspace checks passed and Windows workspace checks failed. Windows Server 2022 ran `cargo test --locked --workspace`. Core reached the live exchange and `Observer::collect` returned Winsock error 10022 (`WSAEINVAL`). An unbound `SOCK_RAW` returns that error from `recv`, and the error discarded the connection tables before the test could read them. The aggregate workspace check then failed because Windows failed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560322) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560835) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533943936) The correction binds the raw socket to one non-loopback IPv4 address and keeps a capture error on the gap list. This Windows job is Windows Server 2022. It is not a Windows 10/11 client or a signed-driver load.

On `ab01883653187bbebd5e9197a80a92b784d89e36`, Linux workspace checks, Windows workspace checks, and the aggregate Workspace check passed. The pull request job checks out `GITHUB_SHA`, which for this event was merge commit `9cbde2c6364482b17a9006da2b9ac7b52e9f15f0`. Its parents are `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` and `ab01883653187bbebd5e9197a80a92b784d89e36`, and its tree `1438ea55d6b733baf93ac4a87ef3a9e5972a0b51` equals the head tree. Windows Server 2022 ran `cargo test --locked --workspace` and passed 30 Core tests, 15 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. Both live network tests passed, including the Core test that failed on the previous head. The kernel live test waited through the capture interval. The log does not print whether a TLS record or a capture gap was recorded, and this loopback exchange is not visible to a Windows raw socket, so encryption was not claimed from that run. The service tests again denied the pipe to a restricted token, and the kernel tests again refused to start the missing image. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140535599347) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140535599069) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140536000163)

The published commit status `winstrata/merge-policy` on `fcb7e3d61881a87e05d92f76846df86d6fdd7778` failed with the description “Plan 009 must merge before plan 011”. [First policy run](https://github.com/zemeng5208/winstrata/actions/runs/46007292445) The same status on `ab01883653187bbebd5e9197a80a92b784d89e36` failed with the same description “Plan 009 must merge before plan 011”. The workflow check “Evaluate merge policy from main” succeeded on both heads; the status context is the result that matters. [Second policy run](https://github.com/zemeng5208/winstrata/actions/runs/46007911416) Those descriptions predate the merge of plan 009. Plan 010 has since merged. This plan did not bypass that gate. Windows 10/11 client behavior, HVCI, a signed `strata-net.sys` load, topology, discovery and PCAPNG export were not run. Untagged connection metadata is not persisted. E2E-04 is not complete. No signed driver was loaded.

On `65c39fe2f27444a21eb7c132b0acf24beeaf5595`, Linux workspace checks, Windows workspace checks, and the aggregate Workspace check passed. The pull request job checks out `GITHUB_SHA`, which for this event was merge commit `af2a472294fca8efdceb888b347feedc8b40852d`. Its parents are `8fe3014846605a726249f64d58eaca9362eaacd4` and `65c39fe2f27444a21eb7c132b0acf24beeaf5595`, and its tree `424babfc6bb83c1fca26ed2a966db3a47254e739` equals the head tree. Linux passed 40 Core tests, 20 kernel tests, 11 protocol library tests, 2 protocol integration tests, and 7 service tests. Windows Server 2022 ran `cargo test --locked --workspace` and passed 41 Core tests, 22 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. Both live network tests passed. The three Windows file and registry tests passed again, including a real file create, rename, and remove and a volatile HKCU DWORD. A `SourceFailure` gap was not accepted as success. The kernel live test waited through the capture interval. The log does not print whether a TLS record or a capture gap was recorded, and this loopback exchange is not visible to a Windows raw socket, so encryption was not claimed from that run. The kernel tests again refused to start the missing image. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554172239) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554171840) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554788086)

The published commit status `winstrata/merge-policy` on `65c39fe2f27444a21eb7c132b0acf24beeaf5595` failed with the description “Plan 010 must merge before plan 011”. The workflow check “Evaluate merge policy from main” succeeded. The status context is the result that matters. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46013406302) That description was current before plan 010 merged. This plan did not bypass that gate. This Windows job is Windows Server 2022. It is not a Windows 10/11 client, HVCI, or a signed `strata-net.sys` load. E2E-04 is not complete. Untagged connection metadata is not persisted. `CatalogHost` still returns `image_absent`. No signed driver was loaded.

On `34385e9ad0c097d236dc2fce3a2bb675bd4042cb`, Linux workspace checks passed and Windows workspace checks failed. The pull request job checks out `GITHUB_SHA`, which for this event was merge commit `5ac2c9a51b9d2def92f396181afa9dd88932a93a`. Windows Server 2022 ran `cargo test --locked --workspace`. Core passed 45 tests, including both live network tests and the three file and registry tests. Kernel finished 23 passed and 1 failed. `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` created `WinStrata008MissingImage`, `StartService` failed, and `DeleteService` succeeded, but the next `OpenServiceW` still opened the probe while `service_control_manager_lists_existing_driver_services` was enumerating drivers. The test panicked with “probe service still exists”. The aggregate workspace check failed because Windows failed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018382) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018902) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561538349) The removal check now waits up to 2 seconds for `ERROR_SERVICE_DOES_NOT_EXIST` and still fails if the probe remains. This Windows job is Windows Server 2022. It is not a Windows 10/11 client or a signed-driver load. The correction has not been executed on Windows.

On `e0abe645789b1f32173612d22ce4459d42191dee`, Linux workspace checks, Windows workspace checks, and the aggregate Workspace check passed. The pull request job checks out `GITHUB_SHA`, which for this event was merge commit `dd320140c986bf2404822b4b4e5722adfb223e46`. Its parents are `145617f466fbb446085ec237a0593da50422e5d7` and `e0abe645789b1f32173612d22ce4459d42191dee`, and its tree `96a0bd60d5e0b101c309d24c2c62c42ff77e2b8e` equals the head tree. Linux passed 44 Core tests, 23 kernel tests, 11 protocol library tests, 2 protocol integration tests, and 7 service tests. Windows Server 2022 ran `cargo test --locked --workspace` and passed 45 Core tests, 24 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. Both live network tests passed. The three Windows file and registry tests passed. `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` passed after closing the probe handle and waiting at most 2 seconds for `ERROR_SERVICE_DOES_NOT_EXIST`. The process-tree test passed. The log does not print whether a TLS record or a capture gap was recorded, and this loopback exchange is not visible to a Windows raw socket, so encryption was not claimed from that run. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564015455) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564014932) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564426419)

The published commit status `winstrata/merge-policy` on `e0abe645789b1f32173612d22ce4459d42191dee` succeeded. Its description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46016285056) `792117c4f948ff6c3fe8e5ef161e12d8699ddf26` waited up to 5 seconds. Its published description is also “Merge order, blockers, and policy files checked”. [Earlier policy run](https://github.com/zemeng5208/winstrata/actions/runs/46016008053) The 2 second bound is the one recorded above. This Windows job is Windows Server 2022. It is not a Windows 10/11 client, HVCI, or a signed `strata-net.sys` load. E2E-04 is not complete. Untagged connection metadata is not persisted. `CatalogHost` still returns `image_absent`. No signed driver was loaded.

## PR 012 verification

On Linux 6.12.113+ x86_64, Rust and Cargo 1.100.0, and 4 Intel Xeon virtual CPUs, `cargo test --locked -p winstrata-core --lib -- --test-threads=8` passed 35 Core tests, 7 of them hybrid-storage tests. `cargo test --locked --workspace -- --test-threads=8` also passed those 35, 11 protocol library tests and 2 protocol integration tests. `cargo build --locked -p winstrata-core` reported no warnings. `cargo check --locked --target x86_64-pc-windows-msvc -p winstrata-core` type-checked the Windows target. It did not run Windows tests or link a Windows program.

The hybrid tests wrote and read back objects, relations, events, metrics, risk-tagged PCAPNG captures and snapshot metadata. The segment test set the segment limit to 256 bytes. The index test confirmed that a payload token occurs once in the directory tree and that the journal does not keep a second copy of the body. The capacity test compared regular-file lengths in the six directories. The corruption test changed a token inside a committed payload. The same-process query returned `InvalidData` and did not return the body. Reopen rolled that commit back (`rolled_back_commits` at least 1), kept the earlier object, and left the damaged token out of the file. The implementation also drops later complete journal frames that were not applied. This test did not write another successful commit after the damaged one. A torn journal tail and a torn segment tail were truncated on reopen, with `rolled_back_commits` equal to 0. An untagged capture was rejected before any write and left the capture directory empty. Retention days were stored and read back after reopen, and the test data was not deleted. A repeated event sequence and a failed batch did not extend committed bytes. After the journal was made unwritable, `commit_hybrid` returned permission denied, the session became `NeedsDirectory` and live mode stopped. Restoring the mode and selecting the directory again left the earlier object in place and left the rejected object absent. An event delivered by the bus was stored by the caller and read back. Migration copied that record and left it in the source.

A release build committed 2,000 events in 17 ms. The test bound is 30 seconds. The same test took 145 ms in debug. That is one commit and one sync, not a sustained ingest measurement. `reserve(u64::MAX)` returned insufficient space through the existing capacity check and did not fill a physical disk. This host has no `tshark`, `tcpdump` or `editcap`, so no external PCAPNG tool was run. The test checks section-header magic `0x0A0D0D0A` and reads the packet bytes back with the in-tree parser.

`cargo dev doctor` and `cargo dev verify` were not run on this host because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The `cargo test --locked --workspace` command used by verify was run directly. The lockfile adds no new external crate. Windows tests were not run on this host. Windows 10/11 client behavior, ReFS, encryption, E2E-05, E2E-09 and E2E-10 were not run.

On `dfe59001d1647d8093fe8a90881efdc9a397f045`, GitHub Workspace, Linux workspace and Windows workspace checks succeeded. The Linux job ran the repository workspace script. The Windows Server 2022 job ran `cargo test --locked --workspace` and succeeded. The unwritable-journal test is compiled only on Linux. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/45998179293) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45998179293/job/140502774850) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45998179293/job/140502775240)

`53408d7e2ba450b5cacc15923c513f9fc9e1881b` only recorded that result. Its Linux workspace check succeeded and its Windows workspace check failed. `writes_query_segments_index_and_capacity` failed inside `Hybrid::create` with Windows error 1305, “The revision level is unknown.” The same test passed in the previous Windows job. Workspace checks failed because Windows failed. `winstrata/merge-policy` still reported “Plan 008 must merge before plan 012”. [Failed workspace run](https://github.com/zemeng5208/winstrata/actions/runs/45998553679) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504031911) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504032301) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45998573050)

`53408d7e2ba450b5cacc15923c513f9fc9e1881b` has the same Rust code as `dfe59001d1647d8093fe8a90881efdc9a397f045`, so the documentation commit did not regress it. The other hybrid creates in that Windows process passed. The failure was one `Hybrid::create`. Error 1305 says “The revision level is unknown.” That is a security-descriptor revision that could not be read, not a failed DACL comparison. A mismatched owner or ACE returns permission denied. `ae67295c44f077e60f1de19d509d65e11c9a9fda` retried `FileIdInfo`, which runs after the descriptor check, so that retry did not cover this error. Linux, Windows and Workspace checks on that commit still succeeded, and the 33 Windows Core tests included the previously failing test. `winstrata/merge-policy` still reported “Plan 008 must merge before plan 012”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/45999114566) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999114566/job/140505957251) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999114566/job/140505958054) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45999134216)

The following correction retries only error 1305, at most four times, while creating a private directory and while rereading its security descriptor. The existing owner and ACE rejection checks stay in place. Linux, Windows and Workspace checks succeeded on that correction, `5243b91d50948f89d92635adb7a02f169f89c54f`. All 33 Windows Core tests passed, including the previously failing `writes_query_segments_index_and_capacity`. `winstrata/merge-policy` still reported “Plan 008 must merge before plan 012”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/45999546267) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999546267/job/140507373140) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999546267/job/140507373627) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/45999573630). Windows 10/11 client behavior, ReFS, encryption, E2E-05, E2E-09 and E2E-10 were not run.

After merging main `9f70e62a01bbedcdcbb09af956945eef2e23dcd5`, head `3a4136ece12b511b225812cad51b42d64ffd4649` passed Linux workspace checks. Windows Core hybrid tests were 33 passed and 0 failed. Windows failed in `scm::service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` at `kernel/src/scm.rs:234` with “probe service still exists”. Kernel tests were 8 passed and 1 failed. `kernel/src/scm.rs` is unchanged from main, where this test passed. `DeleteService` had returned success and the handle was closed; `OpenServiceW` still found `WinStrata008MissingImage` immediately. The check now waits up to two seconds, closes any handle it opens, and still requires the entry to be gone with `ERROR_SERVICE_DOES_NOT_EXIST`. It does not skip the test or accept a remaining service. On `804576c7e64fe13685982a59f59e1ad8cb8257cf`, Linux, Windows and Workspace checks succeeded. Windows kernel tests were 9 passed and 0 failed, including `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed`. Windows Core tests remained 33 passed and 0 failed. The published `winstrata/merge-policy` description on that head at 2026-11-27T13:12:06Z is “Plan 009 must merge before plan 012”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46005008401) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46005008401/job/140525861744) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46005008401/job/140525862091) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46005031606). The earlier Windows failure is [job 140524531045](https://github.com/zemeng5208/winstrata/actions/runs/46004612235/job/140524531045).

On `9aa4a889493cf32942b4160b53a158bccb5bdc08`, Linux, Windows and Workspace checks succeeded. The workflow checked out GitHub merge `810f3bdcdf1b90d56bf5a9406e53f9abb4477af8`, and that tree is the same as this head. Windows Server 2022 passed 44 Core tests, 16 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test and 7 service tests. `windows_file_watch_reports_real_changes_without_content` created, renamed and removed a real file. `windows_registry_watch_reports_exact_values` reported the exact registry values. `SourceFailure` was not treated as a successful file event. Kernel tests included `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed`, which still requires `ERROR_SERVICE_DOES_NOT_EXIST`. The published `winstrata/merge-policy` description at 2026-11-27T14:09:26Z is “Plan 010 must merge before plan 012”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46013292016) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013292016/job/140553958840) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013292016/job/140553959197) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46013321543). This Windows job is Windows Server 2022. Windows 10/11 client behavior, ReFS, encryption, an external PCAPNG tool, E2E-05, E2E-09 and E2E-10 were not run.

On `5438a0638029451b413414920a3a16a93c943919`, Linux, Windows and Workspace checks succeeded. The workflow checked out GitHub merge `66a0638d01069f95624a0f2e9b9a135ed535fe3e`, and that tree is the same as this head. Linux passed 48 Core tests, 16 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. Windows Server 2022 passed 48 Core tests, 18 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test and 7 service tests. `windows_file_watch_reports_real_changes_without_content` created, renamed and removed a real file. `windows_registry_watch_reports_exact_values` reported the exact registry values. `windows_registry_failure_leaves_the_file_watch_running` kept the file watch running. `SourceFailure` was not treated as a successful file event. `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` still requires `ERROR_SERVICE_DOES_NOT_EXIST`. The commit status `winstrata/merge-policy` is failure. Its published description at 2026-11-27T14:21:55Z is “Plan 011 must merge before plan 012”. The workflow check “Evaluate merge policy from main” completed successfully and posted that status. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46015210229) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46015210229/job/140560472914) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46015210229/job/140560473492) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46015228164). That description is the roadmap order gate. It is not a workspace-test failure. Windows 10/11 client behavior, ReFS, encryption, an external PCAPNG tool, E2E-05, E2E-09 and E2E-10 were not run.

On `b6481384b0796c1dccd526202613036cba346c69`, Linux workspace checks succeeded and Windows workspace checks failed. The workflow checked out GitHub merge `589045bd100c7bb15b8aff43890b12357f1f1d39`, and that tree is the same as this head. `hybrid::tests::measured_event_batch_round_trips` failed inside `Hybrid::create` with Windows error 1336, “The access control list (ACL) structure is invalid.” The other hybrid creates in that process passed, including `writes_query_segments_index_and_capacity`. File watch, registry watch, registry-failure, network, and process tests passed. Kernel and service tests did not run because Core stopped at this failure. Error 1336 is returned by the security-descriptor read, before the owner and ACE comparison. A mismatched owner or ACE still returns permission denied and is not retried. The same read now retries errors 1305 and 1336, at most four times, and still returns the error if it persists. The commit status `winstrata/merge-policy` on `b6481384b0796c1dccd526202613036cba346c69` is success. Its published description at 2026-11-27T15:01:37Z is “Merge order, blockers, and policy files checked”. That head is not a review head because its Windows workspace check failed. [Failed workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46021115653) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685037) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685441).

On `31f15a72cc2ff4d63136caa8517dd64a448a0001`, Linux, Windows, and Workspace checks succeeded. The workflow checked out GitHub merge `70ccbfb5a9ba8a0296c83cbea86e847278166552`, and that tree is the same as this head. Linux completed at 2026-11-27T15:05:09Z and passed 51 Core tests, 23 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. Windows Server 2022 completed at 2026-11-27T15:05:57Z and passed 51 Core tests, 24 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test and 7 service tests. `measured_event_batch_round_trips` passed. `windows_file_watch_reports_real_changes_without_content` created, renamed and removed a real file. `windows_registry_watch_reports_exact_values` reported the exact registry values. `windows_registry_failure_leaves_the_file_watch_running` kept the file watch running. `SourceFailure` was not treated as a successful file event. `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` still requires `ERROR_SERVICE_DOES_NOT_EXIST`. Workspace checks completed at 2026-11-27T15:06:04Z after both platform jobs. The commit status `winstrata/merge-policy` is success. Its published description at 2026-11-27T15:05:04Z is “Merge order, blockers, and policy files checked”. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46021609862) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140582388769) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140582388175) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140583101255) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46021644582). This record’s own Linux, Windows, and Workspace checks are not back yet, so this record is not the review head. Windows 10/11 client behavior, ReFS, encryption, an external PCAPNG tool, E2E-05, E2E-09 and E2E-10 were not run.

## Decisions and open assumptions

| ID | Status | Evidence and follow-up |
|---|---|---|
| ADR-000 | Owner confirmed | Publish the project as `zemeng5208/winstrata` under Apache-2.0. The initial GitHub commit contains the license. Preserve it. Add a NOTICE only if later material adds an applicable notice obligation. |
| ADR-001 | Accepted in PR 000 | Adopt linked bilingual documentation under `docs/` and `docs/zh-CN/`, stable plan and rule IDs, a single engineering record, and the proposed component directory layout. |
| ADR-002 | Owner confirmed | Pin Rust and Cargo 1.100.0, Node.js 24.22.3 LTS, and pnpm 11.25.0. Use Cargo and pnpm root workspaces and keep this phase free of external Rust or JavaScript packages. |
| ADR-003 | Owner confirmed | Use the official Microsoft WDK and Windows SDK x64 10.0.26100.6584 import libraries locally under their respective tool licenses for the Linux probe. |
| ADR-004 | Owner confirmed | Begin Phase 1 with the initial event, object, error and version contracts. Use `serde` 1.0.229 with `derive`, `serde_json` 1.0.154, and their locked transitive dependencies for JSON encoding and decoding. [Protocol contracts](../architecture/PROTOCOLS.md) |
| ADR-005 | Owner confirmed | Use the token SID to isolate data, default to the D drive and keep a locator and session lock in Local AppData. Pin windows-sys 0.61.2, windows-link 0.2.1 and Linux development dependency libc 0.2.191. All three use MIT OR Apache-2.0. OSV returned no known advisories for those versions on 2026-11-27. [Storage API](../architecture/CORE-STORAGE.md) |
| ADR-006 | Owner confirmed | On 2026-11-27 the owner designated UI Moments (`guanmo-ai/ui-moments`) as an additional specified UI source. The three built-in themes stay unchanged. The designation reuses existing interactive components and motion. It does not approve Fluent UI or Astryx as product dependencies, does not start plan 016, and does not replace the plan 004 measurements of Amicro, Glasswork, and shadcn-admin. UI Moments still needs the same source, license, WebView2, and performance review before integration. [Frontend standard](../architecture/FRONTEND.md#section-9). [OI-009](OPEN_ITEMS.md#oi-009) |
| ADR-007 | In effect | On 2026-11-28 the owner decided that the GUI must be replaceable and that the official GUI must keep the four sources, three themes, and source tracking. The rule is [AG-64](../../AGENTS.md#ag-64), assigned as plan 053 immediately after 014. The owner merged it as `90601459c3662a586cc335c234315d54b20422be`. It does not select a technical stack. The dependency cells of 015 and 016 do not list 053. [Source register](GUI_SOURCES.md). [OI-036](OPEN_ITEMS.md#oi-036). |
| AS-001 | Partially verified | Linux linked both x64 probes. Plans 008 and 011 do not add an INF/CAT package or load a signed driver. Representative load and unload on Windows with Secure Boot and HVCI enabled remain open. PR 050 must verify the full Linux cross-build. |
| AS-002 | Partially verified | The [platform report](../architecture/PLATFORM_FEASIBILITY.md) records Server 2022 probes. Later Windows Server 2022 jobs did run the plan 008 token, pipe, and SCM denial checks. Plan 015 ran Linux language containment. Its Windows container test has not run. Ordinary-user GUI remains PR 016, sustained performance PR 048, and Windows 10/11 clients PR 049. |
| AS-003 | Pending decision | Confirm accounting and cleanup semantics, untagged metadata retention, WebView2 themes, Windows support, and performance methods in the [open decision list](../roadmap/PLAN.md#section-19). Plan 011 does not persist untagged connection metadata. |
| AS-004 | Recorded constraint | Plan 007 uses the Rust standard library for its worker pool because no async-runtime crate is approved. A different runtime needs a separate dependency decision. [Core runtime](../architecture/CORE-RUNTIME.md) |
| AS-005 | Recorded limit | The service authenticates the OS user, not the process role. A process running as the service owner can send role `core`. `GuiClient` exposes only status, and the server rejects `gui`, `plugin` and `script` for subscribe, release and audit. A Linux language plugin cannot open a socket, so it cannot reach that endpoint. An unsandboxed same-user process still can. [Service IPC](../architecture/SERVICE-KERNEL.md) |
| AS-006 | Recorded limit | Plan 009 uses `ReadDirectoryChangesW` and `RegNotifyChangeKeyValue` in the user process. Those APIs do not report change-time precision or the acting process, so `precision_ns` and the process field are omitted. A signed minifilter or registry callback was not loaded. This limit does not forbid a later approved kernel callback. [File and registry collection](../architecture/FILE-REGISTRY.md) |
| AS-007 | Recorded limit | Plan 010 samples processes. A process that starts and exits between samples is not an event, and the tracker does not invent a sequence hole for it. Exit time is the sample time. ETW, kernel callbacks, command lines and service stop records are not part of this plan. The plan 010 branch first recorded this limit as AS-006; plan 009 already owns that id on main. [Process sources](../architecture/PROCESS.md) |
| AS-008 | Recorded constraint | Plan 012 adds no SQLite crate and no other new crate. Structured objects, events, metrics, snapshots and captures use versioned segments. The index stores locations and CRCs only. Replacing that format with SQLite needs a separate dependency decision. The merged plan 010 record already uses AS-007, so this constraint is AS-008. [Core storage](../architecture/CORE-STORAGE.md) |
| AS-009 | Recorded constraint | Plan 013 uses the operating system's AES-256-GCM and PBKDF2-HMAC-SHA256. Linux calls OpenSSL 3 `libcrypto.so.3`. Windows calls CNG. No cryptographic crate was added. The portable vault does not use DPAPI, because that ciphertext is bound to one Windows profile. [Core storage](../architecture/CORE-STORAGE.md) |

## Errors and handover

Full fields are in the [global error register](ERRORS.md) and the module registers. This table is an index. It does not replace those records.

| ID | State | Discovery, impact and retest |
|---|---|---|
| ERR-000 | Resolved | On 2026-11-27 GitHub HTTPS denied development-branch push with HTTP 403. There was no personal-account installation covering the repository. The owner configured it and a single development-branch dry-run succeeded. |
| ERR-001 | Resolved by owner configuration | GitHub returned HTTP 403 for ruleset creation by the integration. The owner saved the protection ruleset. Retrieving the branch, rulesets and effective branch rules confirmed active enforcement. The integration still lacks the settings permission. |
| ERR-002 | Resolved in the Linux workspace | PR 001 preflight found no Rust or Cargo on PATH. The approved official toolchain was installed into the project’s ignored local tooling directory after verifying the Rustup installer checksum. Both version checks and the actual build passed. |
| ERR-003 | Resolved | The first Linux driver link failed because the selected x64 WDK import archive did not export `KeQueryInterruptTime`. Inspected the archive, switched to the documented export `KeQueryTimeIncrement`, and reran both probes and PE inspection. |
| ERR-004 | Resolved on PR 004 | PR 003 merged with a failed policy status while only Workspace checks was required and strict latest-base was off. PR 004 passed both checks on head `1788410`. The effective rules require `Workspace checks`, `winstrata/merge-policy` and an up-to-date branch, with GitHub Actions as the source for both checks and no bypass actors. [PR 003 policy failure](https://github.com/zemeng5208/winstrata/actions/runs/45964752411) · [PR 003 main CI](https://github.com/zemeng5208/winstrata/actions/runs/45965182726) · [PR 004 policy success](https://github.com/zemeng5208/winstrata/actions/runs/45968732577) · [Effective rules](https://api.github.com/repos/zemeng5208/winstrata/rules/branches/main) |
| ERR-005 | Resolved | Main `a2471d5` failed `real_process_tree_pid_lifecycle_and_dedup` at `core/src/process.rs:905`. Plan 052 kept the exit assertion and waited for a complete sample. Windows workspace checks on merge `004974215e239f96160b47d3eef40a84c316e802` passed. [ERR-013](modules/core.md#err-013) is the same defect. [Core](modules/core.md#err-005) |
| ERR-006 | Resolved | Head `d180ae5` published `winstrata/merge-policy` as “PR title and branch must identify a plan ID in the roadmap” because main's roadmap had no 052. The repair is on main `0049742` and still rejects a dropped or reordered ID. The merge check “Evaluate merge policy from main” succeeded. [Errors](ERRORS.md#err-006) |
| ERR-007 | Resolved | Plan 011 Windows `WSAEINVAL` on `fcb7e3d`. Retested on `ab018836`. [Kernel](modules/kernel.md#err-007) |
| ERR-008 | Resolved | Windows probe service remained after `DeleteService`. Retested before plans 011 and 012 merged. [Kernel](modules/kernel.md#err-008) |
| ERR-009 | Resolved | Plan 012 Windows error 1305 on `53408d7`. Retested on `5243b91`. [Core](modules/core.md#err-009) |
| ERR-010 | Resolved | Plan 012 Windows error 1336 on `b6481384`. Retested on `31f15a72`. [Core](modules/core.md#err-010) |
| ERR-011 | Resolved | Plan 009 Windows file-watch failures on `83cd443` and `798b91f`. Retested on `565599e`. [Core](modules/core.md#err-011) |
| ERR-012 | Resolved | Plan 013 Windows backup ACL failure on `62b7bc1`. Retested on `36b5cd6`. [Core](modules/core.md#err-012) |
| ERR-013 | Resolved | Same defect as ERR-005. Not a second error. [Core](modules/core.md#err-013) |
| ERR-014 | Resolved | Plan 006 Windows sharing violation. Failing SHA unknown. Retested on `b3f56ab`. [Core](modules/core.md#err-014) |
| ERR-015 | Resolved | Plan 005 default decoder accepted positional arrays or numeric tags. Retested on the `995d148` candidate. [Protocols](modules/protocols.md#err-015) |
| ERR-016 | Resolved | Plan 007 Linux thread-release failure on `58452bd`. Retested before merge. [Core](modules/core.md#err-016) |
| ERR-017 | Resolved | Plan 008 Windows pipe failures on `4f7dbf1` and `c056e32`. Retested on `fe4b591`. [Services](modules/services.md#err-017) |
| ERR-018 | Resolved | Plan 017 Windows scope filter rejected the current user's 8.3 profile on `df34c74`. Retested on `f4c95f2`. [Core](modules/core.md#err-018) |

## PR 009 verification

On Linux x86_64 with Rust 1.100.0 and an Intel Xeon host, `cargo test --workspace --locked` passed 36 Core tests, 13 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. The new Core tests decode file notifications, pair renames, reject truncated names, diff registry values, keep SDDL only when it fits an identifier, omit `precision_ns`, and confirm that Linux subscribe returns `unsupported` without publishing. The new kernel tests cover one-shot start, stop at zero, fault isolation, a failed stop, the 64-subscription limit, an unsupported start, drop, and unsafe detail text. The same Core and kernel library tests passed with `RUSTFLAGS="-Dwarnings"`. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-kernel -p winstrata-service` type-checked the Windows watchers. Those tests were not executed on this host. The lockfile adds the existing `winstrata-kernel` path package to Core and no new external crate version. Core enables the already pinned `Win32_System_Registry` feature of `windows-sys` 0.61.2.

`cargo dev doctor` was not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly.

The Windows tests that remain unexecuted on this Linux host are `windows_file_watch_reports_real_changes_without_content`, `windows_registry_watch_reports_exact_values`, and `windows_registry_failure_leaves_the_file_watch_running`. They create, rename and delete a real file, reject a nested change, stop on the last release, write and delete a volatile HKCU DWORD, and keep the file watch running when the registry key is missing. A live overflow of the 16 KiB file buffer was not forced. No signed driver was loaded. Windows 10 and Windows 11 clients, Secure Boot, HVCI, E2E-02, process attribution and plugin presentation were not run.

On `83cd44377fd4588c7706a6f227ca6e819a7e177e`, Linux workspace checks passed and `winstrata/merge-policy` reported “Merge order, blockers, and policy files checked”. Windows Server 2022 ran `cargo test --locked --workspace` and `winstrata-core` finished with 34 passed and 4 failed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533973394) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533972873) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140534358882) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46007410135) `linux_and_invalid_scope_publish_nothing` called `open` with `/tmp/winstrata-009-unused`. On Windows that string is not an absolute path, so `open` returned `collector_fault` / `invalid collection scope` before subscribe. The registry assertion required `registry.value_added`, the evidence `t=4;a=11000000`, and the raw subject `HKCU\...` inside JSON. JSON escapes backslashes, so that subject check cannot succeed even when the fields are present. The panic does not by itself show that the DWORD event was absent. Both file tests reached their 8 second deadline without a subject containing the created file name. `ReadDirectoryChangesW` was given a stack address for the byte count. An overlapped completion can write that address after the call returns. The call now passes null and reads the count from `GetOverlappedResult`. The scope test is split: every host rejects a relative directory and `..\Software`, and Linux still checks that subscribe returns `unsupported` and publishes nothing. The registry assertion now compares the event type, subject id, and evidence fields. After that split, this Linux host passed 37 Core tests, 13 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests with `cargo test --workspace --locked`. The correction is type-checked for `x86_64-pc-windows-msvc` with `RUSTFLAGS="-Dwarnings"` and has not been executed on Windows.

On `798b91ff5a394d6fec2820fe0142ecac873fcb35`, Linux workspace checks passed and `winstrata/merge-policy` again reported “Merge order, blockers, and policy files checked”. Windows Server 2022 passed 36 Core tests, including `invalid_scope_is_rejected` and `windows_registry_watch_reports_exact_values`. Two file tests failed. Each saw only `gap:SourceFailure` and did not see the created file. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537031986) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537032504) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537559877) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46008333018) The first `ReadDirectoryChangesW` stored the kernel completion in an `OVERLAPPED` value that the function then moved. `GetOverlappedResult` read the moved copy, so a real directory change was reported as `source_failure` and the watch stopped. The overlapped structure, byte count, and buffer now stay at the address given to the first call. A missing registry key is not what stopped the file watch.

On `565599ed4f6125fdfa737d4e83087027211879c2`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. `winstrata/merge-policy` reported “Merge order, blockers, and policy files checked”. Windows Server 2022 ran `cargo test --locked --workspace` and passed 38 Core tests, 16 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. `windows_file_watch_reports_real_changes_without_content` created, renamed, and removed a real file. `windows_registry_watch_reports_exact_values` added, changed, and removed a volatile HKCU DWORD, including evidence `t=4;a=11000000`. `windows_registry_failure_leaves_the_file_watch_running` kept the file watch running when the registry key was missing. The kernel tests again refused to start a missing image. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140539785857) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140539785271) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140540125932) · [Merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46009138740) This Windows job is Windows Server 2022. It is not a Windows 10/11 client, a signed-driver load with Secure Boot and HVCI, or a forced overflow of the 16 KiB buffer. `precision_ns` stays omitted. Process attribution remains PR 010. Plugin presentation remains PR 021. E2E-02 remains open. No signed driver was loaded.

The owner merged PR #15 as `8fe3014846605a726249f64d58eaca9362eaacd4` at 2026-11-27T14:01:49Z. Parents are `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` and `e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0`. `e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0` contains `565599ed4f6125fdfa737d4e83087027211879c2`. The main workflow runs [Linux, Windows, and Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46012223713) and [merge policy](https://github.com/zemeng5208/winstrata/actions/runs/46012223697) succeeded. When plan 011's record was written, the combined commit-status API for `8fe3014846605a726249f64d58eaca9362eaacd4` returned no status contexts, so no published description is claimed for that SHA. The acceptance limits above remain. Signed driver load and unload, Service Control Manager registration of `winstrata-service`, an interactive unelevated GUI, and E2E-14 and E2E-15 also remain open from plan 008. A `ready` phase from a test host is not a loaded driver.

## PR 010 verification

On Linux x86_64, Rust 1.100.0 and an Intel Xeon host, `RUSTFLAGS="-Dwarnings" cargo test --workspace` passed 32 Core tests, 9 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. The new tests read the live process table. A real child was the child of the test process, had one start event, kept that identity across a second sample, and had one exit after it was reaped. The table contained a chain of at least three processes. Those events published on the core bus with contiguous sequences and no recorded loss. The kernel sample included the current process image, at least one thread and a module named for the test executable, and the device and boot ids were stable across two samples. This host's sample contained 33 processes, 0 service rows and 0 service events, with service enumeration available. The cgroup tree had no `.service` unit, so the service test asserted that no `process.service` event was created. The PID reuse rule was run by placing two real start times on one PID. That was a tracker input, and the operating system did not recycle a PID in the test.

`cargo check --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-core -p winstrata-service` type-checked the Toolhelp, registry, Service Control Manager, pipe and token tests with warnings denied. That local check did not execute the Windows tests. No signed driver was loaded. `cargo dev doctor` was not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly. The lockfile adds `winstrata-kernel` to Core and `libc` to the kernel package. Both crates were already locked. No new external crate version was added.

On head `5bff80632ccdf9567d249fcdf8d526bd8f4065f9`, GitHub recorded successful Linux workspace, Windows workspace and Workspace checks. The jobs executed test merge `a21f6c7964744bcf01642ca82edb64be5ab256e6`. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140531964285) passed 32 Core tests, 9 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140531964652) is Windows Server 2022, version 10.0.20348. It passed 31 Core tests, 11 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test and 7 service tests. `real_process_tree_pid_lifecycle_and_dedup` and `service_associations_are_indirect_and_deduplicated` passed there. The Windows service test requires Service Control Manager enumeration, at least one Win32 service process, an inferred `service:` event, and no repeat of that event on the next sample. Cargo kept the sample counts inside the passing test, so this record does not state a service-row total. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140532328842) succeeded after both platform jobs. The commit status `winstrata/merge-policy` is failure. Its published description is “Plan 009 must merge before plan 010”. The workflow check “Evaluate merge policy from main” completed successfully and posted that status. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46006824031). That description is the roadmap order gate. It is not a workspace-test failure, and this PR does not bypass it. Signed `strata-proc` load, ETW, command lines, service stop records, Windows 10/11 client runs, and E2E-02 and E2E-03 remain open.

On `84e8d7b09360d118ce4e3b798a765540c7668eee`, the branch includes main `8fe3014846605a726249f64d58eaca9362eaacd4`. The workspace jobs executed test merge `0290921eb516fb01c192a5f867f28504cd85d67e`. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554172168) passed 41 Core tests, 16 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554171637) is Windows Server 2022 and passed 42 Core tests, 18 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test and 7 service tests. The process-tree, PID-lifecycle, indirect-service and deduplication tests passed, as did `windows_file_watch_reports_real_changes_without_content`, `windows_registry_watch_reports_exact_values` and `windows_registry_failure_leaves_the_file_watch_running`. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554529820) succeeded after both platform jobs. The commit status `winstrata/merge-policy` is success. Its published description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46013377149). Signed `strata-proc` load, ETW, command lines, service stop records, Windows 10/11 client runs, and E2E-02 and E2E-03 remain open.

The owner merged PR #13 as `145617f466fbb446085ec237a0593da50422e5d7`. Parents are `8fe3014846605a726249f64d58eaca9362eaacd4` and `788440e421a78a95424a8d828cc914111cd985b4`. The main workflow runs [Linux, Windows, and Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46014395187) and the [merge-policy workflow](https://github.com/zemeng5208/winstrata/actions/runs/46014395234) succeeded. When this record was updated, the commit-status API for `145617f466fbb446085ec237a0593da50422e5d7` returned no contexts, so no published description is claimed for that SHA. Signed `strata-proc` load, ETW, command lines, service stop records, Windows 10/11 client runs, and E2E-02 and E2E-03 remain open.

## PR 013 verification

On Linux x86_64, Rust 1.100.0, `cargo test --locked --workspace` passed 59 Core tests, 23 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. The new tests enable encryption, reject a short password and a store that already has records, keep plaintext tokens and the password out of the user directory and the backup package, lock reads while a live commit still succeeds, reject a wrong password, change the password, rotate the data key, migrate the directory and decrypt at the new location while the source remains, then restore a full package and its incremental package. A forged `../` package is rejected before a file is written. Tampering one package byte fails verification. Auto-lock blocks the next read and still accepts a commit.

`cargo check --locked --tests --target x86_64-pc-windows-msvc --workspace` type-checked the Windows CNG path. It did not execute those tests. `cargo dev doctor` and `cargo dev verify` were not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly. `Cargo.lock` did not change. The only dependency edit enables the existing `windows-sys` 0.61.2 feature `Win32_Security_Cryptography`. No new crate version was added. Linux links OpenSSL 3.0.13 `libcrypto.so.3`. AF_ALG is not available on this kernel.

On `62b7bc1dde69cd793373e48abcdd8891e2a5c022`, the pull request jobs checked out merge commit `7194a17723440535cd880ddce353b38d1c6ce164`. Its parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and `62b7bc1dde69cd793373e48abcdd8891e2a5c022`, and its tree `207de4a0a7ef7945f63ae734f064537345e6f60d` equals that head. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824466) succeeded. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824049) is Windows Server 2022, version 10.0.20348. It passed 58 Core tests and failed `backup_and_restore_keep_ciphertext_integrity`. The tampered package was written with the default ACL, so private-file verification returned `PermissionDenied` before the checksum could return `InvalidData`. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140601291295) failed because Windows failed. The published `winstrata/merge-policy` description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46026990533). The tampered package is now created with the same private-file call as a real backup, and the test still requires `InvalidData`.

On `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd`, the pull request jobs checked out merge commit `f5f00dac8b669a033329d1703cfdeabf391681b6`. Its parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd`, and its tree `c36bd9afcd1c7d73d8698422e12423b4aa6f9bde` equals that head. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443948) succeeded. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474) is Windows Server 2022, version 10.0.20348. `cargo test --locked --workspace` passed 59 Core tests, including `backup_and_restore_keep_ciphertext_integrity`, 24 kernel tests, 11 protocol library tests, 2 protocol integration tests, 1 live system-event test, and 7 service tests. `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` passed. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140603096459) succeeded after both platform jobs. At 2026-11-27T15:44:06Z the published `winstrata/merge-policy` description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46027478356). The pull request `mergeable_state` for that head was `clean`. This record’s own three checks are not back yet, so this record is not the review head. After the owner merged plan 013, main `a2471d5fc13f0a307ee39d2629c454aea4537809` failed the Windows workspace check. See [ERR-013](modules/core.md#err-013). That result belongs to the plan 013 main commit. Plan 052 later repaired it. The review-head pass is not a retest of that failure.

Windows 10/11 client behavior, ReFS, a second physical device, a second OS account, the GUI lock, an external PCAPNG tool, and E2E-10 were not run and are not marked passed. Key rotation is not claimed to be crash-safe. The Windows job above is not a Windows 10/11 client. Plan 052 later repaired the plan 013 main process-exit failure and still requires that exit.

## PR 014 verification

On Linux x86_64, Rust 1.100.0 and an Intel Xeon host, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 59 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 5 runtime tests and 7 service tests. The new protocol tests cover manifest round trip, unknown permissions, the rescue flag, positional JSON, and major-zero compatibility. The runtime tests install real `winstrata-runtime` processes. They load a plugin whose dependency is missing, enable it only after that dependency is enabled, keep private files inside each plugin, forward a capability call, revoke and grant `plugin.call`, pause subscriptions, leave a caller running when its dependency faults, recover the last healthy package, reject a declined update and a broken manifest, honor a pin, replace a capability provider, keep history after uninstall, restart only an already enabled plugin from the batch, and report `dependency_unrecoverable` when both the live manifest and the recovery copy are gone. A mutual dependency starts neither process. An event of another type is not delivered as an observation to the subscribed plugin. Opening plugins before storage is selected returns `storage_unavailable`. The 25 official identities stay installed, and only `strata.rescue` is excluded from batch enablement.

`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-protocols -p winstrata-core -p winstrata-runtime` type-checked the Windows process path. Those tests were not executed on this host. `cargo dev doctor` and `cargo dev verify` were not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly. `Cargo.lock` adds the path package `winstrata-runtime`. No new external crate version was added.

The local counts above were taken before this rebase. The branch is now rebased onto main `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637`.

On `f3e9685091079599843b0cb29ca63de8352f648b`, [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140650820484) succeeded. The published commit status `winstrata/merge-policy` is success. Its description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46041744383). A successful workflow check named “Evaluate merge policy from main” is not that published status. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140650820130) is Windows Server 2022, version 10.0.20348. Core passed 60 tests, including `real_process_tree_pid_lifecycle_and_dedup`. Four runtime lifecycle tests failed. Parallel scratch directories shared one timestamp and `create_dir` returned os error 183. `open_plugins` then rejected the canonical `\\?\` path with `invalid_input` because the directory anchor accepts only an ordinary drive path. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140651621090) failed because Windows failed. That head added a process id and a counter to each scratch directory. The process-exit assertion is unchanged.

On `8778b09a853b18816517186e94aeb33e7b272869`, [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653078009) succeeded at 2026-11-27T17:31:09Z. The published commit status `winstrata/merge-policy` is success. Its description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46042411289). A successful workflow check named “Evaluate merge policy from main” is not that published status. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653078516) is Windows Server 2022, version 10.0.20348, and finished at 2026-11-27T17:31:33Z. Core passed 60 tests, including `real_process_tree_pid_lifecycle_and_dedup`. Four runtime lifecycle tests failed in `open_plugins` with os error 32, “The process cannot access the file because it is being used by another process.” Reopening the plugin directory by path conflicted with the pin that already held it. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653560062) failed because Windows failed. The host now keeps that pin. The lifecycle assertions are unchanged. Windows 10/11 client behavior, OS containment, the 25 collectors, GUI opt-in, signed updates, and E2E-06, E2E-11, and E2E-15 were not run and are not marked passed. This record’s own Linux, Windows, Workspace, and published `winstrata/merge-policy` checks are not back yet, so this record is not the review head. The order is 013, 052, 051, then 014. This PR does not change policy files.

The owner merged PR #16 as `a2471d5fc13f0a307ee39d2629c454aea4537809` at 2026-11-27T15:48:53Z. Parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and review head `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`. Both commits have tree `68a5db4598a9659a437368289d368ce60dd5b7d2`. Main Linux passed. Main Windows failed `real_process_tree_pid_lifecycle_and_dedup`, and Workspace failed because Windows failed. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/46028223956) The same tree passed Windows on the review head minutes earlier. [Review-head CI](https://github.com/zemeng5208/winstrata/actions/runs/46027962309) See [ERR-013](modules/core.md#err-013). Plan 052's record called that failure ERR-005. Plan 052 carries that repair and still requires the exit. Plan 014 does not change that test.

## PR 052 verification

Plan 052 starts from main `a2471d5fc13f0a307ee39d2629c454aea4537809` on branch `pr/052-process-exit-sample`. It is inserted after 013 and before 014. The requested order is 013, 052, then 014, with 015–050 unchanged. Plan 051 is not in the roadmap files, so this plan does not write its row. The tracker still refuses to emit `process.exited` when the PID remains visible without a positive start time or when the sample is truncated. The real child test still asserts one exit, one later sample without a repeated exit, and removal from the tree. `unreadable_or_truncated_sample_is_not_an_exit` checks that an unreadable start, a zero start and a truncated sample are not exits, and that a later complete sample which omits the PID is one exit.

On Linux x86_64, Rust 1.100.0 and an Intel Xeon host, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 60 Core tests, 23 kernel tests, 11 protocol library tests, 2 protocol integration tests and 7 service tests. `real_process_tree_pid_lifecycle_and_dedup` also passed in 20 separate runs. `node --test .github/scripts/merge-policy.test.mjs` passed 9 tests on Node.js v22.23.4. Those tests accept inserting 052 between 013 and 014, and they reject reusing merged 013, merging 014 before 052, dropping 014, and reordering 014 relative to 015 and to 050. A draft, a merge blocker, a stale base, a mismatched title, and a missing owner comment still fail. The same script run against a local GitHub stand-in reads the test-merge roadmap and posts those results on the head. The roadmap order read from both plan files on that head is 013, 052, 014, and the row count is 52. Plan 051 inserts its row after 052. The combined order is 013, 052, 051, 014, and the row count is 53. `cargo dev doctor` and `cargo dev verify` were not run because the active Node.js is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly. `Cargo.lock` did not change. No new crate was added. See [ERR-006](ERRORS.md#err-006). On `d180ae58afdfff1ce826875abb577792159e98a7`, Linux, Windows and Workspace succeeded, and the published policy status failed because that main had no 052. The owner then merged plan 052 as `004974215e239f96160b47d3eef40a84c316e802`. Linux, Windows and Workspace checks on that merge passed, and the check “Evaluate merge policy from main” succeeded. The commit-status API for that merge SHA returned no contexts when this record was written. Windows 10/11 client behavior, ETW, a signed `strata-proc` load, E2E-02 and E2E-03 were not run. This Linux host did not execute the Windows Toolhelp path.

## PR 015 verification

Plan 015 starts from main `90601459c3662a586cc335c234315d54b20422be`, the merge of GitHub PR #24. That main already contains plan 014 at `0accacbaa2dac43db3845cc8c08f23b4e831c413` and plan 053. The branch is `pr/015-language-runtimes-5b20`. Roadmap order is 014, 053, 015, 016. It adds the Python, JavaScript, and TypeScript SDKs, binds Node.js 24.22.3 and Python 3.11 or newer on that major from the project files, and starts those interpreters only after the versions match. Each plugin gets its own modules. A catalog module is visible only when `modules.json` names it. Disable removes the Python environment and the process. Revoking `event.subscribe` drops that plugin's bus subscription.

On Linux x86_64, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3, `WINSTRATA_NODE` pointed at that Node binary and `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed, including the existing native lifecycle tests and the new language tests. A real Python script and a real Node script were denied a file outside the ruleset, a TCP socket, a Unix socket, and `execve`. An inherited descriptor was `EBADF`. A handle the script opened inside its state directory stayed readable. TypeScript `plugin.ts` returned its payload through Node's type stripping. A Node binary reporting 1.2.3 was rejected. `cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-runtime -p winstrata-shim` type-checked the AppContainer and job path. Those Windows tests were not executed. `cargo dev doctor` and `cargo dev verify` were not run because the default `node` on PATH is v22.23.4 and the pinned engine is 24.22.3. The workspace test command was run directly with the pinned Node binary. `Cargo.lock` adds the path package `winstrata-shim` and lists the already locked `libc` on `winstrata-runtime`. No new external crate version was added. The `windows-sys` 0.61.2 features for job objects, AppContainer profiles, environment blocks, and pipes were enabled.

On `bf9a67b6d0d1e779dfc63fd93597dea7095c6f09`, Linux workspace checks succeeded and the published `winstrata/merge-policy` description is “Merge order, blockers, and policy files checked”. Windows workspace checks failed `windows_language_plugins_enforce_the_container_boundary` with Win32 error 1336, “The access control list (ACL) structure is invalid.” Workspace checks failed because Windows failed. The grant now merges one allow entry into the existing DACL and applies it to the existing tree.

On `91a5f1dab6157510fb1a4e027fefe8becebbbd47`, Linux workspace checks succeeded and the published `winstrata/merge-policy` description is again “Merge order, blockers, and policy files checked”. Windows got past the ACL merge and then failed the same test with Win32 error 32, “The process cannot access the file because it is being used by another process,” while opening `stderr.log`. The parent had already opened that file. Windows now leaves the log for the sandboxed process to create.

On `f29022e0729b4b6f82efc961bf2cdb4025fd48b5`, Linux workspace checks succeeded and the published `winstrata/merge-policy` description is again “Merge order, blockers, and policy files checked”. Windows then failed the same test with Win32 error 203, “The system could not find the environment option that was entered.” `CreateEnvironmentBlock` had been called with a null token. It now uses the current user token, which is the launch that plan 004 recorded as working.

On `b4f782e67e40adc6e8d3b48b2df967bba884bda7`, Linux workspace checks succeeded and the published `winstrata/merge-policy` description is again “Merge order, blockers, and policy files checked”. Windows created the process and the venv launcher then failed with “Unable to create process using” the project Python. The job allows one process, and that launcher needs a second one. Windows now starts the project Python directly. The one-process limit and the test's child-process denial stay.

On `d8dcc7c77ea10229bd0c2c30b7272f9678f28c56`, Linux workspace checks succeeded and the published `winstrata/merge-policy` description is again “Merge order, blockers, and policy files checked”. Windows created the project interpreter and then failed the same test with `permission_denied: storage must be owned by the current user with its private DACL`. Merging the package allow entry had cleared `SE_DACL_PROTECTED` and added a second ACE, so the next open of that private object was rejected. The grant now keeps the protected bit when it was already set. The private-DACL check still requires the owner's full-control entry and still rejects every other extra SID. It accepts one additional allow entry only when that SID is the plugin's own AppContainer profile. A grant that canonicalizes to a volume root is refused. The branch also contains main `90601459c3662a586cc335c234315d54b20422be`.

On `13483c1eb7750795bf042a1d12e00cdb51f34d8c`, [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140683485683) succeeded at 2026-11-27T18:43:01Z. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140683485996) succeeded at 2026-11-27T18:44:13Z. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140684225933) succeeded at 2026-11-27T18:44:20Z. The published commit status `winstrata/merge-policy` is success. Its description is “Merge order, blockers, and policy files checked”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46051468945). A successful workflow check named “Evaluate merge policy from main” is not that published status. That head is a review head. This later record only writes that result down, so its own four gates are not those results.

Windows 10/11 client behavior, the script editor, and E2E-06, E2E-07, and E2E-12 were not run and are not marked passed.

## PR 016 verification

Plan 016 starts from main `58b7d4fb13f5084222bb985c5c4a81a8b82692de`, the merge of GitHub PR #22 at 2026-11-27T18:50:26Z. Parents are `90601459c3662a586cc335c234315d54b20422be` and `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`. The branch is `pr/016-official-default-gui`. It does not reuse closed PR #21 or `pr/016-desktop-gui`. Roadmap order stays 015, then 016, then 017. `PLAN.md` is unchanged.

On Linux x86_64, Rust 1.100.0, Node.js 24.22.3, and Python 3.12.3, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 61 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, and 4 desktop tests. The desktop tests persist a theme through `gui.json`, reject a subscribe command, read service status through `GuiClient`, and check the vendored SHA-256 register. `cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-desktop` type-checked the window, tray, and WebView2 loader path. Those Windows tests were not executed. No ordinary Windows GUI session was run. E2E-11 is not complete. `Cargo.lock` adds the path package `winstrata-desktop`. No new external crate version was added. The official shell is bundled with esbuild from the approved sources' lockfiles. It mounts the UI Moments Ink Switch and Signal Return from revision `c9eece0fe425ee7dfe97d162d39d1665c3bf9368`. Vite is not adopted.

This record's own Linux, Windows, Workspace, and published `winstrata/merge-policy` checks are not back yet, so this record is not the review head.

## PR 017 verification

Plan 017 starts from main `ad10523d81870d106eeef553a426beeb250e94ff`, the merge of GitHub PR #25. Parents are `58b7d4fb13f5084222bb985c5c4a81a8b82692de` and `e028aa0af006a777a8080afbe8cf15e88ebb37ad`. The branch is `pr/017-onboarding-modes`. It does not reuse closed PR #21 or `pr/016-desktop-gui`. Roadmap order stays 016, then 017, then 018. `PLAN.md` is unchanged.

On Linux x86_64, Rust 1.100.0, and Node.js 24.22.3 from `WINSTRATA_NODE`, `cargo build --locked --workspace` then `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 66 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, and 5 desktop tests. The new desktop test drives location, opt-in, scope, retention, boot, encryption, baseline, live, pause, resume, and history through the loopback bridge. A missing parent is not replaced. Rescue stays out of the batch. Plugins stay disabled. Pause, history, and loss stay distinct. The driver note is `not_configured` because this host has no service endpoint. `node --test .github/scripts/merge-policy.test.mjs` passed 9 tests on Node.js 24.22.3. The default `node` on this host is v22.23.4, so `cargo dev doctor` was not run. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-desktop` type-checked the Windows file watch and the window stop path. Those Windows tests were not executed. No ordinary Windows GUI session was run. E2E-01 and E2E-11 are not complete. No new external crate version was added. The official shell was rebuilt with esbuild from the approved sources. Fluent UI and Astryx were not added.

On `df34c741e80d02e711dc97b8b8eeec34eae05f24`, Linux workspace checks passed and Windows workspace checks failed. Windows Server 2022 ran `cargo test --locked --workspace`. Three Core tests failed: `scope::tests::foreign_profiles_and_unselected_types_stay_out`, `scope::tests::registry_process_and_interface_choices_are_explicit`, and `onboarding::tests::baseline_scope_pause_history_and_loss_stay_distinct`. The runner's temporary directory sits under the current user's profile, and Windows spelled that profile with an 8.3 short name that did not match `USERPROFILE`. The scope filter treated those paths as another user's private profile, so the baseline snapshot had no entries. [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706127654) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706126963). The correction compares the current profile's long and short names and still excludes a different user's profile. A selected scope with no matching files stores the baseline object without an empty snapshot. [ERR-018](modules/core.md#err-018).

On `f4c95f2d0e0077d765ede17278348a679c75e165`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. The pull request jobs checked out merge `5d8e81711740c84fab7d32bdc5270a5cdd5e89aa`. Its parents are `ad10523d81870d106eeef553a426beeb250e94ff` and `f4c95f2d0e0077d765ede17278348a679c75e165`, and its tree `89b473da381c91a748bfa01e025b394650d87326` equals that head. Linux passed 66 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, and 5 desktop tests. Windows Server 2022 ran `cargo test --locked --workspace` and passed 66 Core tests, including the three tests that failed on `df34c74`, 24 kernel tests, 14 protocol library tests, 2 protocol integration tests, 1 live system-event test, 1 Windows language test, 5 runtime lifecycle tests, 7 service tests, and 5 desktop tests. The desktop bridge test passed there. That run is not a Windows 10/11 client and not a WebView2 session. E2E-01 and E2E-11 are not complete. The published commit status `winstrata/merge-policy` is success. Its description is “Merge order, blockers, and policy files checked”. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708787222) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708786928) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140709323825) · [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46059132995). A successful workflow check named “Evaluate merge policy from main” is not that published status. That head is a review head. This later record only writes that result down, so its own four gates are not those results.

## PR 025 verification

Plan 025 starts from main `2b4912a715a957b48e5451514a3a6d8393203545`, the merge of GitHub PR #27. Parents are `857115ebbdc364358e6487609b59c56be80b2e3c` and `6b07f3f1240622a38f39f11f79abe60a9855a005`. Tree `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`. The branch is `pr/025-strata-health`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 024 and before plan 026. An earlier restack included main through plan 022, `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`. Plans 023 and 024 were not on that main. A later restack included main through plan 023, `99ee221c74f22da63268462d8373c70b2047145f`. Plan 024 was not on that main. This restack includes main through plan 024, `d34d8cadb052270a2db9c3b299847f5e6d591d9b`. This plan does not implement plan 026.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node`, `cargo dev doctor` passed. The `node` already on `PATH` was 22.23.4, so the doctor and the language tests used the pinned binary through `PATH` and `WINSTRATA_NODE`. After this branch included the plan 020 merge, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 70 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 `winstrata-strata-health` integration tests, 1 process-plugin test, and 3 registry tests. The health integration test filled a real bus until events were lost, left one scheduler task queued, rejected another with `queue_full`, and waited until a running task was counted as timed out. The plugin report matched those live counters, including a measured IPC latency. Pause did not append another report line. Resume appended one. Disable wrote `joined` to `released`. The process collector, when seeded beside the same runtime, stayed disabled and wrote no `events.jsonl`. `node --test .github/scripts/merge-policy.test.mjs` passed 9 tests. `Cargo.lock` adds the path package `winstrata-strata-health` and no new external crate version. The plan 020 package `winstrata-strata-env` stays. `pnpm-lock.yaml` is unchanged.

Service, driver, storage and GUI readings are [OI-047](OPEN_ITEMS.md#oi-047). Separate collector buses are [OI-048](OPEN_ITEMS.md#oi-048). E2E-08 and E2E-15 are not complete. The official shell was not changed by this plan, and [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. No Fluent UI or Astryx package was added.

On `4b152ccbaee5346a7f76f55b99ee1efa4c55d0c9`, tree `2fc04f89c529471eac56736c3f75c480393c68c6`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. The pull request jobs checked out merge `cf6d7cee42c0f65f873e264713c8a4c137d4c26c`. Its parents are `ac37d400c338fe4364260db76a43eeea6226f792` and that head, and its tree equals that head. Windows Server 2022 ran `cargo test --locked --workspace`. The health tests passed, including `live_faults_queues_latency_and_loss_match_the_runtime`. That run is not a Windows 10 or Windows 11 client. [OI-042](OPEN_ITEMS.md#oi-042) is closed for that job. [OI-001](OPEN_ITEMS.md#oi-001) stays open. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734667702) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734668243) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140735180772). The published commit status `winstrata/merge-policy` failed. Its description is “Plan 021 must merge before plan 025”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46067012244). The workflow check “Evaluate merge policy from main” succeeded on that run. That workflow check is not the published status. On that head, plans 021 through 024 were not on main, so that predecessor failure was expected and is not a defect. Those four results belong only to `4b152cc`. This restack does not reuse them, and its own four gates are not those results.

After this restack onto `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` with Node.js 24.22.3. It passed 71 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 `winstrata-strata-health` integration tests, 1 process-plugin test, 3 registry tests, and 8 `winstrata-strata-trace` tests. `Cargo.lock` keeps `winstrata-strata-health` and the plan 021 path package `winstrata-strata-trace`. No new external crate version was added. This host did not run the Windows tests. That local run is the tree that became head `8e41ff2cc01f4485c069ce8df914d8010118dc6c`. The four gates later recorded for `8e41ff2` belong only to that head. This newer restack does not reuse them.

After this restack onto `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` with Node.js 24.22.3. It passed 71 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 `winstrata-strata-health` integration tests, 1 process-plugin test, 3 registry tests, 13 `winstrata-strata-services` unit tests, 1 services observation test, and 8 `winstrata-strata-trace` tests. `Cargo.lock` keeps `winstrata-strata-health` and the plan 022 path package `winstrata-strata-services`. No new external crate version was added. This host did not run the Windows tests. The open health gaps are [OI-047](OPEN_ITEMS.md#oi-047) and [OI-048](OPEN_ITEMS.md#oi-048). [OI-042](OPEN_ITEMS.md#oi-042) stays closed only for the `4b152cc` Server 2022 job, and that pass does not close [OI-001](OPEN_ITEMS.md#oi-001). [OI-043](OPEN_ITEMS.md#oi-043) and [ERR-021](modules/strata-services.md#err-021) stay open. The later numbering head `55240ac57d1108e6aea58f23c9fc52288219ed32` recorded its own four gates. Linux workspace checks, Windows workspace checks, and Workspace checks passed. The published status `winstrata/merge-policy` failed with “Plan 023 must merge before plan 025”. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748334569) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748334955) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748918974) · [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46071235609). Those four results belong only to `55240ac`.

After this restack onto `99ee221c74f22da63268462d8373c70b2047145f`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` with Node.js 24.22.3. It passed 71 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 `winstrata-strata-health` integration tests, 1 process-plugin test, 3 registry tests, 13 `winstrata-strata-services` unit tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, and 8 `winstrata-strata-trace` tests. `tests/probes.rs` compiled zero tests on this host. `Cargo.lock` keeps `winstrata-strata-health` and adds the plan 023 path package `winstrata-strata-startup`. No new external crate version was added. This host did not run the Windows tests and did not retest [OI-049](OPEN_ITEMS.md#oi-049). The open health gaps stay [OI-047](OPEN_ITEMS.md#oi-047) and [OI-048](OPEN_ITEMS.md#oi-048). [OI-042](OPEN_ITEMS.md#oi-042) stays closed only for the `4b152cc` Server 2022 job. E2E-08 and E2E-15 stay open. Head `fe8438eff53f2a9bd1821587b69f87515bb67556` later recorded its own four gates. Linux workspace checks, Windows workspace checks, and Workspace checks passed. The published status `winstrata/merge-policy` failed with “Plan 024 must merge before plan 025”. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140760911938) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140760911702) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140761563716) · [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46075150783). Those four results belong only to `fe8438e`.

After this restack onto `d34d8cadb052270a2db9c3b299847f5e6d591d9b`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` with Node.js 24.22.3. It passed 71 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 `winstrata-strata-health` integration tests, 1 process-plugin test, 3 registry tests, 8 `winstrata-strata-pulse` unit tests, 1 pulse observation test, 13 `winstrata-strata-services` unit tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, and 8 `winstrata-strata-trace` tests. `tests/probes.rs` compiled zero tests on this host. `Cargo.lock` keeps `winstrata-strata-health` and adds the plan 024 path package `winstrata-strata-pulse`. No new external crate version was added. This host did not run the Windows tests and did not retest [OI-046](OPEN_ITEMS.md#oi-046) or [OI-049](OPEN_ITEMS.md#oi-049). The open health gaps stay [OI-047](OPEN_ITEMS.md#oi-047) and [OI-048](OPEN_ITEMS.md#oi-048). [OI-042](OPEN_ITEMS.md#oi-042) stays closed only for the `4b152cc` Server 2022 job. E2E-08 and E2E-15 stay open. The four gates on this restack are not back.

## PR 019 verification

Plan 019 is restacked onto main `857115ebbdc364358e6487609b59c56be80b2e3c`, the merge of GitHub PR #26. Parents are `88249119943516437819d93eb7f7bcd50c3b45b8` and `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`. Tree `e3504f162f67459ddfed19ffa0e17ed71186f551`. The signature verifies as GitHub. The branch remains `pr/019-strata-registry`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 018 and before plan 020. Plan 018 is on this main. This plan does not implement 020.

On the previous head `18a5bf8a44ebeb363dba05ddb7b346eb2f903950`, whose parent was `88249119943516437819d93eb7f7bcd50c3b45b8`, Linux workspace checks, Windows workspace checks, and Workspace checks succeeded. The published `winstrata/merge-policy` status failed with “Plan 018 must merge before plan 019”. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140712736878) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140712737247) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140713283732) · [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46060594152). The Windows job ran `cargo test --locked --workspace` and passed 67 Core tests. `product_keys_open_and_the_baseline_is_not_a_change`, `current_user_and_system_values_keep_before_and_after`, `an_incomplete_snapshot_does_not_invent_a_value_diff`, and `registry_is_in_process_and_other_official_plugins_stay_absent` passed there. The registry package reported 5 passed. The workflow check “Evaluate merge policy from main” succeeded on that run. That workflow check is not the published status. Those results belong to `18a5bf8`, not to this restack. This Linux host did not open HKCU or HKLM.

On this Linux restack, Rust 1.100.0 and Node.js 24.22.3, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 67 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, and 3 `winstrata-strata-registry` tests.

This restack's own Linux, Windows, Workspace, and published `winstrata/merge-policy` checks are not back yet, so this record is not the review head. OI-016 and E2E-02 stay open.

## PR 020 verification

Plan 020 starts from main `2b4912a715a957b48e5451514a3a6d8393203545`, the merge of GitHub PR #27. Parents are `857115ebbdc364358e6487609b59c56be80b2e3c` and `6b07f3f1240622a38f39f11f79abe60a9855a005`. The branch is `pr/020-strata-env`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 019 and before plan 021. The owner merged it as `ac37d400c338fe4364260db76a43eeea6226f792`.

On this Linux x86_64 host, Rust 1.100.0 and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4), `cargo build --locked --workspace` then `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 68 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-registry` tests, and 3 `winstrata-strata-env` tests. Linux `Session::start` returns `unsupported` and publishes nothing. `node --test .github/scripts/merge-policy.test.mjs` passed 9 tests on Node.js 24.22.3. `cargo dev doctor` was not run because the default `node` is v22.23.4. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-env -p winstrata-core -p winstrata-runtime` type-checked the Windows environment watch, including the volatile-key tests and `environment_is_in_process_and_linux_does_not_publish`. Those Windows tests were not executed. [OI-039](OPEN_ITEMS.md#oi-039) stays open. E2E-02 is not complete. `Cargo.lock` adds the path package `winstrata-strata-env` and no new external crate version. `windows-sys` stays 0.61.2. The official shell was not changed, and [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. Fluent UI and Astryx were not added.

## PR 021 verification

Plan 021 is in-process `strata.trace` on branch `pr/021-strata-trace`. The base is `ac37d400c338fe4364260db76a43eeea6226f792`, the merge of GitHub PR #31 (plan 020). This change does not edit `PLAN.md` and does not re-implement plan 020. The requested merge position is immediately after plan 020 and before plan 022.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` on `PATH` is v22.23.4), `RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` and `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 68 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-registry` tests, and 8 `winstrata-strata-trace` tests. The trace tests cover scope rejection, size and permission evidence without file bytes, an SDDL that does not fit, a removal that does not invent an owner, an escaped name, exact-path history links, notification classification, and a Linux start that returns `unsupported`. `trace_is_in_process_and_linux_cannot_start_it`, `registry_is_in_process_and_other_official_plugins_stay_absent`, and `official_plugins_stay_absent_until_their_own_plans` passed. `Cargo.lock` adds the path package `winstrata-strata-trace` and no new external crate version. `windows-sys` stays 0.61.2.

`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-trace -p winstrata-core -p winstrata-runtime` type-checked the Windows watch. `cargo dev doctor` was not run because the `node` on `PATH` is v22.23.4 and the pinned engine is 24.22.3.

On head `0b46a2edba97a587d774d1b721f714dde840f6a6`, Linux workspace checks passed. Windows workspace checks failed: `windows_trace_records_metadata_without_content` saw `gap:SourceFailure` and no `file.added`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687). That defect is [ERR-019](ERRORS.md#err-019). The fix parks `OVERLAPPED` before issuing the read. `windows_file_watch_overflow_records_a_lost_gap` passed in the same job, so [OI-018](OPEN_ITEMS.md#oi-018) is closed. Workspace checks failed because Windows failed. [Workspace job](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140727555931).

On head `dc9d9e378f9f585929f6acfc18944411f1bbcc75`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981281) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981512) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140729687776). Windows Server 2022 passed `windows_trace_records_metadata_without_content`: the create, size change, and removal were observed, the secret bytes were absent, `precision_ns` was omitted, and the process field was omitted. That pass does not close ERR-019 for the restack. It closed [OI-016](OPEN_ITEMS.md#oi-016). It is user-mode metadata, not kernel attribution. The published `winstrata/merge-policy` status on that head failed with “Plan 020 must merge before plan 021”, because plan 020 was not yet on main. “Evaluate merge policy from main” succeeded and is not the published status. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46065298950). Those results belong to `dc9d9e3`. On restacked head `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386`, Linux workspace checks passed and Windows workspace checks passed `windows_trace_records_metadata_without_content`. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532555) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532200). The published `winstrata/merge-policy` status on that head succeeded. [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46066382831). Workspace checks on that head passed. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732982382). Those four results belong to `2b0ad8d`. The commit that records this retest does not claim its own four gates. No GUI session was run. E2E-02 is not complete. E2E-03 stays on plan 035. No signed file minifilter was loaded.
## PR 024 verification

Plan 024 starts from main `2b4912a715a957b48e5451514a3a6d8393203545`, the merge of GitHub PR #27. This record is updated after merging main `99ee221c74f22da63268462d8373c70b2047145f`, the merge of GitHub PR #35. Parents of that main are `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` and `791258b5374e84c20e420c12c4a3ac972e93ac4a`. The branch remains `pr/024-strata-pulse`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 023 and before plan 025. Plans 020, 021, 022, and 023 are on this main. This plan does not re-implement 020, 021, 022, or 023, and it does not implement 025, 026, 027, or 032. The pulse Windows GPU, VRAM, and thermal gap stays [OI-046](OPEN_ITEMS.md#oi-046). The resolved pulse metric-path defect stays [ERR-023](modules/core.md#err-023). Plan 022 keeps ERR-020 and ERR-021. Plan 023 keeps [OI-049](OPEN_ITEMS.md#oi-049). Plan 025 holds OI-040, OI-041, and OI-042. The open plan 027 branch holds OI-044, OI-045, and ERR-022. E2E-08 stays open. The four gates on this restack are not these earlier results.

On this Linux x86_64 host, after that merge, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3, `cargo build --locked --workspace` then `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-registry` tests, 8 `winstrata-strata-trace` tests, 8 `winstrata-strata-pulse` unit tests, and 1 `winstrata-strata-pulse` observe test. `WINSTRATA_NODE` pointed at Node.js 24.22.3. The `node` already on `PATH` is v22.23.4. The observe test required a measured memory total, available memory no greater than that total, used memory equal to the difference, a CPU delta from 0 through 1,000,000 ppm, a process count of at least one, a baseline CPU reading with no value in the first history line, peaks for memory total, a committed hybrid series `pulse.memory.total.bytes`, and no hybrid series for an unsupported GPU reading. Pause held the sample count. Disable wrote `joined`.

This host has no cpufreq, thermal zone, hwmon, power supply, RAPL, or DRM directory, so those readings are unsupported. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-runtime -p winstrata-strata-pulse -p winstrata-strata-env -p winstrata-strata-trace` type-checked the Windows CPU, memory, frequency, battery, and process path together with the environment and trace watches. Those Windows tests were not executed. GPU utilization, VRAM, and thermal on Windows stay `unsupported` with reason `reader_absent`. That is [OI-046](OPEN_ITEMS.md#oi-046). E2E-08 is not complete. `Cargo.lock` adds the path package `winstrata-strata-pulse` and no new external crate version. The official shell was not changed. [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. Fluent UI and Astryx were not added.

On `a2606194d44534b1e9f0791711e5fc93c6c1704f`, Linux workspace checks passed and Windows workspace checks failed. The pulse observe test measured CPU and memory, then recorded `store` as `failed` because the canonical `\\?\` path was passed to the workspace anchor. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46067628416/job/140736681773). Workspace checks failed because Windows failed. The published `winstrata/merge-policy` status failed with “Plan 022 must merge before plan 024”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46067646832). That order result is expected while plan 022 is absent from main. It is not [ERR-023](modules/core.md#err-023). The prefix is removed in `c827132aa9d072a0239594d12729e53c2ec81eff`. On that head, Linux workspace checks passed, Windows workspace checks passed, and Workspace checks passed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171180) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171555) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738791133). The published `winstrata/merge-policy` status failed with “Plan 022 must merge before plan 024”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46068086984). “Evaluate merge policy from main” succeeded and is not that published status. Those four results belong to `c827132`. This later record writes them down, so its own four gates are not those results. [ERR-023](modules/core.md#err-023) is resolved by that Windows run.

This record's own Linux, Windows, Workspace, and published `winstrata/merge-policy` checks are not back yet, so this record is not the review head. Head `78aa824729553a021bdb87967f0ff90df8c8b3d4` is not this merge.


## PR 022 verification

On head `be55f03b39a45c2118285ddc2f434b97a56c6e42`, before this update from main `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`, this Linux x86_64 host with Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4), `cargo build --locked --workspace` then `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 67 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-registry` tests, 12 `winstrata-strata-services` library tests, and 1 services observation test. That observation test enabled `strata.services`, sampled an empty live inventory, held the sample count while paused, and wrote `joined` on disable. Pid 1 is `tini`. `/proc/modules` is 0 bytes. No cgroup `.service` unit was running, so the live sample emitted no `service.state`, `driver.state`, `service.created`, or `service.stopped`. `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` passed 9 tests on Node.js 24.22.3. `cargo dev doctor` was not run because the default `node` is v22.23.4. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-services` type-checked the Service Control Manager capture and the Windows probe tests. Those Windows tests were not executed. This host did not open the Service Control Manager, did not create `WinStrata022Probe`, and did not observe a live driver load or a live transition into stopped. That limit is [OI-043](OPEN_ITEMS.md#oi-043). E2E-03 and E2E-14 are not complete. `Cargo.lock` adds the path package `winstrata-strata-services` and no new external crate version. Collection by `strata.process` and `strata.registry` is unchanged. [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. On head `20b7bb1502fafde469dbec45d02294ecd1d21d0a`, Linux workspace checks passed. Windows workspace checks failed. Workspace checks failed because Windows failed. The published status `winstrata/merge-policy` failed with “Plan 020 must merge before plan 022”. The workflow check “Evaluate merge policy from main” succeeded and is not that published status. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727119199) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727118812) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727885057) · [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46064709684). Windows Server 2022 ran `cargo test --locked --workspace`. `missing_image_probe_records_creation_start_type_and_deletion` passed. `service_control_manager_observes_a_driver_and_denies_a_restricted_token` failed because `capture` returned Win32 error 5 before the Service Control Manager opened. [ERR-020](modules/strata-services.md#err-020). The correction opens the manager after an access-denied identity read. When the manager opens, the service and driver rows stay, and the snapshot records `identity:5`. At that head the correction was not yet retested on Windows. OI-043 stays open.

After this update from main `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-registry` tests, 3 `winstrata-strata-env` tests, 13 `winstrata-strata-services` library tests, 1 services observation test, and 8 `winstrata-strata-trace` tests. `an_identity_gap_keeps_the_service_and_driver_rows` passed: an `identity:5` gap keeps the service row. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.registry`, `strata.env`, and `strata.trace` in process and `strata.services` registered only when its collector is beside the runtime. Pid 1 is `tini` and `/proc/modules` is 0 bytes. This host did not open the Service Control Manager, so [OI-043](OPEN_ITEMS.md#oi-043) stays open and E2E-03 and E2E-14 stay open. Node.js 24.22.3 passed 9 `merge-policy.test.mjs` tests. `RUSTFLAGS="-Dwarnings" cargo check --locked --offline --tests --target x86_64-pc-windows-msvc -p winstrata-strata-services -p winstrata-core -p winstrata-runtime` type-checked those crates. The Windows tests were not executed on this host. On head `1987f4826f92aaf5794d4678d3d4b43872932a97`, Linux workspace checks passed. Windows workspace checks failed `missing_image_probe_records_creation_start_type_and_deletion`: `service.start-type` for `WinStrata022Probe` was 0, expected 1. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899946) · [Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687) · [Workspace failure](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140738578743). Workspace checks failed because Windows failed. The published `winstrata/merge-policy` status succeeded with “Merge order, blockers, and policy files checked”. [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46068030319). “Evaluate merge policy from main” succeeded and is not that published status. The same Windows job passed `service_control_manager_observes_a_driver_and_denies_a_restricted_token`, so [ERR-020](modules/strata-services.md#err-020) is resolved. The start-type failure is [ERR-021](modules/strata-services.md#err-021). `OpenServiceW` was called with a service name that `wide` did not terminate with NUL, so the config read could fail and both samples stayed `Unknown`. The correction appends that NUL and keeps the config buffer aligned. The probe test still captures once and still requires one `service.start-type`. This host cannot retest that probe. A Windows typecheck is not that retest. OI-043 stays open. E2E-03 and E2E-14 stay open. The four gates on the commit that records this correction are not back yet.

## PR 023 verification

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (the `node` already on `PATH` was v22.23.4), `cargo dev doctor` passed with that Node.js and pnpm 11.25.0. `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 1 `winstrata-strata-process` test, 3 `winstrata-strata-registry` tests, 3 `winstrata-strata-env` tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 8 `winstrata-strata-trace` tests, 5 `winstrata-strata-startup` library tests, and 2 startup observation tests. `real_startup_and_task_observation_releases_on_disable` enabled `strata.startup`, sampled the live host files, held the sample count while paused, and wrote `joined` on disable. `linux_autostart_and_timer_changes_keep_attribution_across_restart` wrote one user autostart desktop file and one user timer, recorded `startup.added` and `task.added`, changed the command, reloaded `inventory.json` after disable, and recorded `startup.changed` with `before=` and no second `startup.state` for that id. Pid 1 is `tini`. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.startup` registered only when `winstrata-strata-startup` is beside the runtime. This host did not open Windows Run keys, startup folders, StartupApproved, shortcut local paths, or the Task Scheduler. `tests/probes.rs` compiled zero tests here. That limit is [OI-049](OPEN_ITEMS.md#oi-049). E2E-03 and E2E-14 are not complete. [OI-043](OPEN_ITEMS.md#oi-043) stays open. [ERR-021](modules/strata-services.md#err-021) stays open in the services register. This plan does not retest it. Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-startup -p winstrata-core -p winstrata-runtime` type-checked those crates. The Windows tests were not executed on this host. `Cargo.lock` adds the path package `winstrata-strata-startup` and no new external crate version. `windows-sys` stays 0.61.2. `pnpm-lock.yaml` is unchanged. [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. `PLAN.md` is unchanged. This local run is not the four gates on the review head. On review head `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` only, Windows workspace checks passed on image `windows-2022`, Windows Server 2022. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957334). At 2026-11-27T21:55:44Z (05:55:44 Asia/Shanghai) that log shows `windows_run_folder_link_and_task_changes_are_attributed ... ok` and `real_startup_and_task_observation_releases_on_disable ... ok`. [OI-049](OPEN_ITEMS.md#oi-049) records that probe. The same head's Linux workspace checks, Workspace checks, and published `winstrata/merge-policy` status also passed, and those results stay on that SHA. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957065) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140755477979) · [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46073270745). The published description is “Merge order, blockers, and policy files checked”. This commit is a later head. Those four results are not this head's gates. Windows 10 and Windows 11 stay [OI-001](OPEN_ITEMS.md#oi-001). E2E-03, E2E-14, [OI-043](OPEN_ITEMS.md#oi-043), and [ERR-021](modules/strata-services.md#err-021) stay open. Head `67eeb5f48163574d60ea317a2172473623e8419e` is not this evidence.

## Handover

The owner merged plan 013 as `a2471d5fc13f0a307ee39d2629c454aea4537809` at 2026-11-27T15:48:53Z. Parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`. Tree `68a5db4598a9659a437368289d368ce60dd5b7d2`. That main failed Windows workspace checks. See [ERR-005](modules/core.md#err-005).

The owner then merged plan 052 as `004974215e239f96160b47d3eef40a84c316e802`. Windows workspace checks on that commit passed. The process-tree test still requires one real exit. Plan 051 does not change that test.

The owner then merged plan 051 as `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637` at 2026-11-27T17:19:35Z. Its head is `b855c188c85bb9916bc388232f1469e9b849fcad`. This record does not attach a CI URL to that merge. Do not close [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11). Open items are in [OPEN_ITEMS.md](OPEN_ITEMS.md). Key rotation is not crash-safe and is not accepted. Windows 10/11, ReFS, a second physical device, a second OS account, the GUI lock, external PCAPNG tools, and E2E-10 remain unverified.

The owner merged plan 014 as `0accacbaa2dac43db3845cc8c08f23b4e831c413` at 2026-11-27T17:41:19Z. The owner then merged plan 053 as `90601459c3662a586cc335c234315d54b20422be`. That main is the base for plan 015. Roadmap order is 014, 053, 015, 016.

The owner merged plan 015 as `58b7d4fb13f5084222bb985c5c4a81a8b82692de` at 2026-11-27T18:50:26Z. Parents are `90601459c3662a586cc335c234315d54b20422be` and `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`. That main is the base for plan 016. Roadmap order stays 015, then 016, then 017.

The owner merged plan 016 as [GitHub PR #25](https://github.com/zemeng5208/winstrata/pull/25), commit `ad10523d81870d106eeef553a426beeb250e94ff`. Parents are `58b7d4fb13f5084222bb985c5c4a81a8b82692de` and `e028aa0af006a777a8080afbe8cf15e88ebb37ad`. That main was the base for plan 017.

The owner merged plan 017 as [GitHub PR #28](https://github.com/zemeng5208/winstrata/pull/28), commit `88249119943516437819d93eb7f7bcd50c3b45b8`. Parents are `ad10523d81870d106eeef553a426beeb250e94ff` and `cf7e7067ebcb248de3b1191852c84ace1236a36d`. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-01 and E2E-11 stay open.

The owner merged plan 018 as [GitHub PR #26](https://github.com/zemeng5208/winstrata/pull/26), commit `857115ebbdc364358e6487609b59c56be80b2e3c`, at 2026-11-27T20:02:11Z. Parents are `88249119943516437819d93eb7f7bcd50c3b45b8` and `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`. Tree `e3504f162f67459ddfed19ffa0e17ed71186f551`. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-02 and E2E-03 stay open.

The owner merged plan 019 as [GitHub PR #27](https://github.com/zemeng5208/winstrata/pull/27), commit `2b4912a715a957b48e5451514a3a6d8393203545`, at 2026-11-27T20:14:12Z. Parents are `857115ebbdc364358e6487609b59c56be80b2e3c` and `6b07f3f1240622a38f39f11f79abe60a9855a005`. Tree `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`. This record does not attach a CI URL to that merge. E2E-02 stays open.

The owner merged plan 020 as [GitHub PR #31](https://github.com/zemeng5208/winstrata/pull/31), commit `ac37d400c338fe4364260db76a43eeea6226f792`, at 2026-11-27T20:44:17Z. Parents are `2b4912a715a957b48e5451514a3a6d8393203545` and `579f85d63b338e4502f95abdbd122c3a815e2902`. Tree `eaf2cb961158b3cf0c76fc7c7685f8339e8817b8`. This record does not attach a CI URL to that merge. The real environment stores were not opened on the Linux authoring host. [OI-039](OPEN_ITEMS.md#oi-039) stays open. E2E-02 stays open.

The owner merged plan 021 as [GitHub PR #29](https://github.com/zemeng5208/winstrata/pull/29), commit `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`, at 2026-11-27T20:59:05Z. Parents are `ac37d400c338fe4364260db76a43eeea6226f792` and `8a1a2483dfa148645469eceeee055d2a01e2a878`. Tree `9b7b5a0d6288a36052ad294b8e92507b1606ebe1`. This record does not attach a CI URL to that merge. OI-016 and OI-018 stay closed. [ERR-019](ERRORS.md#err-019) is the plan 021 `OVERLAPPED` defect, resolved by the Windows retest on restacked head `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386`, not by `dc9d9e3`. E2E-02 stays open.

The owner merged plan 022 as [GitHub PR #30](https://github.com/zemeng5208/winstrata/pull/30), commit `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`, at 2026-11-27T21:20:12Z. Parents are `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` and `4b2d8bde503dbc1080def8bb74cad0de23dce8cb`. Tree `c5325e78a4c88bad49bb0fa62730ab5568d5af99`. This record does not attach a CI URL to that merge. Windows Service Control Manager observation stays [OI-043](OPEN_ITEMS.md#oi-043). [ERR-020](modules/strata-services.md#err-020) is resolved. [ERR-021](modules/strata-services.md#err-021) stays open. E2E-03 and E2E-14 stay open.

The owner merged plan 023 as [GitHub PR #35](https://github.com/zemeng5208/winstrata/pull/35), commit `99ee221c74f22da63268462d8373c70b2047145f`, at 2026-11-28T06:06:17+0800. Parents are `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` and `791258b5374e84c20e420c12c4a3ac972e93ac4a`. This record does not attach a CI URL to that merge. [OI-049](OPEN_ITEMS.md#oi-049) records the Windows Server 2022 probe on `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`. Windows 10 and Windows 11 stay [OI-001](OPEN_ITEMS.md#oi-001). [ERR-021](modules/strata-services.md#err-021) stays open in the services register. This restack does not retest it. E2E-03 and E2E-14 stay open.

The owner merged plan 024 as [GitHub PR #33](https://github.com/zemeng5208/winstrata/pull/33), commit `d34d8cadb052270a2db9c3b299847f5e6d591d9b`, at 2026-11-28T06:18:07+0800. Parents are `99ee221c74f22da63268462d8373c70b2047145f` and `7c84ef909ae811aedcf78bb75cf8a426d4e3bfc7`. This record does not attach a CI URL to that merge. [OI-046](OPEN_ITEMS.md#oi-046) stays open. [ERR-023](modules/core.md#err-023) stays resolved. This restack does not retest them. E2E-08 stays open.

The owner merged plan 025 as [GitHub PR #32](https://github.com/zemeng5208/winstrata/pull/32), commit `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07`, at 2026-11-28T06:26:27+08:00. Parents are `d34d8cadb052270a2db9c3b299847f5e6d591d9b` and review head `21aed39dcbf4f59dc91929485d4a9b0591e9ec87`. Tree `15515fe599215c000649b8cf193c63fff4c7b832`. Author zemeng5208. The signature verifies as GitHub. This record does not attach a CI URL to that merge. E2E-08 and E2E-15 stay open. The checks recorded for earlier plan 025 heads belong only to those heads.

## PR 026 verification

Plan 026 starts from main `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07`. The branch is `pr/026-strata-budget`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 025 and before plan 027. This plan does not implement plan 027.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4). `RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` completed. `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` then passed 74 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, 6 `winstrata-strata-budget` unit tests, 3 `winstrata-strata-budget` integration tests, 3 `winstrata-strata-env` tests, 3 `winstrata-strata-health` unit tests, 2 health integration tests, 1 process-plugin test, 8 `winstrata-strata-pulse` unit tests, 1 pulse observation test, 3 registry tests, 13 `winstrata-strata-services` unit tests, 1 service observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, and 8 `winstrata-strata-trace` tests. `tests/probes.rs` compiled 0 tests on this host. The budget integration test allocated 8 MiB, filled the event bus until it recorded a loss, paused on a 1 KiB memory limit, resumed when the ceilings were restored, paused on a zero queue limit, paused on measured CPU above 1 ppm, left `regulation.jsonl` unchanged across a frame pause, and rejected `emit` with `budget_paused` while `EventBus::publish` still enqueued. A repeated pause did not add another budget gap. Each budget gap was `GapReason::Lost` with no range. Disable wrote `joined`. Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `Cargo.lock` adds the path package `winstrata-strata-budget` and no new external crate version. `windows-sys` stays 0.61.2. The added feature is `Win32_System_ProcessStatus`. `pnpm-lock.yaml` is unchanged. [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. This plan does not add Fluent UI or Astryx.

The first Windows typecheck rejected an unused `std::thread` import in the budget integration test. That import is now compiled only on Linux. The three budget integration tests were rerun on this host and passed. `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-strata-budget -p winstrata-runtime` then completed. Those Windows tests were not executed. [OI-050](OPEN_ITEMS.md#oi-050) stays untested. [OI-051](OPEN_ITEMS.md#oi-051) stays unimplemented. [OI-047](OPEN_ITEMS.md#oi-047) and [OI-048](OPEN_ITEMS.md#oi-048) stay open. [OI-046](OPEN_ITEMS.md#oi-046) and [OI-049](OPEN_ITEMS.md#oi-049) were not retested. E2E-08 and E2E-15 stay open. The four gates on this head are not back yet. The owner merges. This agent does not.

## PR 018 verification

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (the `node` already on `PATH` was 22.23.4), the tree restacked onto `88249119943516437819d93eb7f7bcd50c3b45b8` passed `RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` and `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`: 66 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 5 desktop tests, and 1 process-plugin test. The process test spawned `/bin/sleep 120`. It recorded one `process.started` for that child with observed `procfs` attribution and complete time, at least one `process.thread.started` and one `process.module.loaded` for the same identity, and a `tree.json` parent link to the test process. A later sample did not repeat the start. Pause held the sample count still. After the child was reaped there was one `process.exited` with partial completeness, and the next sample did not repeat it. Disable wrote `joined` to `released`, the collector process was gone, and the sample count did not move. `Cargo.lock` adds the path package `winstrata-strata-process` and no new external crate version.

This host did not run the Windows tests, an ordinary Windows GUI session, or a signed driver. E2E-02 and E2E-03 are not complete. The official shell was not changed by this plan, and [GUI_SOURCES.md](GUI_SOURCES.md) is unchanged. ETW, kernel callbacks, command lines, and processes that exist only between samples stay open in [OI-015](OPEN_ITEMS.md#oi-015).

## PR 027 verification

Plan 027 is based on main `2b4912a715a957b48e5451514a3a6d8393203545`, the merge of GitHub PR #27 (plan 019), and then merged with main through `5ec88a15db88c3f323445123d60733b89103cddc` so the branch stays mergeable after plans 020 through 026. The branch is `pr/027-strata-script`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 026 and before plan 028. This plan does not implement 028.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-toolchain/node/bin/node` (the `node` already on `PATH` was 22.23.4), after the merge with `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`, `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 1 process-plugin test, 3 registry tests, 3 environment tests, 8 trace tests, 3 script unit tests, and 1 script workbench test. The workbench test created, edited, highlighted, completed, and diagnosed scripts, ran Python, JavaScript, and TypeScript, paused and continued a debugger, fired manual, event, scheduled, and conditional triggers, enforced publish, subscribe, and private-storage permissions, rejected a missing module, timed out a loop, denied a read of `/etc/passwd` and a write into `presets/`, and left that directory empty. Disable wrote `joined`. The process collector test still recorded one real child and did not change its sample behavior. `Cargo.lock` keeps the path packages from plans 020 and 021 and adds `winstrata-strata-script`. No new external crate version was added.

After the merge with main `6eebc2a`, the same host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 3 script unit tests, and 1 script workbench test. The workbench test still ran Python, JavaScript, and TypeScript and left presets empty. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.script` and `strata.services` registered only when their programs are beside the runtime. The process, registry, environment, trace, and services collection tests still passed. `Cargo.lock` also keeps `winstrata-strata-services`. No new external crate version was added.

After the merge with main `99ee221c74f22da63268462d8373c70b2047145f`, the same host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 3 script unit tests, and 1 script workbench test. The workbench test still ran Python, JavaScript, and TypeScript and left presets empty. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.script` and `strata.startup` registered only when their programs are beside the runtime. `Cargo.lock` also keeps `winstrata-strata-startup`. No new external crate version was added. OI-044, OI-045, and E2E-07 and E2E-12 stay open. OI-049 stays plan 023.

After the merge with main `d34d8cadb052270a2db9c3b299847f5e6d591d9b`, the same host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 69 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 8 `winstrata-strata-pulse` tests, 1 pulse observation test, 3 script unit tests, and 1 script workbench test. The workbench test still ran Python, JavaScript, and TypeScript and left presets empty. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.script` and `strata.pulse` registered only when their programs are beside the runtime. `Cargo.lock` also keeps `winstrata-strata-pulse`. No new external crate version was added. OI-044, OI-045, and E2E-07 and E2E-12 stay open. OI-046 stays plan 024. OI-049 stays plan 023.

After the merge with main `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07`, the same host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 71 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 8 `winstrata-strata-pulse` tests, 1 pulse observation test, 3 `winstrata-strata-health` tests, 2 health diagnosis tests, 3 script unit tests, and 1 script workbench test. The workbench test still ran Python, JavaScript, and TypeScript and left presets empty. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.script` and `strata.health` registered only when their programs are beside the runtime. `Cargo.lock` also keeps `winstrata-strata-health`. No new external crate version was added. OI-044, OI-045, and E2E-07 and E2E-12 stay open. OI-042 stays closed on Windows Server 2022. OI-046 stays plan 024. OI-047 and OI-048 stay plan 025. OI-049 stays plan 023.

Headless Chrome loaded the official shell, opened Scripts, and clicked Check presets. The only command posted was `script-workbench` with `{"op":"empty"}`. The page showed presets 0 and that the workbench is not running. The bridge test before a storage location returned the same idle body and did not create a plugins directory. `enable` from the bridge still returns 403.

On head `e08cf7ee2dfe42303276a0426d7cec46a6f02867`, Linux workspace checks passed and Windows workspace checks failed. The workbench test required `winstrata_shim.dll` before any script ran. That is [ERR-022](modules/strata-script.md#err-022). On head `a66da7b749ef5657d55f72cccd2d699783dd4a6f`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. The Windows workbench test passed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46069484949/job/140742722189). ERR-022 is resolved by that job. The official scripts page on Windows and a Windows AppContainer stay [OI-044](OPEN_ITEMS.md#oi-044) and [OI-045](OPEN_ITEMS.md#oi-045). [OI-039](OPEN_ITEMS.md#oi-039) remains the plan 020 environment item. OI-040 through OI-042 stay with plan 025. [OI-043](OPEN_ITEMS.md#oi-043) stays plan 022. E2E-07 and E2E-12 are not complete. The owner merges. This agent does not.

After the merge with main `5ec88a15db88c3f323445123d60733b89103cddc`, the same host ran `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`. It passed 74 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 6 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 8 `winstrata-strata-pulse` tests, 1 pulse observation test, 3 `winstrata-strata-health` tests, 2 health diagnosis tests, 6 `winstrata-strata-budget` unit tests, 3 budget regulation tests, 3 script unit tests, and 1 script workbench test. The workbench test still ran Python, JavaScript, and TypeScript and left presets empty. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.script` and `strata.budget` registered only when their programs are beside the runtime. `Cargo.lock` also keeps `winstrata-strata-budget`. No new external crate version was added. OI-044, OI-045, and E2E-07 and E2E-12 stay open. OI-042 stays closed on Windows Server 2022. OI-046 stays plan 024. OI-047 and OI-048 stay plan 025. OI-049 stays plan 023. OI-050 and OI-051 stay plan 026.

## PR 028 verification

Plan 028 starts from main `4ed6298d4e6eb927d564472ff3122d4f12bd8f05`, the merge of plan 027. The branch is `pr/028-strata-filter`. `PLAN.md` is unchanged. This plan does not implement plan 029, 030, or any later plan. The pull request stays a draft.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node-24/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4). `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` passed 74 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 7 desktop tests, 3 environment tests, 1 process-plugin test, 3 registry tests, 8 trace tests, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 8 `winstrata-strata-pulse` tests, 1 pulse observation test, 3 `winstrata-strata-health` tests, 2 health diagnosis tests, 6 `winstrata-strata-budget` unit tests, 3 budget regulation tests, 3 script unit tests, 1 script workbench test, 4 `winstrata-strata-filter` library tests, and 1 filter integration test. `tests/probes.rs` compiled 0 tests on this host. The filter integration test dropped self-labeled writes, logs, and IPC, kept an outside change, dropped an untagged raw packet, applied a GUI exclude, ran one Python script for the batch, wrote one `WFB1` file, ignored a later self observation of that file, and logged a fallback when the script id was missing. Disable wrote `joined`. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.filter` registered only when `winstrata-strata-filter` is beside the runtime. Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `Cargo.lock` adds the path package `winstrata-strata-filter` and no new external crate version. `pnpm-lock.yaml` is unchanged.

Headless Chrome loaded the official shell, opened Filters, typed `/tmp/gui-noise`, and clicked Save rule and Show counts. The posted commands were `filter-apply` for that exclude rule and `filter-apply` for `show`. The page showed kept 0, avoided 0, overhead 0, and that the filter is not running. The bridge test before a storage location returned the same idle body and did not create a plugins directory. The page does not send `enable`. This Linux session does not close [OI-053](OPEN_ITEMS.md#oi-053).

This host has no `x86_64-pc-windows-msvc` target installed, and it did not execute the Windows filter tests. [OI-053](OPEN_ITEMS.md#oi-053) stays untested.

On head `bc009ea2ee3481ae8a9fea295c246380249cd32a`, Linux workspace checks, Windows workspace checks, and Workspace checks passed. [Linux job](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784425938) · [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784426136) · [Workspace job](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140785027756). The Windows log shows `gui_script_batch_io_and_self_recursion ... ok` at 2026-11-27T23:28:02Z and 4 filter library tests passed. That closes [OI-052](OPEN_ITEMS.md#oi-052) for that head. The published `winstrata/merge-policy` status failed with “PR is in draft”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46082494828). That status is the draft gate. This record does not mark the pull request ready. [OI-052](OPEN_ITEMS.md#oi-052) stays closed only for that recorded job. [OI-053](OPEN_ITEMS.md#oi-053) stays untested. [OI-039](OPEN_ITEMS.md#oi-039) stays plan 020. [OI-042](OPEN_ITEMS.md#oi-042) stays closed on Windows Server 2022. [OI-043](OPEN_ITEMS.md#oi-043) stays plan 022. [OI-044](OPEN_ITEMS.md#oi-044) and [OI-045](OPEN_ITEMS.md#oi-045) stay plan 027. [OI-046](OPEN_ITEMS.md#oi-046) stays plan 024. [OI-047](OPEN_ITEMS.md#oi-047) and [OI-048](OPEN_ITEMS.md#oi-048) stay plan 025. [OI-049](OPEN_ITEMS.md#oi-049) stays plan 023. [OI-050](OPEN_ITEMS.md#oi-050) and [OI-051](OPEN_ITEMS.md#oi-051) stay plan 026. [ERR-021](modules/strata-services.md#err-021) stays open. No new error is recorded. E2E-04, E2E-05, E2E-07, and E2E-08 stay open. A fresh published `winstrata/merge-policy` success is not recorded while the pull request stays a draft. The owner marks the draft ready and merges. This agent does not.

## PR 029 verification

Plan 029 starts from main `4ed6298d4e6eb927d564472ff3122d4f12bd8f05` and this restack includes main `f63fcb887898b1c8d409c1ab442b7f99439b900f`, the merge of plan 028. The branch is `pr/029-strata-tag`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 028 and before plan 030. Plan 030 is not started here. Plan 028's OI-052 and OI-053 stay as that plan wrote them.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4), pid 1 is `tini`. `RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace` completed. `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace` then passed 74 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 7 desktop tests, 6 `winstrata-strata-budget` unit tests, 3 budget regulation tests, 3 environment tests, 3 `winstrata-strata-health` unit tests, 2 health diagnosis tests, 1 process-plugin test, 8 `winstrata-strata-pulse` unit tests, 1 pulse observation test, 3 registry tests, 3 script unit tests, 1 script workbench test, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 8 trace tests, and 2 `winstrata-strata-tag` tests. `tests/probes.rs` and the Windows-only bins compiled 0 tests on this host. Doc-tests compiled 0 tests. `manual_script_and_plugin_tags_keep_untagged_packets_off_disk` tagged one real loopback flow and one real file, tagged the same flow evidence through an enabled script that held `plugin.call`, and tagged a process through `fixture.tagger`. A forged actor was overwritten. The default memory-only policy wrote no packet file. Untagged and rejected tags wrote none. One qualifying tag wrote exactly one capture. A later tag of a released id returned `unavailable` and published `tag.late`. Mode `all` returned `policy_rejected`. Disable wrote `joined`. `uninstall` returned `builtin_retained`. `tag_stays_absent_until_the_binary_is_beside_the_runtime` returned `implementation_absent`. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.tag` registered only when `winstrata-strata-tag` is beside the runtime.

Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `cargo dev doctor` was not run because the default `node` is v22.23.4. `Cargo.lock` adds the path package `winstrata-strata-tag` and no new external crate version. `pnpm-lock.yaml` is unchanged. The official shell was rebuilt from the approved sources. Headless Chrome loaded that shell, opened Tags, and clicked Apply tag. The only command posted was `tag-apply`. The page showed `safety none` and that StrataTag is not running. The bridge test before a storage location returned `enabled` false and `safety` `none`, did not create a plugins directory, and `enable` still returns 403. This host has no `x86_64-pc-windows-msvc` target, so the Windows tests were not executed and were not type-checked. That gap is [OI-055](OPEN_ITEMS.md#oi-055). The Windows tag page is [OI-054](OPEN_ITEMS.md#oi-054). Local-agent tagging is [OI-056](OPEN_ITEMS.md#oi-056). Plan 028 keeps OI-052 and OI-053. This record does not rewrite them. [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) and [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05) are not complete. [ERR-021](modules/strata-services.md#err-021) stays open with services. `plugins/strata-tag` has no error. On superseded head `e3dcdd2a89df501b885f3941f4d5312c035126d8`, Linux workspace checks passed and Windows workspace checks failed. `debug-start` returned `faulted`. That is [ERR-024](modules/strata-script.md#err-024). Workspace checks failed because Windows failed. The published `winstrata/merge-policy` status failed with “PR is in draft”. That draft result is expected. This record does not mark the pull request ready. The Windows retest of ERR-024 is not recorded yet. The four gates on the current head are not back yet. The owner merges. This agent does not.

After this branch included main `f63fcb887898b1c8d409c1ab442b7f99439b900f`, the same Linux host ran `RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace` and then `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace` with Node.js 24.22.3 at `/tmp/winstrata-node/bin/node`. That run passed 74 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 8 desktop tests, 6 `winstrata-strata-budget` unit tests, 3 budget regulation tests, 3 environment tests, 4 `winstrata-strata-filter` library tests, 1 filter integration test, 3 `winstrata-strata-health` unit tests, 2 health diagnosis tests, 1 process-plugin test, 8 `winstrata-strata-pulse` unit tests, 1 pulse observation test, 3 registry tests, 4 script unit tests, 1 script workbench test, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 2 `winstrata-strata-tag` tests, and 8 trace tests. `tests/probes.rs` and the Windows-only bins compiled 0 tests. Doc-tests compiled 0 tests. `official_plugins_stay_absent_until_their_own_plans` passed with both `strata.filter` and `strata.tag` registered only when their own programs are beside the runtime. The desktop tests include the idle filter page and the idle tag page. The script unit tests include `a_partial_pause_file_is_read_after_it_is_complete`. That Linux result does not close [ERR-024](modules/strata-script.md#err-024). Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `Cargo.lock` keeps both path packages and adds no new external crate version. `pnpm-lock.yaml` is unchanged. The official shell was rebuilt from the approved sources and contains both `/filters` and `/tags`. This host still has no `x86_64-pc-windows-msvc` target. [OI-054](OPEN_ITEMS.md#oi-054), [OI-055](OPEN_ITEMS.md#oi-055), and [OI-056](OPEN_ITEMS.md#oi-056) stay open. [OI-052](OPEN_ITEMS.md#oi-052) and [OI-053](OPEN_ITEMS.md#oi-053) stay as plan 028 wrote them. The four gates on this restacked head are not back yet. The pull request stays a draft. The owner marks it ready and merges. This agent does not.

On head `a4f2edd6efd32a504723664f037677f294279592`, Linux workspace checks succeeded at 2026-11-27T23:46:51Z ([job 140790097932](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790097932)), Windows workspace checks succeeded at 2026-11-27T23:47:48Z ([job 140790098053](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053)), and Workspace checks succeeded at 2026-11-27T23:47:54Z ([job 140790639964](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790639964)). All three are run 46084283846. Those results belong only to that head. This register commit does not carry them. The Windows log shows `editor_languages_debug_triggers_logs_permissions_and_empty_presets ... ok` and `a_partial_pause_file_is_read_after_it_is_complete ... ok`, which resolve [ERR-024](modules/strata-script.md#err-024) for that retest only. The same log shows `manual_script_and_plugin_tags_keep_untagged_packets_off_disk ... ok` and `tag_stays_absent_until_the_binary_is_beside_the_runtime ... ok`, which close [OI-055](OPEN_ITEMS.md#oi-055) for that head and that job only. That close is not a writing-host pass beyond the close condition, and it is not a waiver. [OI-054](OPEN_ITEMS.md#oi-054) and [OI-056](OPEN_ITEMS.md#oi-056) stay open. [OI-052](OPEN_ITEMS.md#oi-052) stays closed only for head `bc009ea2ee3481ae8a9fea295c246380249cd32a`, and [OI-053](OPEN_ITEMS.md#oi-053) stays open. Both stay the plan 028 text. The latest published `winstrata/merge-policy` status on `a4f2edd6efd32a504723664f037677f294279592` is still the draft failure, status 60084632535 at 2026-11-27T23:49:51Z, [run 46084623319](https://github.com/zemeng5208/winstrata/actions/runs/46084623319), description “PR is in draft”. “Evaluate merge policy from main” is not that published gate. The Linux, Windows, Workspace, and published `winstrata/merge-policy` results for this register commit are not back. The pull request stays a draft.

## PR 030 verification

Plan 030 starts from main `cce7f6d1ed6b58cfd6ab12fb28e778a2782a2f6b`, which includes the merge of plan 029 at review head `b078344da68ccd4f34bbdb7703707ee0b1c1027f`. The branch is `pr/030-strata-storage`. `PLAN.md` is unchanged. The requested merge position is immediately after plan 029 and before plan 031. Plan 031 is not started here. OI-039 through OI-056 and ERR-019 through ERR-024 stay as already recorded. [OI-024](OPEN_ITEMS.md#oi-024) stays a pending owner decision. This plan does not close it.

On this Linux x86_64 host, Rust 1.100.0, Python 3.12.3, and Node.js 24.22.3 at `/tmp/winstrata-node/bin/node` (`WINSTRATA_NODE`; the `node` already on `PATH` was v22.23.4). Pid 1 is `tini`. `RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace` completed. `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace` then passed 78 Core tests, 23 kernel tests, 14 protocol library tests, 2 protocol integration tests, 3 language tests, 5 runtime lifecycle tests, 7 service tests, 9 desktop tests, 6 `winstrata-strata-budget` unit tests, 3 budget regulation tests, 3 environment tests, 4 `winstrata-strata-filter` library tests, 1 filter integration test, 3 `winstrata-strata-health` unit tests, 2 health diagnosis tests, 1 process-plugin test, 8 `winstrata-strata-pulse` unit tests, 1 pulse observation test, 3 registry tests, 4 script unit tests, 1 script workbench test, 13 `winstrata-strata-services` library tests, 1 services observation test, 5 `winstrata-strata-startup` library tests, 2 startup observation tests, 1 `winstrata-strata-storage` test, 2 `winstrata-strata-tag` tests, and 8 trace tests. `tests/probes.rs` and the Windows-only bins compiled 0 tests on this host. Doc-tests compiled 0 tests.

`thresholds_survive_restart_and_confirmed_deletion_updates_indexes` configured the decimal ladder through an enabled script that held `plugin.call`, kept the pending warning and one decline across restart, refused expiration, capacity, and a forged confirm, then deleted one capture segment only after `confirm_storage`. Reopen did not restore that capture. A protected reason held its segment. A saved log was deleted only after confirmation. A file outside `<user>/logs` remained. Disabling the plugin still returned `storage` `ready`. `confirmed_segment_drop_updates_the_index_after_reopen` removed a relation that pointed at a dropped object. `official_plugins_stay_absent_until_their_own_plans` passed with `strata.storage` registered only when `winstrata-strata-storage` is beside the runtime.

Node.js 24.22.3 ran `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` and passed 9 tests. `cargo dev doctor` was not run because the default `node` is v22.23.4. The official shell was rebuilt with that default Node and the approved sources. `packages/ui/dist/shell.js` contains `/storage` and `storage-status`. `Cargo.lock` adds the path package `winstrata-strata-storage` and no new external crate version. `pnpm-lock.yaml` is unchanged. The bridge test before a storage location returned `enabled` false and `storage` `unavailable`, did not create a plugins directory, and the page source does not send `enable`. On head `f4b27ac0f128ecf5548f9b32f0aab888112bff06`, Linux workspace checks succeeded. Windows attempt 1, [job 140801875313](https://github.com/zemeng5208/winstrata/actions/runs/46087953366/job/140801875313), timed out in `plugins/strata-process` before the storage integration test ran. This plan does not change that package. Windows attempt 2, [job 140803723177](https://github.com/zemeng5208/winstrata/actions/runs/46087953366/job/140803723177), completed 2026-11-28T00:35:38Z and failed `thresholds_survive_restart_and_confirmed_deletion_updates_indexes` at `cleanup.rs:253` with `storage must be owned by the current user with its private DACL`. That is [ERR-025](modules/strata-storage.md#err-025). Workspace checks failed because Windows failed. The published `winstrata/merge-policy` status failed with “PR is in draft”. Those results belong only to that head. [OI-058](OPEN_ITEMS.md#oi-058) stays open. The Windows storage page is [OI-059](OPEN_ITEMS.md#oi-059). The tray tip stays the product name ([OI-057](OPEN_ITEMS.md#oi-057)). MCP configuration is [OI-060](OPEN_ITEMS.md#oi-060). [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05) and [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15) are not complete. The pull request stays a draft. The owner marks it ready and merges. This agent does not.

The fix creates the plugin files with the same explicit owner and protected DACL Core uses for a private file. `open_existing` is unchanged. Plan 018 is unchanged. On this Linux host, `RUSTFLAGS="-Dwarnings" cargo test --locked --offline -p winstrata-strata-storage --test cleanup` passed `thresholds_survive_restart_and_confirmed_deletion_updates_indexes`. That pass does not close [ERR-025](modules/strata-storage.md#err-025) or [OI-058](OPEN_ITEMS.md#oi-058). `RUSTFLAGS="-Dwarnings" cargo check --target x86_64-pc-windows-msvc --offline -p winstrata-strata-storage` compiled the plugin. `Cargo.lock` adds `windows-sys` to this path package and no new crate version. The Windows retest in the next paragraph belongs only to head `2b4a20271a626607cdff60f1b97db62de930cda7`. The pull request stays a draft.

On head `2b4a20271a626607cdff60f1b97db62de930cda7`, Linux workspace checks succeeded at 2026-11-28T01:42:59Z ([job 140822369632](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822369632)), Windows workspace checks succeeded at 2026-11-28T01:44:07Z ([job 140822369803](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822369803)), and Workspace checks succeeded at 2026-11-28T01:44:12Z ([job 140822961595](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822961595)). All three are run 46094411828. The Windows log shows `thresholds_survive_restart_and_confirmed_deletion_updates_indexes ... ok`. That closes [ERR-025](modules/strata-storage.md#err-025) and [OI-058](OPEN_ITEMS.md#oi-058) only for that head and that Windows job. It is not a waiver. This register commit does not carry those results. The published `winstrata/merge-policy` status on `2b4a20271a626607cdff60f1b97db62de930cda7` is failure, status 60088250937 at 2026-11-28T01:42:20Z, description “PR is in draft”, [run 46094430077](https://github.com/zemeng5208/winstrata/actions/runs/46094430077). That draft result is expected. [OI-057](OPEN_ITEMS.md#oi-057), [OI-059](OPEN_ITEMS.md#oi-059), [OI-060](OPEN_ITEMS.md#oi-060), and [OI-024](OPEN_ITEMS.md#oi-024) stay open. The pull request stays a draft.

## PR 055 verification

Plan 055 starts from `main` `4f257aee948d10af41e7fbddb96d8cfaa46697af` on branch `pr/055-platform-isolation` in an isolated worktree under `.winstrata/worktrees/pr-055-platform-isolation`. It adds bilingual [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) (baseline `4f257aee948d10af41e7fbddb96d8cfaa46697af`), [AG-65](../../AGENTS.md#ag-65), the mandatory active-reading entry in `AGENTS.md` and `docs/zh-CN/AGENTS.md`, linked standard/roadmap updates, and [OI-061](OPEN_ITEMS.md#oi-061). No runtime code, Linux reserve, or lockfile is changed. Node.js 24.22.3 passed `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`, `git diff --check`, and bilingual relative-link/anchor verification. Owner approval (`Approve gate policy at <full head SHA>`) and owner merge are required under [AG-12](../standards/GIT_AND_PR.md#ag-12) and [AG-60](../../AGENTS.md#ag-60).

## PR 054 verification

Plan 054 started on `4f257ae` and updated cleanly onto `main` `27585604b198e663ee8fd542dac3db0cf7036e26` ([PR 055](../roadmap/PLAN.md#pr-055)) on branch `pr/054-windows11-remediation`, inserted immediately after 055 and before 031 (`030` -> `055` -> `054` -> `031`). Under [AG-65](../../AGENTS.md#ag-65), this record cites [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at baseline commit `27585604b198e663ee8fd542dac3db0cf7036e26` and synchronizes both language versions of `PLATFORM_ISOLATION.md` with the Windows 11 AppContainer and desktop host changes below while leaving Linux reserves untouched. Local tools installed strictly inside the ignored project workspace directory `.winstrata/` without touching OS accounts, system services, drivers, or disk partitions: `rustfmt` for `1.100.0-x86_64-pc-windows-msvc`, and portable `TShark (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` and `Editcap (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` under `.winstrata/toolchain/wireshark/App/Wireshark`.

On Windows 11 Home Chinese x64 (`10.0.26200`, build `26200`, ordinary unelevated user `windows_ordinary` without administrator token):
- Feasibility and baseline checks on `4f257ae`: `cargo dev doctor` (`rustc 1.100.0`, `Node.js 24.22.3`, `pnpm 11.25.0`), `cargo dev build`, `pnpm install --frozen-lockfile --lockfile-only`, `.github/scripts/pr004-windows.ps1` (`cim-os` 180 ms, `event-log` 8 records 49 ms, `job-object` win32Error 1816 / 2 members exited 42 ms, `administratorToken: false`), `.github/scripts/pr004-appcontainer.ps1` (`readExitCodes: [5,0,5]`, `requestedExtraCapabilities: 0`, 5092 ms), and `.github/scripts/pr004-mcp.test.mjs` (1/1 passed) all succeeded. Live embedded Edge WebView2 `158.0.4370.45` with Microsoft-signed `WebView2Loader.dll` `1.0.2903.40` passed both the offline UI Moments check (`packages/ui/vendor/ui-moments/gallery/originals/index.html`, `startupMs: 531`, `blockedExternalRequests: 0`, `samples: 30`, `intervalMedianMs: 6.1`, `intervalP95Ms: 54.6`) and the live official GUI session (`startupMs: 685`, unset initial theme, 3 themes saved in `gui.json`, `zh-CN` toggle, `windows_ordinary` on `/service`, D-drive onboarding and `live`/`pause`/`resume`/`history`, `/scripts` `presets: 0`, `/filters` `kept: 0`, `/tags` `safety: "none"`, `/storage` armed threshold `1000000000`, `480x700` `scrollWidth: 480`).
- Baseline `cargo test --locked --workspace --no-fail-fast` passed 17 targets (`winstrata-desktop` 9, `winstrata-protocols` 14+2+1, `winstrata-runtime::lifecycle` 5, `winstrata-service` 7, `winstrata-strata-budget` 6+3, `winstrata-strata-filter` 4+1, `winstrata-strata-health` 3+2, `winstrata-strata-process` 1, `winstrata-strata-pulse` 5+1, `winstrata-strata-script` 4+1, `winstrata-strata-services` 14+1+1/2 `scm`, `winstrata-strata-startup` 6+1, `winstrata-strata-storage` 1, `winstrata-strata-tag` 2, `winstrata-strata-trace` 8) and hit Win32 Error 5 (`拒绝访问`) only in 6 test targets requiring an Administrator token (`winstrata-core` 76/78, `winstrata-kernel` 22/24, `winstrata-strata-env` 2/6, `winstrata-strata-registry` 3/5, `winstrata-strata-services --test scm` 1/2 with [ERR-021](modules/strata-services.md#err-021) Open, and `winstrata-strata-startup --test probes` 0/1).
- Fixes implemented and verified on branch `pr/054-windows11-remediation` (re-verified after merging `27585604b198e663ee8fd542dac3db0cf7036e26`):
  - Formatted `toolchains/dev` ([OI-021](OPEN_ITEMS.md#oi-021)); `cargo fmt --check -p winstrata-dev` exits 0.
  - Resolved unused variable warning in `plugins/strata-process/tests/observe.rs` (`assert!(plugin_pid > 0);`).
  - Fixed Windows AppContainer Python/Node prefix isolation and `sys._base_executable` venv resolution ([ERR-026](modules/core.md#err-026)); `cargo test --locked -p winstrata-runtime --test languages_windows` passed 2/2 (`windows_language_plugins_enforce_the_container_boundary` and `declared_windows_node_and_python_match_project_pins`) and left no `S-1-15-2-*` residue on shared runtime directories.
  - Fixed `apps/desktop` x64 `WebView2Loader.dll` discovery via `vswhere.exe` (`CREATE_NO_WINDOW`), `ICoreWebView2Controller` `AddRef`/storage/`Close`/`Release`, `WM_SIZE` resize, `WM_PAINT` fallback URL, `WM_DESTROY` cleanup, and pending storage tray tooltips ([ERR-027](modules/desktop.md#err-027), [OI-057](OPEN_ITEMS.md#oi-057)); `cargo test --locked -p winstrata-desktop` passed all 11 tests including `tray_tip_shows_pending_storage_categories_and_keeps_files` and `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`.
  - Verified external PCAPNG tools (`WINSTRATA_REQUIRE_PCAP_TOOLS=1`) via `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment` with `TShark` 4.6.10 and `Editcap` 4.6.10 reading `"reason": "risk.connection"` and preserving `0x0A0D0D0A` ([OI-006](OPEN_ITEMS.md#oi-006)).
  - Registered [ERR-028](modules/core.md#err-028) / [OI-062](OPEN_ITEMS.md#oi-062) (open): `node.exe` static `USER32.dll`/`SHELL32.dll`/`ole32.dll` imports exit `0xC0000142` (`STATUS_DLL_INIT_FAILED`) in zero-capability AppContainer when inherited desktop DACL grants `AC` only `CCDTCRRC`.
  - Updated bilingual `PLATFORM_ISOLATION.md` ([AG-65](../../AGENTS.md#ag-65)) and passed `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`, `cargo dev doctor`, `cargo dev build`, and `cargo check --locked --workspace --all-targets`.
  - Recorded 2026-11-28 owner bench dispositions deferring Windows 10 ([OI-001](OPEN_ITEMS.md#oi-001)), ReFS ([OI-002](OPEN_ITEMS.md#oi-002)), second physical machine ([OI-003](OPEN_ITEMS.md#oi-003)), second OS account ([OI-004](OPEN_ITEMS.md#oi-004)), signed kernel drivers/HVCI ([OI-007](OPEN_ITEMS.md#oi-007)), Linux-only `cross-probe` ([OI-012](OPEN_ITEMS.md#oi-012)), and SCM service registration ([OI-014](OPEN_ITEMS.md#oi-014)). Submitted on branch `pr/054-windows11-remediation` for owner approval (`Approve gate policy at <full head SHA>`) and owner merge; not merged to `main`.

On head `78126971cc4b18ef08f9285dc10d04842becd598` (GitHub PR #41), [Linux workspace checks](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171643) passed, while [Windows workspace checks](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171830) on `windows-2022` (`20261123.376.1`) failed at `runtimes/tests/languages_windows.rs:208` with `PluginError { code: "unhealthy", detail: "plugin timed out" }` (`EXCHANGE_WAIT = 3s`). That regression is registered as [ERR-029](modules/core.md#err-029). Under [AG-65](../../AGENTS.md#ag-65), this follow-up actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `main` commit `27585604b198e663ee8fd542dac3db0cf7036e26` and branch commit `78126971cc4b18ef08f9285dc10d04842becd598` and updated both language versions in place. Without changing `EXCHANGE_WAIT`, `sock.settimeout(1)`, sandbox security boundaries, or existing test assertions, `core/src/plugins/sandbox.rs` now uses single-handle `SetKernelObjectSecurity` (`SE_DACL_PROTECTED` and `SE_DACL_AUTO_INHERITED` preserved) for non-inheritable grants (`prefix`, `Lib`, and files) so Win32 `ntmarta` never re-propagates ACLs across `Lib\site-packages`, restores read+execute access to `Lib\__pycache__` stdlib bytecode while keeping `site-packages` and non-runtime stdlib bloat (`test`, `tests`, `idlelib`, `tkinter`, `turtledemo`, `ensurepip`, `venv`) excluded, skips redundant read-only DACL writes when `S-1-15-2-1` already covers read+execute, serializes prefix DACL updates via `ACL_LOCK`, and adds Windows SDDL unit tests plus `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets` in `runtimes/tests/languages_windows.rs`. On the Linux x86_64 verification host (`Rust 1.100.0`, `Python 3.12.16`), `RUSTFLAGS="-Dwarnings" cargo check --locked --target x86_64-pc-windows-msvc --workspace --all-targets`, `RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-core` (79/79), and `node --test .github/scripts/merge-policy.test.mjs` passed with `Cargo.lock` and `pnpm-lock.yaml` unchanged. On head `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec` (run `46178533505`), `Linux workspace checks` succeeded at `2026-11-28T18:57:37Z` ([job 141082630282](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630282)), `Windows workspace checks` on `windows-2022` succeeded at `2026-11-28T18:58:21Z` ([job 141082630472](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630472), passing both `sandbox::windows::tests` unit tests and 3/3 `languages_windows.rs` tests in `3.55s`), and `Workspace checks` succeeded at `2026-11-28T18:58:27Z` ([job 141083102888](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141083102888)), resolving [ERR-029](modules/core.md#err-029). This record commit writes down that retest; the owner approves gate policy on the current head SHA and merges.

<a id="pr-031-verification"></a>

## PR 031 verification

Plan 031 (`strata.net` / `StrataNet`, `PL-02`) branches from `main` at `9fa7f5c1d92ff03c52bbd8343b86c26317779da9` (`PR 054` merged) on `pr/031-strata-net`. Under [AG-65](../../AGENTS.md#ag-65), this work actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at commit `9fa7f5c1d92ff03c52bbd8343b86c26317779da9` before editing platform code (`plugins/strata-net/src/{platform.rs,windows.rs,linux.rs}` and `core/src/{network.rs,hybrid/pcap.rs,plugins/net.rs}`) and synchronized both language versions of `PLATFORM_ISOLATION.md` alongside bilingual `NET.md`, `PLUGINS.md`, `NETWORK-SOURCES.md`, `DATA.md`, `REQUIREMENTS.md`, `ERRORS.md`, `OPEN_ITEMS.md`, `STATUS.md`, and `modules/strata-net.md` while leaving existing Linux technical reserves intact. `Cargo.lock` adds only the 13-line `winstrata-strata-net` workspace entry with zero new external dependencies; `pnpm-lock.yaml`, `packages/ui/dist`, and `GUI_SOURCES.md` are unchanged.

Local verification on Windows 11 Home Chinese x64 (`10.0.26200`, ordinary unelevated user without administrator token):
- `cargo dev doctor` (`rustc 1.100.0`, `cargo 1.100.0`, `Node.js 24.22.3`, `pnpm 11.25.0`), `cargo fmt --check -p winstrata-strata-net`, `rustfmt --edition 2024 --check core/src/plugins/net.rs`, `RUSTFLAGS="-Dwarnings" cargo check --locked --workspace --all-targets`, and `cargo dev build` all exited `0` with zero warnings.
- `RUSTFLAGS="-Dwarnings"` `WINSTRATA_REQUIRE_PCAP_TOOLS=1` `cargo test --locked -p winstrata-strata-net -- --nocapture`: passed `1/1` unit test (`proto::tests::port_numbers_never_override_wire_headers`) and `3/3` integration tests (`net_stays_absent_until_beside_runtime_and_isolates_faults`, `live_traffic_attribution_scope_topology_discovery_and_zero_untagged_disk_writes`, `risk_only_captures_commit_to_hybrid_integrate_with_storage_and_export_valid_pcapng`), including real host loopback TCP attribution with verified PID + start time, interface scope filtering, filter-vs-budget gap separation, `observed` vs `inferred` topology edges, default-off authorized discovery bounds, zero untagged packets/metadata on disk (`stats.json` aggregates only, protected DACL `O:<user>D:P(A;;FA;;;<user>)`), `Hybrid` + `strata.storage` capture integration, and external `TShark (Wireshark) 4.6.10` (2 verified frames) + `Editcap 4.6.10` (`-F pcapng`) checks.
- `WINSTRATA_REQUIRE_PCAP_TOOLS=1` `cargo test --locked -p winstrata-core --lib`: passed `79/81` tests including `network::tests::*` and `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment`; only the 2 pre-existing unelevated HKLM Registry Error 5 tests (`plugins::env::tests::environment_is_in_process_and_linux_does_not_publish` and `plugins::registry::tests::registry_is_in_process_and_other_official_plugins_stay_absent`) failed under the ordinary user token.
- `cargo test --locked -p winstrata-desktop`: passed all `11/11` tests in `tests\official_gui.rs`.
- `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` (`9/9` passed), `git diff --check`, and bilingual Markdown relative-link/anchor verification all exited `0`.
- Remaining open boundaries: [OI-025](OPEN_ITEMS.md#oi-025) (zero untagged connection metadata persisted pending owner decision), [OI-007](OPEN_ITEMS.md#oi-007) (signed kernel driver `strata-net.sys`), [OI-034](OPEN_ITEMS.md#oi-034) (authorized elevated/driver live TLS capture), GUI `/network` page ([PR 042](../roadmap/PLAN.md#pr-042)), MCP exposure ([PR 045](../roadmap/PLAN.md#pr-045)), sustained load ([PR 048](../roadmap/PLAN.md#pr-048)), and full [E2E-04](OPEN_ITEMS.md#e2e-04). Requires owner `Approve gate policy at <full head SHA>` under [AG-65](../../AGENTS.md#ag-65) because `PLATFORM_ISOLATION.md` is updated.

On initial [GitHub PR #42](https://github.com/zemeng5208/winstrata/pull/42) head `1ec5ac1eebe692133224a3a4f6cc405c182a3012` (run `46264995800`), `Linux workspace checks` ([job 141352900229](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900229)) and `Windows workspace checks` ([job 141352900147](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900147)) passed `winstrata-core`, `winstrata-desktop`, `winstrata-kernel`, `winstrata-protocols`, and `languages_windows.rs`, then failed at `runtimes/tests/lifecycle.rs:167` because `official_plugins_stay_absent_until_their_own_plans` did not yet list `winstrata-strata-net` ([ERR-030](modules/strata-net.md#err-030)). After updating `runtimes/tests/lifecycle.rs` and confirming `5/5` local `lifecycle` tests plus all 11 non-admin plugin crates (`winstrata-service`, `strata-budget`, `strata-filter`, `strata-health`, `strata-net`, `strata-process`, `strata-pulse`, `strata-script`, `strata-storage`, `strata-tag`, `strata-trace`) passed with `-Dwarnings`, hosted CI on `fc75e7e80abd5602e222fc4a7738536ccd759b3b` (run `46265775559`) passed `Linux workspace checks` at `2026-11-29T13:08:28Z` ([job 141355286531](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286531)), `Windows workspace checks` on `windows-2022` at `2026-11-29T13:09:38Z` ([job 141355286845](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286845)), and `Workspace checks` at `2026-11-29T13:09:44Z` ([job 141355913792](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355913792)), resolving [ERR-030](modules/strata-net.md#err-030). Owner merged PR #42 into `main` as `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` (`2026-11-29T13:20:45Z`), and post-merge `main` CI passed ([WinStrata CI 46266963465](https://github.com/zemeng5208/winstrata/actions/runs/46266963465) and [WinStrata merge policy 46266963552](https://github.com/zemeng5208/winstrata/actions/runs/46266963465)).

<a id="pr-032-verification"></a>

## PR 032 verification

Plan 032 (`strata.disk` / `StrataDisk`, `PL-19`) branches from `main` at `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` (`PR 031` merged) on `pr/032-strata-disk`. Under [AG-65](../../AGENTS.md#ag-65), this work actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` before editing platform code (`plugins/strata-disk/src/{windows,linux}.rs`, `core/src/platform/windows.rs`, and `core/src/{lib.rs,storage_policy.rs,plugins/disk.rs}`) and synchronized both language versions of `PLATFORM_ISOLATION.md`, [DISK.md](../architecture/DISK.md), [OWNER_CONFIRMATIONS.md](OWNER_CONFIRMATIONS.md), [modules/strata-disk.md](modules/strata-disk.md), `PLUGINS.md`, `PULSE.md`, `HEALTH.md`, `DATA.md`, `REQUIREMENTS.md`, `ERRORS.md`, `modules/core.md`, `OPEN_ITEMS.md`, and `STATUS.md` while keeping Linux reserves intact. `Cargo.lock` adds only `winstrata-strata-disk` with zero new external dependencies; `pnpm-lock.yaml`, `packages/ui/dist`, and `GUI_SOURCES.md` are unchanged.

During Windows 11 testing on `budget_warnings_pause_gap_hybrid_persist_and_locked_vault`, [ERR-031](modules/core.md#err-031) (`os error 1305` / `ERROR_UNKNOWN_REVISION`) exposed a pre-existing `PrivateAccess` early-drop use-after-free in `core/src/platform/windows.rs` (`Anchor::open_child`); changing line 428 to borrow `&access` and normalizing `drive_path` in `Core::write_plugin_private` resolved the defect and all `winstrata-strata-disk` (3/3 unit, 3/3 integration) and `winstrata-runtime --test lifecycle` (5/5) tests pass with `RUSTFLAGS="-Dwarnings"`. Full local workspace, link, and hosted GitHub Actions CI verification results accompany this PR before merge. Requires owner `Approve gate policy at <full head SHA>` under [AG-65](../../AGENTS.md#ag-65).

On [GitHub PR #43](https://github.com/zemeng5208/winstrata/pull/43) commit `5acae798b051abdf4119467f8a809b2cbc971d75`, [WinStrata CI 46274462593](https://github.com/zemeng5208/winstrata/actions/runs/46274462593) passed all three CI checks (`Linux workspace checks` [job 141382471478](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471478), `Windows workspace checks` [job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227) passing `winstrata-core` 81/81, `winstrata-strata-disk` 3/3, `winstrata-strata-services::scm` 2/2, `winstrata-strata-budget` 6+3, and `winstrata-runtime::lifecycle` 5/5, and `Workspace checks` [job 141383068957](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141383068957)). Based on that evidence and merged `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` ([run 46266963465 / job 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)), this reconciliation update marks `PR 026`–`PR 030` as `Merged`, resolves [ERR-021](modules/strata-services.md#err-021), closes [OI-039](OPEN_ITEMS.md#oi-039), [OI-043](OPEN_ITEMS.md#oi-043), and [OI-050](OPEN_ITEMS.md#oi-050) for Windows Server 2022 (keeping Windows 10/11 client coverage in [OI-001](OPEN_ITEMS.md#oi-001)), and synchronizes [OWNER_CONFIRMATIONS.md](OWNER_CONFIRMATIONS.md).

<a id="pr-056-verification"></a>

## PR 056 verification

Plan 056 (`Official desktop GUI refactor + ERR-032 Chinese selection fix`) merged from `main` `1cea6963225f72a93056bdb78758ac637d80a44c` via [GitHub PR #44](https://github.com/zemeng5208/winstrata/pull/44) (`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9`) into `main` as `7be379a8245d77e448cc6e2b0f1304e602e9e254`; post-merge `main` [WinStrata CI 46851485654](https://github.com/zemeng5208/winstrata/actions/runs/46851485654) and [WinStrata merge policy 46851485651](https://github.com/zemeng5208/winstrata/actions/runs/46851485651) passed cleanly, closing [OI-023](OPEN_ITEMS.md#oi-023) and resolving [ERR-032](modules/desktop.md#err-032).

<a id="pr-057-verification"></a>

## PR 057 verification

Plan 057 (`Option A MIT Style Studio, frameless Win11 DWM Acrylic chrome, and ERR-033 sidebar overlap/collapse fix`) branches from merged `main` `7be379a8245d77e448cc6e2b0f1304e602e9e254` (`PR 056` merged) onto `pr/057-style-studio-and-chrome`. Under [AG-65](../../AGENTS.md#ag-65), work actively read [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) at `7be379a8245d77e448cc6e2b0f1304e602e9e254` before editing `apps/desktop/Cargo.toml` (`Win32_Graphics_Dwm`, `Win32_UI_Controls`, `Win32_UI_Input_KeyboardAndMouse`), `apps/desktop/src/{lib,main,host,prefs,bridge}.rs`, `apps/desktop/tests/official_gui.rs`, `packages/ui/build.mjs`, `packages/ui/compose/*`, `packages/ui/vendor/*`, `packages/ui/upstream.json`, `packages/ui/dist/*`, `.github/scripts/merge-policy.test.mjs`, and bilingual documentation (`PLAN.md`, `PLATFORM_ISOLATION.md`, `FRONTEND.md`, `GUI_SOURCES.md`, `ERRORS.md`, `modules/desktop.md`, `OWNER_CONFIRMATIONS.md`, `STATUS.md`).

- **Owner P0 Option A confirmations recorded**: On `2026-12-02`, the owner confirmed **Option A** built-in MIT component slot registry & Settings Style Studio reusing only the four locked MIT upstream sources (`shadcn-admin`, `recharts`, `Amicro`, `Glasswork`, `UI Moments`; real backend data only, zero Fluent UI / Astryx) with recommended defaults (`1C/2C/3C/4C/5C/6C/7C/8A`, `desktop` backdrop, `fade-in`, `card-hover`, `ink-switch`, `dialog`, `signal-return`, `radiusPx: 14`, `blurPx: 18`, `opacityPct: 68`) persisted in `Preferences.ui_style`.
- **Frameless Win11 chrome & `ERR-033` fix**: Added `WM_NCCALCSIZE` + `WM_NCHITTEST` borderless frame handling, `DwmExtendFrameIntoClientArea` + `DWMWCP_ROUND` + `DWMSBT_TRANSIENTWINDOW` Acrylic, transparent `ICoreWebView2Controller2::put_DefaultBackgroundColor(0)`, and custom header `— □ ×` window controls in `apps/desktop/src/host.rs`; fixed `packages/ui/build.mjs` `candidatesFrom` parentheses splitting so Tailwind v4 `w-(--sidebar-width)` / `w-(--sidebar-width-icon)` compile cleanly, separated `--ws-radius-px` from length `--radius`, made surfaces translucent over `.ws-backdrop`, and hid collapsed rail labels ([ERR-033](modules/desktop.md#err-033)).
- **Strict CSP fixes validated**: Added Shadow DOM + external `./moments.css` + CSSOM `HoldConfirmButton` and `MomentsLoader` (all 18 original loaders) without inline `<style>` tags or `style="..."` attributes, keeping `style-src 'self'` without `'unsafe-inline'`.
- **`node packages/ui/build.mjs`**: Exited `0` cleanly and built `packages/ui/dist/{shell.js (1169572 B), layout.css (96870 B), glass.css (11019 B), shell.css (11428 B), moments.css (27000 B), index.html (638 B), NOTICES.txt (5856 B), stamp.json (11228 B)}` with clean temp/child-process teardown.
- **`RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-desktop -- --nocapture`**: Passed **17/17** tests on `pr/057-style-studio-and-chrome` (all 15 baseline tests plus `layout_css_compiles_sidebar_width_utilities` and `ui_style_persists_validates_and_window_commands_respond`).
- **`RUSTFLAGS="-Dwarnings" cargo check --locked --workspace --all-targets`**: Passed all workspace crates cleanly.
- **`node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`**: Passed **9/9** (updated roadmap length assertion to 58 plans with `057` between `056` and `033`).
- **Live headless Microsoft Edge CDP verification** against temporary real `Bridge`: `ok: true`, initial `lang: "zh-CN"` & `theme: "white-acrylic"`, expanded sidebar geometry (`sbLeft: 0, sbRight: 256, sbWidth: 256, mainLeft: 256, headerLeft: 268`), collapsed sidebar geometry (`sbWidth: 66, sbRight: 66, mainLeft: 72, labelWidth: 0`), Style Studio slot switch (`1B`, `paper-fold`) persisted to `gui.json` and reset cleanly to `1C`, header `EN` -> `"en"` and `中文` -> `"zh-CN"` persistence in `gui.json`, all 3 themes (`black-acrylic`, `liquid-glass`, `white-acrylic`) switching & persisting, 12/12 routes rendered, `480×700` layout fit (`480 <= 480`) on `/settings` and `/`, and `0` runtime exceptions / `0` console errors / `0` CSP errors. (Because `PLAN.md`, `PLATFORM_ISOLATION.md`, and `.github/scripts/merge-policy.test.mjs` are modified, owner `Approve gate policy at <full head SHA>` comment is required before merge.)

<a id="phase-2-review"></a>

## Phase 2 acceptance review

**2026-12-12 follow-up.** The [Windows client report](CLIENT_061.md) adds ordinary-user evidence to the previous review. The local 061 build ran seven monitors together. It exercised all three script languages, folder selection, deletion cancellation and confirmation, tray recovery and history across an encrypted restart. The [requirements matrix](../roadmap/REQUIREMENTS.md) and [open items](OPEN_ITEMS.md) distinguish this coverage from the original branch and the separate 034 draft. Phase 2 still needs full linked workflows, privileged and hardware coverage, sustained measurements and owner acceptance.

### Baseline of 2026-12-11

The owner placed [058](../roadmap/PLAN.md#pr-058) between 057 and 033. The review used main `8bdba92`, the [requirements matrix](../roadmap/REQUIREMENTS.md), the [acceptance scenarios](../roadmap/ACCEPTANCE.md#section-15), and each [open item](OPEN_ITEMS.md). The team read [AG-65](../standards/PLATFORM_ISOLATION.md) at document revision `61674543ba510d3a7d8e354559d3b2c64ef6f083` before implementation. On this baseline, 40 plan PRs were merged in order and all 19 full scenarios remained open.

| Plans and capability | Evidence available | Remaining acceptance |
|---|---|---|
| 018–023 process, registry, environment, files, services and startup | Real process lifetime, registry and PATH events, file metadata, SCM reads and startup probes. See [process](../architecture/PROCESS.md), [trace](../architecture/TRACE.md) and [services](../architecture/SERVICES.md). | E2E-02/03/14 require correlated GUI history and client coverage. Signed driver loading and service registration require a dedicated Windows host (OI-001/007/014/015/049). |
| 024–026 resource counters, health and budgets | Live counters and bounded budget reactions are recorded in [Pulse](../architecture/PULSE.md) and [Budget](../architecture/BUDGET.md). | E2E-08/15 require representative sustained load, memory/IO measurements and recovery. GPU/thermal, shared health and GUI budgets remain OI-046/047/048/051. |
| 027–030 scripting, filtering, tags and storage | SDK execution, event filtering, tag retention and confirmed cleanup have module evidence in [Script](../architecture/SCRIPT.md) and [Storage](../architecture/STORAGE.md). | E2E-05/06/07 need real user workflows, restart and full storage thresholds. User-script child containment on Windows (OI-045), GUI workflows and MCP integration stay open. |
| 031–032 network and disk | User-mode topology, selective PCAPNG checked by external tools, disk I/O and explicit unsupported SMART readings. See [Net](../architecture/NET.md) and [Disk](../architecture/DISK.md). | E2E-04/08 require authorized non-loopback capture, elevated/device-specific SMART, and interactive views (OI-034/063). |
| 055, 054, 056–058 platform and desktop | Approved platform standard, Win11 WebView2, languages, themes, persisted layout, and sidebar checks. Plan 058 tests real JS and TS plugins. | E2E-11 needs the whole Windows GUI workflow. E2E-17–19 need replacement GUI/host authorization/source evidence and an owner-assigned roadmap position. OI-019/062 track runtime environment coverage. |

**Phase 2 acceptance remains open.** The owner inserted [059](#pr-059) between 058 and 033. Those two predecessors and direct dependencies 018, 021 and 028 have merged. AG-49 still applies to client, driver, GUI and workload acceptance. Plan 033 covers local signature, certificate chain, integrity and provenance. Full software lifecycle and cross-plugin search also depend on later plans.

On the first PR #46 test merge 03861153921f3431d280c4fe1750c2e23a6bb641 (head 544aed5), Windows Server 2022 passed 246 Rust tests and Linux passed 231. Both reported zero failures and zero ignored tests. Windows exercised all 12 fixtures that require machine registry, SCM or Task Scheduler rights. Its five language tests included JS/TS on ordinary and restricted desktops. Both target-specific production dependency graphs, the nine merge-policy regressions and the warnings-denied all-target check passed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174) · [Linux job](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800561671).

The follow-up verified Windows desktop input status and the denied switch permission on two independent desktops. It also verified that both failed-launch paths reap the process before returning the original Windows error. [ERR-036](modules/core.md#err-036).

The follow-up Windows 11 ordinary-user run of `cargo test --workspace --locked --offline --no-fail-fast` executed 247 tests. 235 passed, including all five Windows language tests, five lifecycle tests, 17 desktop tests and the new cleanup test. The other 12 returned access denied at HKLM, SCM or Task Scheduler fixture setup. The isolated Windows job exercises these fixtures on the same source. [PR #46 checks](https://github.com/zemeng5208/winstrata/pull/46/checks).

On test merge 2e8d20b0b33c952b2907ce1882c3cd49abfab1c3 (head fc2ee94), Windows Server 2022 passed all 247 Rust tests, including both failed-launch paths, and Linux passed all 231. Each job reported zero failures and ignored tests. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808504203) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808503891).

The owner approved the 058 trigger repair on December 11 after the existing PR event was blocked by GitHub. Protected main was dispatched against PR #46 and published the expected draft block. All nine policy regressions passed with the new notification payload. The hosted receipt on merged main is tracked before 033 merges. [ERR-037](ERRORS.md#err-037) · [OI-064](OPEN_ITEMS.md#oi-064).

The final 058 test merge f292ef106745a9b5ea25f9b9586d1eb7a9c8f8e6 joined main 8bdba92 and head cf95c28. Windows passed 247/247 and Linux passed 231/231 Rust tests plus nine policy regressions. The read-only notification succeeded for the actual pull request. Protected main evaluated that same head and recorded the expected draft block. The automatic handoff on merged main remains OI-064. [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/48735080146) · [Notification](https://github.com/zemeng5208/winstrata/actions/runs/48735080391) · [Policy](https://github.com/zemeng5208/winstrata/actions/runs/48736087511).

The owner merged #46 as 7652bdf on December 11. Windows and Linux passed again on [merged main](https://github.com/zemeng5208/winstrata/actions/runs/48737180928). On protected main 7652bdf the automatic policy verified test merge 22b06887eefdaeebb7f109b380be790fd8146b5d and published failure / PR is in draft to b25031cd509e2975d257112dcadab9fc79d09fbb. [Notification](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [Automatic policy](https://github.com/zemeng5208/winstrata/actions/runs/48737531052).

<a id="pr-033-preflight"></a>

### Plan 033 acceptance preparation

On Windows 11 build 26200, WinVerifyTrust ran with cache-only URL retrieval and revocation checking disabled for these samples. The installed Python executable verified with publisher Python Software Foundation and a four-certificate chain. A test-owned copy with one text change reported TRUST_E_BAD_DIGEST (0x80096010) and a different local SHA-256. The unsigned workspace executable reported TRUST_E_NOSIGNATURE (0x800B0100). A test-created Zone.Identifier stream yielded ZoneId=3. Temporary samples were removed. Files and hashes stayed local. This verifies inputs for PL-22. Catalog signatures, offline revocation evidence, normal plugin lifecycle, provenance correlation and update comparison remain for plan 033. [WinTrust flags](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data).

On the stacked 033 preparation branch, an additional ordinary-user test checked the installed Windows catalogs. The embedded check on cmd.exe returned TRUST_E_NOSIGNATURE, but WinTrust verified the open file as a signed catalog member with publisher Microsoft Windows and a three-certificate chain. The unsigned workspace binary had no SHA-256 or SHA-1 catalog membership. AG-65 was reread at revision fc2ee948d8517b72675596541c1a6c54dcabdf52. Plugin implementation stays open under [OI-065](OPEN_ITEMS.md#oi-065). [Plan 033 acceptance contract](../architecture/TRUST.md).

<a id="pr-033-implementation"></a>

### Plan 033 implementation and shared-writer regression

The first implementation at 9de0926 passed both [candidate workspaces](https://github.com/zemeng5208/winstrata/actions/runs/48740784777). Additional local acceptance then reproduced a lost Core metric and a rejected long Unicode path. The owner approved shared hybrid commit and recovery repairs in #47. The AG-65 follow-up read revision was 9de092678c1e6e8af85661147d35045e0c08e0ed. The normal enabled plugin now inspects embedded and catalog signatures, modified and unsigned files, zone and original trace events. It persists the before/after evidence under the user's vault policy.

Windows 11 x64 build 26200 passed 8 host tests, 10 hybrid-storage tests, 6 encryption/backup tests, 5 language runtime tests and 5 lifecycle tests. The stale Core handle, four concurrent writers, reverse delivery of two real plugin results, long Chinese paths, protected data and stale cleanup selection all had explicit assertions. Production dependency trees for both targets are isolated. The actual Windows x64 plugin imports wintrust.dll, crypt32.dll and bcrypt.dll. [ERR-039](modules/core.md#err-039) · [ERR-040](modules/strata-trust.md#err-040) · [ERR-041](modules/core.md#err-041).

The 0875848 test merge failed a new segment-fixture assertion on both hosted platforms. An exact checkout on Windows 11 also caught a final authorization check denying completed results. The fixes preserve the private-file requirement and caller scope checks. [ERR-042](modules/core.md#err-042) · [ERR-043](modules/strata-trust.md#err-043) · [Candidate checks](https://github.com/zemeng5208/winstrata/pull/47/checks).

Candidate a638a217eab62125d54b2b492a2ee22fecc752a3 passed [258 Windows tests](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846372294) and [240 Linux tests](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846371864). A separate Windows 11 run exposed a cancellation race and an additional encrypted-cleanup scenario reproduced a key-rotation failure. After both corrections the local host suite passed 8/8 eight times and the protection suite passed 7/7. The final head, verified merge parents, run and counts are recorded in [PR #47](https://github.com/zemeng5208/winstrata/pull/47). [ERR-044](modules/strata-trust.md#err-044) · [ERR-045](modules/core.md#err-045).

During the exact 8886caa Windows 11 rerun, the test harness reused a timestamp-based directory name. Atomic directory allocation passed all 96 host cases in 12 consecutive eight-thread runs. [ERR-046](modules/strata-trust.md#err-046).

The candidate containing both product fixes, 8886caa81d44dc132e42c9bef551276ae55ce36a, passed [259 Windows Server 2022 tests](https://github.com/zemeng5208/winstrata/actions/runs/48746043324/job/149849772078) and [241 Ubuntu 24.04 tests](https://github.com/zemeng5208/winstrata/actions/runs/48746043324/job/149849772643), with zero ignored in both jobs. The following change addresses the parallel test fixture and its engineering record. [Latest candidate checks](https://github.com/zemeng5208/winstrata/pull/47/checks).

<a id="pr-033-sync"></a>

### Plan 033 integration after 059

The owner merged #48 at `c40e1bf5e8028dc5732184f5ffd501cdc05cda47` on 2026-12-11 at 23:03 UTC. The tree matched the tested head `87496a4`. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) passed 241 Ubuntu and 257 Windows Server 2022 tests with zero ignored. Local main passed 87 Core, 18 desktop and 12 Node tests. Both registers and the roadmap were reviewed. The first WebView2 timeout on the earlier candidate did not recur.

Integrated `1911c18` with that main after reading PLATFORM_ISOLATION at `87496a49268b2a408e77190d4364f83be08a4f8c` and the 033 additions at `1bb5c2db001b98a592c3947944404e8db2928f66`. Resolved the vault constructor and eight bilingual register conflicts. Debian 13 x64 reproduced [ERR-058](modules/core.md#err-058) and [ERR-059](modules/strata-trust.md#err-059). After both fixes, `cargo test --locked --offline -p winstrata-core -p winstrata-strata-trust -p winstrata-desktop --no-fail-fast` passed 92 Core, 6 trust host and 18 desktop tests. The policy and first-use Node suites passed 12 tests. [Current hosted results](https://github.com/zemeng5208/winstrata/pull/47/checks). Earlier Windows 11 results apply to their original revisions. [OI-065](OPEN_ITEMS.md#oi-065) stays open.

Both x64 targets passed `cargo check --locked --workspace --all-targets --offline --target <triple>` and the production dependency trees stayed separate. The full Debian run with `cargo test --locked --workspace --offline --no-fail-fast` passed 247 tests and failed the same five as local main with zero ignored. Landlock, device-backed volume and service visibility remain unavailable here. The 60 error IDs and 82 item and scenario IDs match in both languages.

On the `7284ac7` candidate, Windows Server 2022 passed 270 tests. [Ubuntu CI](https://github.com/zemeng5208/winstrata/actions/runs/48896436135) returned `WouldBlock` in the independent writer regression. [ERR-060](modules/core.md#err-060) records the repair. All 93 local Core tests and 30 repetitions of the four-writer test passed. The owner placed 060 before 033 on 2026-12-11. Keep #47 in draft through integration and repeat the platform checks on its next merge candidate.

<a id="pr-033-after-060"></a>

### Plan 033 after the 060 merge

On 2026-12-11 at 23:46 UTC the owner merged [#49](https://github.com/zemeng5208/winstrata/pull/49) as `552b3dc50c44422f643ae1b9f00000bc5eb6ef65`. The fetched parents are `c40e1bf` and `3fa9889`. Its tree matches the reviewed head. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48900621404) passed 253 Linux and 270 Windows Server 2022 tests with zero ignored, including lifecycle cleanup and the Windows missing-image test. [OI-007](OPEN_ITEMS.md#oi-007) and [OI-014](OPEN_ITEMS.md#oi-014) remain open.

Read PLATFORM_ISOLATION at `3fa9889602e6b4fb7ebf6f12945aded4c54849b2` and the draft additions at `7284ac719a8b862f0fa6441b67c975bfca6e7e69` before verification. Reviewed both registers and integrated main into `004f496` without conflicts in `c4221e9`. The tree matched the rehearsal. Kernel, services and gate files match main. The [earlier policy check](ERRORS.md#pr-047-policy-recheck) could not verify the old candidate.

On Debian 13 x64, `cargo dev doctor` passed. The workspace check and normal dependency trees passed for Linux x64 and Windows x64 MSVC. Strict Clippy for the trust plugin, kernel and service passed after the [UTF-16 adjustment](modules/strata-trust.md#after-060). The same locked full test command as above passed 260 with zero ignored and the same five local environment failures as 060. This includes 93 Core, 18 desktop, 34 kernel, eight service and six trust host passes. All 12 Node policy and first-use tests passed. See [#47 checks](https://github.com/zemeng5208/winstrata/pull/47/checks) for execution on the actual candidate. [OI-065](OPEN_ITEMS.md#oi-065) stays open.

<a id="pr-034"></a>

## Plan 034 · StrataDependency draft

2026-12-12 UTC. Development base `ad4a14f71ba50b1948fff625bbe8402568a84db7` includes owner-merged [#47](https://github.com/zemeng5208/winstrata/pull/47) and prerequisites 018, 021, 022 and 033. [Main CI](https://github.com/zemeng5208/winstrata/actions/runs/48902836468) passed 265 Linux and 285 Windows Server tests. The owner authorized the next draft. Merge order remains 033 → [061 #50](https://github.com/zemeng5208/winstrata/pull/50) → 034 → 035. Recheck actual main after 061. Read [AG-65](../standards/PLATFORM_ISOLATION.md) at `7ffd7d9370da83e6773dfa56b54712047d3cf564` and reviewed the roadmap, open items, errors, plugin and security contracts before implementation.

[PL-21 and REQ-07.03](../roadmap/REQUIREMENTS.md) use the [native plugin](../architecture/DEPENDENCY.md). Core checks existing grants, paths and file identity. The plugin observes loaded libraries, processes, configured services and drivers. It owns the graph and one comparison, with bounded in-memory replies. No third-party dependency, GUI control, installation, elevated operation or removal action was added. The [engineering record](modules/strata-dependency.md) includes per-launch measurements, ERR-080–084 and ERR-087–089. [OI-066](OPEN_ITEMS.md#oi-066) covers client and integration evidence. E2E-03 and E2E-09 remain open.

On Debian 13 x64 with Rust 1.100.0, the locked workspace built in debug and release. Both Linux GNU and Windows MSVC passed the package Clippy checks with `--all-targets --no-deps -- -D warnings`. Five dependency tests passed in both Linux profiles, plus six runtime lifecycle and six trust host tests in debug. After the inventory fix the full local locked suite passed 265 tests with five existing environment failures involving Landlock, a disk device and service or module inventory. No test was skipped or weakened to obtain a pass. Hosted evidence belongs on the draft.

Reread AG-65 at `2d45527424501046d77b59427dbe6da71e2ba9b4`. The [previous draft](https://github.com/zemeng5208/winstrata/actions/runs/48914432346) passed 271 Linux and 292 Server tests. Its preview with #50 at `4a449f2` passed 179 Linux cases, the MSVC check and both localized Chromium workflows. [ERR-087](modules/strata-dependency.md#err-087) fixes long-path pagination. Six dependency tests passed per Linux profile including a real 942-byte trace, all pages and reordered-path rejection. The local full run passed 267 cases with the same five environment failures. ERR-085 and ERR-086 belong to #50. Recheck the actual combined tree after the owner merges #50.

At handover, reviewed AG-65 at `2d45527424501046d77b59427dbe6da71e2ba9b4` for 034 and `5914428fec9d75fcb06fff69bd6d509efd24c44a` for 061, and rechecked both registers. The [preceding CI run](https://github.com/zemeng5208/winstrata/actions/runs/48918664638) passed 272 Linux and 293 Windows Server tests. Reproduced and fixed [unrelated revocation interrupting a query](modules/strata-dependency.md#err-088) and [an old page returning after file restoration](modules/strata-dependency.md#err-089). Seven dependency cases passed in each Linux profile. Six lifecycle cases, six trust cases, nine policy checks and both strict package checks passed. Local `cargo test --locked --offline --workspace --no-fail-fast` passed 268 with zero ignored and the same five environment failures. See the [individual launches](modules/strata-dependency.md).

A preview with #50 at `4a449f2` passed the MSVC all-target check, the Linux workspace build and 181 regression tests. Removing one portable program’s test library left the second program and its library intact. StrataTrust detected the executable replacement. Reopening the host kept trust history and discarded the temporary graph. Linux StrataTrace does not support file-event attribution. Chromium passed all 12 routes in both languages, three themes, window handoff, encrypted restart, automatic locking, cleanup confirmation and shutdown of four monitors. Client validation remains in [OI-066](OPEN_ITEMS.md#oi-066).

On draft `a2674e1`, [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48950782621/job/150557214877) passed 273 cases. The Windows Server dependency tests passed before the health suite hit [a temporary directory collision](modules/strata-health.md#err-090). The fix changes test directory allocation and cleanup only. Linux passed 32 cases with occupied paths and five more health cases on the integration preview. Runtime code, startup measurements, grants and assertions are unchanged. See [#51 checks](https://github.com/zemeng5208/winstrata/pull/51/checks) for the final platform results.
