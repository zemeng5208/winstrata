# StrataDependency engineering record

[简体中文](../../zh-CN/records/modules/strata-dependency.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/DEPENDENCY.md) · [OI-066](../OPEN_ITEMS.md#oi-066)

Run `cargo test --locked -p winstrata-strata-dependency` with the repository toolchain. In two private directories the test compiles, starts and waits for two separate programs linked to private copies of a library with the same name. Verify PIDs, start times, separate local files, common runtime use, complete pagination and redacted paths. After both exit remove one test library. The old association must distinguish the missing file from the untouched one. Other tests cover authorization, lock, pause, revocation and replacement.

## Linux release measurements

Eight starts per program, Debian x64. Compare main `ad4a14f` with 16 available plugins to draft 034 with 17. All are disabled during desktop tests. Column pairs show the desktop peak RSS through the first state and CPU across the whole launch, including 20 refreshes. Each launch wrote one startup record, each refresh interval wrote zero bytes and the desktop had no child at the first workspace state. This excludes an external browser. After first launch median desktop peak rose 84 KiB and median refresh time rose from 0.82 to 0.93 ms.

Separately, the real host enabled the release collector eight times. For each start it traced twelve live instances of one linked program 32 times, including all pages. One program remained one library user throughout. Plugin CPU uses 100 ticks per second. Every 500 ms pause added zero measured ticks. The plugin wrote zero physical bytes during sampling and exited after disable. Median peak was 1,818 KiB. Results are local observations without Windows client or long-duration coverage.

| Run | Main KiB | 034 KiB | Main CPU ms | 034 CPU ms | Plugin start KiB | Plugin peak KiB | Plugin CPU ticks | Median trace µs |
|---|---|---|---|---|---|---|---|---|
| 1 | 4016 | 4080 | 28.37 | 30.47 | 1456 | 1848 | 14 | 5541 |
| 2 | 4716 | 4796 | 10.21 | 19.35 | 1460 | 1804 | 13 | 5447 |
| 3 | 4716 | 4856 | 14.13 | 11.14 | 1468 | 1796 | 14 | 5589 |
| 4 | 4740 | 4812 | 14.82 | 15.38 | 1492 | 1820 | 15 | 5694 |
| 5 | 4716 | 4808 | 11.48 | 14.64 | 1468 | 1816 | 14 | 5993 |
| 6 | 4724 | 4844 | 12.74 | 11.16 | 1460 | 1804 | 13 | 5588 |
| 7 | 4740 | 4700 | 15.09 | 13.57 | 1516 | 1844 | 13 | 5466 |
| 8 | 4740 | 4696 | 17.54 | 18.42 | 1460 | 1856 | 15 | 6003 |

The first follow-up collector series had a median peak of 1,888 KiB versus 1,832 KiB in the earlier run. Rebuild `b3a6b60` and alternate eight fresh collector launches per build, reversing order on each pair. Each run queried all pages 32 times for 12 real program instances. The paired median peaks were 1,894 and 1,862 KiB. The medians of per-run trace medians were 7.069 and 7.086 ms. There were no observed physical writes or CPU ticks during the half-second pauses. Brief runs are sensitive to host load. See [#51](https://github.com/zemeng5208/winstrata/pull/51) for the individual runs.

<a id="err-080"></a>

## ERR-080

- Error ID: ERR-080
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034)
- Environment: Debian 13 x64 · Rust 1.100.0
- Reproduction method: Trace one local image, rename it and copy an identical executable back before requesting a page.
- Evidence: The first replacement regression returned the old page instead of missing.
- Root cause: The cursor checked the path without checking the file identity.
- Impact: Old associations could be applied to a different executable.
- Fix plan: Compare file ID, volume, size and modification time in host memory. Discard the previous selection on mismatch.
- Retest result: The failing case now passes in debug and release with a fresh trace after rejection.
- Current state: Fixed and retested locally

<a id="err-081"></a>

## ERR-081

- Error ID: ERR-081
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034)
- Environment: Debian 13 x64 · Rust 1.100.0
- Reproduction method: Build all native programs and run the runtime lifecycle suite.
- Evidence: The inventory test failed at lifecycle.rs line 170 with the seventeenth implementation present.
- Root cause: The manual chain of availability assertions predated the dependency program.
- Impact: A correct disabled built-in failed the workspace gate.
- Fix plan: Use one table for native programs. Check all 25 identities for disabled status, availability and retention. Check each absent implementation refuses enable.
- Retest result: All five lifecycle tests passed. The full local rerun left only the five previously documented environment failures.
- Current state: Fixed and retested locally

<a id="err-082"></a>

## ERR-082

- Error ID: ERR-082
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Windows Server 2022 · [job 150433981318](https://github.com/zemeng5208/winstrata/actions/runs/48913331932/job/150433981318)
- Reproduction method: Trace a selected image in a user temporary directory with short and expanded path forms.
- Evidence: All four host tests failed with permission_denied on 2d45527. The native SCM service and driver graph test passed.
- Root cause: File checks used the normalized root but process checks compared the normalized target with the original root. Windows 8.3 names can differ from expanded names.
- Impact: An authorized application was refused.
- Fix plan: Use the same canonical root and image for both checks. Keep the original root, file type, reparse and user checks in force.
- Retest result: The locked MSVC workspace check, four Linux host cases and six trust cases passed. Verify the Windows host on #51.
- Current state: Corrected, native retest on draft

<a id="err-083"></a>

## ERR-083

- Error ID: ERR-083
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Debian 13 x64 · Rust 1.100.0
- Reproduction method: Read a page through a second plugin, revoke and regrant plugin.call, then replay its old cursor.
- Evidence: The original Linux lifecycle regression returned the page after regrant.
- Root cause: The provider keyed the page by caller name and selection without accounting for the caller's grant or process lifetime.
- Impact: A later session of the same caller could use a previous selection.
- Fix plan: Invalidate the sample on loss of either permission. Detach it on pause, shutdown, replacement or fault. Require a new baseline after session changes.
- Retest result: All six lifecycle tests pass, including the previously failing case, a cross-caller denial and stop plus restart.
- Current state: Corrected, native retest on draft

<a id="err-084"></a>

## ERR-084

- Error ID: ERR-084
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Windows Server 2022 · [job 150436068936](https://github.com/zemeng5208/winstrata/actions/runs/48913943074/job/150436068936)
- Reproduction method: Start two real dynamically linked programs from different user temporary folders and query both.
- Evidence: At fae06d9, all scope, lock, replacement and SCM checks passed, but neither running program appeared in the selected set.
- Root cause: The graph compared only canonical targets to OS image records. Validated short input paths were discarded by the host.
- Impact: A live program and its private DLL could appear absent.
- Fix plan: Carry differing authorized aliases on Windows. Normalize only exact image aliases and direct siblings of those verified directories. No basename fallback or filesystem lookup of other processes.
- Retest result: Both strict package checks and all Linux dependency and lifecycle tests passed. Native test observations on #51.
- Current state: Corrected, native retest on draft

<a id="err-087"></a>

## ERR-087

- Error ID: ERR-087
- Discovery time: 2026-12-12 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Debian 13 x64 · Rust 1.100.0 · `b3a6b60`
- Reproduction method: Select a running program and four other local executable files with long UTF-8 names. Send a 942-byte trace and request the next page using the same paths.
- Evidence: The real host returned a first page and a valid offset. The next caller request fit 1,024 bytes but the old host returned invalid_input.
- Root cause: The host forwarded the entire authorized selection plus the cursor again. The extra internal context made the second frame longer than the allowed payload.
- Impact: An accepted multi-program request could have unreachable rows.
- Fix plan: Pin one ordered selection and its file generations in the host. On each page recheck the complete selection, grants, scope, lock and files, then forward only the actual caller, sample and offset. Keep the plugin caller and sample check. Serialize the page without a temporary joined string.
- Retest result: The original request, full traversal and rejection after reordering passed in debug and release. Six lifecycle tests, six trust host tests and both strict target checks passed.
- Current state: Corrected, native retest on draft
