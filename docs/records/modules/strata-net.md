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

<a id="err-219"></a>

## ERR-219

- [Register](../ERRORS.md#err-219) · U04 · PL-02 · 2026-12-27 14:33 UTC · [L191-L218](https://github.com/zemeng5208/winstrata/blob/abeee47503477988401cbea805eae9d610def9e4/plugins/strata-net/src/lib.rs#L191-L218)
- Code review of 095 on Windows and Linux. Open a Net state directory containing incomplete JSON or a file that cannot be read. NetEngine::open treated both as new and immediately wrote defaults. The previous writer truncated the destination before the replacement had succeeded. This could reset aggregate totals or leave an incomplete file. No loss on an owner device was observed.
- Preserve bad input, distinguish absence, bound and validate the read, and publish through a private file in the same directory. Confirm failed publication leaves old bytes intact, then verify normal restart and recovery on hosted runners.
- [Hosted retest](https://github.com/zemeng5208/winstrata/actions/runs/52129282588) passed 50 Windows and 47 Linux checks including malformed, linked and conflicting files. No automatic retry or overwrite after a conflict. Candidate and main remain separate.

<a id="err-220"></a>

## ERR-220

- [Register](../ERRORS.md#err-220) · U04 · PL-02 · OI-025 · 2026-12-27 14:38 UTC · [L435-L459](https://github.com/zemeng5208/winstrata/blob/abeee47503477988401cbea805eae9d610def9e4/plugins/strata-net/src/lib.rs#L435-L459)
- Code review on 095. On a fresh Net engine the first topology request could pass caller text to run_observation. A policy string and out-of-range cap could then enter the aggregate file. This violated the allowed-field contract. No untagged payload persistence is authorized.
- Use trusted host policy for the initial observation, exclude topology arguments from persisted state and validate modes and caps. Verify with an isolated sentinel, an unchanged policy and inspection of every test file.
- [Topology and counter retest](https://github.com/zemeng5208/winstrata/actions/runs/52129282588) passed on both platforms, including the initial topology call, unchanged policy and shutdown flush. The output is limited to versioned totals and validated settings.

<a id="err-223"></a>

## ERR-223

- [Register](../ERRORS.md#err-223) · 096 · 2026-12-27 15:11 UTC · [52128648914](https://github.com/zemeng5208/winstrata/actions/runs/52128648914)
- Review of core/src/plugins/net.rs and plugins/strata-net/src/lib.rs at abeee475. With only a nonmatching interface selected, direct requests could pass an empty interfaces array or a caller-selected scope. The plugin also built topology from a broader adapter snapshot and could reuse the last page after a scope change. The desktop query path already filters arbitrary payloads. No evidence of user data leaving the machine.
- The host owns the interface scope. Reject outside selections, invalidate cached views on a scope change and restrict interfaces, routes, neighbors and DNS before building topology. Check both platforms with an absent interface and a running source. Keep untagged details in memory only. Retest in progress.
- [Live scope retest](https://github.com/zemeng5208/winstrata/actions/runs/52129282588) passed on Windows and Linux including an unavailable adapter, host-selected scope and untagged traffic. Recheck real routing and lock revocation in the full candidate and main suites.

<a id="err-224"></a>

## ERR-224

- [Register](../ERRORS.md#err-224) · 096 · 2026-12-27 15:19 UTC · [52126708200](https://github.com/zemeng5208/winstrata/actions/runs/52126708200)
- GitHub Windows 2022 production GUI and all 25 plugins for 660 s. The Net process made two periodic saves totaling 618 B. No final write or joined marker was seen after closing the window. PluginHost::drop asked four samplers to stop and killed the others via Live::finish. The pilot moved counts into memory, so the last batch could be lost even on a normal exit. This pilot is outside the product baseline.
- Use the existing bounded stop exchange for Net as well. Compare exact counter values on both sides of a pause, a stop, a plugin reload and a window close, including a live 25-plugin run. Keep the existing exit limits. Awaiting verification.
- [Isolated lifecycle tests](https://github.com/zemeng5208/winstrata/actions/runs/52129282588) passed on both hosts. [Full-window retest](https://github.com/zemeng5208/winstrata/actions/runs/52196304994) with 25 plugins and 660.047 s of active polling saw 302 observations already stored, 332 in memory, 332 on disk after close, and `joined`. A stale PID was rejected. Check candidate and main independently.

<a id="err-231"></a>

## ERR-231

- [Register](../ERRORS.md#err-231) · 096 · 2026-12-28 01:07 UTC · [52200209609](https://github.com/zemeng5208/winstrata/actions/runs/52200209609)
- Review of the 096 branch before merge found a window between checking the old bytes and publishing the new file. Two valid Net processes using the same directory could both pass that check and publish conflicting totals. No loss was observed on a user device.
- Hold one exclusive file lock per runtime and workspace, with private file checks. The reusable zero-byte lock carries no observations. The real reload and competing-writer checks passed on Windows (51) and Linux (48) with another workspace active. Repeat on the candidate and main.
