# WinStrata incremental upgrade handover

[简体中文](../zh-CN/records/HANDOVER_075.md) · [Approved upgrade](../roadmap/UPGRADE.md) · [Progress](STATUS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md)

## Resume here

As of 2026-12-18 UTC, [#81](https://github.com/zemeng5208/winstrata/pull/81), [#82](https://github.com/zemeng5208/winstrata/pull/82) and [#83](https://github.com/zemeng5208/winstrata/pull/83) merged in order. Main `4f144e30e582c4f6370ce47e740407e50796967c` has the same tree and both parents as candidate `9a837dba`. [Measurements](STATUS.md#pr-077) cover all 25 plugins, paging, alternating writes and GUI checks. The first Windows Net opt-out test on main failed. A rerun at the same commit passed.

[078 / #85](https://github.com/zemeng5208/winstrata/pull/85) passed candidate and protected checks at `6cabe54c` and merged normally to `41cdf9980e04315899cd14a925e66b81a55714ad`. The actual candidate and main share the same tree and parents. Retests passed for [ERR-131](modules/core.md#err-131) and [ERR-137](modules/core.md#err-137). [Ten main supplements](STATUS.md#pr-078) passed. The main Windows suite exposed early pause replies in Process, then Services. Linux passed 372 tests.

[079 / #87](https://github.com/zemeng5208/winstrata/pull/87) merged at `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1`, matching candidate `a499916e` by tree and parents. [Main verification](STATUS.md#post-079) passed 410 Windows and 381 Linux tests, the aggregate and 19 additional jobs. Closed #86 with evidence and kept its label.

[080 / #88](https://github.com/zemeng5208/winstrata/pull/88) merged at `9ecc0d8e3fd94f9bf4a6f9b05d174dc70f852fea`. [Candidate and main](STATUS.md#post-080) passed 31 jobs each with the same tree and parents.

[081 / #89](https://github.com/zemeng5208/winstrata/pull/89) merged at `c5303f35396d41591f6df23fb831538c97755ec5`. [Candidate and main](STATUS.md#post-081) passed 31 jobs each. [082 / #91](https://github.com/zemeng5208/winstrata/pull/91) updated first-party licensing on main at `f95ee21ce9c15ea2271d1b6334798ca3e9b90b43`. Preserve third-party terms and earlier grants.

[083 / #92](https://github.com/zemeng5208/winstrata/pull/92) merged at `a10b3c06f26f09d29d2671c973bff853396495e1`. [Candidate 40/40, main 39/40](STATUS.md#post-083). Windows Telemetry missed the first frame after manual recovery under [ERR-160](modules/desktop.md#err-160).

[084 / #93](https://github.com/zemeng5208/winstrata/pull/93) merged normally at `b5f403ae28d902e50c3d3957c5dc0e4aace320c2`. Tree and parents matched. [Candidate and main passed 46 jobs each](STATUS.md#post-084), including the first frame after manual recovery. Keep tracking WebView2 startup.

[085 / #95](https://github.com/zemeng5208/winstrata/pull/95) merged normally at `2a6d7db4867ee12284a28c10ad65c674902ced7f`. [Candidate and main](STATUS.md#post-085) passed 54 checks each. An additional test reproduced [stale pages after reselection](modules/core.md#err-169) on main. Retain the [#94 naming record](ERRORS.md#err-167).

[086 / #96](https://github.com/zemeng5208/winstrata/pull/96) merged normally at `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3`. Verified both parents and the tree. [Candidate and main](STATUS.md#post-086) each passed 55/55, including [ERR-168](modules/desktop.md#err-168), [ERR-169](modules/core.md#err-169) and [ERR-170](modules/core.md#err-170).

[087 / #97](https://github.com/zemeng5208/winstrata/pull/97) merged normally at `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9`. [Candidate 62/62, main 60/62](STATUS.md#post-087). [ERR-175](modules/desktop.md#err-175) passed the rerun. [ERR-174](modules/desktop.md#err-174) blocked subsequent features.

[088 / #98](https://github.com/zemeng5208/winstrata/pull/98) merged normally at `120146bfcb934821e74bdeaa20b4aeefc18ab03c`. [Revised candidate and actual main](STATUS.md#post-088) each passed 62/62 including 36 successful window exits and cleanups in total. Retain the original unattributed graph failure and client checks.

[089 / #99](https://github.com/zemeng5208/winstrata/pull/99) merged normally at `046ade268ed0e20d9bcc750be54399de4e708449`. [Candidate and actual main](STATUS.md#post-089) matched both parents and tree and each passed 71/71 (Windows 436, Ubuntu 403, 18 window exits each).

[090 / #100](https://github.com/zemeng5208/winstrata/pull/100) merged normally at `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`. [Candidate and actual main](STATUS.md#post-090) matched both parents and tree (`c2677e2b`) and each passed 80/80 (Windows 441, Ubuntu 408, 18 window exits each; retain first-launch [ERR-147](modules/desktop.md#err-147) job `160150617575` alongside same-commit rerun `160154183687` 6/6 pass).

Continue [091](STATUS.md#pr-091) on `pr/091-shared-disk-view` ([#101](https://github.com/zemeng5208/winstrata/pull/101)). Reread AG-65 at `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`. Use GitHub-hosted runners for builds, tests and load. Preserve local changes, runtime folders and the existing stash. Keep isolated probes out of the product.

### Implementation checklist · 2026-12-25

Report each verified step as a share of its own checklist. Track acceptance separately in the [acceptance matrix](../roadmap/ACCEPTANCE.md) and [open items](OPEN_ITEMS.md).

- 077 completed 10/10 (100%) on its incremental checklist. 078 repaired the Net conflict on main.
- [078 and 079](STATUS.md#post-079) each completed 10/10 (100%), including corrected main shutdown regression.
- [080](STATUS.md#post-080) completed 10/10 (100%), including protected merge and main verification.
- [081](STATUS.md#post-081) completed 10/10 (100%), including protected merge and main verification.
- [083 and 084](STATUS.md#post-084) each completed 10/10 (100%). Main verified the [ERR-160](modules/desktop.md#err-160) fix.
- [085](STATUS.md#post-085) and [086](STATUS.md#post-086) each completed 10/10 (100%). The 086 main retest confirmed that reselection cannot revive old dependency pages.
- [087](STATUS.md#post-087) completed 10/10 (100%). Plan 088 repaired the exit regression and verified it on actual main.
- [088](STATUS.md#post-088) completed 10/10 (100%). Keep the original exit deadlines, directory protections, service coverage and all failures.
- [#98](https://github.com/zemeng5208/winstrata/pull/98) first candidate 60/62. Rechecked [ERR-176](modules/core.md#err-176) through [ERR-180](modules/desktop.md#err-180), including [ERR-179](modules/strata-services.md#err-179) service reads and [ERR-177](modules/strata-apps.md#err-177) fixture files. 089 preserves the shutdown, service and fixture repairs.
- [089](STATUS.md#post-089) completed 10/10 (100%), including candidate 71/71, protected merge to `046ade26` and main recheck 71/71.
- [090](STATUS.md#post-090) completed 10/10 (100%), including candidate 80/80, protected merge to `827a5b54` and main recheck 80/80 (preserving ERR-147 cold-launch timeout `160150617575` and same-commit rerun `160154183687` 6/6 pass).
- [091](STATUS.md#pr-091) completed 8/10 (80%). Shared Disk/Pulse/Storage preview, host-only `preview-v1`, read-only `storage_policy::preview`, ERR-183 and ERR-184 fixes, dual-platform `WinStrata CI` green, 23/23 UI tests and 8/8 identical hosted artifact hashes, 25-plugin 9-phase measurements (48→24→8 convergence, 208 evaluations / 576 deliveries / 0 disk writes) and bilingual records. Next run full 89/89 candidate validation on [#101](https://github.com/zemeng5208/winstrata/pull/101), complete owner/gate checks, merge and recheck main.
- U03 plans 072–077 merged. Sustained alternating writes, power loss, migration and Windows clients remain [open](OPEN_ITEMS.md). Continue U04 beyond the first two consumers across [eight source families](OPEN_ITEMS.md#oi-067).
- Four of eleven [upgrade packages](../roadmap/UPGRADE.md) have incremental changes on main (36.4%). They cover U01 self-monitoring, U02 write reductions, U03 history and U04 shared collection. Full acceptance is 0/11. Follow the dependencies for U04 shared collection, U05 saving policies and application profiles, U06 retention and recovery, U07 on-demand operation, U08 network views, U09 providers and plugins, U10 history playback and U11 regression and delivery.

### Resume procedure

1. Read the [project rules](../../AGENTS.md), [platform isolation standard](../standards/PLATFORM_ISOLATION.md), [upgrade](../roadmap/UPGRADE.md) and three registers above. Extend the existing implementation. Every official workflow needs an accessible navigation path, reuse of the official components, themes and layout, and tests of success, errors, recovery and reopening.
2. Plan 074 at `2a50999` fixed the Windows test directory collision. The [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49201271639) passed. Monitor [ERR-109](modules/strata-net.md#err-109). Live display remains the vault default. 077 lets users opt into encrypted saving per session. Leave existing plaintext files intact. Keep the guard on rollback or disable Pulse in protected workspaces.
3. Review [plan 075](../roadmap/PLAN.md#pr-075). Handover `a27106c` preceded implementation `65929cc`. A write copies the candidate index once. Queries still return up to 4,096 rows ordered by time, sequence and source. In the [local trial](STATUS.md#pr-075), selecting 64 rows reduced retained positions from 10,043 to 64. Query time rose from 71.876 to 76.770 ms. See the [Release comparison](#comparison-075).
4. Verify the exact candidate tree, parents, blockers, Linux, Windows, aggregate and merge-policy checks. Leave owner decisions in draft PRs. Keep test branches separate from production and use protected PR merges.
5. [#81](https://github.com/zemeng5208/winstrata/pull/81) at `129a5f16` timed out on Linux. See [ERR-110 through ERR-112](modules/core.md#err-110) for cause, correction and retest. Check [fresh Linux state, Overview clipping and probe](modules/desktop.md#err-113). [Sensor scans](../architecture/PULSE.md#sensor-cadence) drain at pause and never replay cached values. Use hosted runners for builds, concurrency tests, GUI and all-25 comparisons. Preserve local runtime data.

## Existing work and measurement scope

| Plans | Evidence |
|---|---|
| 066–068 | [GUI rule](../../AGENTS.md#ui-completion), [incremental roadmap](../roadmap/UPGRADE.md) and [Settings self-monitoring](STATUS.md#pr-068) |
| 069–071 | Process checkpoints, startup inventory and service summaries. [Same-runner Windows trial](https://github.com/zemeng5208/winstrata/actions/runs/49161617692) measured idle logical writes of 97.797 → 3.432 MB per minute, mean CPU of 0.434 → 0.357 cores and summed RSS of 364.279 → 353.257 MB |
| 072–073 | Sample at 200 ms, batch up to eight frames and check a two-second deadline in the loop. Reuse append state without retaining directory handles. The collector acknowledges pause. [Early comparison](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) predates the handle and pause corrections |
| 074 | [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) covered both languages, three themes, five widths, release and no new plaintext history. [Revised comparison](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) separately exercises background costs and tail delivery |

The Windows Server 2022 Release background trials had no GUI. All 25 plugins reported running each second, 22 in separate plugin processes and three inside the host. Some on-demand tasks stayed idle. Each sampling window lasted 60 seconds. Shared pages can count repeatedly in RSS. Process logical writes and VM writes cannot establish SSD wear.

The [revised paired trial](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) swapped only Pulse, using the batching version from 072 as the baseline. The table averages two idle windows per build in old, new, new, old order. Compare only within one runner.

| Per 60-second window | 072 baseline | Revised |
|---|---:|---:|
| Mean CPU, host and process tree (logical cores) | 0.465 | 0.440 |
| Mean summed RSS (MB) | 356.25 | 352.54 |
| Process logical writes (MB) | 2.820 | 2.313 |
| Whole VM writes including unrelated activity (MB) | 9.657 | 20.305 |
| Pulse logical reads (MB) | 0.982 | 0 |
| Pulse logical writes (MB) | 1.290 | 1.273 |

All four rounds disabled Pulse with pending readings. Reopening matched timestamps and values for all 27,657 measured points, including 13,713 on the revised build. Disabling the revised Pulse took 39.354 and 38.550 ms.

<a id="comparison-075"></a>

## Plan 075 on the merged tree

[Same-host comparison](https://github.com/zemeng5208/winstrata/actions/runs/49263059905/job/151561669713) · [Release test and counters](https://github.com/zemeng5208/winstrata/tree/9e25eb18f8412e50c4da45c9707c7562d3776976/.github/scripts). Windows Server 2022 10.0.20348, EPYC 7763, 4 logical CPUs, 17,174.36 MB of memory and Microsoft Virtual Disk. Ran 074, 075, 075, 074 with a fresh workspace per round, 5 s warmup per phase and 60 s of measurements. Checked 25/25 running each second. Totals cover the host, 22 plugin processes and 22 console hosts. Trace, Registry and Env ran in the host. No GUI. Some on-demand operations remained idle.

| Mean per window | CPU cores | RSS MB | Private commit MB | Process read / write MB | VM disk read / write MB | Data growth MB |
|---|---:|---:|---:|---:|---:|---:|
| Idle 074 | 0.459 | 355.41 | 178.13 | 150.525 / 2.276 | 0.053 / 7.719 | 1.252 |
| Idle 075 | 0.445 | 355.07 | 178.33 | 150.142 / 2.264 | 1.577 / 11.668 | 1.248 |
| History 074 | 0.539 | 359.91 | 181.77 | 188.412 / 2.170 | 0.002 / 8.639 | 1.157 |
| History 075 | 0.537 | 360.43 | 182.98 | 186.901 / 2.618 | 0.049 / 9.167 | 1.170 |

Each history round used 10,043 events with descending timestamps, 300 queries returning the first 64 rows and 20 appends. Mean query time fell from 7.274 to 6.768 ms. Append time rose from 81.033 to 82.258 ms, with p95s of 136.525, 161.065, 175.683 and 169.113 ms in run order. Reopening took 112.133 and 94.798 ms on average respectively. Verified the ordered 4,096 rows and all appends on reopening. The four stop tests checked every time, value and peak across 27,217 Pulse points, including 13,548 on 075. The two Pulse stops on 075 took 39.853 and 55.616 ms.

The process plugin accounts for 0.446 MB of the 0.448 MB increase in logical writes during history activity. Observed 2, 4, 2 and 2 tree replacements. Pulse wrote about 1.22 MB each time. MB means 10⁶ bytes. RSS can double count shared pages. Process counters include pipes. VM counters include system activity and delayed writes. Physical NAND writes and wear are unknown. Keep this short all-on run separate from the regular background and Windows client targets. [Linux eligibility](modules/core.md#err-117) and [Windows asset checks](modules/desktop.md#err-116) have separate records.

## Remaining work and boundaries

- The first main run hit a [short-batch assertion](modules/core.md#err-110) and a [protected start timeout](modules/core.md#err-111) on Linux. The [same commit passed on rerun](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2). Plan 075 verifies recovery against committed metrics and preserves the timeout.

- Check [ERR-104](modules/desktop.md#err-104) through [ERR-108](modules/core.md#err-108) for Windows control files, protection, pause confirmation and shutdown. Forced termination can still lose the pending tail.
- [Saved history](../architecture/FRONTEND.md#saved-history) in 076 pages objects, events and gaps with linked evidence. Recheck [ERR-118](ERRORS.md#err-118) through [ERR-122](ERRORS.md#err-122) and [E2E-09](OPEN_ITEMS.md#e2e-09). Continue encrypted Pulse archival within the existing vault boundary, preserve earlier plaintext, and check forced exits, mixed writers and long client runs.
- Apply the [acceptance matrix](../roadmap/UPGRADE.md#delivery) to U01/U02 on-demand coverage, clients, long runs, shutdown cost and device counters. Follow the approved U04–U11 order, keeping live 2D network topology separate from the 3D history view.
- Local measurement code lives on `bench/u03-writer-probe` and `bench/u03-history-probe`. Windows sampling uses `bench/u03-session` and WebView2 uses `bench/u03-vault-webview`. Use these only for reproduction. Exclude probes, raw logs, keys and build caches from releases.
