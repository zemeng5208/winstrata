# WinStrata incremental upgrade handover

[简体中文](../zh-CN/records/HANDOVER_075.md) · [Approved upgrade](../roadmap/UPGRADE.md) · [Progress](STATUS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md)

## Resume here

At this checkpoint on 2026-12-14 UTC, verified main is [#79](https://github.com/zemeng5208/winstrata/pull/79) at `df8fbf55bbdff34037a9cbd8f7604922086c1e7c`. [Main checks](https://github.com/zemeng5208/winstrata/actions/runs/49200710343) passed. Check the current remote main, PR heads and checks for subsequent changes. Plan numbers differ from GitHub PR numbers.

1. Read the [project rules](../../AGENTS.md), [platform isolation standard](../standards/PLATFORM_ISOLATION.md), [upgrade](../roadmap/UPGRADE.md) and three registers above. Extend the existing implementation. Every official workflow needs an accessible navigation path, reuse of the official components, themes and layout, and tests of success, errors, recovery and reopening.
2. Check [#80](https://github.com/zemeng5208/winstrata/pull/80), `pr/074-pulse-protection`. Head `2a50999` at handover fixes the Windows test directory collision. Check the [rerun](https://github.com/zemeng5208/winstrata/actions/runs/49201271639) and post-merge workflow. With a vault, Pulse offers live readings only. Leave existing private files intact. Keep the protection guard on rollback or disable Pulse in protected workspaces.
3. Continue with `pr/075-bounded-history` on top of 074. This handover precedes the implementation commit. Writes use one candidate index copy. Cross-source queries keep the requested locations in a standard-library heap and return time, sequence and source order. A single query remains capped at 4,096 rows. Check reopening, ties, time ranges, empty results and late validation failure.
4. Verify the exact candidate tree, parents, blockers, Linux, Windows, aggregate and merge-policy checks. Leave owner decisions in draft PRs. Keep test branches separate from production and use protected PR merges.

## Existing work and measurement scope

| Plans | Evidence |
|---|---|
| 066–068 | [GUI rule](../../AGENTS.md#ui-completion), [incremental roadmap](../roadmap/UPGRADE.md) and [Settings self-monitoring](STATUS.md#pr-068) |
| 069–071 | Process checkpoints, startup inventory and service summaries. [Same-runner Windows trial](https://github.com/zemeng5208/winstrata/actions/runs/49161617692) measured idle logical writes of 97.797 → 3.432 MB per minute, mean CPU of 0.434 → 0.357 cores and summed RSS of 364.279 → 353.257 MB |
| 072–073 | Sample at 200 ms, batch up to eight frames and check a two-second deadline in the loop. Reuse append state without retaining directory handles. The collector acknowledges pause. [Early comparison](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) predates the handle and pause corrections |
| 074 | [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) covered both languages, three themes, five widths, release and no new plaintext history. [Revised comparison](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) separately exercises background costs and tail delivery |

The Windows Server 2022 Release background trials had no GUI. All 25 plugins reported running each second, 22 in separate plugin processes and three inside the host. Some on-demand tasks stayed idle. Windows lasted 60 seconds. Shared pages can count repeatedly in RSS. Process logical writes and VM writes cannot establish SSD wear.

## Remaining work and boundaries

- Check [ERR-104](modules/desktop.md#err-104) through [ERR-108](modules/core.md#err-108) for Windows control files, protection, pause confirmation and shutdown. Forced termination can still lose the pending tail.
- U03 still needs search beyond the first 4,096 records, pagination, large histories, replay with other writers, encrypted archival and preservation of existing files. Bounded selection alone does not deliver pagination.
- Apply the [acceptance matrix](../roadmap/UPGRADE.md#delivery) to U01/U02 on-demand coverage, clients, long runs, shutdown cost and device counters. Follow the approved U04–U11 order, keeping live 2D network topology separate from the 3D history view.
- Local measurement code lives on `bench/u03-writer-probe` and `bench/u03-history-probe`. Windows sampling uses `bench/u03-session` and WebView2 uses `bench/u03-vault-webview`. Use these only for reproduction. Exclude probes, raw logs, keys and build caches from releases.
