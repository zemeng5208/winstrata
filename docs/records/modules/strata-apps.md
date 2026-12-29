# StrataApps module error register

[简体中文](../../zh-CN/records/modules/strata-apps.md) · [Global errors](../ERRORS.md) · [Open items](../OPEN_ITEMS.md) · [StrataApps](../../architecture/APPS.md)

This register tracks errors specific to `plugins/strata-apps` and `core/src/plugins/apps.rs` under [AG-63](../../../AGENTS.md#ag-63).

No confirmed unresolved errors are recorded for Plan 035 (`strata.apps`). Local Windows 11 x64 integration tests (`4/4` in `plugins/strata-apps/tests/host.rs`) passed covering reconstructed baseline, real executable install/run/update/uninstall, read-only remnant evidence, manual sessions with anti-timing-overlap attribution, hard-link & sparse-file logical vs actual disk usage, shared ownership, and host vault/scope/pause/revocation boundaries. Remaining Windows 10, elevated installer matrix, and full E2E-03/E2E-09 flows stay tracked in [OPEN_ITEMS.md](../OPEN_ITEMS.md).

<a id="err-151"></a>

## ERR-151

- 2026-12-17 00:12:28 UTC · [Plan 080](../STATUS.md#pr-080) · [Error index](../ERRORS.md#err-151) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49938797377/job/153921109024).
- Select a program directory under the current account's home. Enable process observation and both Process and Apps. Start four instances there and a namesake elsewhere. The shared view returned zero rows instead of four. The [Windows control](https://github.com/zemeng5208/winstrata/actions/runs/49938797377/job/153921108482) passed.
- Native Linux children start with a cleared environment. Without `HOME`, the private directory check excluded even the authorized account's home. The original temporary directory fixture missed that boundary. Keep the environment cleared. Use the [standard library](https://doc.rust-lang.org/std/env/fn.home_dir.html) only when the variable is missing and real and effective user IDs match. Require an absolute home and compare path components case-sensitively. Keep unknown and other private homes excluded.
- Fix `13064ea9` added a child with no environment, a case variant and a different account. The [original GUI flow](https://github.com/zemeng5208/winstrata/actions/runs/49940013398/job/153925301805) and [encrypted retest](https://github.com/zemeng5208/winstrata/actions/runs/50203060128) passed. Fixed and retested. [Final 080 candidate and main](../STATUS.md#post-080) passed.

<a id="err-152"></a>

## ERR-152

- 2026-12-18 01:17:15 UTC · [Plan 080](../STATUS.md#pr-080) · [Error index](../ERRORS.md#err-152) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/50199606649/job/154817304948) and [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50199606649/job/154817304464).
- At `ce3d6abd`, disable dashboard refresh and show four processes in a protected workspace. Clearing on the 8 s automatic lock and recovery after unlocking passed. Stop only the verified Apps child of the test workspace. After 2.35 s the host still reported its old PID as running and the page still showed four stale rows.
- The host trusted the live map without checking child exit. At `8a03dabc` reuse the process handle for a nonblocking check at state reads and shared delivery boundaries. Detach the exited instance, join the worker, release subscriptions and audit the fault. Preserve the user's choice. Withhold stale views if verification fails. Do not start a replacement.
- [Four retests](https://github.com/zemeng5208/winstrata/actions/runs/50203060128) covered exiting Apps or Process on either platform. Each cleared the table within the original bound and preserved the other PID. Follow the on-screen directions to turn the faulted plugin off and on in Plugins. Four rows returned before global stop. Fixed and retested. [Final 080 candidate and main](../STATUS.md#post-080) passed.

<a id="err-153"></a>

## ERR-153

- 2026-12-18 02:33 UTC · [080](../STATUS.md#pr-080) · [Index](../ERRORS.md#err-153) · Windows self-review.
- At `9a4e0719` trace `running_image` to Windows `file_metrics`. The existing inventory falls back to logical length on failure and the [compressed-size query](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getcompressedfilesizew) can also return file length for ordinary files. Labeling either as allocation could mislead users.
- At `679fb9ee` the view reads [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info) from the same read-only handle and distinguishes length, allocation and unknown. [Native checks](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854637046) and the [Windows GUI](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636885) passed. A real executable measured 139 KiB long with 140 KiB allocated. Existing inventory and write counters are unchanged. Reviewed the unavailable path. A real volume lacking support remains under [OI-067](../OPEN_ITEMS.md#oi-067).

<a id="err-177"></a>

## ERR-177

- 2026-12-24 12:26:23 UTC · [Register](../ERRORS.md#err-177) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51584003159/job/159432766672) · `987f0a71`.
- Ran `cargo test --locked -p winstrata-strata-apps --test host shared_activity -- --nocapture` with three parallel tests. In `shared_activity_projects_one_fresh_sample_and_discards_revoked_access` the real program could not start at `host.rs:129`. OS error 26 preceded the access and sampling assertions. Both other tests passed.
- ETXTBSY from [execve(2)](https://man7.org/linux/man-pages/man2/execve.2.html) indicates an executable open for writing. The original log identifies neither the specific path nor the writer. Inspect fixture creation and copying. Reproduce the conflict on hosted Linux and check distinct files, real PIDs, out-of-scope exclusion and revocation. Preserve parallelism, deadlines and assertions. Merge blocked.
- Reviewed other tests that copy and execute programs. Apps and Security both use `sample_app.rs`. Move the existing compiler helper to `tests/support/program_pair.rs`. On Linux, build each same-named fixture with a separate rustc process and wait for its completion. Assert matching names and distinct device/inode pairs. Keep copying on Windows. Test setup only. No new wait, retry or external dependency. The original writer remains unknown.
- [Cross-platform check](https://github.com/zemeng5208/winstrata/actions/runs/51585670915) `baab09f3`. On each of three Ubuntu hosts, a writable copy gave OS error 26 and returned the real PID after closing the writer. Ten rounds per host covered the original three concurrent tests and Security filtering. Passed 120/120. The complete host suites then passed 7 Apps and 4 Security cases per machine on three Ubuntu hosts and one Windows host, 44/44. Retain the initial failure and verify candidate and main.
- 2026-12-25 UTC · [088 candidate and main](../STATUS.md#post-088) · Real same-name files, process projection and Security scope checks passed on both targets.

<a id="err-186"></a>

## ERR-186

- [Register](../ERRORS.md#err-186) · 091 / #101 · `main` · 2026-12-26 04:03:28 UTC · `a35be39a` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160439475993).
- In `sharing_windows`, the three focused shared_activity cases and 21 desktop activation tests passed. The subsequent package run failed in `shared_activity_joins_the_existing_process_worker_without_starting_another` at host.rs line 728. The first read after enabling Process returned `unavailable`. Seven other host cases passed.
- Root cause unknown. Check the same job and the Process and Apps transfer path on hosted Windows. Keep the failure visible and the next merge pending until the regression is addressed.
- 2026-12-26 04:13 UTC · [Windows baseline](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884341) · `7d89d00f` · Reproduced the same assertion. The strict reader returned `RecvTimeoutError::Timeout` after 2012.481 ms. Concurrent first capture through save took 1455.335 and 1466.251 ms. Subsequent enumeration took about 285 ms. Worker wakeup and delivery order remain under investigation with the original two-second budget.
- The same-commit rerun [160444565249](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160444565249) passed. The initial failure stands. Unlike module reads, a strict request did not wake the worker. After the first save it still waited 200 ms from completion. The second save completed about 32 ms after the reader expired. Separate wakeup from eligibility to join an active scan. Only modules may join. Apps still attaches before enumeration. Comparison [160444884076](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884076) passed four package rounds on a different machine, with 129 strict waits and a maximum of 1008.418 ms. No speedup is inferred across machines. Full regression pending.
- 2026-12-26 04:43:04 UTC · [160454396637](https://github.com/zemeng5208/winstrata/actions/runs/51897941208/job/160454396637) · On Windows machine 3 the first read after provider restart (host.rs:752) again returned unavailable. The other two machines passed four rounds each. Retain notification, remove repeat tree conversions, buffer same-batch event writes and flush before publication. Retesting. Individual file timings on that machine are unknown.
- 2026-12-26 07:44:00 UTC · [views_windows 160514186264](https://github.com/zemeng5208/winstrata/actions/runs/51916702782/job/160514186264) ([views_linux 160514186478](https://github.com/zemeng5208/winstrata/actions/runs/51916702782/job/160514186478) passed) · The same `host.rs:752` strict read returned `unavailable` again during parallel Windows package runs. In regular mode, `ProcessTracker::observe` still cloned full process/module sets twice on the cold sample, `append_events` double-validated and allocated a String per event, `tree_json` still built a full `serde_json::Value` DOM, and live reader delivery waited behind `checkpoint.save`. Eliminate duplicate process/module clones in `core/src/process.rs`, stream events directly through a 64 KiB `BufWriter`, write byte-identical compact `tree.json` without a `Value` DOM, and deliver the published sample to a waiting reader before `checkpoint.save` (preserving all event flushes, pause checkpoints, 2 s wait and 3 s deadlines). Add exact byte-equivalence unit test `tree_json_matches_serde_json_with_escaped_fields_and_relations`.
- 2026-12-26 08:38:19 UTC · [51922376031](https://github.com/zemeng5208/winstrata/actions/runs/51922376031) passed 5/5: `views_linux` (`160532455747`, 297/297), `views_windows` (`160532456149`, 324/324) and three Windows stress hosts (`160532456066`, `160532455983`, `160532456157`, 4 rounds each of `shared_activity`, `strata-process` + `strata-apps` plus 24-case `plugin_activation`, 324/324). Full PR #102 candidate and main verification pending.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The first-read timeout passed after the wakeup and checkpoint changes. File timings on the original failing machine remain unknown.

<a id="err-247"></a>

## ERR-247

- [Register](../ERRORS.md#err-247) · 097 · PR #107 (`82a940f4`) · 2026-12-29 08:19:03 UTC · [52479035641 attempt 1 / job 162348747708](https://github.com/zemeng5208/winstrata/actions/runs/52479035641/job/162348747708)
- `module-privacy-windows (apps)` on `codex/u04-program-view-candidate` (`e914627c`) passed automatic lock clearing at `08:18:49.701Z` and unlock restoration through Settings and Service at `08:18:54.344Z`. At `08:19:03.411Z` (`9.067 s` after unlock, past the fixture's `8 s` idle auto-lock), `EXITED` reported `[ ['strata.process', 'stopped', false], ['strata.dependency', 'stopped', false], ['strata.apps', 'faulted', false] ] 0`, failing `u01-gui.mjs:240:33` with `AssertionError: Expected values to be strictly equal: null !== 5344`.
- The first failing VM did not log the vault lock state during the second check, so the cause of the delay on that host remains **unknown**. The `stopped,stopped,faulted` fingerprint at `9.067 s` matches the `8 s` auto-lock behavior measured across four hosts below. Keep the original timeouts and isolation assertions intact.
- Same-commit rerun [52479035641 attempt 2 / job 162356366423](https://github.com/zemeng5208/winstrata/actions/runs/52479035641/job/162356366423) (`08:26:32Z–08:29:25Z`) passed (`9/9` jobs). Four-host relock control [52480884121](https://github.com/zemeng5208/winstrata/actions/runs/52480884121) (`codex/u04-097-apps-lock-timing` @ `f15966a5`, 4/4 PASS) observed unlocked isolation at `2,732 / 2,751 / 2,793 / 2,775 ms` (`running,running,faulted`), locked relock at `9,043 / 9,051 / 9,101 / 9,082 ms` (`stopped,stopped,faulted`), and post-second-unlock isolation at `2,709 / 2,714 / 2,760 / 2,738 ms`. The first failure remains retained on record.
