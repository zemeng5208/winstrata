# Core error register

[简体中文](../../zh-CN/records/modules/core.md) · [Global register](../ERRORS.md) · [Open items](../OPEN_ITEMS.md)

Authoritative error records for `core`. [AG-63](../../../AGENTS.md#ag-63) requires these fields. STATUS.md is not a substitute.

<a id="err-016"></a>

## ERR-016

- Error ID: ERR-016
- Discovery time: 2026-11-27, Linux workspace job on `58452bd` during plan 007
- Related PR: plan 007, before merge
- Environment: GitHub Actions Linux workspace
- Reproduction method: `cargo test` reached `unsubscribe_and_shutdown_release_queues_without_keeping_threads`
- Evidence: [Linux failure](https://github.com/zemeng5208/winstrata/actions/runs/45982561210/job/140450010980). `live_threads` was already 0, and one thread id still matched the scheduler name immediately after join. Windows workspace checks on that commit succeeded.
- Root cause: the check treated a thread id that still carried the scheduler name immediately after join as a live thread. The later fix records each thread's start time and waits up to two seconds for the kernel to drop the task entry. A deeper scheduler leak was not shown.
- Impact: Linux workspace checks failed. The merge-policy evaluation on that commit succeeded.
- Fix plan: implemented in plan 007 before merge. This record does not change that code.
- Retest result: eight consecutive local `cargo test --locked -p winstrata-core --lib -- --test-threads=16` runs passed, including that test. GitHub Workspace, Linux, and Windows checks succeeded on `0dceae00c8693cd84c6c061538206233622a27da`. Main CI succeeded on the plan 007 merge `3e0097a44f54d552662b39ab3621002ebce59505`.
- Current state: resolved

<a id="err-009"></a>

## ERR-009

- Error ID: ERR-009
- Discovery time: 2026-11-27, Windows workspace job on `53408d7e2ba450b5cacc15923c513f9fc9e1881b` during plan 012
- Related PR: plan 012, before merge
- Environment: GitHub Actions `windows-2022`
- Reproduction method: `cargo test --locked --workspace` entered `writes_query_segments_index_and_capacity` and `Hybrid::create`
- Evidence: Windows error 1305, “The revision level is unknown.” [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504032301). The same Rust code had passed on `dfe59001d1647d8093fe8a90881efdc9a397f045`. Other hybrid creates in the failing process passed.
- Root cause: the recorded cause is a security-descriptor revision that could not be read. It is not a failed DACL comparison. Why that read failed once is otherwise unknown.
- Impact: Windows workspace checks failed, so Workspace checks failed
- Fix plan: retry error 1305 at most four times while creating a private directory and while rereading its descriptor. Owner and ACE rejection checks stay. Implemented in plan 012 before merge.
- Retest result: `5243b91d50948f89d92635adb7a02f169f89c54f` passed all 33 Windows Core tests, including the previously failing test
- Current state: resolved

<a id="err-010"></a>

## ERR-010

- Error ID: ERR-010
- Discovery time: 2026-11-27, Windows workspace job on `b6481384b0796c1dccd526202613036cba346c69` during plan 012
- Related PR: plan 012, before merge
- Environment: GitHub Actions `windows-2022`
- Reproduction method: `cargo test --locked --workspace` entered `hybrid::tests::measured_event_batch_round_trips` and `Hybrid::create`
- Evidence: Windows error 1336, “The access control list (ACL) structure is invalid.” [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685441). Other hybrid creates in that process passed. Kernel and service tests did not run because Core stopped.
- Root cause: the security-descriptor read returned 1336 before the owner and ACE comparison. A mismatched owner or ACE still returns permission denied and is not retried. Why the read failed once is otherwise unknown.
- Impact: Windows workspace checks failed. That head was not a review head.
- Fix plan: the same read retries errors 1305 and 1336 at most four times and still returns the error if it persists. Implemented in plan 012 before merge.
- Retest result: `31f15a72cc2ff4d63136caa8517dd64a448a0001` passed, including `measured_event_batch_round_trips`
- Current state: resolved

<a id="err-011"></a>

## ERR-011

- Error ID: ERR-011
- Discovery time: 2026-11-27, Windows jobs on `83cd44377fd4588c7706a6f227ca6e819a7e177e` and `798b91ff5a394d6fec2820fe0142ecac873fcb35` during plan 009
- Related PR: plan 009, before merge
- Environment: GitHub Actions `windows-2022`
- Reproduction method: `cargo test --locked --workspace` ran the file and registry watch tests
- Evidence: on `83cd443` Core finished 34 passed and 4 failed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533972873). On `798b91f` two file tests saw only `gap:SourceFailure`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537032504).
- Root cause: the first failure used a stack address for the `ReadDirectoryChangesW` byte count and a JSON subject check that could not match escaped backslashes. The second failure stored the kernel completion in an `OVERLAPPED` value that the function then moved. The recorded fix keeps the overlapped structure, byte count, and buffer at the address given to the first call.
- Impact: Windows workspace checks failed on both heads
- Fix plan: implemented in plan 009 before merge
- Retest result: `565599ed4f6125fdfa737d4e83087027211879c2` passed the three Windows file and registry tests
- Current state: resolved

<a id="err-012"></a>

## ERR-012

- Error ID: ERR-012
- Discovery time: 2026-11-27, Windows job on `62b7bc1dde69cd793373e48abcdd8891e2a5c022` during plan 013
- Related PR: GitHub PR #16, plan 013, before the review head
- Environment: GitHub Actions `windows-2022`, version 10.0.20348
- Reproduction method: `cargo test --locked --workspace` ran `backup_and_restore_keep_ciphertext_integrity`
- Evidence: 58 Core tests passed and that test failed. The tampered package was written with the default ACL, so private-file verification returned `PermissionDenied` before the checksum could return `InvalidData`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824049).
- Root cause: the tampered package did not use the private-file ACL used by a real backup
- Impact: Windows workspace checks failed, so Workspace checks failed
- Fix plan: create the tampered package with the same private-file call and still require `InvalidData`. Implemented before merge.
- Retest result: review head `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd` passed 59 Core tests, including that test. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474).
- Current state: resolved

<a id="err-005"></a>
<a id="err-013"></a>

## ERR-005

- Error ID: ERR-005. ERR-013 is the same defect, not a second error.
- Discovery time: 2026-11-27T15:49:51Z
- Related PR: GitHub PR #16 merge, plan 013, main `a2471d5fc13f0a307ee39d2629c454aea4537809`
- Environment: GitHub Actions `windows-2022`. The runner label is Windows Server 2022. It is not a Windows 10 or Windows 11 client.
- Reproduction method: WinStrata CI on that main commit runs `cargo test --locked --workspace` in the step “Test the workspace on Windows”. The suite panicked in `process::tests::real_process_tree_pid_lifecycle_and_dedup` at `core/src/process.rs:905`, assertion `has_event(&third, PROCESS_EXITED, pid, start)`.
- Evidence: [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605027762) completed at 2026-11-27T15:49:51Z with conclusion failure. [Linux job](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605027316) succeeded at 2026-11-27T15:49:30Z. [Workspace job](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605466118) failed because Windows failed. The merge parents are `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` and `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`. That second parent has the same tree as main. Its only difference from review head `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd` is the STATUS records, so the Rust test code matches the review head. The review-head Windows job passed 59 Core tests, so this assertion did not fail there. [Review-head Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474). The same tree also passed on `31f22d3`. [Later review-head Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46027962309/job/140604132924). The failure log does not include the sample.
- Root cause: unknown. The assertion failed. The same test code had passed on the review head minutes earlier, so the failure may be intermittent. That possibility is not a root cause and does not close the error. A truncated sample, or a PID that remains listed without a positive start time, both suppress `process.exited`. Which of those two occurred on this run was not captured.
- Impact: confirmed CI failure on main `a2471d5`. Workspace checks failed. [REQ-06.02](../../roadmap/REQUIREMENTS.md) was not accepted for that run. Plan 052 is the designated product fix. Plan 051 does not change the test. The plan 007 thread-release failure is [ERR-016](#err-016).
- Fix plan: plan 052 keeps the exit assertion and waits for a complete sample that omits the instance or replaces its start time. It does not treat a missing event as success. The owner merged that plan as `004974215e239f96160b47d3eef40a84c316e802`. Plan 051 does not change `core/src/process.rs` or the test.
- Retest result: Windows workspace checks on merge `004974215e239f96160b47d3eef40a84c316e802` passed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46036724064/job/140633882007). Linux and Workspace checks on that commit also passed. The root cause of the earlier failure remains unknown.
- Current state: resolved

<a id="err-014"></a>

## ERR-014

- Error ID: ERR-014
- Discovery time: 2026-11-27, during plan 006, before candidate `b3f56ab`. The failing commit SHA is unknown.
- Related PR: GitHub PR #7, plan 006
- Environment: Windows, during config replacement. The job URL is unknown.
- Reproduction method: replace configuration while long-lived pins were held on shared ancestors. The exact command of the failing candidate is unknown.
- Evidence: the plan 006 record says earlier candidates hit a Windows sharing violation during config replacement, and long-lived pins on shared ancestors interfered with sibling renames. No failing SHA or job URL was stored.
- Root cause: the session held pins that blocked the replacement and sibling renames. The session now holds only its locator lock file between operations.
- Impact: those earlier Windows candidates failed. The later recorded candidate passed.
- Fix plan: implemented in plan 006 before merge
- Retest result: candidate `b3f56ab` passed 20 Core tests on Windows Server 2022. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947209). A native NTFS regression confirmed that a private directory stays pinned while an ordinary sibling can be renamed.
- Current state: resolved

<a id="err-018"></a>

## ERR-018

- Error ID: ERR-018
- Discovery time: 2026-11-27, Windows workspace job on `df34c741e80d02e711dc97b8b8eeec34eae05f24` during plan 017
- Related PR: GitHub PR #28, plan 017, before merge
- Environment: GitHub Actions `windows-2022`. The runner label is Windows Server 2022. It is not a Windows 10 or Windows 11 client.
- Reproduction method: `cargo test --locked --workspace` reached `scope::tests::foreign_profiles_and_unselected_types_stay_out`, `scope::tests::registry_process_and_interface_choices_are_explicit`, and `onboarding::tests::baseline_scope_pause_history_and_loss_stay_distinct`
- Evidence: [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706127654). `admits_file` and `admits_process` rejected a path under `std::env::temp_dir()`. `build_baseline` then returned `a full snapshot needs at least one entry`. Linux workspace checks on the same commit passed. [Linux job](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706126963).
- Root cause: the runner temporary directory is inside the current user's profile, and Windows spelled that profile with an 8.3 short name that did not match the owner parsed from `USERPROFILE`. The scope filter treated the current user's own directory as another user's private profile.
- Impact: Windows workspace checks failed, so Workspace checks failed. The selected baseline could not be stored for a directory under that profile.
- Fix plan: compare the current profile's long name and 8.3 short name, and expand an existing ancestor of the candidate path. A different user's private profile stays excluded. A selected scope with no matching files stores the baseline object and does not write an empty snapshot. The tests are unchanged.
- Retest result: `f4c95f2d0e0077d765ede17278348a679c75e165` passed Windows workspace checks. The pull request job checked out merge `5d8e81711740c84fab7d32bdc5270a5cdd5e89aa`. Its parents are `ad10523d81870d106eeef553a426beeb250e94ff` and `f4c95f2d0e0077d765ede17278348a679c75e165`, and its tree `89b473da381c91a748bfa01e025b394650d87326` equals that head. Windows Server 2022 ran `cargo test --locked --workspace` and passed 66 Core tests, including the three tests named above, 24 kernel tests, 14 protocol library tests, 2 protocol integration tests, 1 live system-event test, 1 Windows language test, 5 runtime lifecycle tests, 7 service tests, and 5 desktop tests. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708786928). Linux workspace checks and Workspace checks on that head also passed. This job is Windows Server 2022. It is not a Windows 10/11 client or a WebView2 session.
- Current state: resolved

<a id="err-023"></a>

## ERR-023

- Error ID: ERR-023
- Numbering: plan 022 owns ERR-020 and ERR-021. The open plan 027 branch owns ERR-022. This pulse defect is ERR-023.
- Discovery time: 2026-11-27T21:04:07Z
- Related PR: GitHub PR #33, plan 024, head `a2606194d44534b1e9f0791711e5fc93c6c1704f`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022
- Reproduction method: `cargo test --locked --workspace` reached `counters_history_and_unsupported_readings_survive_pause_and_disable`
- Evidence: the sample document had `store` equal to `failed` after CPU and memory were measured. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46067628416/job/140736681773). Linux workspace checks on that head passed. The published `winstrata/merge-policy` status failed with “Plan 022 must merge before plan 024”. That order result is expected and is not this defect.
- Root cause: `commit_plugin_metrics` passed the canonical state path to `Anchor::open`. On Windows that path begins with `\\?\`, and the anchor accepts only a drive path, so every metric commit failed.
- Impact: Windows history stayed in the private files, and the plan 012 series was not written. Windows workspace checks failed, so Workspace checks failed.
- Fix plan: drop a canonical `\\?\` drive prefix before opening the anchor. The directory-shape check stays. The pulse observe test stays.
- Retest result: on `c827132aa9d072a0239594d12729e53c2ec81eff`, Windows Server 2022 `cargo test --locked --workspace` passed, including `counters_history_and_unsupported_readings_survive_pause_and_disable`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171555). Linux workspace checks and Workspace checks on that head also passed. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171180) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738791133). The published `winstrata/merge-policy` status on that head failed with “Plan 022 must merge before plan 024”. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46068086984). That order result is expected and is not this defect. This later record writes that retest down, so its own four gates are not those results.
- Current state: resolved

<a id="err-026"></a>

## ERR-026

- Error ID: ERR-026
- Discovery time: 2026-11-28, during local Windows 11 verification after main `4f257ae`
- Related PR: plan 054, branch `pr/054-windows11-remediation` (source behavior from plan 015)
- Environment: Windows 11 Home Chinese x64 (10.0.26200, build 26200, ordinary unelevated user), Python 3.12 with project venv launcher on `PATH`, Node.js 24.22.3
- Reproduction method: `. .\.winstrata\env.ps1; cargo test --locked -p winstrata-runtime --test languages_windows`
- Evidence: `windows_language_plugins_enforce_the_container_boundary` failed during Windows AppContainer startup first with `isolation_unavailable: sandbox grant exceeded the file limit` when recursively walking host runtime trees (>20,000 entries under host `site-packages`), and on Python launch after narrowing runtime grants failed with `No pyvenv.cfg file` inside `stderr.log`. Dropping an active grant also left explicit AppContainer SID ACEs on shared runtime paths until revocation was added.
- Root cause: (1) `grant_tree` recursively visited every descendant of the Python/Node installation prefix, exceeding the 20,000-file grant cap and exposing host `site-packages`; (2) passing `.winstrata/venv/Scripts/python.exe` directly on `cfg!(windows)` invoked the venv redirector binary inside a 1-process Job Object and AppContainer without access to the outer `.winstrata/venv/pyvenv.cfg`; (3) `Profile`/`Guard` did not revoke granted ACEs upon drop, and protected DACLs were touched on non-protected inherited descendants.
- Impact: Python language plugins could not start inside the Windows AppContainer on a Windows 11 host with populated runtime trees or a project venv on `PATH`, and test cleanup left AppContainer SID ACEs on the runtime directory.
- Fix plan: in `core/src/plugins/sandbox.rs` and `core/src/plugins/language.rs`, resolve `sys._base_executable` on `cfg!(windows)` in `Toolchain::bind`, replace recursive runtime tree walking with non-inheritable top-level/stdlib-only prefix grants (`grant_python_prefix` skipping `site-packages` and `__pycache__`, `grant_node_prefix` skipping subdirectories such as `node_modules`), only grant `SE_DACL_PROTECTED` descendants inside `walk_grant`, and revoke all recorded ACEs via `revoke_all` on drop. Implemented on branch `pr/054-windows11-remediation` (`78126971cc4b18ef08f9285dc10d04842becd598`); the Server 2022 CI timeout regression introduced by skipping `Lib\__pycache__`, walking unused stdlib bloat directories, and calling propagating `SetNamedSecurityInfoW` on non-inheritable prefix/stdlib directories is tracked and fixed under [ERR-029](#err-029).
- Retest result: `cargo test --locked -p winstrata-runtime --test languages_windows` passed 2/2 tests on Windows 11 (`78126971cc4b18ef08f9285dc10d04842becd598`) with `RUSTFLAGS="-Dwarnings"` (`windows_language_plugins_enforce_the_container_boundary` and `declared_windows_node_and_python_match_project_pins`), verifying local/catalog module load, denied host file read, denied TCP socket, denied HKCU registry access, denied `cmd.exe` spawn, private file preservation, and clean `tasklist` exit plus ACE revocation (`icacls` confirmed no `S-1-15-2-*` residue). On Windows Server 2022 CI (`78126971cc4b18ef08f9285dc10d04842becd598`), `languages_windows.rs:208` timed out; see [ERR-029](#err-029) for the follow-up fix and Server 2022 retest.
- Current state: resolved on branch `pr/054-windows11-remediation` (follow-up Server 2022 regression tracked in [ERR-029](#err-029))

<a id="err-028"></a>

## ERR-028

- Error ID: ERR-028
- Discovery time: 2026-11-28, during plan 054 expansion of `languages_windows.rs`
- Related PR: plan 054, branch `pr/054-windows11-remediation` (source behavior from plan 015)
- Environment: Windows 11 Home Chinese x64 (10.0.26200, build 26200, ordinary unelevated user) under desktop `WinSta0\exebox-*` (`(A;;CCDTCRRC;;;AC)`) with zero-capability AppContainer and Node.js 24.22.3 (`win-x64`)
- Reproduction method: run JavaScript/TypeScript plugin (`node.exe` 24.22.3) via `spawn_windows` inside a zero-capability AppContainer (`S-1-15-2-*`), or launch an isolated `node.exe -e "process.exit(42)"` probe in the same container
- Evidence: `host.enable("fixture.jswin")` failed on first IPC frame read with `unavailable: failed to fill whole buffer` and 0-byte `stderr.log`. Standalone PowerShell/C AppContainer probe returned exit code `0xC0000142` (`STATUS_DLL_INIT_FAILED`) for `node.exe`, `user32`, `ole32`, and `shell32` probes, while `kernel32`, `crypt32`, `winmm`, and `dbghelp` returned `42`. `dumpbin /dependents` confirmed `node.exe` statically imports `USER32.dll`, `SHELL32.dll`, and `ole32.dll`, whereas `python.exe` / `python312.dll` import only `KERNEL32.dll`, `ADVAPI32.dll`, `WS2_32.dll`, `bcrypt.dll`, and `VERSION.dll`. Thread desktop SDDL showed `ALL APPLICATION PACKAGES` (`AC`) granted `CCDTCRRC` only.
- Root cause: `node.exe` statically links `USER32.dll` / `SHELL32.dll` / `ole32.dll`, whose DLL initialization fails with `STATUS_DLL_INIT_FAILED` (`0xC0000142`) inside a zero-capability AppContainer whenever the inherited Window Station / Desktop DACL denies desktop access required by `USER32.dll` (observed on the restricted execution desktop and applicable to non-interactive Session 0 service desktops).
- Impact: JavaScript and TypeScript language plugins fail to initialize on Windows hosts/sessions whose inherited desktop DACL does not grant `AC` full user32 desktop initialization rights. Python language plugins are unaffected and pass.
- Fix plan: Plan 058 uses a private desktop per Node process and preserves host-validated module paths. The desktop, standard-handle list and zero-capability token live through creation of the single-process job member.
- Retest result: Win11 build 26200 passed all five `languages_windows` tests. Both SDKs ran concurrently on ordinary and restricted host desktops, with positive IPC and negative permission checks. See the [Phase 2 review](../STATUS.md#phase-2-review).
- Current state: fixed on Windows 11 and on PR #46 candidate 0386115. [Windows Server 2022 regression](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174).

<a id="err-029"></a>

## ERR-029

- Error ID: ERR-029
- Discovery time: 2026-11-28T14:26:37Z
- Related PR: GitHub PR #41, plan 054, branch `pr/054-windows11-remediation`, head `78126971cc4b18ef08f9285dc10d04842becd598` (merge commit `eed0a6d36633d8ba540e163fb912ba350e488e20` against `main` `27585604b198e663ee8fd542dac3db0cf7036e26`)
- Environment: GitHub Actions `windows-2022` (`Windows Server 2022 Datacenter 10.0.20348`, runner image `20261123.376.1`, 2-vCPU VM, Python 3.12 under `C:\hostedtoolcache\windows\Python\3.12.x\x64`)
- Reproduction method: `cargo test --locked --workspace` reached `windows_language_plugins_enforce_the_container_boundary` at `runtimes/tests/languages_windows.rs:208` (`host.call("fixture.pywin", "probe.pywin", "net x").unwrap()`)
- Evidence: [Windows job 141008171830](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171830) panicked at `runtimes\tests\languages_windows.rs:208:14` with `PluginError { code: "unhealthy", detail: "plugin timed out" }` (`EXCHANGE_WAIT = 3s` in `core/src/plugins/process.rs:29`) after `declared_windows_node_and_python_match_project_pins`, `host.enable("fixture.pywin")` (`ping`), `module localmod`, `module sharedmod`, and `read <secret>` had already succeeded in the same test. [Linux job 141008171643](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171643) passed; [Workspace job 141008609927](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008609927) failed because Windows failed; `winstrata/merge-policy` ([run 46154540324](https://github.com/zemeng5208/winstrata/actions/runs/46154540324)) posted the expected `Policy changes require owner confirmation for this exact head SHA`. On the exact same runner image `20261123.376.1` 48 minutes earlier on `main` `27585604b198e663ee8fd542dac3db0cf7036e26` ([Windows job 140995841213](https://github.com/zemeng5208/winstrata/actions/runs/46150489623/job/140995841213)) and 25+ prior `windows-2022` runs, `languages_windows.rs` passed in `9.8s–13.3s`.
- Root cause: Confirmed regression introduced by the [ERR-026](#err-026) sandbox ACL changes in `core/src/plugins/sandbox.rs`, exposed by the interaction of `C:\hostedtoolcache` ACLs, Windows WFP loopback filtering, and 2-vCPU VM I/O/Defender contention on `windows-2022`: (1) `grant_python_prefix` skipped `Lib\__pycache__`; unlike `C:\Program Files`, `C:\hostedtoolcache\windows\Python\3.12.x\x64` carries no `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) ACE, denying the zero-capability AppContainer read access to all precompiled top-level stdlib `.pyc` files (`socket.cpython-312.pyc`, `selectors.cpython-312.pyc`, `enum.cpython-312.pyc`, etc.) so every top-level stdlib import hit `ERROR_ACCESS_DENIED` on `.pyc` open and compiled `.py` source at runtime; (2) `grant_one` and `revoke_all` called `SetNamedSecurityInfoW` even for non-inheritable directory grants on `prefix` and `Lib` (`grfInheritance = 0`), causing Win32 `ntmarta` to walk and re-propagate existing `(OI)(CI)` ACEs across the entire subtree (including `Lib\site-packages`), while `grant_python_prefix` also ran `grant_tree` across ~5,600 non-runtime stdlib files (`Lib\test`, `idlelib`, `tkinter`, `turtledemo`, `ensurepip`, `venv`), rewriting tens of thousands of NTFS security descriptors right before `CreateProcessW` and invalidating `WdFilter.sys` (`MsMpEng.exe`) scan caches; (3) in a zero-capability AppContainer, Windows WFP (`AppContainerLoopback` at `FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4`) silently drops loopback `connect(("127.0.0.1", 9))` packets without TCP RST, always consuming the full `1.0s` `sock.settimeout(1)` wait, so that mandatory `1.0s` wait plus lazy `import socket` (`_socket.pyd` + `select.pyd` + `mswsock.dll` synchronous Defender `SEC_IMAGE` scans + uncached `.py` compilation) exceeded the `3.0s` `EXCHANGE_WAIT` budget on the 2-vCPU `windows-2022` VM, whereas Windows 11 Home local (`10.0.26200`) masked the extra latency on bare-metal NVMe storage with warm local scan caches and lower CPU contention.
- Impact: `windows_language_plugins_enforce_the_container_boundary` timed out at `runtimes/tests/languages_windows.rs:208` on Windows Server 2022 CI, failing `Windows workspace checks` and `Workspace checks` and blocking PR #41 (`PR 054`).
- Fix plan: Keep `EXCHANGE_WAIT = 3s`, `sock.settimeout(1)`, zero AppContainer capabilities, 1-process Job Object, host `site-packages` exclusion, private DACL checks, and all existing test assertions unchanged. In `core/src/plugins/sandbox.rs`: (1) update single-object/non-inheritable DACLs via `CreateFileW` (`FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`) + `GetSecurityInfo` + `SetEntriesInAclW` + `SetKernelObjectSecurity` (preserving `SE_DACL_PROTECTED` and `SE_DACL_AUTO_INHERITED`) whenever `inheritable && path.is_dir()` is false so `prefix` and `Lib` never trigger recursive `ntmarta` subtree re-propagation; (2) restore read+execute grant on `Lib\__pycache__` so precompiled stdlib `.pyc` bytecode loads directly under `python -s -B -E`, while keeping `site-packages` excluded and skipping non-runtime stdlib bloat (`test`, `tests`, `idlelib`, `tkinter`, `turtledemo`, `ensurepip`, `venv`); (3) skip redundant read-only DACL writes when `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) already covers `FILE_GENERIC_READ | FILE_GENERIC_EXECUTE` (including split `Program Files` ACEs); (4) serialize prefix DACL updates with `ACL_LOCK` and add Windows SDDL unit tests in `core/src/plugins/sandbox.rs` plus live AppContainer regression test `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets` in `runtimes/tests/languages_windows.rs`.
- Retest result: On head `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec` (run `46178533505`), `Windows workspace checks` on `windows-2022` succeeded at `2026-11-28T18:58:21Z` ([Windows job 141082630472](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630472)): `plugins::sandbox::windows::tests::python_prefix_grants_bytecode_skips_site_packages_and_preserves_auto_inheritance` and `plugins::sandbox::windows::tests::existing_all_application_packages_acl_skips_redundant_dacl_writes` passed in `winstrata-core`, and `runtimes/tests/languages_windows.rs` passed 3/3 tests (`declared_windows_node_and_python_match_project_pins`, `windows_language_plugins_enforce_the_container_boundary`, and `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets`) in `3.55s`. `Linux workspace checks` ([job 141082630282](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630282)) and `Workspace checks` ([job 141083102888](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141083102888)) on that head also succeeded; `winstrata/merge-policy` ([run 46178531135](https://github.com/zemeng5208/winstrata/actions/runs/46178531135)) posted only the expected owner policy-confirmation requirement.
- Current state: resolved on branch `pr/054-windows11-remediation` (verified on `windows-2022` head `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec`)

<a id="err-031"></a>

## ERR-031

- Error ID: ERR-031
- Discovery time: 2026-11-29T13:45Z during PR 032 local Windows 11 testing
- Related PR: PR 032 (`pr/032-strata-disk`), fixing existing code in `core/src/platform/windows.rs`
- Environment: Windows 11 Home Chinese x64 (`10.0.26200`, ordinary unelevated user)
- Reproduction method: `cargo test --locked -p winstrata-strata-disk` running `budget_warnings_pause_gap_hybrid_persist_and_locked_vault` when calling `Core::plugin_workspace_footprint` -> `Anchor::open` / `Anchor::open_child`
- Evidence: `disk.observe` with `{"persist":true}` failed with `os error 1305` (`ERROR_UNKNOWN_REVISION`, `修订级别未知。`) beyond the 4x `retry_unknown_revision` loop.
- Root cause: In `core/src/platform/windows.rs`, `Anchor::open_child` stored `access.as_ref().map_or(null(), |sd| sd.descriptor().cast())` inside `OBJECT_ATTRIBUTES`, then moved `access` by value in `if let Some(access) = access { access.verify(...)?; }` and dropped `PrivateAccess` (`LocalFree` on `SecurityDescriptor`) before the subsequent `open(FILE_OPEN, FILE_SHARE_READ | FILE_SHARE_WRITE)` call, causing `NtCreateFile` to read a freed `SecurityDescriptor`.
- Impact: Intermittent `ERROR_UNKNOWN_REVISION` (`1305`) / `ERROR_INVALID_ACL` (`1336`) failures whenever opening a private directory anchor on Windows.
- Fix plan: Borrow `if let Some(access) = &access` in `core/src/platform/windows.rs` so `PrivateAccess` remains alive past all `NtCreateFile` calls in `Anchor::open_child`, and normalize `\\?\` verbatim prefixes in `Core::write_plugin_private` via `drive_path`.
- Retest result: Local Windows 11 `cargo test --locked -p winstrata-strata-disk -- --nocapture` passed 3/3 unit + 3/3 integration tests and `cargo test --locked -p winstrata-runtime --test lifecycle` passed 5/5 under `RUSTFLAGS="-Dwarnings"`. Hosted GitHub Actions on PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75` ([run 46274462593 / windows-2022 job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)) also passed 81/81 `winstrata-core` tests, 3/3 `winstrata-strata-disk` tests, and 5/5 `lifecycle` tests cleanly.
- Current state: resolved on branch `pr/032-strata-disk` (verified on Windows 11 local and `windows-2022` PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75`).

<a id="err-034"></a>

## ERR-034

- Error ID: ERR-034
- Discovery time: 2026-12-11 14:24 +08:00
- Related PR: Plan 058, based on `8bdba92`. See the [global register](../ERRORS.md).
- Environment: Windows 11 x64 build 26200, Node 24.22.3, zero-capability AppContainer, project SDK on D:.
- Reproduction method: Run `windows_node_plugins_start_together_and_enforce_isolation` with the original Windows launcher on a desktop where USER32 initializes.
- Evidence: `fixture.jswin` exited before its first IPC reply. Node stderr reported `EPERM` in `lstat` on the volume root from `realpathSync`.
- Root cause: Node resolves the entry path through ancestors outside the scoped read grants. This occurs after DLL initialization and is distinct from [ERR-028](#err-028).
- Impact: JS/TS plugins can fail at startup even on an accessible desktop.
- Fix plan: Plan 058 uses a private desktop per Node process and preserves host-validated module paths. The desktop, standard-handle list and zero-capability token live through creation of the single-process job member.
- Retest result: Win11 build 26200 passed all five `languages_windows` tests. Both SDKs ran concurrently on ordinary and restricted host desktops, with positive IPC and negative permission checks. See the [Phase 2 review](../STATUS.md#phase-2-review).
- Current state: fixed on Windows 11 and on PR #46 candidate 0386115. [Windows Server 2022 regression](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174).

<a id="err-035"></a>

## ERR-035

- Error ID: ERR-035
- Discovery time: 2026-12-11 14:41 +08:00 during plan 058 review
- Related PR: 058, Windows language process startup. [Global register](../ERRORS.md).
- Environment: Windows 11 x64 build 26200, ordinary user.
- Reproduction method: create one test-owned AppContainer profile and request its name twice more.
- Evidence: on the base, any failed profile creation calls `DeleteAppContainerProfile` with the requested name and retries creation. In the fixed build both duplicate requests return `0x800700b7`.
- Root cause: the failure path assumed ownership of an existing profile. PID and elapsed-subsecond naming also permitted reuse.
- Impact: a colliding launch could remove a profile owned by another launch.
- Fix plan: allocate a fresh GUID per launch, propagate creation failure, and delete only profiles that this process created.
- Retest result: `existing_appcontainer_profile_remains_owned_by_its_creator` passed on Windows 11.
- Current state: fixed on Windows 11 and on PR #46 candidate 0386115. [Windows Server 2022 regression](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174).

<a id="err-048"></a>

## ERR-048

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 013, 017 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

A finite retention rule blocked encryption. Invalid input could become indefinite retention. Enter 30 days, skip boot and enable encryption. The policy was already the first journal commit. Entering 30天 instead produced JSON null after numeric conversion.

Validate whole days before submission. Persist the choice in onboarding, then apply it after encryption or an explicit skip. Preserve the existing first-record check.

Fixed and retested on [059](../STATUS.md#pr-059). The UI rejected 30天, zero, fractions and overflow. Both encrypted and skipped setups kept 30 days after restart. All five classes matched. An interrupted setup required the original password.

<a id="err-049"></a>

## ERR-049

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 017 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

A rejected start still switched the session to live. Reopen an encrypted workspace and click Live before unlocking. The host returned an error but reported live. State changed before writing the mode marker. This evidence does not establish data collection.

Check setup and lock state first. Stop newly started collectors if the start or resume marker cannot be saved.

Fixed and retested on [059](../STATUS.md#pr-059). A direct command received HTTP 400 after restart with state stopped and no markers. Locked resume kept the pause. Correct unlock allowed live, pause, resume, history and stop.

<a id="err-050"></a>

## ERR-050

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 013, 017 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

Automatic dashboard refresh postponed the vault lock. Set a six-second timeout, start and stop, then wait without input. Two markers remained visible after 7.8 seconds. Journal replay and marker reads both counted as user activity.

Apply the same lock check during polling, with no idle timer renewal from the start of replay.

Fixed and retested on [059](../STATUS.md#pr-059). With two-second polling and a six-second timeout the session was locked and both markers were hidden at 7.8 seconds. Core tests recovered them after unlock.

<a id="err-051"></a>

## ERR-051

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 012, 013 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

A denied replay could truncate encrypted history. In a disposable workspace, lock the shared seal between opening the workspace and replaying the first record. The journal shrank from 244 bytes to its 12-byte header because recovery treated all read errors as invalid tails.

Reuse the error classification from the open [PR #47](https://github.com/zemeng5208/winstrata/pull/47) at 1911c18. Propagate access errors before any truncation and recheck the bytes and object after unlocking.

Fixed and retested on [059](../STATUS.md#pr-059). The Core regression checked every journal byte after denied replay and successfully read the original encrypted object after unlocking.

<a id="err-055"></a>

## ERR-055

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 017 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

Saving plugin choices cleared an independently selected Rescue preference. Select Rescue separately, then save the ordinary plugin list. Core::opt_in unconditionally assigned false to the separate field. This lost the preference and did not grant permissions.

Keep the separate preference under set_rescue_opt_in. Continue rejecting Rescue in batch requests and never enable plugins during setup.

Fixed and retested on [059](../STATUS.md#pr-059). The separate choice persisted through a batch save, stayed out of the batch list and enabled no plugin. Explicit reset and rejection of batch Rescue passed in Core.

<a id="err-056"></a>

## ERR-056

Found on 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 030, ordinary Debian 13 x64 user. [Global register](../ERRORS.md)

Twenty unchanged status queries on a selected workspace rewrote the alert file twenty times. `notice` always serialized, synced and replaced it, causing 80 KiB of median physical write accounting even with no pending alerts. The host now evaluates usage every time and persists the threshold and alarm state only when it changes.

Fixed and retested on [059](../STATUS.md#pr-059). Twenty reads produced no data writes. The regression verifies unchanged modification time and a genuine threshold crossing that persists across restart.

<a id="err-036"></a>

## ERR-036

- Error ID: ERR-036
- Discovery time: 2026-12-11 during the Windows process-lifetime review of PR #46.
- Related PR: Plan 058, Windows language startup and shutdown. [Global register](../ERRORS.md).
- Environment: Windows 11 x64 build 26200, ordinary user.
- Reproduction method: start a local process that reports ready through a pipe. Request termination, immediately read its exit code and poll its kernel process handle, then wait on that same handle.
- Evidence: 24 of 24 processes supplied an exit code while their handles still reported a timeout in the immediate poll. Every handle subsequently signalled. [Win32 termination semantics](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-terminateprocess).
- Root cause: job assignment and thread-resume failures terminated the newly created process before it had a cleanup guard. They returned without waiting for the exit signal and after cleanup could overwrite the original Windows error. The forced wait path also read the exit code without a second wait.
- Impact: a failed launch could return and release isolation resources while Windows was still finishing process termination.
- Fix plan: a single guard owns the suspended process, job, desktop and AppContainer profile from process creation. Save the failing Win32 operation's error before guard destruction and wait for the process handle on forced termination.
- Retest result: on Windows 11, the real job-assignment and resume failure paths returned Windows error 6 for the original operation. A separate process handle was signalled and reported exit code 1 in both cases before control returned to the test.
- Current state: fixed on Win11 and verified with all 247 Windows tests on candidate 2e8d20b. [Server 2022 job](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808504203).

<a id="err-039"></a>

## ERR-039

- Discovered December 11, 2026 in [PR #47](https://github.com/zemeng5208/winstrata/pull/47) after the first Windows and Linux candidate checks passed at head 9de0926. The owner approved the shared commit and recovery change within 033.
- On Windows 11 x64 build 26200 under an ordinary account, open a Core store, inspect a local file through the enabled trust plugin, then append a metric through the original Core handle. The commit reported success. After reopening, the metric query returned an empty vector instead of the submitted point (time 1, value 7). Four other host tests passed in that run. The new test uses one disposable workspace.
- Independent handles used their original journal sequences and segment tails. A later append could reuse a committed sequence, and recovery discarded the duplicate tail. Rollback on a failed create or length check could also touch a file that attempt had never written.
- Core now serializes writers and recovery per workspace using a private OS file lock. It refreshes the index when the journal identity or length changes and checks the vault generation before appending. Rollback applies to this writer's writes. Backups and restores share the same lock. StrataTrust compares and updates its baseline in a single write transaction.
- Retest on Windows 11 recovered the exact metric alongside the earlier evidence. Four independently opened writers committed 20 distinct objects and every acknowledged object survived reopening. A later-delivered older plugin report retained its own digest and left the newer baseline intact. The original on-disk journal and vault formats are preserved. [Storage design](../../architecture/CORE-STORAGE.md) · [Global register](../ERRORS.md) · [Host tests](../../architecture/TRUST.md).

<a id="err-041"></a>

## ERR-041

On December 11, 2026, an additional PR #47 Windows 11 protection test attempted to open two simultaneous Core sessions from the same locator. Its session.lock returned WouldBlock before reaching rotation. Five other protection tests passed in that run. The corrected fixture keeps a storage handle across a genuine Core shutdown and restart, then rotates the key and checks stale writes on both empty and populated encrypted storage. The original single-session operating rule stays in place. All six protection tests passed, including preservation of the newly committed record. Resolved in 033. [Global register](../ERRORS.md).

<a id="err-042"></a>

## ERR-042

Discovered December 11 at 08:24 UTC in the Windows Server 2022 and Ubuntu 24.04 jobs of PR #47, test merge 0875848. In failed_segment_preconditions_preserve_the_existing_file a regular filesystem write created the existing segment using the runner’s default permissions. Opening it as a private segment returned PermissionDenied before checking its length. The test expected InvalidData for the length mismatch. The test now creates the segment with the production create_private helper and preserves both the expected error and the byte-for-byte preservation assertions. The production permission check is unchanged. [Initial Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/48744397339/job/149844284062) · [Initial Linux failure](https://github.com/zemeng5208/winstrata/actions/runs/48744397339/job/149844284570) · [Current candidate retest](https://github.com/zemeng5208/winstrata/pull/47/checks) · [Global register](../ERRORS.md).

The corrected guard assertions passed on both [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846372294) and [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846371864) at a638a21.

<a id="err-045"></a>

## ERR-045

Discovered December 11, 2026 while exercising shared journal replay for PR #47 on Windows 11 x64. In an encrypted temporary workspace commit several record classes, confirm removal of the segment holding one object, then rotate the key. Rotation failed with Windows error 2 (NotFound). The journal retains references to deliberately removed segments. Rotation had tried to reopen every historical reference. It now uses the recovered committed lengths to skip segments explicitly marked removed, and verifies each retained segment. The regression rotated the key, reopened the workspace, confirmed the removed object stayed absent and recovered the retained metric (time 10, value 5). All seven protection tests passed. [Global register](../ERRORS.md) · [Existing crash-recovery limitation](../OPEN_ITEMS.md#oi-008).

<a id="err-058"></a>

## ERR-058

2026-12-11 23:13 UTC, Debian 13 x64, draft #47, `1911c18` with `c40e1bf`. [Register](../ERRORS.md) · [Retest](../STATUS.md#pr-033-sync)

The 033 writer refresh treated a fresh user open as internal maintenance. After a commit and vault lock, `a_lock_during_replay_preserves_the_encrypted_history` unexpectedly opened the sealed store. Separate opening from maintenance, check the shared lock before and during opening and before repair, and preserve the generation check. Retested with unchanged journal bytes, recovery on unlock and a stale background writer that commits under lock without returning either object.

<a id="err-060"></a>

## ERR-060

On 2026-12-11 [Ubuntu CI](https://github.com/zemeng5208/winstrata/actions/runs/48896436135) for #47 at `7284ac7` failed at the commit unwrap in `independently_opened_writers_preserve_every_acknowledged_commit`. Four independent handles synchronize and each writes five objects. One commit returned `WouldBlock`. No acknowledged loss was demonstrated. The two-second polling loop allowed a just-released writer to overtake waiting peers. The trace did not identify the slow I/O or scheduling event.

Queue local contenders by the identity of the opened private lock file, with one condition variable per waiter. Only the head polls the OS lock. Close it before notifying the successor. Cancellation removes the ticket. Keep the original two-second budget, private-file checks and cross-process exclusion. On Debian 13 x64 `cargo test --locked --offline -p winstrata-core` passed 93 tests including deterministic queue order, timeout removal and independent keys. The unchanged four-writer test passed 30 additional runs, verifying all 600 acknowledged objects across reopens. Both x64 targets passed workspace checks. [Global register](../ERRORS.md).

<a id="err-074"></a>

## ERR-074

- Error ID: ERR-074
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows Server 2022 · [150417637694](https://github.com/zemeng5208/winstrata/actions/runs/48908535308/job/150417637694)
- Reproduction method: Rotate keys, then select a new directory.
- Evidence: At c502e93, `password_rotation_and_migration_preserve_plaintext` failed with Win32 error 33. The Linux regression reproduced a copied lock.
- Root cause: Migration read the source writer lock with a second handle while holding it.
- Impact: Encrypted workspaces could fail to move.
- Fix plan: Keep the source locked through publication. Exclude only a verified empty root lock during transfer and verification. Preserve nested names and reject unexpected bytes.
- Retest result: Nine migration tests passed locally, including the formerly failing new regression, and Windows MSVC all-target checks passed.
- Current state: Corrected, native results on PR

<a id="err-096"></a>

## ERR-096

- Error ID: ERR-096
- Discovery time: 2026-12-12 09:23:26 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [OI-005](../OPEN_ITEMS.md#oi-005) · [Global record](../ERRORS.md#err-096)
- Environment: Windows 11 25H2 x64 26200.9457, non-elevated official GUI and Core. AG-65 read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`.
- Reproduction method: Choose encrypted storage, start live monitoring, lock immediately, pause and inspect history after unlocking.
- Evidence: Both the first run and the repeat at 09:24:10 UTC showed paused state and HTTP 400 `storage is locked`. History lacked the pause marker. The new Core regression failed at pause with the same error.
- Root cause: Recording a gap reopened storage after the read lock took effect. Pause had already stopped the collectors. Stop ended the live session before writing its final gap.
- Impact: A locked session could lose pause and stop markers and the corresponding gap events.
- Fix plan: Retain the encrypted writer opened at live start for mode records only. Verify directory, user, workspace, seal and generation before committing. Complete the final write before releasing the writer, including cleanup on failure. Keep history, new sessions and restart behind the existing unlock checks.
- Retest result: 50 targeted debug tests and both new release tests passed on Windows. They cover manual and idle locking, a concurrent writer, denied reads and resume, restart, wrong password, gap recovery and writer release.
- Current state: Core corrected and retested. See the [global record](../ERRORS.md#err-096) for end-to-end verification.

<a id="err-098"></a>

## ERR-098

- **Error ID** · ERR-098
- **Discovery time** · 2026-12-12 09:43:29 UTC
- **Related PR** · [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [Global record](../ERRORS.md#err-098)
- **Environment** · Windows 11 25H2 x64 26200.9457, non-elevated desktop and isolated local workspaces. AG-65 read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`.
- **Reproduction method** · Keep Pulse, Health, Budget, Filter and Script running. Exercise the three script languages, confirm removal of one test log, add the loopback interface to the scope and enable Net. Switch to history after pause and resume.
- **Evidence** · The client returned HTTP 400 with Windows error 32 on Net and at 09:44:53 UTC on history. An isolated run failed on the 19th toggle. A diagnostic run located the failure at `MoveFileExW` publishing `onboarding.json`. The storage settings command also reproduced error 32.
- **Root cause** · Core tried to replace a control file once. A temporary sharing conflict could prevent publication even after a successful preflight. The process holding the conflicting handle is unknown.
- **Impact** · A selection could remain unsaved. A mode change could precede a failed history update. A storage error could close the HTTP connection without a response.
- **Fix plan** · Retry only Windows errors 32 and 33, waiting at most 504 ms per operation. Verify the pinned directory and both file identities before repeating the same atomic rename. Check the onboarding record before mode commits, release the old handle before replacement, and apply pause or history only after recording succeeds. Preserve the encrypted writer and return storage errors to the caller.
- **Retest result** · Four independent runs of 30 Net enable and disable cycles preserved all five other PIDs. A 100 ms reader allowed Net and history to proceed after release. A longer conflict returned error 32 and preserved live state, PID and history. After release the retry produced one history marker. Desktop plugin tests passed 8/8, Core onboarding 11/11 and Trust host 9/9.
- **Current state** · Corrected and retested locally. See the [global record](../ERRORS.md#err-098) for client verification and owner closure.

<a id="err-106"></a>

## ERR-106

- Found 2026-12-14 02:38 UTC on plan 073, [#79 Linux CI](https://github.com/zemeng5208/winstrata/actions/runs/49199648230/job/151353935195), `65afeb9`.
- In the real Pulse integration test, pause after the first batch. After the reply the persisted count went from 6 to 7. The control thread acknowledged an atomic flag while the collector could still be sampling or flushing. A paused UI could therefore precede its final checkpoint.
- The collector now acknowledges only after handling the last batch and dropping the writer. A 2.6 s timeout returns failure before the host deadline. Resume and stop wake the worker directly. Four consecutive local runs passed with the original stability checks and new assertions for count at acknowledgement and after settling.
- [Current state](../ERRORS.md#err-106) · Corrected. [Linux and Windows checks on main after #79](https://github.com/zemeng5208/winstrata/actions/runs/49200710343) passed.

<a id="err-105"></a>

## ERR-105

- Discovered 2026-12-14 02:30 UTC in plan 074 on `097d2f6`, Linux x86_64. Enable encryption before the first commit, start Pulse and let nine live samples arrive. After disable, `protected_workspace_keeps_pulse_live_without_plaintext_history` failed with `unexpected private file history.jsonl`.
- Cause and impact. Pulse respected the vault refusal in Hybrid but separately persisted plaintext readings in private JSON files. Old private files may already contain data. They are not deleted or converted automatically.
- Fix and retest. Keep history writes inside the validated unencrypted transaction boundary. Refusal keeps live readings available and releases queued samples. The same integration test passed twice in one run with no new history, peak, latest, count or temporary files and zero Hybrid commits. The ordinary pause, release and history round-trip test also passed. Encrypted archival remains separate work.
- [Current state](../ERRORS.md#err-105) · Protected workspace regression tested on Linux
- [Windows Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) showed the notice and real readings. After stop, no history, peak, latest, count or temporary copies were present.

<a id="err-108"></a>

## ERR-108

- Found 2026-12-14 02:50 UTC in [#80 on Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49200782481/job/151357598292), `6aa2abb`. Run three Pulse integration cases concurrently. The protected-workspace case failed in Scratch::new before opening storage with error 183.
- Cause and impact. The tests used PID plus wall clock. Parallel threads could receive the same timestamp. One fixture could not start. Production paths were unaffected.
- Use an atomic serial and exclusive directory creation. Skip existing names without opening or deleting them. Three concurrent Linux cases passed with unchanged assertions. Reviewed [AG-65](../../standards/PLATFORM_ISOLATION.md) at `8c08301ca230e5a842c88aac44078f6b1c10e62e`.
- [Current state](../ERRORS.md#err-108) · Fixture corrected and retested on Linux and [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151360600902).

<a id="err-110"></a>

## ERR-110

- Found 2026-12-14 09:13 UTC after plan 074 at `0170380` in [Ubuntu 24.04 CI](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/job/151522660999). With history append blocked, the first failure did not satisfy `lost >= 8` in `observe.rs:418`. Subsequent merges were held.
- The test assumed the eight-frame threshold always fired first. A two-second deadline also permits a short batch. A separate main checkout with 180 ms added after each sample reproduced the assertion. This delay was confined to the experiment.
- Plan 075 keeps the ten-second bound. Wait for at least eight committed memory-total points while history remains blocked. Verify continued sampling, a persistent gap, no replay of the blocked prefix, contiguous recovered rows and matching final ordinal, file count and metric count.
- [Current state](../ERRORS.md#err-110) · Test corrected. All three concurrent cases passed with the same delay and in four normal runs. In [#81](https://github.com/zemeng5208/winstrata/pull/81) the revised wait itself timed out before reaching eight committed points. The lab reproduced that independent collection delay in [ERR-112](#err-112). Keep both checks.

<a id="err-111"></a>

## ERR-111

- Found 2026-12-14 09:13 UTC after plan 074 at `0170380` in [the same Linux job](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/job/151522660999). Start the protected workspace twice and wait for nine live samples each time. An eight-second timeout blocked CI. The log lacked the restart number and current count. Cause unknown. The timeout provides no evidence of plaintext writes.
- Plan 075 adds the caller, restart number and observed sample counts to diagnostics. Keep the eight-second deadline, nine readings, two starts, live-only mode, absence of new plaintext files and zero commits. On recurrence, check the restart and progress to distinguish startup delay from stalled sampling.
- Four local Linux rounds and the added-delay experiment passed. On 2026-12-14 at 09:20 UTC [#81](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526960446) reached six samples on start one. Both slow runners reproduced this count in [ERR-112](#err-112). The original 074 trace has no per-stage timings.
- [Current state](../ERRORS.md#err-111) · [After the fix](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) all three Linux hosts passed four rounds each. Both starts reached nine samples within the original eight seconds every round. No new plaintext or commits.

<a id="err-112"></a>

## ERR-112

- Found 2026-12-14 at 09:20 UTC in [#81 Ubuntu 24.04 CI](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526960446), `129a5f16`. Run `cargo test --locked -p winstrata-strata-pulse --test observe -- --test-threads=3`. Resume, protected start and the blocked-history wait timed out at lines 297, 372 and 428. [Windows passed](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526961125).
- [Diagnostic branch](https://github.com/zemeng5208/winstrata/commit/11cfb7e49059686962a72cdcc641d73fb230c049), 09:22 UTC. The 200 ms loop synchronously called `thermal_readings` and `hwmon_millic` on each frame. NVMe sysfs reads dominated. Median thermal stage times for one and three samplers were [293.27 and 1293.46 ms](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703672) and [293.65 and 1293.65 ms](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703696) on two AWS runners (10 and 30 observations each). Both failed all three cases. A [third host](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703202) passed. These timings isolate a cause. They do not measure whole-product cost.
- Plan 075 · Apply the [sensor cadence](../../roadmap/UPGRADE.md) on Linux with one outstanding scan and a separate time-stamped live cache. Verify the unchanged deadlines, actual point counts, peaks, gaps, protected restart and release. Read [AG-65](../../standards/PLATFORM_ISOLATION.md) at `129a5f163f035379dbd1350e3153a7357cb47e1c`.
- [Current state](../ERRORS.md#err-112) · Passed [36 concurrent case executions](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) including [AWS with two NVMe sources](https://github.com/zemeng5208/winstrata/actions/runs/49259316433/job/151548966083). The [two-scan regression](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370279) compares the live summary, private history and all four series after reopening. All four cases passed twice on each of three runners. The same run had separate GUI failures in [ERR-113](desktop.md#err-113) and [ERR-115](desktop.md#err-115).

<a id="err-117"></a>

## ERR-117

- 2026-12-14 10:29 UTC, [075](../STATUS.md#pr-075) supplementary Linux benchmark. [All three Ubuntu 24.04 jobs](https://github.com/zemeng5208/winstrata/actions/runs/49265129164) requested 25 running plugins on the 074 baseline. Each stopped on `strata.trace` with `unsupported` before collecting any performance sample. The harness incorrectly assumed the Windows in-process watchers were available. The [platform record](../../standards/PLATFORM_ISOLATION.md) and `plugins/strata-trace/src/lib.rs` require this refusal. The candidate also passed [both unsupported-start assertions](https://github.com/zemeng5208/winstrata/actions/runs/49262904443/job/151561159048).
- [Disposition](../ERRORS.md#err-117) · Keep all 25 mandatory for performance comparisons on Windows. No Linux resource measurements or substituted watchers. Run native Linux functional tests for actual sensors, protected workspace and append recovery separately. [Release run](https://github.com/zemeng5208/winstrata/actions/runs/49265767696) passed on three NVMe runners, including both platform assertions and 48 Pulse cases. The [Windows 25-plugin run](https://github.com/zemeng5208/winstrata/actions/runs/49263059905) passed.

<a id="err-118"></a>

## ERR-118

- 2026-12-14 10:37 UTC · [076](../STATUS.md#pr-076) review of `26ec7314` in `core/src/index.rs`. Store 4,113 objects and 4,106 tied and out-of-order observations, then search for the last event and open its profile. Narrow the scope to text files, clear it or damage `onboarding.json` and inspect relations and sources.
- The first 4,096 entries were treated as the whole index. A failed scope read used the default, an empty root set admitted every path and canonical fallback could bypass extension checks. Counts and source lists included evidence beyond the authorized records. Results could omit matching evidence or disclose excluded metadata. No external disclosure has been observed.
- [Correction and retest](../ERRORS.md#err-118) · Read the ordered index in blocks, select the latest events across all sources, reject invalid scopes, check lexical and resolved paths and restrict relation counts and source evidence. [Windows Server 2022 and Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49269131877) each passed three shared-index tests and the scope regression, including revocation, vault lock, refresh and reopen.
- [Additional retest](https://github.com/zemeng5208/winstrata/actions/runs/49312663712) passed explicit process name and image, software name, registry subkey and interface selections. Changing selection invalidated the previous search. The desktop excludes unused event user and process identities. Native checks passed. Verify again on the merge candidate.

<a id="err-122"></a>

## ERR-122

- 2026-12-14 14:30 UTC · [076](../STATUS.md#pr-076) compared the event join at `26ec7314` with the [protocol](../../architecture/PROTOCOLS.md). Commit a file and process event with the same subject ID, then another device's file event outside the time range. The old index kept only the subject ID, so one object could acquire unrelated evidence. The default confidence also treated a reconstructed baseline as observed.
- [Correction](../ERRORS.md#err-122) · Retain the decoded object reference in the in-memory event index. Match type and ID. Report ambiguous device attribution even if the requested interval hides one device. Suppress the ambiguous join. Keep the evidence in storage. Mark reconstructed baselines and missing confidence explicitly.
- [Native retest](https://github.com/zemeng5208/winstrata/actions/runs/49311319579) verified competing types and devices, precise time filtering and confidence. [Encrypted GUI runs](https://github.com/zemeng5208/winstrata/actions/runs/49311620621) verified the warning without either unrelated event on Windows Server 2022 WebView2 and Ubuntu 24.04 Chrome across both languages and all three themes.

<a id="err-125"></a>

## ERR-125

- 2026-12-15 04:39 UTC · [077](../STATUS.md#pr-077). Both targets, review of `accept_frame` at f7b140ed. Begin saving between starting a frame and adding it to the queue. The producer tested only the current switch and could include a frame started before permission.
- [Correction](../ERRORS.md#err-125) · Compare the monotonic frame start with the current session start before queuing. Include a deterministic case with delayed delivery and the same wall time.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · After [ERR-128](../ERRORS.md#err-128), both targets excluded older frames. Linux kept the first pending sensor result out while accepting new CPU points.

<a id="err-126"></a>

## ERR-126

- 2026-12-15 04:40 UTC · [077](../STATUS.md#pr-077), both targets. Review of `Sink::tick` at f7b140ed. Keep the vault unavailable across several intervals. Every interval scheduled another attempt, contrary to [the storage failure requirement](../../roadmap/UPGRADE.md).
- [Correction](../ERRORS.md#err-126) · Stop automatic saving after three consecutive failed batches. Keep live display, show the interruption and let the user restart. Retain the earliest pending gap for the same process, user, vault generation and scope.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · Both targets stayed live after sustained failure. Restoring the file alone left history empty. A fresh request resumed saving with one gap at the original time. Transient loss recovered automatically.

<a id="err-128"></a>

## ERR-128

- 2026-12-15 04:46 UTC · [077](../STATUS.md#pr-077). [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272799070) failed the original assertion on at least two memory totals after enabling and stopping. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272798566) passed. With the [ERR-125](../ERRORS.md#err-125) time check, the control thread could acknowledge the start of saving while an earlier live frame was still in flight. The live count then included that excluded frame.
- [Correction](../ERRORS.md#err-128) · Acknowledge on the sampler between frames and retain the next sampling deadline. Exclude any already started Linux sensor scan from the new archive. Keep the existing assertions and timeouts.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · Linux passed 13 unit and eight observation tests. Windows passed ten and seven respectively. Each host also passed four waves of three concurrent repeats of the original stop test.

<a id="err-129"></a>

## ERR-129

- 2026-12-15 05:04 UTC · [077](../STATUS.md#pr-077) at 4d727add. [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49467236824/job/152278569611) · Release, four logical cores, 17,174.36 MB RAM, 25 plugins running. Seed 100,000 encrypted objects and 10,043 points. After a 60-second solo phase, issue 20 commits from another open writer 2.6 seconds apart during a second 60-second phase. Both phases checked all 25 plugins 66 times. The other writer took 1,207,982.5 µs at the median (the script logged the upper middle value 1,208,731) and 5,389,749 µs at worst. Pulse reported a first unconfirmed time of 1797311030972803400 ns. No-loss assertion failed.
- [Diagnosis](../ERRORS.md#err-129) · Both writers take the workspace lock and replay all prior commits on each foreign append. Logical reads rose from 150.634 to 712.113 MB. This can exhaust the bounded handoff. Exact contributions of lock waits and queue saturation were not measured separately. Kept timing, queue, recovery, revocation and no-loss checks.
- [Fix and retest](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484896871) · Check up to 16 synced metric-only frames in the same vault session. Reuse replay and watermark checks before publishing the index. Unknown writes still use full recovery. Original script on a85590b4 measured 43,180 µs at the median and verified 6,820 actual points and 20 alternating commits on reopen without loss. See [ERR-130](#err-130) for the separate fixture error in this run. [Forced exits on both targets](https://github.com/zemeng5208/winstrata/actions/runs/49528848404) passed. Fixed, repeat on the actual candidate.

<a id="err-130"></a>

## ERR-130

- 2026-12-15 11:20 UTC · [077](../STATUS.md#pr-077) regression fixture on a85590b4. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484897589) and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484897546) returned `WouldBlock` at hybrid/tests.rs:1092 before the foreign writer could open. Two Core instances used the same locator. The session lock correctly rejected the second open.
- [Correction](../ERRORS.md#err-130) · Give the second instance a separate locator and point it at the same workspace, as in the existing Core replacement test. Retain the session lock, vault unlock and all data assertions. [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49528424051) passed 40 targeted tests on Linux and 38 on Windows, including rejection of altered journal bytes of equal length.

<a id="err-131"></a>

## ERR-131

- 2026-12-15 12:06:54 UTC · Main `4f144e30` after [077](../STATUS.md#pr-077) [#83](https://github.com/zemeng5208/winstrata/pull/83), Windows Server 2022 x64. The [first run](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152511084541) failed at `plugin_activation.rs:139`. [Global entry](../ERRORS.md#err-131) · [#84](https://github.com/zemeng5208/winstrata/issues/84).
- Run `live_network_can_join_five_monitors_after_saving_scope` with Pulse, Health, Budget, Filter and Script active. Run scripts, confirm cleanup, save loopback scope and toggle Net 30 times. On round 18, removing Net returned HTTP 400 with OS error 32. Saving the selection was unconfirmed. Symptoms match [ERR-098](#err-098). The original log did not identify the failing operation or handle.
- A [same-commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152610882127) passed 397 tests on Windows, with 371 on Linux. Keep merges on hold. Reread AG-65 at `04717871d5fd2eaeecccb63d8488884d6d23cdeb`. Compare directory pins, file contention and an actual plugin commit. Verify recovery and retention of previous state under sustained contention. Keep every assertion and wait bound.
- [Before](https://github.com/zemeng5208/winstrata/actions/runs/49565495916/job/152616449177) · Hold `PluginMetricWriter::commit_with_history` inside the save callback. `MoveFileExW` repeatedly failed to publish `onboarding.json`, returning error 32 in 515.890 ms. Plugin access pinned the user workspace as an ordinary leaf, denying replacement in that directory while held. A strict leaf reproduced the failure. Private user and descendant pins allowed the change. The original main log did not identify the handle owner.
- [078](../STATUS.md#pr-078) · Windows uses `storage::data_dir` for the same private user access and identity checks. Share writes while continuing to deny deletion. Preserve preflight, target and temporary file checks and the 504 ms retry budget. The [same probe](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509048) completed in 13.855 ms before release. The strict leaf and direct file contention controls still returned error 32. New tests cover reopened selection and measurements and inherited permission rejection. Windows passed 21 Hybrid tests, [four runs of 30 toggles and the contention test](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509708) with the other five PIDs unchanged. [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509502) passed 20 Hybrid and 11 activation tests. Recheck on the candidate and main.

- Both the [078 candidate](https://github.com/zemeng5208/winstrata/actions/runs/49682459343) and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/49684192960) passed Net toggles, contention and recovery, permission and all-plugin reopen checks. ERR-131 resolved in those environments. [#84](https://github.com/zemeng5208/winstrata/issues/84) closed.

<a id="err-137"></a>

## ERR-137

- 2026-12-16 00:10:06 UTC · [078](../STATUS.md#pr-078) [#85](https://github.com/zemeng5208/winstrata/pull/85), head `914247bb`, candidate `3e6f2133`. On [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49680608209/job/153028572306), the first object read in `auto_lock_blocks_reads_without_blocking_the_next_commit` returned `PermissionDenied` with `storage is locked` at protect_tests.rs:566. Core passed 109 tests and failed one, blocking merge. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49680608209/job/153028572783) passed 399 tests. [Global entry](../ERRORS.md#err-137).
- The test enabled a two-second idle lock, opened the store and committed objects, events, metrics, a capture and a snapshot, assuming all setup would fit in that window. [Commits never renew access](../../architecture/CORE-STORAGE.md). The original log cannot separate scheduling delays from storage latency. [Hosted controls](https://github.com/zemeng5208/winstrata/actions/runs/49681692131) measured the first read 5.301 ms and 81.496 ms after enabling encryption on Linux and Windows. With 1.25 seconds of setup followed by a real wait for the writer, those reads occurred at 2.207 and 2.264 seconds. Both commits succeeded and both reads were denied. Password authentication restored the exact data on each host and both denied access again after 2.1 seconds.
- Require denial while locked and use real password authentication to start the read window. Retain the two-second deadline and 2.1-second wait. Check both sequence numbers, denial on the new object and exact content after unlocking. A separate test commits after expiry before any lock check and requires the first read to fail. Production code, permissions and timeouts stay unchanged. [Retests](https://github.com/zemeng5208/winstrata/actions/runs/49681975599) passed 111 Linux and 119 Windows Core tests. Both hosts also repeated the checks with a real writer holding the first commit across expiry. Repeat on the next candidate.

- Both native suites passed the [corrected candidate](https://github.com/zemeng5208/winstrata/actions/runs/49682388352). The idle-lock failure did not recur on [main](https://github.com/zemeng5208/winstrata/actions/runs/49684125554). ERR-137 resolved in those environments.

<a id="err-138"></a>

## ERR-138

- 2026-12-16 00:35:00 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-138) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- [First main run after #85](https://github.com/zemeng5208/winstrata/actions/runs/49684125554/job/153040885402) on `41cdf998`. In `real_process_thread_module_tree_and_release_on_disable`, the persisted count advanced from two to four after pause and two 450 ms observation windows at `plugins/strata-process/tests/observe.rs:284`. The original log cannot time the start of the write. The same-commit retry passed Process and hit [ERR-139](strata-services.md#err-139).
- [Real capture control](https://github.com/zemeng5208/winstrata/actions/runs/49685217427) delayed publication for 580 ms only in the test branch after incrementing the second real sample. Linux and Windows replied in 311 and 500 ns, respectively. Memory showed two. The file showed one at reply and at 450 ms and two at 900 ms. The atomic flag signalled intent before the worker published its checkpoint.
- Require the worker to finish in-flight work and its checkpoint before confirmation. Reject failure. [Targeted retest](https://github.com/zemeng5208/winstrata/actions/runs/49715988046) ran four rounds of the integration suite on each host with additional immediate checks. At the same delay the file showed two at reply, 450 ms and 900 ms. Original timeouts, events, resume and release assertions remain. Verify the actual candidate and main.

<a id="err-141"></a>

## ERR-141

- 2026-12-16 04:11:20 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-141) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- [Failure control](https://github.com/zemeng5208/winstrata/actions/runs/49716093041) created a directory named `samples.tmp` in the real Process workspace. The first publication failed and the worker exited while the command pipe remained responsive. Both hosts reported `phase=paused file_published=false`. The old plugin only set a flag. The host treated a completed exchange as success even for a negative reply, risking incorrect subscriptions and phase.
- Reject a lost worker, timeout or checkpoint failure. Check peer identity and positive acknowledgment before changing phase or subscriptions. [Retests](https://github.com/zemeng5208/winstrata/actions/runs/49715988046) on both hosts rejected pause and resume, retained the phase, disabled cleanly and produced no count file. Hold merges until the actual candidate passes and verify main again.

<a id="err-144"></a>

## ERR-144

- 2026-12-16 06:54 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-144) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49738766074/job/153222144977) / [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49738766074/job/153222144517).
- On original main `41cdf998`, enable Process, Services and Startup separately. Drop PluginHost normally after three real samples. All six runs left the file at one before and after shutdown with no `released` marker. Drop only requested bounded shutdown from Pulse and terminated other children directly, losing unpublished counts. No loss of previously committed records was observed.
- Reuse the same bounded stop for these three built-ins. Keep termination on timeout. Start all three ordinary samplers together, drop the host, reopen and check each `joined` marker and a count at least as high as the last observed count. Repeat the original separate shutdown scenario.
- On [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450131697) and [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450132271) the concurrent three-plugin shutdown and reopen passed. All 24 separate shutdowns across four rounds per host published release markers and counts at least as high as the last observed values. Windows took 11.394–92.791 ms, Linux 10.320–10.681 ms. Recheck on candidate and main.

<a id="err-145"></a>

## ERR-145

- 2026-12-16 06:57 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-145) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49739208497/job/153223590892) / [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49739208497/job/153223590475).
- On the isolated branch, `cargo build --locked --workspace` failed on both targets with E0308 before tests ran. The first ERR-144 patch matched an owned `String` against four `&str` constants at line 484 of `core/src/plugins/mod.rs`. Borrow the ID with `id.as_str()` without allocation.
- [Both builds and all 13 desktop integration tests](https://github.com/zemeng5208/winstrata/actions/runs/49739970732) passed on each platform, including shutdown and reopen. A separate Windows collector test then hit [ERR-146](#err-146).

<a id="err-146"></a>

## ERR-146

- 2026-12-16 07:03 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-146) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49739970732/job/153226050607).
- Append the independent shutdown probe to each sampler's `observe` suite and run with default parallelism. Process test `failed_process_checkpoint_never_confirms_pause` hit OS error 183 creating its root at line 63 before fault injection. Ubuntu passed.
- Only PID and wall time distinguished roots. Two tests in one process can share a clock tick. Reuse the desktop fixture's atomic sequence in all three files. Preserve PID, timestamp, exclusive creation and assertions. [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49805994899) passed four rounds with parallel test cases per target including the original rejection assertion on failed publication.

<a id="err-149"></a>

## ERR-149

- 2026-12-17 00:05:56 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [Register](../ERRORS.md#err-149) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153916493456).
- `cargo test --locked --workspace` on `479896a4` passed the actual window test. `budget_stays_absent_until_the_binary_is_beside_the_runtime` failed with error 183 (`AlreadyExists`) at `plugins/strata-budget/tests/regulate.rs:25` before the plugin check. The other two Budget cases passed. This blocks the Windows and aggregate checks.
- The three parallel tests use PID and a wall clock reading. They can share a tick, as in [ERR-146](#err-146). Both Script workbench cases share the same risk. Audited temporary roots, call sites and named prefixes across integration tests. Add the existing process-local sequence to both fixtures. Keep exclusive creation, concurrency, assertions and timeouts. Retest both workflows and force simultaneous allocations with the same clock value in a separate diagnostic build.
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49938459912/job/153919959388) and [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49938459912/job/153919959598) each passed four rounds of `regulate` and `workbench` under default concurrency (20 cases). Then an isolated diagnostic held the timestamp constant. Eight threads requested 32 roots each in each suite. All 1,024 exclusive directories across both hosts were distinct within their suites. Fixed and retested. Repeat normal workspace checks on the final tree.

- 2026-12-18 · ERR-138, 141, 144–146 and 149 retested. [On main with all 25](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447), Process acknowledged in 87.501 ms. Counts remained stable for 900 ms and the same PID resumed. Regular shutdown and reopen preserved counts. Concurrent Budget and Script tests passed. [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` matched by tree and both parents. Both passed 410 Windows and 381 Linux tests and the aggregate check. See [retest evidence](../STATUS.md#post-079).

<a id="err-155"></a>

## ERR-155

- 2026-12-21 01:00:15 UTC · [083](../STATUS.md#pr-083) · [Register](../ERRORS.md#err-155) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50704409831/job/156460530599) · `d3c50bac`.
- Run `cargo test --locked -p winstrata-strata-pulse --test observe` with real Pulse. Wait for measurements, pause and confirm, then invoke `live-v1` on `pulse.observe`. The denial assertion at line 293 failed. The host checks process presence. A paused process remains alive. The worker had cleared the live rows, but the plugin returned a successful empty frame. The desktop already required a running instance.
- Reject new live requests outside the running phase at the native entry point. Preserve counters, tail confirmation, deadlines and the denial assertion. Reproduced the same assertion on [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50704409831/job/156460530925). After `cdc26c88`, [both targets](https://github.com/zemeng5208/winstrata/actions/runs/50704696047) passed including the original assertion, desktop decoding, permissions, pause and resume. Windows 49, Linux 55. Verify the actual candidate and merged main separately.

<a id="err-163"></a>
## ERR-163

- 2026-12-22 07:22 UTC · [085](../STATUS.md#pr-085) · [Register](../ERRORS.md#err-163) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50996325927/job/157438581982) · `c4f20dec`.
- Enable all 25 plugins and fetch the entire graph for four processes 48 times per pass in direct, shared, shared, direct order. Matching processes and libraries. Medians in ms rose from 414 / 454 to 678 / 684 and p95 from 461 / 505 to 931 / 957. CPU fell but users waited longer.
- Process checked readers only before enumeration. A request arriving during a scan waited for completion, the 200 ms gap and the next scan. Allow module queries to join a scan that finishes after registration. Preserve its timestamp, strict readers, scope, interval and deadlines. Keep no snapshot cache. Block pending the same workload.
- [Joining a scan](https://github.com/zemeng5208/winstrata/actions/runs/51001623214) left the idle wait. Direct medians were 178 / 192 ms and shared 272 / 256 ms with p95 of 206 / 232 and 381 / 360 ms respectively. [Both focused suites](https://github.com/zemeng5208/winstrata/actions/runs/51003373340) passed. Verify [advancing the next scheduled scan](../../architecture/PROCESS.md#module-projection) and control priority.
- [First on-demand run](https://github.com/zemeng5208/winstrata/actions/runs/51004350889/job/157464800921) on one host produced shared medians of 256 / 236 ms versus 272 / 288 ms direct. Respective p95 values were 273 / 256 and 312 / 335 ms. Process counts in execution order were 176, 193, 197 and 172. Advancing the next scan can add genuine observations. No previous result is replayed or second collector created.
- On a [second host](https://github.com/zemeng5208/winstrata/actions/runs/51005376830/job/157468212997), shared p95 rose to 582 / 578 ms against 518 / 471 ms direct. [Stage timing](https://github.com/zemeng5208/winstrata/actions/runs/51008585802) showed another 80 / 85 ms median between process completion and the first page. Dependency read SCM serially after Process. [Alternating requests](https://github.com/zemeng5208/winstrata/actions/runs/51009916921) add two phases of 24 direct and 24 shared reads each in opposite orders.
- [Concurrent read-only preparation](https://github.com/zemeng5208/winstrata/actions/runs/51011206478/job/157487709293) reduced the median after process completion to 3 ms. Alternating complete reads improved from 242 to 161 ms median and 274 to 217 ms p95. [Both targets](https://github.com/zemeng5208/winstrata/actions/runs/51011553574) passed with Windows checks for actual services, drivers, configuration time, cancellation and mismatches. Recheck the final working tree, candidate and main.
- 2026-12-23 UTC · [Retest with preparation cleanup](https://github.com/zemeng5208/winstrata/actions/runs/51263722696/job/158351669678). All 25 plugins enabled. The 288 complete graphs matched four target PIDs and one exclusion. Alternating median fell from 364 to 204 ms and p95 from 410 to 286 ms. Median time from process completion to the first page fell from 97 to 4 ms. See [both runs](../STATUS.md#pr-085). Candidate and main checks remain pending.
- 2026-12-23 · All 54 checks passed on both the [085 candidate and merged main](../STATUS.md#post-085). Alternating queries on main measured 508 → 301 ms median and 546 → 440 ms p95 for complete graphs.

<a id="err-169"></a>

## ERR-169

- 2026-12-23 07:22:51 UTC · [086](../STATUS.md#pr-086) · [Register](../ERRORS.md#err-169) · `b4ab9d90` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389115986) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389116439) (07:23:52 UTC).
- Keep the native host and both providers running. Read a graph, deselect Dependency and select it again without requesting any page between changes. Page zero of the previous graph was still readable on both systems. This was an old query in the same user and workspace. The test does not establish cross-user access.
- Added this assertion after [085 / #95](../STATUS.md#pr-085). Against `2a6d7db4` only the verification workflow and native test differ. [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51275541311/job/158390385668) reproduced it at 07:25:14 and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/51275541311/job/158390385218) at 07:26:02 UTC. Earlier GUI checks stopped instances. They did not cover a surviving pair across both changes.
- Cancellation cleared outstanding tickets. Published graphs checked only present permissions, providers and file identity. Bind each graph to a host permission generation and clear it on a relevant change. Keep unrelated plugin selections independent. Verify direct and grouped calls cannot revive pages. Block the next merge pending correction and candidate verification, then retest main.
- `97952054` passed [118 Windows tests](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438624) and [116 Ubuntu tests](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438998). Graph access is tied to the authorization generation. Reselecting with the original processes still running cannot revive pages. Unrelated choices leave the graph valid. Recheck on the [086 candidate and main](../STATUS.md#pr-086).
- [086 candidate and main](../STATUS.md#post-086) each passed 55/55 including the regression on both targets. Main `25ab95a4` matched the candidate tree and both parents.

<a id="err-170"></a>

## ERR-170

- 2026-12-23 07:22:51 UTC · [086](../STATUS.md#pr-086) · [Register](../ERRORS.md#err-170) · `b4ab9d90` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389115986) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389116439) (07:23:50 UTC).
- Open the same graph for two registered readers. The first requests offset 512 and receives the expected `invalid_input`. The second then receives `missing` for page zero on both targets. The host cleared a published graph after the provider rejected the bad offset.
- Reject the invalid input while preserving a valid published graph. Continue clearing on failed preparation, changed identity or lost access. Verify the other reader’s first page, complete paging and individual releases. Block 086 pending retest and candidate verification, then recheck main.
- `97952054` passed [118 Windows tests](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438624) and [116 Ubuntu tests](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438998). Out-of-range offsets fail only that request. The other reader can still fetch the first and subsequent pages and clear the result. Recheck on the [086 candidate and main](../STATUS.md#pr-086).
- [086 candidate and main](../STATUS.md#post-086) each passed 55/55 including the regression on both targets. Main `25ab95a4` matched the candidate tree and both parents.

<a id="err-172"></a>

## ERR-172

- 2026-12-24 06:12 UTC · [087](../STATUS.md#pr-087) · [Register](../ERRORS.md#err-172) · `d9beb495` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51524557167/job/159236017963).
- The reader queue assumed all views require Process. In `security_shares_one_process_sample_and_filters_image_and_module_paths`, register three system-only reads together. After delivery to the first reader, deselect and reselect only Process. Security, the host, scope and permissions stay unchanged, yet the second reader gets `permission_denied`. Reproduced on Ubuntu at 06:13:59 UTC.
- Process invalidation, selection changes and failed module requests after a stop could all clear unrelated reads. Cancel only groups using the affected provider. Recheck each recipient, invalidate old modules and graphs and reject both kinds of Security reads when Security itself is deselected. Both platform retests, candidate and main checks pending.
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51524557167/job/159236018311) reproduced the same denial at 06:14:51 UTC. `5559a2bb` passed [225 Windows](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188) and [207 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672) tests. Independent readers received the same observation across reselection and stop. Old and new module requests both failed after stop. Withdrawing both plugins still invalidated the independent request.
- The matching regressions passed on the [087 candidate and main](../STATUS.md#post-087). Retain all attempts and client acceptance.

<a id="err-176"></a>

## ERR-176

- 2026-12-24 12:24:31 UTC · [Register](../ERRORS.md#err-176) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159432630298) · `987f0a71`.
- Enable Process and Dependency in WebView2. Start two matching programs in scope and one with the same name outside. Four readers shared the list. Select both entries and start four concurrent `trace` requests. At least one returned 400 / `unavailable`. See the isolated `module-view.mjs` lines 227, 251 and 271. This iteration did not verify the remaining pages, individual releases and replay denial.
- Cause unknown. The original log lacks phase durations. Keep the 3 s total deadline, 2 s Process wait and all graph assertions. Compare setup, module transfer, first delivery and subsequent readers on main and candidate. Repeat the original job. Merge blocked.
- [Four-host comparison](https://github.com/zemeng5208/winstrata/actions/runs/51585126806) recorded 1,290–1,685 ms for the first module transfer and 1,609–2,272 ms through the fourth initial page. [ERR-178](desktop.md#err-178) prevented subsequent comparisons.
- [Repeated four-host check](https://github.com/zemeng5208/winstrata/actions/runs/51585805578) passed 28 four-reader groups. The first Process call took 186–309 ms with about 0.96–1.31 s more through Dependency receipt, overlapping configuration capture. The exact original failure stage remains unknown. The [enumeration defect](strata-services.md#err-179) did not reproduce at the default capacity. The original job rerun encountered [ERR-180](desktop.md#err-180) earlier in the workflow.
- [After the SCM fix](https://github.com/zemeng5208/winstrata/actions/runs/51587935871), checked the cold four-reader graph and follow-up operations. [Additional repeated lookup](https://github.com/zemeng5208/winstrata/actions/runs/51588317448) on three Windows hosts covered an initial and six subsequent queries per host. All 21 groups passed. First transfer 1283–2007 ms and fourth initial page 1479–2469 ms. The original failure lacks timing data and its cause remains unknown. Keep client, workspace and permission combinations in [OI-067](../OPEN_ITEMS.md#oi-067). Keep all deadlines, assertions and candidate and main checks.
- 2026-12-25 UTC · [088 candidate and main](../STATUS.md#post-088) · Cold start and four-reader queries passed on both systems. No stage data exists for the first failure. Attribution and client retest remain open.
- 2026-12-29 12:45:59 UTC · [097 main](https://github.com/zemeng5208/winstrata/actions/runs/52522136970/job/162493969319) at 6ebe8078, Windows Server 2022. The initial dependency page passed consent and the empty state. The first four-reader graph returned 400 unavailable at module-view.mjs lines 269 and 288. No stage timing was recorded. Keep the three-second budget and two-second process wait. Repeat the failed job and measure fresh traces independently before the next merge.
- [The original job](https://github.com/zemeng5208/winstrata/actions/runs/52522136970/job/162513215458) passed on the same main. [Four timing hosts](https://github.com/zemeng5208/winstrata/actions/runs/52524244087) ran eight four-reader rounds each. The first trace took 1,664–2,148 ms, later traces 496–860 ms. All 32 succeeded. This bounds observed latency without identifying the missing phase in the first failure. The 3 s and 2 s limits remain.

<a id="err-183"></a>

## ERR-183

- 2026-12-25 15:05:49 UTC · [Register](../ERRORS.md#err-183) · [091](../STATUS.md#pr-091) · `pr/091-shared-disk-view` · [#101](https://github.com/zemeng5208/winstrata/pull/101) · `5495f8a1` · [Ubuntu 24.04 & Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51804225740).
- On the first hosted `WinStrata CI` run for PR #101, `winstrata-core` failed to compile on both targets with `E0255` (`the name disk is defined multiple times` in `core/src/plugins/activity.rs:20`) and follow-on `E0425`/`E0531` (`PLUGIN` not found in `disk` in `activity/disk.rs` and `activity/readers.rs`).
- Root cause: `core/src/plugins/activity.rs` declared `mod disk;` and also imported `super::disk` in the same namespace.
- Fix: alias `super::disk as disk_plugin` in `core/src/plugins/activity.rs` and reference `disk_plugin::PLUGIN` / `disk_plugin::inject_host_context` across `activity.rs`, `activity/disk.rs` and `activity/readers.rs`.
- Retest: `b2ff5679` passed `WinStrata CI` ([run 51805364770](https://github.com/zemeng5208/winstrata/actions/runs/51805364770), after a same-commit rerun of a single Windows 3 s budget timeout in `dependency_selection_is_scoped_and_pages_end_when_the_source_pauses`), and subsequent heads `be3acca5` ([51884087979](https://github.com/zemeng5208/winstrata/actions/runs/51884087979)) and `d73a7ddb` ([51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)) passed all three CI jobs cleanly on both targets.
- 2026-12-26 UTC · [091 candidate and merged main](../STATUS.md#post-091) each passed 89/89. Windows passed 451 and Ubuntu 418 tests, including disk preview and host isolation.

<a id="err-185"></a>

## ERR-185

- [Register](../ERRORS.md#err-185) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:01:02 UTC · `49f16e6f` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51893599496/job/160440500545).
- Build the locked workspace with warnings denied. Core stopped before tests. The activity module re-exported two unused types. In persistence.rs, consuming the service and startup options to extract sequence numbers made both unavailable for timestamps (E0382).
- Remove the unused re-exports. Borrow each option for both fields so sequence and time come from one sample.
- [Linux](https://github.com/zemeng5208/winstrata/actions/runs/51893599496/job/160440501108) reported the same three compiler errors at 04:03:23 UTC. The [retest](https://github.com/zemeng5208/winstrata/actions/runs/51894071994) of `01d42da4` passed 290 tests on Linux and 317 on Windows. Candidate and main verification remain open.
- 2026-12-26 · [Second candidate retest](../STATUS.md#review-092) · Both workspaces built and tested the shared frames.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The ownership and import corrections passed both workspaces.

<a id="err-188"></a>

## ERR-188

- [Register](../ERRORS.md#err-188) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:14:29 UTC · `511896f2` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51894693683/job/160444004728).
- Run the 25-plugin persistence comparison. After the single-reader phase, sample.py:79 divided CPU time by a zero elapsed interval. The observer exited unsuccessfully and all_live rejected the run. The original fixed schedule can take adjacent readings at the same clock tick after a delay. The reason for the delay is unknown.
- Measure each of the 60 full intervals from the preceding observation with a monotonic high-resolution counter. Keep all phases, checks and timeouts. No estimate or partial result replaces the failed measurement.
- [160449107416](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107416) · Nine phases of 60 full intervals passed, with 66 to 69 checks per phase of all 25 running plugins, 576 requests and a further 48 pairs. See ERR-190 for the separate GUI failure.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The high-resolution observer verified 60 full intervals in each of nine phases.

<a id="err-189"></a>

## ERR-189

- [Register](../ERRORS.md#err-189) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:25:15 UTC · `c539c3d0` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51896224379/job/160448905641).
- Run `plugin_activation` after `shared_activity`. In `cross_consumer_persistence_and_dependency_share_one_sample`, `deliver_persistence` failed at line 2488 with `unavailable` before the first paired graph. The other 23 scenarios passed. Root cause unknown. Trace both existing workers, transfer and group timing on hosted Windows. Retest both orders within the same limits.
- Windows reproduction [160450387592](https://github.com/zemeng5208/winstrata/actions/runs/51896687687/job/160450387592) · Startup cold capture took 5974.343 ms. The paired read timed out after 2013.390 ms. The Services wait in this request was 50.180 ms. Startup cold captures on two other machines took 1879.066 and 1643.332 ms. Later rounds passed. Checking cold task reads and directory enumeration against [ERR-150](strata-startup.md#err-150).
- Windows stage trace [51897183730](https://github.com/zemeng5208/winstrata/actions/runs/51897183730) · 165 tasks. With four readers, enumeration took 841.568 ms before XML work, 1775.700 ms overall. Overlapping the two stages, [51897955626](https://github.com/zemeng5208/winstrata/actions/runs/51897955626) passed two rounds of 24 activation scenarios on four machines (192/192) within existing limits. The selected four-file bound took 995.840 and 2281.931 ms in the task stage. Timings on different hosts do not establish a speedup.
- 2026-12-26 07:28:55 UTC · [#102](https://github.com/zemeng5208/winstrata/pull/102) candidate `e94b80de2bbc2f8bb7597f0e795e6b175587ea09` (head `efc3b0aa`) failed [Windows Server 2022 sharing](https://github.com/zemeng5208/winstrata/actions/runs/51914620280/job/160507519714) again at `plugin_activation.rs:2488` with `unavailable`. Run `shared_activity` before parallel `plugin_activation`. The other 23 tests passed. The failing log has no per-sampler timings. The specific blocked operation on this runner remains unknown. Keep the draft open, measure first enumeration, XML reads, sampler waits and transfers in that order and retest at the original deadlines.
- [Four original runs](https://github.com/zemeng5208/winstrata/actions/runs/51915837344) passed 192/192 in the original order. Cold enumeration took 1647–2436 ms and total task reads 1846–2672 ms. [Six lookahead runs](https://github.com/zemeng5208/winstrata/actions/runs/51916185161) passed 288/288 at the original deadlines. Task times were 1222, 1378 and 2294 ms with four workers and 1023, 1886 and 2227 ms with eight. Keep four, sharing the queue for initial sibling directory buffers. Retain order and the depth limit. No cross-machine speedup estimate.
- 2026-12-26 07:43:10 UTC · [51916681635](https://github.com/zemeng5208/winstrata/actions/runs/51916681635) (`trace_windows (4, 1..4)`: `160514118057`, `160514117982`, `160514117762`, `160514118004`) passed 4/4 on four hosted Windows Server 2022 runners at the original deadlines (including the new `cold_directory_batches_preserve_order_and_depth_limit` unit test). Combined with the [ERR-186](strata-apps.md#err-186) process-session fix, [51922376031](https://github.com/zemeng5208/winstrata/actions/runs/51922376031) passed 5/5 across Ubuntu and four Windows hosts. Full PR #102 candidate and main verification pending.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The Windows cold paired read passed with the original deadline following the task scan fix.

<a id="err-192"></a>

## ERR-192

- [Register](../ERRORS.md#err-192) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:36:51 UTC · `1a058acb` · [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51897585753/job/160453244860).
- Register Security with Services alone and a graph with both sources. Read Security, then register a second view with both sources. The graph shared its new Startup frame and also forwarded the inherited Services frame to the late reader. The new test failed at line 2555 with `late reader reused servicesSequence`. This affects live freshness. No history is inserted.
- Pin only the still-pending provider IDs at pairing. The later view gets a new sample for the other source. Verify mirrored Services and Startup order with real providers on both targets.
- Windows also reproduced this at [160453244447](https://github.com/zemeng5208/winstrata/actions/runs/51897585753/job/160453244447) . After the fix [51897745521](https://github.com/zemeng5208/winstrata/actions/runs/51897745521) passed on both targets. Both provider orders require a strictly newer sequence for the inherited source and the same sequence for the fresh source.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. Both registration orders prevented late reuse of completed measurements.

<a id="err-193"></a>

## ERR-193

- [Register](../ERRORS.md#err-193) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:40 UTC · Source review of `e5bfa6a0` on both targets.
- Walk the error paths after sending some chunks or building the first page but before binding the host reader. A transfer, parse, access or deadline error could leave partial input or an unbound cache in Security. A group-only discard cannot see that new sample yet. No unauthorized delivery was observed.
- Clear the host cursor and send `forget` on every failed first-page installation. Add coverage of partial inputs, an outstanding response and a subsequent empty build. Verification pending.
- 2026-12-26 · [Second candidate retest](../STATUS.md#review-092) · Both platforms passed cleanup tests for partial transfers and pending responses.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. First-page cleanup checks passed for partial transfers, replies and the host cursor.

<a id="err-194"></a>

## ERR-194

- [Register](../ERRORS.md#err-194) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:40:31 UTC · `e5bfa6a0` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51897941208/job/160454396729).
- Run the locked core library tests. `live_child_is_counted_without_logging_process_identity` failed on `tree_rss_kib.unwrap()` at startup_tree.rs:284 with zero reported gaps, after both service metrics passed. 118 other tests passed. A descendant can retain its identity after losing RSS. The affected PID on this machine is unknown. Check an exited but unreaped child in isolation and keep all live-child assertions.
- [160455512155](https://github.com/zemeng5208/winstrata/actions/runs/51898292964/job/160455512155) reproduced both failures together. The exited child had a verifiable identity but no VmRSS. Missing counters propagated through addition without increasing the membership gap count. Count incomplete observations per member and retain other verified totals. [160456249558](https://github.com/zemeng5208/winstrata/actions/runs/51898519825/job/160456249558) passed all three live-child, unreaped-child and missing-host-counter cases.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. Linux tree counter gaps now cover missing readings. The live and exited child regressions passed.

<a id="err-197"></a>

## ERR-197

- Error ID: ERR-197 · [Register](../ERRORS.md#err-197) · Plan 093 (`pr/093-gui-write-storm-and-all-plugins`, base `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`).
- Discovery time: 2026-12-26 (`session_092` live Windows 11 profiling).
- Environment: Local Windows 11 Home Build 26200, i7-13650HX (20 logical cores), 15.6 GB RAM, WD PC SN560 1 TB, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` (run `51931341454`), `156.27 s` / 150 samples @ 1 Hz.
- Reproduction method: Run the shipped Release desktop GUI with `strata.pulse` enabled on a D-drive workspace and observe file growth under `plugins\state\strata.pulse\` and `data\metrics\`.
- Evidence: `plugins\state\strata.pulse\history.jsonl` grew `+2.49 MB` (`13.22 MB -> 15.71 MB`, 27/27 flushes, ~95% of D-drive net delta, ~`1.46 GB/day`) and `latest.json` was rewritten 27/27 times, while compressed `Hybrid` (`data\metrics\s00000003.wsg`) grew only `+101 KB` (25× smaller). Zero production readers consume `history.jsonl` or `latest.json` (legacy tests only).
- Root cause: `strata.pulse` continued appending redundant plaintext `history.jsonl` and rewriting `latest.json` on every flush after compressed `Hybrid` storage became the authoritative store.
- Impact: ~`1.46 GB/day` of needless plaintext D-drive writes (~25× larger than compressed `Hybrid` storage) and duplicate plaintext telemetry on disk.
- Fix plan: In PR 093, stop appending `history.jsonl` and rewriting `latest.json`, write `peaks.json` only on change, and keep compressed `Hybrid` as the single source of truth.
- Retest result: [093 development checks](../STATUS.md#pr-093) passed. [093 candidate and main](../STATUS.md#post-093) both passed.
- Current state: Client verification remains under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-198"></a>

## ERR-198

- Error ID: ERR-198 · [Register](../ERRORS.md#err-198) · Plan 093 (`pr/093-gui-write-storm-and-all-plugins`, base `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`).
- Discovery time: 2026-12-26 (`session_092` live Windows 11 profiling).
- Environment: Local Windows 11 Home Build 26200, i7-13650HX (20 logical cores), 15.6 GB RAM, WD PC SN560 1 TB, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` (run `51931341454`), `156.27 s` / 150 samples @ 1 Hz.
- Reproduction method: Run the shipped Release desktop GUI polling `/state` every 2 s with `marker_count > 0` and no open history snapshot; measure `winstrata-desktop.exe` logical reads and CPU time.
- Evidence: `winstrata-desktop.exe` performed `258.713 MB` of logical reads and consumed `14.578 s` CPU during the `156.27 s` capture while replaying `journal.wsj` (`1.07 MB`+) on each poll.
- Root cause: `Core::markers()` re-opened `Hybrid` and replayed `journal.wsj` (`1.07 MB`+) on every 2 s `/state` poll when `marker_count > 0` and no history snapshot was open.
- Impact: Unnecessary repeated disk/cache reads and elevated desktop process CPU usage during steady-state polling.
- Fix plan: In PR 093, add a metadata-keyed `markers_cache` on `Core`, invalidated on lock/write/directory/journal changes, while always checking vault locked state first.
- Retest result: [093 development checks](../STATUS.md#pr-093) passed. [093 candidate and main](../STATUS.md#post-093) both passed.
- Current state: Client verification remains under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-201"></a>

## ERR-201

- [Register](../ERRORS.md#err-201) · 093 · 2026-12-26 13:44:57 UTC · [51956154060](https://github.com/zemeng5208/winstrata/actions/runs/51956154060) · GitHub Actions
- The locked Core test on both platforms passed the same segment to drop_segments twice. Use distinct segment IDs and keep the deletion, replay and vault-lock assertions.
- [Development retest](https://github.com/zemeng5208/winstrata/actions/runs/51960403533) passed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-208"></a>

## ERR-208

- [Register](../ERRORS.md#err-208) · 094 · 2026-12-27 03:18:41 UTC · [093 / #103](https://github.com/zemeng5208/winstrata/blob/eb20cb3f6012b4932006031027b058b12d5cf52f/docs/records/modules/core.md#err-201)
- On merged main eb20cb3f both Core registers had two identical ERR-201 blocks, one on each side of ERR-198. A repeated insertion made internal links ambiguous. Keep the full entry after ERR-198, including the original failure and retest.
- The duplicate alone was removed. Verify one matching anchor per language on the candidate and main.

<a id="err-229"></a>

## ERR-229

- [Register](../ERRORS.md#err-229) · 097 · 2026-12-28 00:37 UTC · [52196094099](https://github.com/zemeng5208/winstrata/actions/runs/52196094099)
- The isolated Windows and Linux jobs 161406789263 and 161406789732 each returned all 10,043 points. Twenty positions differed across ten equal-time pairs when the test input wrapped from 102 to zero. The new assertion assumed insertion order, but Hybrid orders by time and value.
- Sort only the fixture by the documented query keys. Compare every returned point in its original order, check the full count and the 201 sparse temperature points, and repeat on both platforms. No changes to the reader, existing assertions or time limits.
- [Windows 20 and Linux 24 checks](https://github.com/zemeng5208/winstrata/actions/runs/52196792818) passed on the isolated branch with all 10,043 points, 201 temperature readings and two commits verified. The long live run and candidate checks remain separate.

<a id="err-238"></a>

## ERR-238

- [Register](../ERRORS.md#err-238) · 098 · U05 · 2026-12-28 11:06 UTC · [52281285885](https://github.com/zemeng5208/winstrata/actions/runs/52281285885)
- [Job 161681945043](https://github.com/zemeng5208/winstrata/actions/runs/52281285885/job/161681945043) · On Ubuntu, the full workspace build of 0af362e0 with -Dwarnings failed at plugins/strata-pulse/src/session.rs line 14. Extracting the history helper left ErrorKind referenced only in a test. A narrower package run had logged the warning. The activation tests could not run.
- Qualify the test reference as io::ErrorKind and remove only the unused import. Rerun both platforms with the original warnings policy. [Integrated retest](https://github.com/zemeng5208/winstrata/actions/runs/52282899721) passed 75 Windows and 81 Linux cases including the workspace build, original PID assertion and visibility of the prior scope's tail.

<a id="err-245"></a>

## ERR-245

- [Register](../ERRORS.md#err-245) · 098 · U05 · 2026-12-29 02:33 UTC · [52432280328](https://github.com/zemeng5208/winstrata/actions/runs/52432280328)
- [Job 162194552791](https://github.com/zemeng5208/winstrata/actions/runs/52432280328/job/162194552791) · Source review of 7e8f08e1 after the Windows fault test. Block samples.tmp after two successful commits. The third point was on disk and confirmed frames reached three. The compatibility error discarded the returned sequence in Pending::submit. The UI could therefore show the second commit, even after a successful metadata retry. The prior test verified the count and reopened points only.
- Pass the original commit number to the existing callback inside the write lock. Update the confirmed frame count and measurement commit together, skip empty repair batches and never resubmit points. Check the exact sequence on failure and retry on both targets and in the built-in GUI.
- [8dae3fea](https://github.com/zemeng5208/winstrata/actions/runs/52434217287) passed 111 Windows and 115 Linux checks. In a separate workspace the second commit advanced to the third at the moment the compatibility file failed. Its sequence stayed fixed through repair. All four original points survived reopening. Both readers also rejected contradictory counts and retried a capture across a changed failure state. [WebView2 and Chrome](https://github.com/zemeng5208/winstrata/actions/runs/52434407433) checked the exact displayed sequence in 12 language and theme combinations, including failure, repair, a single matching saved endpoint and pending history navigation. The 72 layout cases passed. Candidate and main remain due.

<a id="err-251"></a>

## ERR-251

- [Register](../ERRORS.md#err-251) · 100 · U05 · 2026-12-29 12:41 UTC · [52522141928](https://github.com/zemeng5208/winstrata/actions/runs/52522141928)
- [Job 162493985447](https://github.com/zemeng5208/winstrata/actions/runs/52522141928/job/162493985447) · On Ubuntu 24.04 and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52522141928/job/162493985710) the prepared 068c4255 failed in pipeline.rs with four E0499 diagnostics. The string closure holds a mutable borrow across direct calls. Its fingerprint also omits optional fields, which could miscount conflicting events as identical redeliveries.
- Keep the existing bounded event key and compare references to the input with derived equality. No raw text enters reports. The Pulse source preview now shares the 300 s default. [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132087) compiled and passed the exact-field and 10,043-input checks. Full preflight remains open.
- [Both hosted targets](https://github.com/zemeng5208/winstrata/actions/runs/52526935582) passed on 5d8cbd37 with warnings denied. Exact comparisons include optional fields and preserve original values only for the life of the input batch. No new persisted fingerprint.

<a id="err-252"></a>

## ERR-252

- [Register](../ERRORS.md#err-252) · 101 · U05 · 2026-12-29 12:43 UTC · [52522182158](https://github.com/zemeng5208/winstrata/actions/runs/52522182158)
- [Job 162494124754](https://github.com/zemeng5208/winstrata/actions/runs/52522182158/job/162494124754) · Windows Server 2022, 7216de04. Create two app directories and a hard-linked shared file inside the selected root. The next relation, detail or pin setup failed with permission_denied in u05_app_archive_pins.rs lines 213, 517 and 977. Ubuntu reached desktop integration.
- The selected and canonical path representations may differ. Diagnose the exact failed authorization stage, preserve user, device, workspace and both endpoint checks and repeat real link, out-of-scope and revocation cases.
- [Windows probe](https://github.com/zemeng5208/winstrata/actions/runs/52524958922/job/162503582372) identified a short-name mismatch at check 5 in all three cases. e6f4c6ee checks incoming paths against selected roots first and rechecks stored anchors against current canonical roots. Hard links, identity, pin and denial tests passed. [Legacy search](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921763) found [ERR-256](#err-256).
- [Windows and Linux](https://github.com/zemeng5208/winstrata/actions/runs/52527833741) passed on b98d5377 including scoped reads, hard links, disallowed names, link escape on Linux, revocation and restart. Actual shared-library loading remains in [OI-069](../OPEN_ITEMS.md#oi-069).

<a id="err-255"></a>

## ERR-255

- [Register](../ERRORS.md#err-255) · 100 · U05 · 2026-12-29 12:50 UTC · [52523658706](https://github.com/zemeng5208/winstrata/actions/runs/52523658706)
- [Job 162499132087](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132087) · Windows Server 2022, d08ac5dd. The repeated cache-event test reached the 12 KiB limit at u05_pipeline_policy.rs line 253. Its JSON includes a full temporary path and explicit empty fields 25 times. The standard 10,043-event check passed.
- Keep all 25 events and both count and byte limits. Check the payload at the actual wire boundary and preserve explicit rejection of over-budget input. Repeat on both systems.
- Ubuntu [162499132363](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132363) also reproduced the limit. [Both targets](https://github.com/zemeng5208/winstrata/actions/runs/52526935582) passed with all 25 full paths through the bounded evaluator, 25 fixed-path inputs through the custom payload, and exact 12,288/12,289-byte acceptance/rejection including UTF-8 and escapes. A counting writer replaces the size estimate. It serializes to a byte count in memory. Stored formats and compression are unchanged.

<a id="err-256"></a>

## ERR-256

- [Register](../ERRORS.md#err-256) · 101 · U05 · 2026-12-29 13:06 UTC · [52526531578](https://github.com/zemeng5208/winstrata/actions/runs/52526531578)
- [Job 162508921763](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921763) · Windows Server 2022, e6f4c6ee. The archive list and pending merge passed. Searching PackagedTool returned no hits at u05_app_archive_pins.rs:890. SearchScope still checked the canonical anchor against the selected short path and lacked archive-specific object checks.
- Share scope and owner checks across search, profiles, graph and archive. Test access before and after revocation, including linked objects. Retest both targets.
- [Both targets](https://github.com/zemeng5208/winstrata/actions/runs/52527833741) passed on b98d5377. One scope implementation now checks stored objects. Queries fetch direct relation endpoints and owning application IDs on demand. Profile, graph and search passed while authorized. Removing the selected root denied both detail routes and removed the search hit.
