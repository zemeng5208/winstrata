# Kernel error register

[简体中文](../../zh-CN/records/modules/kernel.md) · [Global register](../ERRORS.md)

Authoritative error records for `kernel`.

<a id="err-003"></a>

## ERR-003

- Error ID: ERR-003
- Discovery time: 2026-11-27, during plan 003. A clock time was not recorded.
- Related PR: GitHub PR #4, plan 003
- Environment: Linux x86_64 link of the kernel PE32+ probe against the pinned WDK import library
- Reproduction method: `cargo dev cross-probe` linked the kernel image
- Evidence: the first link failed because the selected x64 WDK import archive did not export `KeQueryInterruptTime`. The archive was inspected. The probe switched to the documented export `KeQueryTimeIncrement`. Both probes and PE inspection were rerun. No Windows driver was executed.
- Root cause: the selected import was not an export of that archive
- Impact: the first Linux driver link failed
- Fix plan: implemented in plan 003 before merge
- Retest result: the recorded plan 003 probes linked and were byte-identical across two runs
- Current state: resolved

<a id="err-007"></a>

## ERR-007

- Error ID: ERR-007
- Discovery time: 2026-11-27, Windows workspace job on `fcb7e3d61881a87e05d92f76846df86d6fdd7778` during plan 011
- Related PR: GitHub PR #14, plan 011, before the later green head
- Environment: GitHub Actions `windows-2022`
- Reproduction method: `cargo test --locked --workspace`. Core reached the live exchange and `Observer::collect` returned Winsock error 10022 (`WSAEINVAL`).
- Evidence: [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560835). An unbound `SOCK_RAW` returns that error from `recv`, and the error discarded the connection tables before the test could read them. Linux on that commit passed.
- Root cause: the raw socket was not bound, so `recv` returned `WSAEINVAL` and the collector dropped the tables
- Impact: Windows workspace checks failed, so Workspace checks failed
- Fix plan: bind the raw socket to one non-loopback IPv4 address and keep a capture error on the gap list. Implemented in plan 011 before merge.
- Retest result: `ab01883653187bbebd5e9197a80a92b784d89e36` passed both live network tests on Windows Server 2022
- Current state: resolved

<a id="err-008"></a>

## ERR-008

- Error ID: ERR-008
- Discovery time: 2026-11-27. First recorded Windows failure on `34385e9ad0c097d236dc2fce3a2bb675bd4042cb` during plan 011. The same assertion failed again on plan 012 head `3a4136ece12b511b225812cad51b42d64ffd4649` after main `9f70e62` was merged.
- Related PR: plans 011 and 012, before their review heads
- Environment: GitHub Actions `windows-2022`
- Reproduction method: `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` creates `WinStrata008MissingImage`, `StartService` fails, `DeleteService` succeeds, and the next `OpenServiceW` still opens the probe
- Evidence: plan 011 panic “probe service still exists”. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018902). Plan 012 failed at `kernel/src/scm.rs:234` with the same message. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46004612235/job/140524531045). `kernel/src/scm.rs` was unchanged from a main commit where the test had passed.
- Root cause: `DeleteService` had returned success and the handle was closed, but `OpenServiceW` still found the probe immediately. The Service Control Manager delay beyond that recorded race is unknown.
- Impact: Windows workspace checks failed on both heads
- Fix plan: wait up to two seconds for `ERROR_SERVICE_DOES_NOT_EXIST`, close any handle the check opens, and still fail if the probe remains. The test is not skipped. Implemented before plans 011 and 012 merged.
- Retest result: `e0abe645789b1f32173612d22ce4459d42191dee` passed the test. `804576c7e64fe13685982a59f59e1ad8cb8257cf` passed it with 9 kernel tests and 0 failures.
- Current state: resolved

## Plan 060 review

All seven entries belong to [060](../STATUS.md#pr-060), discovered on 2026-12-11 UTC on Debian 13 x64, Rust 1.100.0, base `c40e1bf`. Times give the confirming test or review to the minute. Earlier discovery times are unknown. Reproduce with `cargo test --locked --offline -p winstrata-kernel -p winstrata-service` or inspect the identified Windows paths at the base. Seven new assertions failed before repair. After repair 42 Linux tests passed in each of debug and release, with strict Clippy checks for both x64 targets. Windows execution is tracked separately on the PR. [Global error register](../ERRORS.md).

<a id="err-061"></a>

## ERR-061

**Module cleanup** · 23:24 UTC · Fixed and retested locally

Subscribe twice to Net, release Proc normally, fail the Reg unload, then drop the manager while Fs panics. The original host received only the two explicit calls. No destructor visited resident modules, so a service session could relinquish its last reference without requesting cleanup.

Visit Ready and UnloadFailed once each during teardown, isolate failures and skip the already released Proc. The regression observes Proc, Reg, Fs, Reg, Net in order. A service-dispatch test also confirms one cleanup per resident module. Actual OS unloading remains OI-007.

<a id="err-062"></a>

## ERR-062

**Collector cleanup** · 23:24 UTC · Fixed and retested locally

Start both channels and let the file stop unwind. The previous destructor exited before requesting registry stop. One failing host could leave an independent channel running.

Contain unwinding per channel during destruction. The new test sees both stop calls. Existing failure, retry, subscription and explicit stop assertions still pass. A process abort cannot run destructors.

<a id="err-063"></a>

## ERR-063

**Payload boundaries** · 23:24 UTC · Fixed and retested locally

Feed an empty 40-byte IPv4/TCP packet in a padded Ethernet frame, an IPv4 fragment and an IPv6 UDP datagram with trailing bytes. The parser used the available slice as payload regardless of declared lengths. Padding could produce a spurious capture or finish a TLS record.

Bound IP and UDP before classification and reject incomplete or fragmented input. Tests cover options, DF, each truncated prefix, a one-byte payload and a complete TLS record. A separate test retains 2,048 of 2,049 bytes and rejects requests outside both limits.

<a id="err-064"></a>

## ERR-064

**Direction and endpoint storage** · 23:24 UTC · Fixed and retested locally

With a wildcard IPv4 listener on 443, the original match treated an IPv6 local endpoint as inbound and could treat an unrelated IPv4 peer as a local listener. It scanned all listeners for every connection and only capped rows after projection.

Index by family, address and port. Restrict wildcard matches to the local or loopback side. Both ambiguous cases return unknown. With 8,196 rows the sampler keeps 8,192, counts four omitted rows and uses the final listener. The live loopback test passed.

<a id="err-065"></a>

## ERR-065

**Process memory and incomplete samples** · 23:24 UTC · Fixed and retested locally

The four-row duplicate PID test changed the allocation address because the sampler drained into a second full-size vector. Linux also retained whole map files and treated an unreadable map as complete. Windows treated all enumeration failures as end-of-list, allowing incomplete process snapshots to look complete.

Compact in place, stream maps, report limited access and distinguish Windows enumeration errors. Tests retain the first known start, sort and deduplicate threads, reuse storage and signal truncation above 4,096. Failure injection against real Toolhelp is unverified.

<a id="err-066"></a>

## ERR-066

**Native table bounds** · 23:23 UTC · Corrected and cross-checked, native evidence on PR

Review of `net/windows.rs` and `system/windows.rs` found typed reads from byte-aligned allocations, names and pointers without full range checks, an odd registry byte count rounded down, and an SCM restart using the remaining byte count as total capacity. Invalid views, truncated data or repeated resizing were possible. An OS crash or actual corrupt Windows return was not observed.

Use aligned storage and check complete regions, counts, termination, cycles and growth. Reject odd sizes. The portable buffer test rejects out-of-range and misaligned offsets, overflow and missing terminators. Windows-only checks exercise short owner tables and the growth cap. See the PR candidate for native execution.

<a id="err-067"></a>

## ERR-067

**SCM negative-test ownership** · 23:23 UTC · Corrected and cross-checked, native evidence on PR

Review of the existing-name branch in `kernel/src/scm.rs` showed that a matching configured image path authorized deletion of a pre-existing entry. A path match cannot establish ownership. No collision was triggered on a real host and no existing service was deleted for verification.

Use a unique name and absent path, refuse collisions and clean up only the creation handle. Review confirmed removal of the old configuration lookup and takeover branch. Keep the missing-image, explicit deletion, two-second disappearance and restricted-token assertions. Native execution is recorded on the PR candidate.
