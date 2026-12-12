# Services error register

[简体中文](../../zh-CN/records/modules/services.md) · [Global register](../ERRORS.md)

Authoritative error records for `services`. The crate directory is `services/`.

<a id="err-017"></a>

## ERR-017

- Error ID: ERR-017
- Discovery time: 2026-11-27. First Windows failure on `4f7dbf1254b647e92d1b06110cc3f4dfe86c8a8d`. Second Windows failure on `c056e32389f0e2a75ec0e1407d0e253a5cdde8ab`. Both were during plan 008.
- Related PR: GitHub PR #12, plan 008, before review head `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795`
- Environment: GitHub Actions `windows-2022`
- Reproduction method: the four service pipe tests in `cargo test --locked --workspace`
- Evidence: on `4f7dbf1`, three clients saw Win32 error 2 because the pipe did not exist when `listen` returned. The fourth test denied the restricted token, and the following ordinary client saw Win32 error 232. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140503975068). On `c056e32`, three clients saw end of stream or a transport error without a native code, and the ordinary client again saw Win32 error 232. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506021647). Linux passed on both commits.
- Root cause: the listener returned before the pipe instance existed. After that was corrected, the client had not requested impersonation, so the service closed the pipe instead of answering.
- Impact: Windows workspace checks failed on both heads
- Fix plan: create the instance before `listen` returns and keep it open while polling. Open the client pipe with `SECURITY_IMPERSONATION`. Implemented in plan 008 before merge.
- Retest result: `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795` passed 7 Windows service tests, including the pipe exchange and the restricted-token denial. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140507919585).
- Current state: resolved

<a id="err-068"></a>

## ERR-068

- Error ID: ERR-068
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Linux IPC / Windows pipes
- Reproduction method: Send a partial service frame and shut down the listener.
- Evidence: The old listener waited 1.9645 s.
- Root cause: A blocked frame read ignored the stop flag.
- Impact: Shutdown waited for a client.
- Fix plan: Use a frame deadline and interrupt pending I/O.
- Retest result: Three local shutdown and rebind cycles under one second. See `shutdown_interrupts_partial_frames_and_allows_a_fresh_listener`.
- Current state: Fixed and checked locally

<a id="err-069"></a>

## ERR-069

- Error ID: ERR-069
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Linux
- Reproduction method: Look up the active user endpoint a second time.
- Evidence: Lookup unlinked the live socket.
- Root cause: Address resolution removed the path before ownership was established.
- Impact: Subsequent clients could lose the service.
- Fix plan: Only the listener holding the directory lease can reclaim a stale socket.
- Retest result: Lookup, rebind and unrelated file preservation passed in `lookup_preserves_live_service_and_restart_reclaims_only_stale_sockets`.
- Current state: Fixed and checked locally

<a id="err-070"></a>

## ERR-070

- Error ID: ERR-070
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Windows
- Reproduction method: Refresh GUI status without a service pipe.
- Evidence: The connection retry loop allowed two seconds for each refresh.
- Root cause: GUI and Core used the same connection budget.
- Impact: The missing service delayed other GUI commands.
- Fix plan: Limit GUI connect retries to 80 ms. Keep the Core deadline.
- Retest result: Cross-checked `absent_service_does_not_stall_the_gui_refresh`. Windows job tracked on the PR.
- Current state: Corrected, Windows evidence on PR
