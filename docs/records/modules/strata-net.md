# StrataNet Error Register

[简体中文](../../zh-CN/records/modules/strata-net.md) · [Global errors](../ERRORS.md) · [Open items](../OPEN_ITEMS.md) · [Network plugin](../../architecture/NET.md)

`plugins/strata-net` (`strata.net`) tracks [OI-017](../OPEN_ITEMS.md#oi-017), [OI-025](../OPEN_ITEMS.md#oi-025), [OI-034](../OPEN_ITEMS.md#oi-034), [OI-051](../OPEN_ITEMS.md#oi-051), and [E2E-04](../OPEN_ITEMS.md#e2e-04) for open design/environment items, and [OI-007](../OPEN_ITEMS.md#oi-007) for signed kernel driver prerequisites.

<a id="err-030"></a>

## ERR-030

- Error ID: ERR-030
- Discovery time: 2026-11-29T12:59:12Z
- Related PR: GitHub PR #42, plan 031, branch `pr/031-strata-net`, head `1ec5ac1eebe692133224a3a4f6cc405c182a3012`
- Environment: GitHub Actions `ubuntu-latest` (`Linux workspace checks`, [job 141352900229](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900229)) and `windows-2022` (`Windows workspace checks`, [job 141352900147](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900147)) in run `46264995800`
- Reproduction method: `cargo test --locked --workspace` compiles `winstrata-strata-net` into `target/debug` beside `winstrata-runtime` and runs `winstrata-runtime --test lifecycle` (`official_plugins_stay_absent_until_their_own_plans` at `runtimes/tests/lifecycle.rs:167`)
- Evidence: Both CI jobs passed `winstrata-core`, `winstrata-desktop`, `winstrata-kernel`, `winstrata-protocols`, and `languages_windows.rs`, then failed at `runtimes/tests/lifecycle.rs:167:5` because `official_plugins_stay_absent_until_their_own_plans` checked `report.phase == "implementation_absent"` for builtin IDs not yet listed in its `collector_present(...)` list (`strata.net` was present beside `winstrata-runtime` and correctly reported `phase = "disabled"` and `availability = "ready"`).
- Root cause: `runtimes/tests/lifecycle.rs` maintained an explicit whitelist of seeded out-of-process collector binaries (`winstrata-strata-process` through `winstrata-strata-storage`) and did not yet include `winstrata-strata-net` (`strata.net`).
- Impact: `Linux workspace checks`, `Windows workspace checks`, and `Workspace checks` failed on head `1ec5ac1eebe692133224a3a4f6cc405c182a3012`.
- Fix plan: Add `net_seeded = collector_present("winstrata-strata-net")`, handle `strata.net` in the `builtins.iter().all(...)` predicate (`!report.enabled && report.phase == "disabled" && report.availability == "ready"`), and verify `builtin_retained` when seeded / `implementation_absent` when absent in `runtimes/tests/lifecycle.rs`.
- Retest result: On head `fc75e7e80abd5602e222fc4a7738536ccd759b3b` (run `46265775559`), `Linux workspace checks` succeeded at `2026-11-29T13:08:28Z` ([job 141355286531](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286531)), `Windows workspace checks` on `windows-2022` succeeded at `2026-11-29T13:09:38Z` ([job 141355286845](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286845)), and `Workspace checks` succeeded at `2026-11-29T13:09:44Z` ([job 141355913792](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355913792)); local Windows 11 (`10.0.26200`) `winstrata-runtime --test lifecycle` passed `5/5` and all 11 non-admin plugin crates passed.
- Current state: resolved on branch `pr/031-strata-net` (verified on head `fc75e7e80abd5602e222fc4a7738536ccd759b3b`)

<a id="err-109"></a>

## ERR-109

- Found 2026-12-14 02:54 UTC on plan 074 in [#80, first attempt](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151359174031), Windows Server 2022, `2a50999`.
- During `cargo test --locked --workspace`, the network integration test expected an error and received a successful response at `plugins/strata-net/tests/net.rs:535`. Windows CI failed and held the merge.
- Cause unknown. This change left the plugin and its tests untouched. The [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151360600902) passed with the original assertion. On recurrence, capture the environment and timing, reproduce separately and check the expected behavior before deciding on a fix.
- [Current state](../ERRORS.md#err-109) · Not reproduced on rerun. Continue tracking.
