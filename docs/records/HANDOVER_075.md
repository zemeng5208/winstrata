# WinStrata incremental upgrade handover

[简体中文](../zh-CN/records/HANDOVER_075.md) · [Approved upgrade](../roadmap/UPGRADE.md) · [Progress](STATUS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md)

## Resume here

On 2026-12-14 UTC, [#80](https://github.com/zemeng5208/winstrata/pull/80) merged at `01703800f80fd4ded99fec20d083cc61434099a9` and [main checks](https://github.com/zemeng5208/winstrata/actions/runs/49251562506) passed on rerun. Check the remote main branch and later PR heads and checks when resuming. Plan numbers differ from GitHub PR numbers.

1. Read the [project rules](../../AGENTS.md), [platform isolation standard](../standards/PLATFORM_ISOLATION.md), [upgrade](../roadmap/UPGRADE.md) and three registers above. Extend the existing implementation. Every official workflow needs an accessible navigation path, reuse of the official components, themes and layout, and tests of success, errors, recovery and reopening.
2. Plan 074 at `2a50999` fixed the Windows test directory collision. The [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49201271639) passed. Monitor [ERR-109](modules/strata-net.md#err-109). With a vault, Pulse offers live readings only. Leave existing plaintext files intact. Keep the guard on rollback or disable Pulse in protected workspaces.
3. Verify the final state of [plan 075](../roadmap/PLAN.md#pr-075). Handover `a27106c` preceded implementation `65929cc`. A write copies the candidate index once. Queries still return up to 4,096 rows ordered by time, sequence and source. In the [local trial](STATUS.md#pr-075), selecting 64 rows reduced retained positions from 10,043 to 64. Query time rose from 71.876 to 76.770 ms. Verify release latency.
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

## Remaining work and boundaries

- The first main run hit a [short-batch assertion](modules/core.md#err-110) and a [protected start timeout](modules/core.md#err-111) on Linux. The [same commit passed on rerun](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2). Plan 075 verifies recovery against committed metrics and preserves the timeout.

- Check [ERR-104](modules/desktop.md#err-104) through [ERR-108](modules/core.md#err-108) for Windows control files, protection, pause confirmation and shutdown. Forced termination can still lose the pending tail.
- U03 still needs search beyond the first 4,096 records, pagination, large histories, replay with other writers, encrypted archival and preservation of existing files. Bounded selection alone does not deliver pagination.
- Apply the [acceptance matrix](../roadmap/UPGRADE.md#delivery) to U01/U02 on-demand coverage, clients, long runs, shutdown cost and device counters. Follow the approved U04–U11 order, keeping live 2D network topology separate from the 3D history view.
- Local measurement code lives on `bench/u03-writer-probe` and `bench/u03-history-probe`. Windows sampling uses `bench/u03-session` and WebView2 uses `bench/u03-vault-webview`. Use these only for reproduction. Exclude probes, raw logs, keys and build caches from releases.
