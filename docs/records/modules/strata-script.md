# StrataScript error register

[简体中文](../../zh-CN/records/modules/strata-script.md) · [Global register](../ERRORS.md) · [Script plugin](../../architecture/SCRIPT.md)

Authoritative error records for `plugins/strata-script`.

[ERR-022](#err-022) is resolved and stays in this history. [ERR-024](#err-024) is resolved for the Windows retest on head `a4f2edd6efd32a504723664f037677f294279592` and stays in this history. The Windows AppContainer gap in [Containment](../../architecture/SCRIPT.md#containment) is [OI-045](../OPEN_ITEMS.md#oi-045), not an error recorded here. The Windows scripts page is [OI-044](../OPEN_ITEMS.md#oi-044). Plan 022 owns [ERR-020](strata-services.md#err-020).

<a id="err-022"></a>

## ERR-022

- Error ID: ERR-022
- Discovery time: 2026-11-27T21:13:42Z
- Related PR: GitHub PR #34, plan 027, head `e08cf7ee2dfe42303276a0426d7cec46a6f02867`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022
- Reproduction method: `cargo test --locked --workspace` reached `editor_languages_debug_triggers_logs_permissions_and_empty_presets`
- Evidence: the test panicked at `plugins/strata-script/tests/workbench.rs:237` with `isolation shim is not beside the script program`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46068679662/job/140740093587). Linux workspace checks on that head passed. The published `winstrata/merge-policy` status failed with “Plan 022 must merge before plan 027”. That order result is expected and is not this defect.
- Root cause: the test required `winstrata_shim.dll` beside the script program. `cargo test` does not build the cdylib-only shim package. The Windows job does not run the workspace build that places `libwinstrata_shim.so` beside the program on Linux. Windows containment does not load this file.
- Impact: Windows workspace checks failed before a script ran. Workspace checks then failed because Windows failed.
- Fix plan: require the shim file only on Unix, where Landlock uses it. Keep the Windows workbench assertions. Do not mark [OI-045](../OPEN_ITEMS.md#oi-045) passed.
- Retest result: on head `a66da7b749ef5657d55f72cccd2d699783dd4a6f`, Windows Server 2022 `cargo test --locked --workspace` passed. `editor_languages_debug_triggers_logs_permissions_and_empty_presets` passed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46069484949/job/140742722189). That run does not close [OI-044](../OPEN_ITEMS.md#oi-044) or [OI-045](../OPEN_ITEMS.md#oi-045).
- Current state: resolved

<a id="err-024"></a>

## ERR-024

- Error ID: ERR-024
- Discovery time: 2026-11-27T23:34:37Z
- Related PR: GitHub PR #38, plan 029, head `e3dcdd2a89df501b885f3941f4d5312c035126d8`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786337911)
- Reproduction method: `cargo test --locked --workspace` reached `editor_languages_debug_triggers_logs_permissions_and_empty_presets`
- Evidence: the test panicked at `plugins/strata-script/tests/workbench.rs:379`. `debug-start` returned `{"code":"faulted","ok":false,"presets":0}`. The job then terminated an orphan `python` process. Linux workspace checks on that head passed. [Linux job](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786338253). Workspace checks failed because Windows failed. [Workspace job](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786937292). The published `winstrata/merge-policy` status failed with “PR is in draft”. That draft result is expected and is not this defect.
- Root cause: `wait_pause` treated `debug/pause.json` as complete as soon as the file existed. The debugger creates that file before the JSON line is finished. A partial read became `faulted`, and the child was dropped without being killed.
- Impact: Windows script debugging returned `faulted` instead of `paused`. Windows workspace checks failed. Workspace checks failed with them. This blocks plan 029 until the Windows retest passes.
- Fix plan: keep reading until the file contains a line number or the debug wait ends. Kill the child when that wait ends in `faulted`. The Linux unit test `a_partial_pause_file_is_read_after_it_is_complete` covers a file that starts empty.
- Retest result: resolved only for the Windows retest on head `a4f2edd6efd32a504723664f037677f294279592`. Windows Server 2022 job 140790098053 in run 46084283846 completed success at 2026-11-27T23:47:48Z. The log shows `editor_languages_debug_triggers_logs_permissions_and_empty_presets ... ok` and `a_partial_pause_file_is_read_after_it_is_complete ... ok`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053). The Linux unit test and the Linux workbench rerun do not close this record. This retest does not close [OI-044](../OPEN_ITEMS.md#oi-044), [OI-045](../OPEN_ITEMS.md#oi-045), [OI-054](../OPEN_ITEMS.md#oi-054), [OI-056](../OPEN_ITEMS.md#oi-056), [OI-052](../OPEN_ITEMS.md#oi-052), or [OI-053](../OPEN_ITEMS.md#oi-053). It does not close [OI-055](../OPEN_ITEMS.md#oi-055); that row is closed separately by the two tag tests in the same job. A later head does not inherit this job.
- Current state: resolved

<a id="err-073"></a>

## ERR-073

- Error ID: ERR-073
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Linux / Windows
- Reproduction method: Read a script output longer than 4 KiB.
- Evidence: Both files were read to EOF and then truncated in memory.
- Root cause: The limit applied after allocation.
- Impact: Large output caused unnecessary memory growth.
- Fix plan: Apply `Read::take(4096)` before reading each stream.
- Retest result: Both targets compile. The cap is on reads into memory, not bytes written by the interpreter.
- Current state: Fixed and checked locally

<a id="err-076"></a>

## ERR-076

- Error ID: ERR-076
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows Server 2022 · [150420726902](https://github.com/zemeng5208/winstrata/actions/runs/48909440572/job/150420726902)
- Reproduction method: Run a JavaScript workbench entry in its AppContainer.
- Evidence: At 25964d7 the Python checks passed. Node failed on a denied lstat of the volume root at workbench.rs line 429.
- Root cause: Node path options were applied only by the language SDK caller.
- Impact: JavaScript and TypeScript could not reliably enter the restricted runtime.
- Fix plan: Apply both preserve-symlinks options in the shared Windows launcher before all Node arguments. Keep root access denied.
- Retest result: MSVC all-target checks for Core and the workbench passed. The original isolated workbench test remains mandatory.
- Current state: Corrected, native results on PR

<a id="err-077"></a>

## ERR-077

- Error ID: ERR-077
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Linux x64 · Node 24
- Reproduction method: Pause the shipped JavaScript debugger on a real breakpoint for 600 ms and continue.
- Evidence: The paused process spent 61 ticks of CPU time.
- Root cause: The debug wrapper spun on Date.now() until the next control check.
- Impact: A paused debugger occupied a CPU core.
- Fix plan: Sleep with Atomics.wait for the same 20 ms control interval.
- Retest result: The updated wrapper consumed zero additional ticks in the same interval. Both runs resumed and printed the expected value.
- Current state: Corrected, native results on PR

<a id="err-095"></a>

## ERR-095

- Error ID: ERR-095
- Discovery time: 2026-12-12 09:22 UTC. Exact second unknown.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [OI-044](../OPEN_ITEMS.md#oi-044) · [Global register](../ERRORS.md#err-095)
- Environment: Windows 11 x64 26200.9457, ordinary user, Node 24.22.3 and AppContainer. The [platform standard](../../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a` under AG-65.
- Reproduction method: Enable a TypeScript script through the host in a workspace beneath a project containing `package.json`. Edit to version 2, then run and debug with a breakpoint.
- Evidence: JavaScript and Python worked in the same UI. TypeScript reported `ERR_INVALID_PACKAGE_CONFIG` while trying to read the parent manifest. An independent host reproduced the run failure and received `invalid_record` on debug start. The SDK also failed to load `plugin.ts` under a parent manifest. The original Windows runtime tests passed 5/5 in a regular directory and 3/5 inside the project.
- Root cause: Both entry points used `.ts`. Node looked up the module type in ancestor directories and encountered a real package file outside the sandbox.
- Impact: Running and debugging could fail in an existing project even when the script itself never read a parent file.
- Fix plan: Preserve existing `.ts` files and versions. Exclusively create a package boundary containing only `{}` in the source directory that scripts can only read. Reuse only identical regular files and reject conflicts. Use `.mts` for the debug wrapper. Where `plugin.ts` has no package manifest, the SDK identifies only the verified entry as a TypeScript ES module and deregisters the resolver after import. Keep local package semantics, signed files and sandbox permissions unchanged.
- Retest result: `cargo test --locked --offline -p winstrata-strata-script -- --test-threads=1` passed 5 unit tests and 2 real host tests. The regression preserved a conflicting file, ran version 2, paused, stepped, continued, checked source integrity, reused the boundary and verified shutdown. Both executions received permission errors reading the parent manifest, which the host verified was unchanged. The `winstrata-runtime` suite `languages_windows` passed 6/6 in each of the default temporary and project directories, including the restricted desktop and the new denied parent manifest regression. After quick setup in the official client (PID 14220), the workbench returned `44` for TypeScript, `42` for Python and `43` for JavaScript. The debugger was exercised by the host test.
- Current state: Workbench and isolated hosts retested. Owner closure pending
