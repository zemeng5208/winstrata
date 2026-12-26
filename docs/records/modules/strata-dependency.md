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

The first follow-up collector series had a median peak of 1,888 KiB versus 1,832 KiB in the earlier run. The comparison used a rebuild of `b3a6b60` and the `4d0a82b` collector, reversing order on each of eight pairs. Each run queried all pages 32 times for 12 real program instances. The paired median peaks were 1,894 and 1,862 KiB. The medians of per-run trace medians were 7.069 and 7.086 ms. There were no observed physical writes or CPU ticks during the half-second pauses. Brief runs are sensitive to host load. See [#51](https://github.com/zemeng5208/winstrata/pull/51) for the individual runs.

### Launches after the permission and file lifetime corrections

Using the release procedure above, start the desktop and collector independently eight times each. The desktop saved one record per launch and wrote zero physical bytes during 160 refreshes. Median host peak after the first launch was 4,812 KiB. The collector median peak over all eight launches was 1,884 KiB. The median of the per-run query medians was 7.514 ms. No CPU tick was observed during each 500 ms pause. Sampling wrote zero physical bytes and the collector exited on disable. This series ran separately from the paired comparison.

| Run | Desktop peak KiB | Desktop CPU ms | Median refresh ms | Plugin start KiB | Plugin peak KiB | Plugin CPU ticks | Median trace µs |
|---|---|---|---|---|---|---|---|---|
| 1 | 3972 | 53.51 | 0.90 | 1468 | 1880 | 20 | 7541 |
| 2 | 4812 | 13.24 | 0.89 | 1464 | 1860 | 24 | 7567 |
| 3 | 4752 | 18.64 | 1.05 | 1492 | 1888 | 20 | 7545 |
| 4 | 4792 | 19.36 | 0.92 | 1404 | 1872 | 21 | 7516 |
| 5 | 4848 | 18.60 | 0.95 | 1512 | 1908 | 21 | 7507 |
| 6 | 4848 | 22.81 | 0.83 | 1508 | 1904 | 21 | 7511 |
| 7 | 4812 | 19.56 | 0.87 | 1504 | 1900 | 20 | 7502 |
| 8 | 4756 | 12.01 | 0.92 | 1468 | 1864 | 21 | 7448 |

## Native retests

At `4d0a82b`, [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48918664638/job/150452014768) passed 272 tests and [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48918664638/job/150452014221) passed 293. Both covered ERR-080 through ERR-084 and ERR-087. Windows also checked real service and driver configurations. GitHub candidate `e90c4a4` had the same tree as the submitted commit. Windows 11 client validation remains in [OI-066](../OPEN_ITEMS.md#oi-066).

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
- Current state: Retested on Linux and Windows Server 2022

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
- Current state: Retested on Linux and Windows Server 2022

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
- Retest result: The locked MSVC workspace check, four Linux host cases and six trust cases passed. The Windows host passed on `4d0a82b`.
- Current state: Retested on Linux and Windows Server 2022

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
- Current state: Retested on Linux and Windows Server 2022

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
- Current state: Retested on Linux and Windows Server 2022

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
- Current state: Retested on Linux and Windows Server 2022

<a id="err-088"></a>

## ERR-088

- Error ID: ERR-088
- Discovery time: 2026-12-12 08:03 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Debian 13 x64 · Rust 1.100.0 · `4d0a82b`
- Reproduction method: Revoke history.read from a different plugin after the provider starts its own query. Then attempt access from the ungranted client.
- Evidence: The real runtime failed the next provider page at lifecycle.rs line 730. The client had no role in that sample.
- Root cause: Grant changes cleared the single cache regardless of its owner. Rejected calls could also clear another caller’s selection.
- Impact: Changing an unrelated plugin permission interrupted a valid query.
- Fix plan: Check which session owns the selection. Revoke access immediately for the provider or active caller. A denied request from another caller leaves that selection intact.
- Retest result: The lifecycle test covers both permissions, a rejected call, active revocation and restart. All six lifecycle cases passed on Linux.
- Current state: Fixed and retested locally

<a id="err-089"></a>

## ERR-089

- Error ID: ERR-089
- Discovery time: 2026-12-12 08:03 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Debian 13 x64 · Rust 1.100.0 · `4d0a82b`
- Reproduction method: Move a selected file away, request its page, restore the same file and retry the old page.
- Evidence: The first request reported missing. The retry returned the original sample at host.rs line 463.
- Root cause: Path validation returned early. The retained identity still matched when the original file returned.
- Impact: An interrupted observation could be resumed as if the selection had remained available.
- Fix plan: End the current caller’s sample on observed file loss. Distinguish this from a stale page token, which must leave the newer sample available.
- Retest result: The original cursor stays invalid after restoration and a new trace works. A separate assertion reads the newer page after rejecting an older token.
- Current state: Fixed and retested locally

<a id="err-164"></a>

## ERR-164

- 2026-12-22 07:56:48 UTC · [085](../STATUS.md#pr-085) · [Register](../ERRORS.md#err-164) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51005117528/job/157467342145) · `4e27a8b7`.
- Check two real programs, select only the second, request the old first page and read the new page. The old page was rejected as intended. The new page incorrectly returned `missing` at `host.rs:261`. [ERR-089](#err-089) covered the same selection and loss of the current file.
- The host compared files and selection before checking the graph ID. A different or missing old path could clear the current graph and interrupt reading. After grants and lock state, verify caller, instances and graph ID before checking paths and file identity. Keep invalidation on loss of the current file, lock, scope changes and revocation.
- [Shared and standalone regression tests](https://github.com/zemeng5208/winstrata/actions/runs/51005679735) covered old files present and absent. Windows 116 and Ubuntu 115 passed including the original [ERR-165](#err-165) assertion. Candidate and main pending.
- 2026-12-23 · All 54 checks passed on both the [085 candidate and merged main](../STATUS.md#post-085). A late request no longer drops a newer selection.

<a id="err-165"></a>

## ERR-165

- 2026-12-22 07:57:59 UTC · [085](../STATUS.md#pr-085) · [Register](../ERRORS.md#err-165) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51005304413/job/157467969720) · `f6555bd6`.
- After the first [ERR-164](#err-164) fix, trace a program, narrow the process scope through Core and request the current page. At `host.rs:488`, expected `permission_denied` and got `missing`. No data was returned. Callers could no longer distinguish denial from expiration. [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51005304413/job/157467970524) reproduced the same failure.
- `trust_scope` clears the active graph on changes. The early check also treated absence as a mismatched token. Reject other tokens early only with an active graph. Otherwise check the path against the new scope before rejecting an expired page. Retain the original assertion and deadlines. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/51005679735/job/157469234780) and [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51005679735/job/157469235068) passed. Candidate and main pending.
- 2026-12-23 · All 54 checks passed on both the [085 candidate and merged main](../STATUS.md#post-085). Narrowing scope still returns `permission_denied`.

<a id="err-166"></a>

## ERR-166

- 2026-12-22 08:04 UTC · [085](../STATUS.md#pr-085) · [Register](../ERRORS.md#err-166) · Windows x64.
- Review of the path handling inherited from 034 identified a missing second program when two short names shared a directory. `observed_key` returned on the first parent match before considering later exact aliases. Select both short names in both orders and verify file identity and the sibling DLL.
- Keep only a verified sibling directory as fallback. Check all exact aliases first. Do not access paths reported by unrelated processes.
- [Before the fix on Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51006859023/job/157473110597), `28ff0558` copied two actual executables, queried `GetShortPathNameW`, verified canonical identity for each alias and invoked the resolver. The second alias mismatched at 08:06:59 UTC. [After the fix](https://github.com/zemeng5208/winstrata/actions/runs/51006970164/job/157473486988), `9472bd78` passed the same test in both orders. Rerun on the candidate and main.
- 2026-12-23 · All 54 checks passed on both the [085 candidate and merged main](../STATUS.md#post-085). Repeated the Windows short-name fixture in both orders.

<a id="err-191"></a>

## ERR-191

- [Register](../ERRORS.md#err-191) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:33 UTC · Git review of `a6dfec0e` against merged 091 · Both targets.
- `Graph::push` discarded rows over 580 B where the existing graph accepted 640 B. New optional header fields had prompted a blanket 60 B reduction. Rows of 581–640 B could disappear even without optional inputs. No stored data changed.
- Restored 640 B per row and 680 B per page packing. Added a full 512-row case including the longest sequence, time, coverage and source fields. Check both final rows, the continuation marker and 1,024 B frame. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/51897585753/job/160453244860) passed the dependency package before the separate [ERR-192](core.md#err-192) failure. Dual-platform retest pending.
- [51897745521](https://github.com/zemeng5208/winstrata/actions/runs/51897745521) · Original row capacity, full page with maximum-width fields and paired real graphs passed on Windows and Linux.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. Full dependency pages passed under the original capacity limits.
