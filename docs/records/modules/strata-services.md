# Services plugin error register

[简体中文](../../zh-CN/records/modules/strata-services.md) · [Global register](../ERRORS.md)

Authoritative error records for `plugins/strata-services`.

<a id="err-020"></a>

## ERR-020

- Error ID: ERR-020
- Discovery time: 2026-11-27T20:37:52Z
- Related PR: GitHub PR #30, plan 022, head `20b7bb1502fafde469dbec45d02294ecd1d21d0a`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022
- Reproduction method: `cargo test --locked --workspace`, test `service_control_manager_observes_a_driver_and_denies_a_restricted_token`
- Evidence: the restricted token called `capture`. It returned `Os { code: 5, kind: PermissionDenied, message: "Access is denied." }` instead of a snapshot with `permission_denied`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727118812). The same job passed `missing_image_probe_records_creation_start_type_and_deletion`. Linux workspace checks passed. Workspace checks failed because Windows failed.
- Root cause: `capture` reads `MachineGuid` before it opens the Service Control Manager. The restricted token is denied that registry read, so the manager is never opened and the permission gap is not recorded.
- Impact: Windows workspace checks failed. An access-denied enumeration was not observed as `service.permission`.
- Fix plan: an access-denied identity read still opens the manager. Manager access denied stays `permission_denied` with an empty inventory. If the manager opens, the service and driver rows are kept and the snapshot also records `identity:5`. That gap does not replace an epoch already known to the tracker.
- Retest result: On head `1987f4826f92aaf5794d4678d3d4b43872932a97`, Windows Server 2022 passed `service_control_manager_observes_a_driver_and_denies_a_restricted_token`. The restricted capture set `permission_denied` and returned an empty inventory. A later unrestricted capture still saw a driver. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687). The same job failed `missing_image_probe_records_creation_start_type_and_deletion`. That failure is [ERR-021](#err-021) and does not reopen this defect.
- Current state: resolved

<a id="err-021"></a>

## ERR-021

- Error ID: ERR-021
- Discovery time: 2026-11-27T21:07:32Z
- Related PR: GitHub PR #30, plan 022, head `1987f4826f92aaf5794d4678d3d4b43872932a97`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022
- Reproduction method: `cargo test --locked --workspace`, test `missing_image_probe_records_creation_start_type_and_deletion`
- Evidence: the assertion at `plugins/strata-services/tests/scm.rs:161` expected one `service.start-type` event for `WinStrata022Probe` and counted 0. `ChangeServiceConfigW` had returned success. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687). The same binary passed `service_control_manager_observes_a_driver_and_denies_a_restricted_token`. Linux workspace checks passed. Workspace checks failed because Windows failed. [Workspace job](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140738578743). The published `winstrata/merge-policy` status succeeded. [Policy status](https://github.com/zemeng5208/winstrata/actions/runs/46068030319).
- Root cause: `OpenServiceW` was given the service name from `wide`, and `wide` did not write a terminating NUL. The service name itself has no NUL. When the bytes after that buffer were not already zero, the open failed, `start_type` stayed `Unknown`, and the next sample compared equal, so the tracker emitted no `service.start-type`. The same missing terminator explains the earlier pass on `20b7bb1502fafde469dbec45d02294ecd1d21d0a`: a zero heap byte let the open succeed. The config buffer was also a `Vec<u8>` for a struct that contains pointers. That read was undefined. The failing job did not record `config_error`; the missing NUL is the defect that produces this count.
- Impact: Windows workspace checks and Workspace checks failed on that head. The merge stays blocked until this Windows probe passes again. [OI-043](../OPEN_ITEMS.md#oi-043) stays open. E2E-03 and E2E-14 stay open. This is not [ERR-019](../ERRORS.md#err-019) and it does not reopen [ERR-020](#err-020). Plan 025 held OI-040, OI-041, and OI-042 when OI-043 was numbered. The open gaps are now OI-047 and OI-048. OI-042 stays closed for the Server 2022 health job.
- Fix plan: `wide` appends a NUL before `OpenServiceW`. The config buffer is allocated as `u64`. The probe test still captures once after `ChangeServiceConfigW` and still requires exactly one `service.start-type` for `WinStrata022Probe`. The assertion is not removed.
- Retest result: Verified implemented in `plugins/strata-services/src/windows.rs` (`wide` appends `[0]`, `query_config` allocates `vec![0u64; ...]`, unit test `a_service_name_passed_to_the_manager_is_null_terminated`). On `windows-2022`, both `missing_image_probe_records_creation_start_type_and_deletion` and `service_control_manager_observes_a_driver_and_denies_a_restricted_token` passed on merged `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` ([run 46266963465 / job 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)) and on PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75` ([run 46274462593 / job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)). That resolves `ERR-021` and closes [OI-043](../OPEN_ITEMS.md#oi-043) for Windows Server 2022 (`OI-001` Windows 10/11 client and `E2E-03`/`E2E-14` stay open).
- Current state: resolved (verified on `windows-2022` `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` & PR #43 `5acae798b051abdf4119467f8a809b2cbc971d75`)

<a id="err-103"></a>

## ERR-103

- 2026-12-13 20:42 UTC. [Plan 071](../STATUS.md#pr-071), Linux development VM, Rust 1.100.0. See [global register](../ERRORS.md#err-103).
- Running `cargo test --locked -p winstrata-strata-services` failed at `src/lib.rs:871` in `live_capture_keeps_a_stable_identity_and_does_not_invent_rows`. Repeated outside the sandbox. This VM has no `/proc/modules` and no active service facts. Capture reported a source failure. The tracker correctly returned a gap.
- The test incorrectly required zero records for every empty list. This rejected a valid failure signal. No production behavior changed for this issue. An empty successful read must still emit nothing. For a source failure require exactly one SourceFailure gap. For a denied request require the gap and permission event. None may invent a service or driver.
- Retest passed 13 library tests, one checkpoint test and one real collector integration test, including pause and disable. Local test defect fixed and retested. Keep Windows client coverage under U02.

<a id="err-139"></a>

## ERR-139

- 2026-12-16 00:40:02 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-139) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- The [main retry](https://github.com/zemeng5208/winstrata/actions/runs/49684125554/job/153044831392) failed at 00:42:25 UTC in `real_service_and_driver_observation_releases_on_disable` at `plugins/strata-services/tests/observe.rs:177`. The live count had advanced. The paused file count failed `paused > settled` against an earlier live count. No per-step latency was logged there.
- [Real capture control](https://github.com/zemeng5208/winstrata/actions/runs/49685431623) delayed publication for 580 ms only in the test branch after incrementing the second real sample. Linux and Windows replied in 290 and 200 ns, respectively. Memory showed two. The file showed one at reply and at 450 ms and two at 900 ms. The atomic flag signalled intent before the worker published its checkpoint.
- Require the worker to finish in-flight work and its checkpoint before confirmation. Reject failure. [Targeted retest](https://github.com/zemeng5208/winstrata/actions/runs/49715988046) ran four rounds of the integration suite on each host with additional immediate checks. At the same delay the file showed two at reply, 450 ms and 900 ms. Original timeouts, events, resume and release assertions remain. Verify the actual candidate and main.

See [ERR-144](core.md#err-144) for the related host shutdown defect.

- 2026-12-18 · ERR-139 passed [on main with all plugins](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447). Services acknowledged in 21.030 ms. Persisted and live counts agreed through two 450 ms windows, with 24 peers still running. [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` matched by tree and both parents. Both passed 410 Windows and 381 Linux tests and the aggregate check. See [retest evidence](../STATUS.md#post-079).

<a id="err-179"></a>

## ERR-179

- 2026-12-24 12:42:23 UTC · [Register](../ERRORS.md#err-179) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51587172189/job/159443348127). Inspected configuration reads while investigating [ERR-176](core.md#err-176).
- [Initial comparison](https://github.com/zemeng5208/winstrata/actions/runs/51586877316) showed both hosted catalogs fit the usual 64 KiB. This does not explain the original graph failure. Keep real SCM and the original retry arithmetic. Vary only the initial capacity in the diagnostic and compare every name with a 256 KiB read. [Two hosts](https://github.com/zemeng5208/winstrata/actions/runs/51587172189) failed to finish the service table in 12 attempts starting at 16 KiB. Drivers reproduced it at 20, 24 and 28 KiB. Capacities moved from 16,384 to 18,952, 15,944 and 19,608 bytes with no guarantee of progress.
- [EnumServicesStatusExW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-enumservicesstatusexw) returns the space for remaining entries. Restarting at zero with just that space can stall observation, pause and dependency queries on larger catalogs. Adopt the existing kernel growth rule up to 256 KiB. On overflow report source failure without inferring deletions. The control returned all 239 services on each host and 379 or 380 drivers with matching name sets.
- Use the documented [QueryServiceConfigW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-queryserviceconfigw) limit of 8 KiB to read each configuration in one call. Reuse aligned memory. Preserve errors and partial coverage without reading previous bytes after failure. Apply the existing per-kind cap of 1,024 before configuration queries. Retest real services, drivers, restricted access, paging and 25-plugin workloads. Verify candidate and main.
- [Native checks](https://github.com/zemeng5208/winstrata/actions/runs/51587707370) at `5c08828b` passed 54 tests on each of three Windows hosts and 47 on Ubuntu. Covered service and driver lists, limits, restricted tokens, missing-image configuration, dependencies and real pause and release. [After the SCM fix](https://github.com/zemeng5208/winstrata/actions/runs/51587935871), three Windows hosts and one Ubuntu host passed cold start, four readers, page release and reopening.
- 2026-12-25 UTC · [088 candidate and main](../STATUS.md#post-088) · Small buffer and full catalog comparison, retry limits, driver and service configuration passed.
