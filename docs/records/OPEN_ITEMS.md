# Open-item register

[简体中文](../zh-CN/records/OPEN_ITEMS.md) · [Errors](ERRORS.md) · [Progress](STATUS.md) · [Index](../INDEX.md)

This register is required by [AG-62](../../AGENTS.md#ag-62). Every still-open item from plans 000 through 013 that the engineering record, acceptance plan, or architecture notes left without these fields is listed here. [STATUS.md](STATUS.md) is not a substitute. Confirmed defects are errors, not rows in this file. [ERR-005](modules/core.md#err-005) was retested on the plan 052 merge.

The handoff owner for every row is repository owner zemeng5208. The developer of the responsible plan runs the named environment and records the result. The owner accepts the close. “Awaiting verification” is not a close condition.

Plan 052 is merged and is the process-exit fix. Plan 051 writes this register and does not close these items. Plan 014 is merged as `0accacbaa2dac43db3845cc8c08f23b4e831c413`. Plan 053 records AG-64 immediately after 014 and does not close these items.

[061 client checks](CLIENT_061.md) on 2026-12-12 used a non-elevated Windows 11 x64 26200.9457 account. Baseline `50c90af` passed 148 targeted tests in 17 groups. The earlier 061 client and the final local build after [ERR-098](ERRORS.md#err-098) are documented separately. The independent 034 candidate is referenced under [E2E-03](#e2e-03). Acceptance remains with the owner.

## Summary

| ID | State | Responsible plan |
|---|---|---|
| [OI-001](#oi-001) | Windows 11 client tested; Windows 10 deferred locally | 049 |
| [OI-002](#oi-002) | Deferred locally (no ReFS volume) | 049 |
| [OI-003](#oi-003) | Deferred locally (no second physical device) | 049 |
| [OI-004](#oi-004) | Deferred locally (no second OS account allowed) | 049 |
| [OI-005](#oi-005) | Windows 11 GUI defect reproduced, Core retested | 042 |
| [OI-006](#oi-006) | Closed on branch `pr/054-windows11-remediation` (`TShark`/`Editcap` 4.6.10) | 054 |
| [OI-007](#oi-007) | Deferred locally (signed driver / HVCI not modified locally) | 008, then 050 for the Linux cross-build |
| [OI-008](#oi-008) | Closed on branch 061 | [061](STATUS.md#pr-061) |
| [OI-009](#oi-009) | Partially tested on Windows 11 Edge WebView2 158.0.4370.45 | 016 |
| [OI-010](#oi-010) | Windows 11 doctor and build passed, verify open | 050 |
| [OI-011](#oi-011) | Windows 11 doctor, init and build recorded, verify open | 050 |
| [OI-012](#oi-012) | Deferred locally (Linux-only `cross-probe`; no Linux artifacts) | 050 |
| [OI-013](#oi-013) | Closed on Windows 11 ordinary user (`pr/054-windows11-remediation`) | 054 |
| [OI-014](#oi-014) | Deferred locally (no SCM service registration allowed) | 008 follow-up |
| [OI-015](#oi-015) | Known limitation | 018, 022 |
| [OI-016](#oi-016) | Closed | 021 |
| [OI-017](#oi-017) | Partially verified (`strata.net` user-mode collection, topology, discovery, PCAPNG); driver `OI-007` & GUI open | 031 |
| [OI-018](#oi-018) | Closed | 021 |
| [OI-019](#oi-019) | Win11 ordinary and restricted desktop tests pass. Dedicated service-session coverage remains open. | 058, 049 |
| [OI-020](#oi-020) | Windows 11 short tests only | 015, 048 |
| [OI-021](#oi-021) | Closed on branch `pr/054-windows11-remediation` | 054 |
| [OI-022](#oi-022) | Pending decision | Owner |
| [OI-023](#oi-023) | Closed by owner decision (2026-12-01, Plan 056) | 056 |
| [OI-024](#oi-024) | Pending decision | 030 |
| [OI-025](#oi-025) | Pending decision | Owner, before 031 persists it |
| [OI-026](#oi-026) | Pending decision | 048 |
| [OI-027](#oi-027) | Pending decision | 049 |
| [OI-028](#oi-028) | Recorded constraint | Stays until a dependency approval |
| [OI-029](#oi-029) | Known limitation | 014, 015 |
| [OI-030](#oi-030) | Recorded constraint | Stays until a dependency approval |
| [OI-031](#oi-031) | Recorded constraint | 038, 042 for REQ-14.03 |
| [OI-032](#oi-032) | Evidence gap | Next records update |
| [OI-033](#oi-033) | Closed by the owner on 2026-11-27 | 051, 058 |
| [OI-034](#oi-034) | Partially verified (`capture_inaccessible` / header TLS classifier verified; elevated live non-loopback capture stays open) | 031 |
| [OI-035](#oi-035) | Known limitation | 016 |
| [OI-036](#oi-036) | Register matches this commit; E2E-19 still open | 016, without a new predecessor |
| [OI-037](#oi-037) | Unimplemented | No roadmap row |
| [OI-038](#oi-038) | Pending decision | Owner |
| [OI-039](#oi-039) | Closed on Windows Server 2022 (`main` job `141358973597` / PR #43 job `141382471227`) | 049 for [OI-001](#oi-001) |
| [OI-042](#oi-042) | Closed on Windows Server 2022 | Clients remain [OI-001](#oi-001), plan 049 |
| [OI-043](#oi-043) | Closed on Windows Server 2022 (`ERR-021` resolved; `main` job `141358973597`) | 049 for [OI-001](#oi-001) |
| [OI-044](#oi-044) | Three languages exercised in WebView2, review pending | 027, 042 |
| [OI-045](#oi-045) | Windows 11 host boundaries tested, review pending | [061](STATUS.md#pr-061) |
| [OI-046](#oi-046) | Windows 11 GPU and thermal zone sampled, review pending | 024, then 048 for the load scenario |
| [OI-047](#oi-047) | Partially addressed (`strata.disk` drive health in 032); service/driver/hybrid/GUI health open | 022, 030, 042 |
| [OI-048](#oi-048) | Known limitation | No roadmap row |
| [OI-049](#oi-049) | Server 2022 probe recorded on `01f26d1`; Windows 10/11 stay [OI-001](#oi-001) | 023 |
| [OI-050](#oi-050) | Closed on Windows Server 2022 (`main` job `141358973597` / PR #43 job `141382471227`) | 049 for [OI-001](#oi-001) |
| [OI-051](#oi-051) | Partially implemented (`net` budget in 031; `disk` budget/cooldown in 032; storage & GUI refresh open) | 030, 016, 042 |
| [OI-052](#oi-052) | Closed on Windows Server 2022 for head `bc009ea` | 028 |
| [OI-053](#oi-053) | Windows 11 live rule and counters exercised | 028 |
| [OI-054](#oi-054) | Closed on Windows 11 (`10.0.26200` `/tags` idle check) | 029 |
| [OI-055](#oi-055) | Closed on Windows Server 2022 for head `a4f2edd` | 029 |
| [OI-056](#oi-056) | Unimplemented | 045 |
| [OI-057](#oi-057) | Closed on branch `pr/054-windows11-remediation` | 054 |
| [OI-058](#oi-058) | Closed for head `2b4a202` job 140822369803 | 030 |
| [OI-059](#oi-059) | Windows 11 accelerated cleanup exercised | 030 |
| [OI-060](#oi-060) | Unimplemented | 045 |
| [OI-061](#oi-061) | Implemented in Plan 050 draft (pending owner merge to `main`) | 050 |
| [OI-062](#oi-062) | Win11 ordinary and restricted desktop tests pass. Dedicated service-session coverage remains open. | 058, 049 |
| [OI-063](#oi-063) | Volume list exercised, SMART matrix open | 042, 048, 049 |
| [OI-064](#oi-064) | Closed on merged main with PR #47 | 058 postmerge, before merging 033 |
| [OI-065](#oi-065) | Windows 11 host integration verified, Windows 10 coverage open | 033, 049 |
| [OI-066](#oi-066) | Dependency evidence on Windows clients remains open | 034, 035, 049 |
| [OI-067](#oi-067) | Shared sample pilot verified. Eight-source acceptance open | 080, U04, U07, U11 |
| [OI-068](#oi-068) | 093 sustained client retest | 093, U07, U11 |
| [E2E-01](#e2e-01) through [E2E-16](#e2e-16) | Not done | See each row |
| [E2E-17](#e2e-17) through [E2E-19](#e2e-19) | Not done | No roadmap row |

<a id="pr-067"></a>

## U01–U11 · Incremental upgrade work

Each [work package](../roadmap/UPGRADE.md#delivery) is tracked separately. U01 has partial coverage. U02–U11 remain open. The linked table supplies its requirement groups, prerequisites, acceptance criteria, rollback and E2E scenarios. The source is [plan 067](STATUS.md#pr-067). Implementation PRs remain unassigned until scheduled. The repository owner holds the handover. After scheduling, the assigned developer must record actual Windows 10/11 x64 results for each affected workflow, including failure and rollback, and compare the 25-plugin measurements where applicable. Close individually only after evidence, regression checks and owner acceptance. Existing OI and E2E records remain independent.

**U01 · [068](STATUS.md#pr-068) onward.** The desktop tree and three 60-second all-running Windows Server workloads cover an initial slice. The developer of the next U01 increment must verify Windows 10/11 WebView2, exercise every applicable workload, include separate services and controls, and measure file attribution, daily and monthly coverage, errors and exit costs before closing U01. See [test matrix](../roadmap/UPGRADE.md#delivery).

For [079](STATUS.md#pr-079) the U01 developer must include [ERR-147 and ERR-148](modules/desktop.md#err-147) in client checks. On each supported Windows client capture cold and repeat WebView2 attachment, authenticated first state, resize, tray restore and exit. Retain each original 10 s limit. Record runtime version and disk timings, investigate any missed deadline and require real client evidence before acceptance. Hosted Server runs alone leave this open.

**U02 · [069](STATUS.md#pr-069).** Process checkpoints and live counts have initial coverage. The developer of each subsequent U02 slice must test Startup and Services independently, retain readable prior data, run all 25 together and include stop and crash behavior on Windows clients. High process churn can still trigger frequent compatibility writes. Keep U02 open until the [acceptance matrix](../roadmap/UPGRADE.md#delivery) passes.

[070](STATUS.md#pr-070) covers Startup. Keep incomplete sources, restart and client evidence in the U02 matrix.

[071](STATUS.md#pr-071) covers Services. Keep the Windows 10/11 matrix, abnormal termination and long observation open.

[079](STATUS.md#pr-079) tracks U02 pause boundaries and live desktop state. [ERR-138 through 141](ERRORS.md#err-138) remain in the error register with [#86](https://github.com/zemeng5208/winstrata/issues/86), now closed with evidence. [Main retested](STATUS.md#post-079). Compare continuous capture, independent pauses, inventories across restart, crashes and resource use with every plugin enabled on Windows 10/11.

**U03 · [072](STATUS.md#pr-072).** The first increment covers short multi-point batches and recovery of committed values. The next U03 developer must verify writer reuse, paging, protection of private history, bounded failure handling, long windows, migration and readable old journals under the [acceptance matrix](../roadmap/UPGRADE.md#delivery).

[073](STATUS.md#pr-073) covers isolated writer reuse, external revisions and errors. Keep mixed-writer replay costs, protected history, bounded queries, long runs, power loss and desktop client evidence open for the U03 developer under the same matrix.

[074](STATUS.md#pr-074) blocks new private plaintext history for Pulse under vault protection. The U03 developer must still verify encrypted archival, handling of pre-existing files without data loss, error recovery after a restart, client Windows tests, paging and long runs before closing this item.

[075](STATUS.md#pr-075) limits temporary event locations and removes a duplicate candidate index. It does not change the first 4,096 records returned by an existing search. The U03 developer must verify cursor continuity, ties, stale snapshots, vault and scope changes, memory and full desktop access over larger histories before closing pagination. [Handover](HANDOVER_075.md). See [ERR-112](modules/core.md#err-112) for sensor cadence. Keep the [OI-046](#oi-046) Windows hardware matrix. The U03 developer will check absent sensors, long pauses and day changes on the specified clients and Linux development hosts. Confirm resource release, no stale measurement and no duplicate history before owner acceptance.

[076](STATUS.md#pr-076) exercises the shared index, paging, controlled inputs of 100,000 objects and 10,043 events and interactive searches on both hosted platforms. The next U03 developer owns Windows 10/11 checks of mixed writers, sustained memory and in-place upgrade. Complete the real application evidence chain under [E2E-09](#e2e-09). Continue encrypted Pulse archival, existing file preservation and power-loss recovery under [E2E-10](#e2e-10). Before acceptance verify every acknowledged point, lock boundaries, absence of new plaintext and readability on rollback.

[077](STATUS.md#pr-077) exercises per-session encrypted saving, byte-for-byte preservation of old private files, stopping, encrypted paging and reopen on hosted machines. The next U03 developer owns [E2E-08](#e2e-08) and [E2E-10](#e2e-10). Verified [short alternating writes](modules/core.md#err-129) and [seven process termination points on both targets](https://github.com/zemeng5208/winstrata/actions/runs/49528848404). The short run leaves Windows 10/11 clients, physical sensors, sustained mixed writers, exit during a persistent outage, power loss, forced exits on uninstrumented clients, key rotation and in-place upgrade and rollback open. Use an isolated client copy to compare acknowledged content and counts, duplicates, gaps, locks, revocation, old bytes and plaintext exposure. Complete [sustained measurements](../roadmap/UPGRADE.md) before requesting acceptance.

**U07 · [Plan 099](STATUS.md#pr-099) (U07-A) & U07-B (deferred).** U07 is split into two minimal increments. **Plan 099 (U07-A)** ([tray release design](../architecture/FRONTEND.md#tray-release), [wire contracts](../architecture/PROTOCOLS.md#tray-release)) implements immediate tray hide suspension (`put_IsVisible(0)` + `html[data-window-hidden='true']`), two-phase hidden-page confirmation (`tray-hide` / `tray-ready`, `canReleaseHiddenPage()`, `data-tray-hold={!!choice || changed || busy}`, conservative `edited` retention until route change), six-step configurable non-blocking WebView2 release (`'immediate'`, `60`, `300` default, `900`, `1800`, `0` keep-in-memory, hot delay updates while hidden, `restore_from_tray` generation bump against stale attach callbacks, `!cfg!(windows)` gate on `set-tray-release`, PR 088 `file_identity`/non-reparse-point profile cleanup without interrupting background collection) and authenticated reopen restoring allowlisted static routes (clearing in-memory `uiResume` on both manual and automatic idle vault lock). Isolated hosted trials passed on `52479726900`, `52482887615` and `52483128891`, while the following Plan 099 acceptance items remain **open and pending final merge-candidate CI, client runs and post-merge `main` verification** (handoff owner: repository owner `zemeng5208`; verification environment: GitHub-hosted `windows-2022`, `ubuntu-24.04`, and Windows 10/11 x64 clients): (1) full `WinStrata CI` (`Linux workspace checks`, `Windows workspace checks`, `isolation_gate`, `merge-policy`) and dual-OS `packages/ui/dist/*` SHA-256 parity on the rebased merge candidate after Plan 098 merges, (2) Windows 10/11 x64 client verification of tray hide → delayed/immediate release → uninterrupted background collection → authenticated reopen and automatic idle-lock `uiResume` clearing, and (3) post-merge `main` re-verification. **U07-B (deferred)** keeps on-demand plugin sleep/wake without losing the first triggering event, per-plugin bounded exponential-backoff fault isolation with official safe fallback (`recovery/<id>`), and per-plugin CPU/memory/I/O/queue/recovery budgets under global hard ceilings (linking [OI-047](#oi-047), [OI-051](#oi-051) and [OI-067](#oi-067)) open until Plan 099 lands; unmeasured process consolidation, `strata.rescue`, [OI-024](#oi-024) and [OI-025](#oi-025) remain untouched.

**Plan 101 (U05-C) · [Per-app archives](../architecture/APPS.md#app-archive), [shared DLL bidirectional links](../architecture/DEPENDENCY.md#app-archive) and [pin protection preview](../architecture/STORAGE.md#pin-protection).** Strictly honors [OI-024](#oi-024) (zero 24 h lossy compaction and zero automatic expiration deletion; `pin_release` and pin expiry leave `deleted_history_records: 0`) and [OI-025](#oi-025) (untagged connection metadata policy unchanged, 0 bytes untagged raw packets on disk, pin grants no delete or capture permission and cannot recover dropped data). Post-rebase merge-candidate Windows Server 2022 and Ubuntu 24.04 CI (including `core/tests/u05_app_archive_pins.rs` real two-app shared DLL + hard-link forward/reverse lookup and single global byte accounting, `apps/desktop/tests/archive_gui.rs`, `cargo dev check-isolation`, and byte-identical `packages/ui/dist/*` SHA-256 parity), real Windows 10/11 desktop `/history/apps` and `/history` `<PinPreviewDialog />` three-theme/bilingual/narrow-width/1 s auto-lock checks, and all-25-plugin regression remain **pending**. Close Plan 101 only after merge-candidate CI, real client evidence and owner review are recorded.

<a id="oi-001"></a>

## OI-001

- [061](STATUS.md#pr-061) · The owner has Windows 11 only. Keep Windows 10 x64 open for a separate client or VM. Server CI cannot certify either client.

- Related requirement: [REQ-29.03](../roadmap/REQUIREMENTS.md)
- Source PR: plans 004 and 006 through 013. Earlier Windows jobs were Windows Server 2022. Plan 054 ran local ordinary-user verification on Windows 11 Home Chinese x64 (10.0.26200, build 26200).
- Current state: Windows 11 client tested. Windows 10 and elevated coverage remain open.
- Reason it is incomplete: Plan 054 verified Windows 11 Home Chinese x64 (10.0.26200) across `pr004-windows.ps1`, `pr004-appcontainer.ps1`, `pr004-mcp.test.mjs`, Edge WebView2 `158.0.4370.45` official GUI + `winstrata-desktop` real `run_window`, Python AppContainer (`fixture.pywin`), external `TShark`/`Editcap` 4.6.10, and 17 passing workspace crates; 6 targets failed only with Win32 Error 5 under the ordinary unelevated token, and Node AppContainer hit [ERR-028](modules/core.md#err-028). On 2026-11-28 the owner confirmed no Windows 10 machine is available locally, so Windows 10 x64 is deferred locally. For 061 see [Windows 11 client evidence](CLIENT_061.md). This adds ordinary-account coverage and keeps the Windows 10 gap. The earlier Node failure has separate [runtime evidence](#oi-062).
- Responsible PR: 049 (Windows 10 x64 if external hardware/VM becomes available, plus elevated-machine regression)
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows 10 x64 and Windows 11 x64 client installations, not Server 2022
- Acceptance criteria: the workspace tests that exist at that time, and the product flows that exist, run on both client versions and the versions are recorded
- Close conditions: Windows 11 evidence is recorded in [STATUS.md](STATUS.md#pr-054-verification); full closure waits for Windows 10 or an owner-approved narrowing of [REQ-02.01](../roadmap/REQUIREMENTS.md).

<a id="oi-002"></a>

## OI-002

- Related requirement: [REQ-11.01](../roadmap/REQUIREMENTS.md)
- Source PR: plans 006, 012, and 013. [Core storage](../architecture/CORE-STORAGE.md) says ReFS has not been exercised.
- Current state: deferred locally (host volumes are NTFS/FAT32 only; owner prohibited disk/system changes)
- Reason it is incomplete: filesystem testing on Windows 11 10.0.26200 and CI used NTFS and Linux host filesystems. All volumes on the owner bench are NTFS or FAT32, with no ReFS partition available.
- Responsible PR: 049
- Handoff owner: repository owner zemeng5208
- Verification environment: a Windows volume formatted ReFS
- Acceptance criteria: private-directory checks, migration, and hybrid create are exercised on ReFS, or the attempt fails and the limitation is recorded
- Close conditions: that evidence is in the repository, or the owner excludes ReFS before release. Not closed by NTFS results.

<a id="oi-003"></a>

## OI-003

- Related requirement: [REQ-14.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 013. The plan 013 acceptance text includes cross-device integrity. A second physical device was not run.
- Current state: deferred locally (single physical machine only)
- Reason it is incomplete: Linux cross-location migration keeps the source on the same host, and on 2026-11-28 the owner confirmed only a single physical machine is available locally.
- Responsible PR: 049. Plan 038 remains plugin and time-range export. Plan 051 does not run the device.
- Handoff owner: repository owner zemeng5208
- Verification environment: two physical machines, using the portable vault
- Acceptance criteria: ciphertext is restored or migrated onto the second machine and decrypts there, and the source remains as the plan 013 rule requires
- Close conditions: that run is recorded. Not closed by the same-host migration.

<a id="oi-004"></a>

## OI-004

- Related requirement: [REQ-14.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 013
- Current state: deferred locally (owner prohibited creating a second local OS account)
- Reason it is incomplete: a second OS account was not run. On 2026-11-28 the owner prohibited creating new OS accounts on this computer.
- Responsible PR: 049
- Handoff owner: repository owner zemeng5208
- Verification environment: two OS accounts on one host
- Acceptance criteria: migration or restore across the two accounts is executed and the user check is recorded
- Close conditions: that run is recorded

<a id="oi-005"></a>

## OI-005

- Related requirement: [REQ-14.01](../roadmap/REQUIREMENTS.md)
- Source PR: plan 013. GUI lock display remains plan 042.
- Current state: Core and the Windows 11 client retested, awaiting owner review
- Reason it is incomplete: In the earlier GUI, pausing a locked live session twice returned HTTP 400 and omitted the pause marker. The [ERR-096](modules/core.md#err-096) Core tests covered encrypted writes, denied reads and restart. In the [final local client](CLIENT_061.md), the lock was visible and the wrong password was rejected. Pause and stop succeeded while locked. After unlocking, history showed `7 pause`, `8 resume` and `9 stop`. The owner has yet to confirm this run.
- Responsible PR: 042
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows GUI on a machine that can lock and unlock the vault
- Acceptance criteria: the lock state is visible, a locked read is refused, and a live commit still follows the plan 013 rule
- Close conditions: that GUI run is recorded. Not closed by the Core tests alone.

<a id="oi-006"></a>

## OI-006

- Related requirement: [REQ-11.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 012. Closed locally in plan 054.
- Current state: closed on branch `pr/054-windows11-remediation`
- Reason it is incomplete: satisfied locally. Plan 054 installed portable `TShark (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` and `Editcap (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` under gitignored `.winstrata/toolchain/wireshark/App/Wireshark`, added `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment` in `core/src/hybrid/tests.rs`, read a real risk-tagged PCAPNG capture file (`reason: "risk.connection"`) via `tshark`, and converted/reread it via `editcap -F pcapng` (verifying `0x0A0D0D0A`).
- Responsible PR: 054
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows 11 Home Chinese x64 (10.0.26200) with Wireshark 4.6.10 CLI tools (`WINSTRATA_REQUIRE_PCAP_TOOLS=1`)
- Acceptance criteria: external tool reads a risk-tagged capture written by the store
- Close conditions: met by `TShark` 4.6.10 and `Editcap` 4.6.10 run on `pr/054-windows11-remediation`.

<a id="oi-007"></a>

## OI-007

- [061](STATUS.md#pr-061) · 061 rechecked the WDK link probe. The probe cannot provide a production driver or a load/unload result.

- [060](STATUS.md#pr-060) · The pinned SDK/WDK probe links on Linux. The only `DriverEntry` belongs to a linkage probe. Four catalog entries still refuse missing images. No signed product driver, Secure Boot or HVCI run.

- Related requirement: [AS-001](STATUS.md) and plan 008 acceptance, which requires Windows load and unload
- Source PR: plans 003, 008, 009, 010, and 011. No signed INF/CAT package was built or loaded. Secure Boot and HVCI were not exercised. `CatalogHost` returns `image_absent`.
- Current state: deferred locally (unaccepted; owner prohibited system/driver modifications on this host)
- Reason it is incomplete: Linux linked the plan 003 probes, and the Windows 11 unelevated bench cannot and must not install test-signed drivers or modify Secure Boot/HVCI.
- Responsible PR: the unfinished plan 008 acceptance. Plan 050 still has to verify the full Linux cross-build and does not by itself close the Windows load.
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with Secure Boot and HVCI enabled, and a signed INF/CAT package
- Acceptance criteria: a representative driver loads and unloads, and the evidence names the package, the Windows edition, and the protection state
- Close conditions: that evidence is recorded. A `ready` result from a test host does not close it. Not marked passed.

<a id="oi-008"></a>

## OI-008

- Related requirement: [REQ-14.01](../roadmap/REQUIREMENTS.md)
- Source PR: 013, interrupted rotation. [Recovery design](../architecture/CORE-STORAGE.md)
- Current state: Closed on branch 061
- Retest evidence: [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) · `c71a97c` · `rotation_resumes_on_reopen_after_process_exit` passed across preparation, replacement, pre-cleanup and damaged staging.
- Responsible PR: [061](STATUS.md#pr-061)
- Handoff owner: repository owner zemeng5208
- Verification environment: fault injection between the rewrite and the rewrap, on Linux and on Windows Server 2022
- Acceptance criteria: that crash does not leave new ciphertext under the old wrap, and the retest is recorded
- Close conditions: the retest passes on both environments. DPAPI stays unused under [OI-031](#oi-031). [REQ-14.03](../roadmap/REQUIREMENTS.md) stays in plans 038 and 042.

<a id="oi-009"></a>

## OI-009

- Related requirement: [REQ-19.01](../roadmap/REQUIREMENTS.md)
- Source PR: owner designation on 2026-11-27, recorded by plan 051. Plan 004 measured Amicro, Glasswork, and shadcn-admin only. Upstream commit read for the designation: `c9eece0fe425ee7dfe97d162d39d1665c3bf9368`.
- Current state: partially tested on Windows 11 Edge WebView2 158.0.4370.45
- Reason it is incomplete: Plan 016 mounts the original Ink Switch and Signal Return from revision `c9eece0fe425ee7dfe97d162d39d1665c3bf9368`. Fluent UI, Astryx, and the Geist font file are not product files. Plan 054 ran `packages/ui/vendor/ui-moments/gallery/originals/index.html` offline inside embedded Edge WebView2 `158.0.4370.45` with Microsoft-signed `WebView2Loader.dll` `1.0.2903.40` (`startupMs: 531`, `blockedExternalRequests: 0`, `beforeChecked: "false"`, `afterChecked: "true"`, `svgCount: 5`, `samples: 30`, `intervalMedianMs: 6.1`, `intervalP95Ms: 54.6`). The selected revision's formal license and version closure by the owner remains open.
- Responsible PR: 016
- Handoff owner: repository owner zemeng5208
- Verification environment: the same class of offline WebView2 measurement used for the three measured sources, plus the selected revision's license and version review
- Acceptance criteria: that evidence is recorded for the selected UI Moments revision, or the owner withdraws the designation
- Close conditions: owner review/closure of the selected revision's license and version is recorded alongside the WebView2 measurement.

<a id="oi-010"></a>

## OI-010

- Related requirement: [REQ-28.03](../roadmap/REQUIREMENTS.md)
- Source PR: plans 007 through 013. Plan 054 ran on Windows 11 with pinned Node.js 24.22.3, pnpm 11.25.0, and Rust 1.100.0 (`rustfmt` installed).
- Current state: Windows 11 doctor and build passed, verify open
- Reason it is incomplete: Plan 054 recorded doctor and build. On 061, `cargo dev doctor` passed on `50c90af`, and `cargo dev build` passed in the Windows 11 worktree. Targeted offline tests cover part of the workspace. A complete `cargo dev verify` result is still missing.
- Responsible PR: 050
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with Node.js 24.22.3 and the pinned Rust toolchain
- Acceptance criteria: `cargo dev doctor` and `cargo dev verify` are recorded on that Windows host
- Close conditions: that record exists.

<a id="oi-011"></a>

## OI-011

- Related requirement: [REQ-28.01](../roadmap/REQUIREMENTS.md)
- Source PR: plan 001. Linux doctor, init, build, and verify passed. Plan 054 ran `doctor` and `build` on Windows 11.
- Current state: Windows 11 doctor, init and build recorded, verify open
- Reason it is incomplete: The 061 baseline passed `cargo dev doctor`. The Windows 11 worktree completed `cargo dev init` with dependencies already present and `cargo dev build` using Rust 1.100.0, Node 24.22.3 and pnpm 11.25.0. A full `cargo dev verify` result is still missing.
- Responsible PR: 050
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows x64 with the pinned toolchain
- Acceptance criteria: `cargo dev doctor`, `cargo dev init`, `cargo dev build`, and `cargo dev verify` pass on that host, or the failures are recorded as errors
- Close conditions: the command results are recorded

<a id="oi-012"></a>

## OI-012

- Related requirement: plan 003 acceptance, link and inspect real artifacts
- Source PR: plan 003. The Linux probes linked. `cargo dev cross-probe` runs on Linux only; the Windows bench `target/` contains no Linux cross-build outputs.
- Current state: deferred locally (no Linux cross-build outputs on this Windows bench)
- Reason it is incomplete: `cargo dev cross-probe` is Linux-only and the Windows local bench holds no Linux `target/` driver artifacts. Signing and load remain [OI-007](#oi-007).
- Responsible PR: 050 for the cross-build evidence on Linux. OI-007 remains the load.
- Handoff owner: repository owner zemeng5208
- Verification environment: Linux cross-build toolchain plus a Windows host inspecting real linked PE images
- Acceptance criteria: the images are inspected on Windows, or the owner records why the Linux inspection remains the only evidence
- Close conditions: that record exists. It does not mark a driver loaded.

<a id="oi-013"></a>

## OI-013

- Related requirement: [AS-002](STATUS.md) and [E2E-11](#e2e-11)
- Source PR: plan 008 and plan 016. Closed locally for Windows 11 ordinary user in plan 054.
- Current state: closed on Windows 11 ordinary user (`pr/054-windows11-remediation`)
- Reason it is incomplete: satisfied on Windows 11 Home Chinese x64 (10.0.26200) under ordinary unelevated user (`administratorToken: false`, `windows_ordinary` on `/service`). Both the live official GUI WebView2 158.0.4370.45 session (`startupMs: 685`, theme switching, `zh-CN` toggle, D-drive onboarding, `480x700` layout check) and `winstrata-desktop` `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits` passed without elevation.
- Responsible PR: 054
- Handoff owner: repository owner zemeng5208
- Verification environment: an ordinary-user Windows 11 10.0.26200 GUI session
- Acceptance criteria: the GUI runs under an unelevated user and the privilege is recorded
- Close conditions: met by Windows 11 ordinary-user evidence in [STATUS.md](STATUS.md#pr-054-verification) (does not waive full E2E-11 dashboard/widgets).

<a id="oi-014"></a>

## OI-014

- [061](STATUS.md#pr-061) · SCM callbacks now exist. Registration, account and recovery under a real service manager remain untested. No automatic installation.

- [060](STATUS.md#pr-060) · Session teardown and the SCM missing-image fixture were reviewed. A persistent installed service and recovery across reboot still require an authorized host.

- Related requirement: plan 008 acceptance for the service control plane
- Source PR: plan 008. `winstrata-service` is not registered with the Service Control Manager.
- Current state: deferred locally (unaccepted; owner prohibited modifying system services)
- Reason it is incomplete: Plan 008 exercised the pipe and token boundary. Registering a real service requires an authorized test host. Server 2022 SCM evidence for ERR-021 is in the [service plugin record](modules/strata-services.md#err-021). On `50c90af`, temporary pipe access, restricted-token denial, stop, restart and read-only SCM observation passed without registering a service or loading a driver.
- Responsible PR: unfinished plan 008 acceptance. The owner schedules the services change. Plan 047 does not replace this item.
- Handoff owner: repository owner zemeng5208
- Verification environment: elevated Windows Service Control Manager (not permitted on owner's single bench)
- Acceptance criteria: `winstrata-service` is created, started, and stopped through the Service Control Manager, or the owner names another plan that owns registration before plan 008 can be called accepted
- Close conditions: one of those two records exists

<a id="oi-015"></a>

## OI-015

- Related requirement: [AS-007](STATUS.md) and [REQ-06.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 010. Sampling does not emit an event for a process that starts and exits between samples. Exit time is the sample time. ETW, kernel callbacks, command lines, and service stop records are not part of plan 010.
- Current state: known limitation
- Reason it is incomplete: Plan 018 presents the plan 010 sample through `strata.process`, including real process, thread, module, tree, and provenance events, and it joins the sampler on disable. The service stop record is now `service.stopped` in plan 022 and is covered by the tracker test. A live Service Control Manager transition into stopped was not observed on this Linux host. ETW, kernel callbacks, command lines, and processes that exist only between samples stay open and are not plan 022. The 061 Windows 11 baseline also verified process trees and exits. It did not exercise kernel callbacks or ETW.
- Responsible PR: Plan 022 records `service.stopped`, and the tracker test covers that record. A live Service Control Manager transition into stopped was not observed on this Linux host ([OI-043](#oi-043)). ETW, command lines, kernel callbacks, and processes that exist only between samples stay open and are not plan 022. They stay open until the owner confirms they remain outside plan 018 or a later plan tests them.
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with the source that plan 018 or 022 actually implements
- Acceptance criteria: the deferred source is tested, or the owner confirms it stays out of those plans
- Close conditions: that confirmation or test is recorded. Not closed by the sampler tests.

<a id="oi-016"></a>

## OI-016

- Related requirement: [AS-006](STATUS.md)
- Source PR: plan 009. `ReadDirectoryChangesW` and `RegNotifyChangeKeyValue` omit `precision_ns` and the acting process. A signed minifilter or registry callback was not loaded.
- Current state: closed
- Reason it is incomplete: the live Windows result is now recorded. The evidence is user-mode size and permission metadata. `precision_ns` and the acting process stay omitted. A signed file minifilter was not loaded. This is not kernel attribution.
- Responsible PR: 021. Plan 019's user-mode registry evidence is recorded and is not kernel attribution.
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows file watch or a later approved kernel callback
- Acceptance criteria: plan 021 tests its before/after attribution, or the omitted fields stay documented
- Close conditions: met on `dc9d9e378f9f585929f6acfc18944411f1bbcc75`. Windows Server 2022 passed `windows_trace_records_metadata_without_content`: a real create, size change, and removal were observed, the secret file bytes were absent, `precision_ns` was omitted, and the process field was omitted. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981512). Not closed by plan 019. Not kernel attribution. [ERR-019](ERRORS.md#err-019) is the failed run that preceded this result.

<a id="oi-017"></a>

## OI-017

- [060](STATUS.md#pr-060) · Validated payload lengths and wildcard attribution. This does not supply representative Windows traffic or a signed network driver.

- Related requirement: plan 011 acceptance and [E2E-04](#e2e-04)
- Source PR: plan 011. Signed `strata-net.sys` load, topology, discovery, and PCAPNG export were not run. Untagged connection metadata is not persisted. `CatalogHost` still returns `image_absent`.
- Current state: partially verified in plan 031 (`strata.net` user-mode topology, discovery, zero untagged disk writes, and Wireshark 4.6.10 PCAPNG export pass; signed `strata-net.sys` remains [OI-007](#oi-007))
- Reason it is incomplete: Plan 031 implements `strata.net` out-of-process user-mode observation, process attribution, wire-header protocol classification, topology (`observed` vs `inferred` links + visibility gaps), default-off bounded local discovery, `stats.json` aggregate-only state, and multi-packet PCAPNG export verified with `tshark`/`editcap` 4.6.10. The 061 client read `/network` statistics without scanning. Signed `strata-net.sys` (`OI-007`, `CatalogHost` still returns `image_absent`), the remaining GUI interactions ([PR 042](../roadmap/PLAN.md#pr-042)), and live elevated non-loopback TLS capture ([OI-034](#oi-034)) remain open.
- Responsible PR: 031 for user-mode `strata.net`; [OI-007](#oi-007) for signed driver; 042 for GUI `/network`
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows (with authorized network capture or signed driver under [OI-007](#oi-007)) and Linux workspace checks
- Acceptance criteria: `strata.net` scenarios are recorded honestly with real visibility gaps, and a signed driver is never claimed unless [OI-007](#oi-007) is closed
- Close conditions: [OI-007](#oi-007) and [E2E-04](#e2e-04) evidence are recorded

<a id="oi-018"></a>

## OI-018

- Related requirement: plan 009 file-watch behavior
- Source PR: plan 009. A live overflow of the 16 KiB file buffer was not forced.
- Current state: closed
- Reason it is incomplete: the live overflow has now been recorded. The production buffer stayed 16 KiB.
- Responsible PR: 021
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows Server 2022, GitHub Actions `windows-2022`
- Acceptance criteria: the test forces the overflow and records the gap behavior
- Close conditions: met. On head `0b46a2edba97a587d774d1b721f714dde840f6a6`, `windows_file_watch_overflow_records_a_lost_gap` passed. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687). The same job later failed [ERR-019](ERRORS.md#err-019) in the trace plugin. That failure does not reopen this overflow result.

<a id="oi-019"></a>

## OI-019

- Related requirement: plan 004 isolation evidence and [REQ-21.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 004 and plan 015; updated in plan 054 on Windows 11.
- Current state: Win11 ordinary and restricted desktop tests pass. Dedicated service-session coverage remains open.
- Reason it is incomplete: Plan 054 recorded the original failure. Plan 058 exercises Python, JavaScript and TypeScript in real AppContainers. A Windows 11 Session 0 run on a dedicated host is still required for that environment. See [ERR-028](modules/core.md#err-028) and the [retest](STATUS.md#phase-2-review).
- Responsible PR: 058 for the runtime fix. 049 for the client/service-session matrix.
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows AppContainer (both interactive `WinSta0\Default` and restricted/Session 0 desktops)
- Acceptance criteria: each named gap is tested across Python, JavaScript, and TypeScript or explicitly bounded with evidence
- Close conditions: [ERR-028](modules/core.md#err-028) / [OI-062](#oi-062) is resolved or explicitly bounded by the owner.

<a id="oi-020"></a>

## OI-020

- Related requirement: [E2E-08](#e2e-08) and [E2E-15](#e2e-15)
- Source PR: plan 007. Windows 10/11 client behavior, GUI latency, sustained pressure, dynamic budgets, authenticated IPC, ReFS, and encrypted migration were not run in that plan. Encrypted migration was later exercised by plan 013 on Linux and on Windows Server 2022 review head `36b5cd6`.
- Current state: Windows 11 short tests only
- Reason it is incomplete: After the short plan 026 Linux run, `50c90af` exercised authenticated pipe access, reduced-token denial, restart, queue pressure, pause and recovery on Windows 11. The 061 worktree added short process and GUI observations. Sustained load, GUI latency under pressure, ReFS and the Windows 10 client remain unverified.
- Responsible PR: 015 for authenticated IPC, 048 for sustained pressure and GUI latency. Plan 026 does not close this row.
- Handoff owner: repository owner zemeng5208
- Verification environment: the environment each responsible plan names
- Acceptance criteria: the named measurement or IPC check is recorded
- Close conditions: those records exist. The 20,000-event Linux release sample does not close them.

<a id="oi-021"></a>

## OI-021

- Related requirement: [REQ-28.03](../roadmap/REQUIREMENTS.md)
- Source PR: plan 006. Closed in plan 054 on branch `pr/054-windows11-remediation`.
- Current state: closed on branch `pr/054-windows11-remediation`
- Reason it is incomplete: satisfied locally. Plan 054 installed the `rustfmt` component for `1.100.0-x86_64-pc-windows-msvc`, formatted `toolchains/dev`, and verified `cargo fmt --check -p winstrata-dev` exits 0.
- Responsible PR: 054
- Handoff owner: repository owner zemeng5208
- Verification environment: pinned Rust 1.100.0 toolchain with `rustfmt`
- Acceptance criteria: `cargo fmt --check -p winstrata-dev` exits 0 cleanly
- Close conditions: met by `cargo fmt -p winstrata-dev` and `cargo fmt --check -p winstrata-dev` on `pr/054-windows11-remediation`.

<a id="oi-022"></a>

## OI-022

- Related requirement: the repository-name row in [open decisions](../roadmap/PLAN.md#section-19)
- Source PR: plan 000
- Current state: pending decision
- Reason it is incomplete: another software business uses winstrata.com. Formal trademark verification is pending.
- Responsible PR: the owner, outside a feature plan
- Handoff owner: repository owner zemeng5208
- Verification environment: the trademark search the owner chooses
- Acceptance criteria: the formal result is recorded
- Close conditions: that result is in the repository

<a id="oi-023"></a>

## OI-023

- Related requirement: [AS-003](STATUS.md) and [REQ-19.02](../roadmap/REQUIREMENTS.md)
- Source PR: the open-decision list, resolved by owner P0 confirmation on 2026-12-01 for Plan 056.
- Current state: closed by owner decision (`white-acrylic` initial default theme + full locked `shadcn-admin` UI primitives and `recharts`)
- Reason it is incomplete: Plan 016 stored no theme until selected and deferred UI suite scope. On 2026-12-01 the owner confirmed **White Acrylic** (`white-acrylic`) as the initial default theme when unset, auto-following Windows display locale into Simplified Chinese with runtime switcher, and reusing the full locked `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI primitives and `recharts` without adding unapproved upstream sources.
- Responsible PR: 056
- Handoff owner: repository owner zemeng5208
- Verification environment: `apps/desktop` and Windows 11 WebView2 (`winstrata-desktop` + DOM/CSP checks)
- Acceptance criteria: White Acrylic renders as initial default when `theme === null` while explicit selection persists in `gui.json`
- Close conditions: met by owner P0 confirmation on 2026-12-01 and implemented in Plan 056 (`pr/056-official-gui-refactor`).

<a id="oi-024"></a>

## OI-024

- Related requirement: [AS-003](STATUS.md) and the capacity row in [open decisions](../roadmap/PLAN.md#section-19)
- Source PR: plans 000 and 012. Retention days can be stored. Cleanup is plan 030. Plan 101 (U05-C [pin protection](../architecture/STORAGE.md#pin-protection)) performs zero 24 h lossy compaction and zero automatic expiration deletion (`pin_release` and expiry yield `deleted_history_records: 0`), leaving `core/src/storage_policy.rs` unchanged.
- Current state: pending decision
- Reason it is incomplete: units, saved-log accounting, the default cleanup selection, and expiration authorization are not confirmed
- Responsible PR: 030
- Handoff owner: repository owner zemeng5208
- Verification environment: the plan 030 cleanup flow
- Acceptance criteria: those semantics are confirmed before cleanup deletes data
- Close conditions: the decision and the plan 030 test are recorded

<a id="oi-025"></a>

## OI-025

- Related requirement: [AS-003](STATUS.md) and [REQ-10.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 011 and plan 031 do not persist untagged connection metadata. Untagged raw packets remain memory-only. Plan 101 (U05-C [pin protection](../architecture/STORAGE.md#pin-protection)) leaves this boundary unchanged: pins never authorize packet capture and never recover dropped or `live_only` data.
- Current state: pending decision
- Reason it is incomplete: whether to persist lightweight untagged connection metadata is undecided. Plan 031 stores only aggregate counts and policy settings in `stats.json` and writes zero untagged IP/domain/process/topology/discovery records to disk.
- Responsible PR: the owner decides before any later PR persists untagged connection metadata
- Handoff owner: repository owner zemeng5208
- Verification environment: not a runtime persistence path until the decision exists
- Acceptance criteria: the decision is written into the roadmap
- Close conditions: that decision is recorded. Plans 011 and 031 keeping untagged metadata in memory do not choose the long-term policy.

<a id="oi-026"></a>

## OI-026

- Related requirement: [AS-003](STATUS.md) and [REQ-27.01](../roadmap/REQUIREMENTS.md)
- Source PR: the acceptance plan gives a suggested procedure. The owner has not confirmed it.
- Current state: pending decision
- Reason it is incomplete: representative workloads, averages and peaks, accounting, and the exact hardware are still open
- Responsible PR: 048
- Handoff owner: repository owner zemeng5208
- Verification environment: the hardware named when the owner confirms the method
- Acceptance criteria: the measurement definition is confirmed before results are declared
- Close conditions: the confirmation is recorded

<a id="oi-027"></a>

## OI-027

- Related requirement: the Windows row in [open decisions](../roadmap/PLAN.md#section-19)
- Source PR: plan 000. Windows 10/11 x64 is the range. The minimum build is not confirmed.
- Current state: pending decision
- Reason it is incomplete: Windows 11 build 26200.9457 supplied one ordinary client sample. It establishes neither a Windows 10 result nor the minimum supported build. See [OI-001](#oi-001).
- Responsible PR: 049
- Handoff owner: repository owner zemeng5208
- Verification environment: the client versions in OI-001
- Acceptance criteria: the minimum supported build is recorded from those runs or from an owner decision
- Close conditions: that record exists

<a id="oi-028"></a>

## OI-028

- Related requirement: [AS-004](STATUS.md)
- Source PR: plan 007. The worker pool uses the Rust standard library because no async-runtime crate is approved.
- Current state: recorded constraint
- Reason it is incomplete: this is a standing constraint, not an unverified claim that an async runtime was tested
- Responsible PR: a future dependency plan, only if a replacement runtime is proposed
- Handoff owner: repository owner zemeng5208
- Verification environment: not applicable while the standard library remains the implementation
- Acceptance criteria: the constraint stays in force until a separate dependency approval
- Close conditions: an approved dependency replaces it, or it remains recorded as the current design. It is not a defect.

<a id="oi-029"></a>

## OI-029

- Related requirement: [AS-005](STATUS.md)
- Source PR: plan 008. The service authenticates the OS user, not the process role. A process running as the service owner can send role `core`.
- Current state: known limitation
- Reason it is incomplete: plugin capability separation is not implemented
- Responsible PR: 014 and 015
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows pipe or the Linux peer, with two processes of the same OS user
- Acceptance criteria: a same-user process cannot gain another role's subscribe rights, or the owner accepts the limit for the release
- Close conditions: the test or the acceptance is recorded

<a id="oi-030"></a>

## OI-030

- Related requirement: [AS-008](STATUS.md)
- Source PR: plan 012. No SQLite crate was added. Replacing the segment format needs a separate dependency decision.
- Current state: recorded constraint
- Reason it is incomplete: this is the approved storage shape, not a missing test of SQLite
- Responsible PR: a future dependency plan, only if SQLite is proposed
- Handoff owner: repository owner zemeng5208
- Verification environment: not applicable while segments remain the store
- Acceptance criteria: the constraint stays until a dependency approval
- Close conditions: that approval, or the constraint remains the current design. It is not a defect.

<a id="oi-031"></a>

## OI-031

- Related requirement: [AS-009](STATUS.md) and [REQ-14.03](../roadmap/REQUIREMENTS.md)
- Source PR: plan 013. The portable vault does not use DPAPI, because that ciphertext binds to one Windows profile and blocks restore on another machine.
- Current state: recorded constraint
- Reason it is incomplete: DPAPI was not used, and it is not claimed as an accepted protection method
- Responsible PR: 038 and 042 still own REQ-14.03. A DPAPI design would be a new dependency and product decision.
- Handoff owner: repository owner zemeng5208
- Verification environment: not a DPAPI run
- Acceptance criteria: the portable vault stays free of DPAPI unless the owner approves a different, non-portable path
- Close conditions: the constraint remains, or a new approved design replaces it. REQ-14.03 is not accepted.

<a id="oi-032"></a>

## OI-032

- Related requirement: evidence for the plan 009 and plan 010 merge commits
- Source PR: merge `8fe3014846605a726249f64d58eaca9362eaacd4` and merge `145617f466fbb446085ec237a0593da50422e5d7`. When those records were written, the commit-status API returned no contexts. The workflow runs themselves succeeded. [Plan 009 main CI](https://github.com/zemeng5208/winstrata/actions/runs/46012223713). [Plan 010 main CI](https://github.com/zemeng5208/winstrata/actions/runs/46014395187).
- Current state: evidence gap
- Reason it is incomplete: On 2026-12-12, repeat checks of both merge SHAs before and after the baseline returned `[]` from the commit status endpoint. Both workflow runs succeeded, but neither status description was recovered. A later published description or explicit owner acceptance is still required.
- Responsible PR: the next records update
- Handoff owner: repository owner zemeng5208
- Verification environment: the GitHub commit-status API for those two SHAs
- Acceptance criteria: a later read records the description, or the owner accepts the workflow success without a stored description
- Close conditions: one of those two outcomes is written down. This is not a product defect.

<a id="oi-033"></a>

## OI-033

- Related requirement: [AG-12](../standards/GIT_AND_PR.md#ag-12). Closing another PR needs the owner's approval.
- Source PR: [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11) (`4017bc7aa8219ea317aa27fb2b65c0d2cd8ef9a3`)
- Current state: Closed by the owner on 2026-11-27
- Reason it is incomplete: Owner `zemeng5208` closed [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11) without merging at `2026-11-27T17:26:51Z`. Confirmed from the GitHub issue API in plan 058.
- Responsible PR: 051 for the documentation, 058 for reconciliation.
- Handoff owner: repository owner zemeng5208
- Verification environment: GitHub
- Acceptance criteria: PR #11 is closed by the owner after the documentation is on main, or the owner keeps it open for a stated reason
- Close conditions: Met. The owner closed the superseded PR after plan 051 merged.

<a id="oi-034"></a>

## OI-034

- Related requirement: plan 011 and plan 031 capture evidence
- Source PR: plan 011 (`AF_PACKET` `EPERM` when unprivileged) and plan 031 (`strata.net` user-mode capture and header classification).
- Current state: known limitation (wire-header TLS classification verified via staged/unit packets and unprivileged `capture_inaccessible` / `driver_image_absent` gaps recorded on Windows 11; elevated live non-loopback capture stays open in authorized lab/CI)
- Reason it is incomplete: unprivileged runs on Linux and ordinary-user Windows 11 do not have raw-socket / WFP driver capture rights on live non-loopback NICs, so live raw sockets report `capture_inaccessible` while protocol classification and selective TLS packet persistence are exercised on controlled frames and live loopback TCP exchanges. The final Windows 11 desktop reported `capture_inaccessible` with OS code `10013` while it displayed the [flow counts](#e2e-04).
- Responsible PR: 031 (records ordinary-user visibility gaps accurately); authorized elevated/driver verification remains open until [OI-007](#oi-007) or an authorized elevated lab run is recorded
- Handoff owner: repository owner zemeng5208
- Verification environment: an authorized capture environment, named as CI or as an approved lab
- Acceptance criteria: the record states the privilege actually used and whether live or controlled TLS headers were classified
- Close conditions: authorized live elevated/driver capture evidence is recorded and never conflates unprivileged or local-root runs with CI

<a id="oi-035"></a>

## OI-035

- Related requirement: the plan 004 toolchain note in the [platform report](../architecture/PLATFORM_FEASIBILITY.md)
- Source PR: plan 004. Known Vite advisory [GHSA-587h-7wmj-h5pm](https://github.com/advisories/GHSA-587h-7wmj-h5pm) affects upstream-locked development tooling.
- Current state: known limitation
- Reason it is incomplete: Plan 016 does not adopt Vite. The official shell is built with the plan 004 integrity-checked esbuild unpack from the approved sources' lockfiles. A production toolchain is still not selected, so the advisory has not been re-reviewed for one.
- Responsible PR: 016, before a production toolchain is selected
- Handoff owner: repository owner zemeng5208
- Verification environment: the advisory and the selected toolchain's lockfile
- Acceptance criteria: a fresh review is recorded before that toolchain is adopted
- Close conditions: the review is recorded. The trial dependency authorization does not close it.

<a id="e2e-01"></a>

## E2E-01

- [059](STATUS.md#pr-059) · Encrypted setup, separate scope, restart and baseline passed on Linux. Repeat in native Windows clients with all storage choices.

- Related requirement: [E2E-01](../roadmap/ACCEPTANCE.md#e2e-01)
- Source PR: the acceptance plan. No end-to-end run is recorded.
- Current state: not done
- Reason it is incomplete: The earlier 061 client completed quick setup from empty settings, canceled and selected real directories, started live monitoring and displayed Pulse readings. The final local build separately verified [locked writes](#oi-005). The eight-step path, encryption, storage alternatives and reconstructed baseline still need a single complete replay.
- Responsible PR: 017
- Handoff owner: repository owner zemeng5208
- Verification environment: a real Windows launch with a chosen data location
- Acceptance criteria: the scenario text in the acceptance plan
- Close conditions: a real run records the expected evidence. Not marked passed.

<a id="e2e-02"></a>

## E2E-02

- [060](STATUS.md#pr-060) · Host cleanup and process sampling regressions cover only part of this scenario.

- Related requirement: [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02)
- Source PR: plans 009 and 010 record that E2E-02 was not run
- Current state: not done
- Reason it is incomplete: plan 020 watches user and system environment and PATH. Plan 021 adds the file plugin and an exact-path history projection. This scenario still needs the GUI query, a chosen disk, and other users. That run was not done. Not marked passed. The 061 baseline exercised real file creation, modification, rename, removal, loss and process exit. It did not change registry or environment settings.
- Responsible PR: 021
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with a chosen disk and test keys
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-03"></a>

## E2E-03

- Related requirement: [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03)
- Source PR: plan 010
- Current state: not done
- Reason it is incomplete: The 061 baseline exercised real process trees, exits and file changes. Separately, [#51 / 034, OI-066](https://github.com/zemeng5208/winstrata/blob/a04ff7402b6d0e31aa0883e853b93b37f2a41dbc/docs/records/OPEN_ITEMS.md#oi-066) at `a04ff74` passed 8 tests per profile and 3 additional Windows 11 checks. Two standard tools went from 0 to 2 to 1 to 0 processes, with four shared modules preserved. Read-only SCM matched two configurations, but the Spooler PID was not verified. Across 96 timed queries, handles returned to 85 in each round. These are separate candidate results. Plan 061 does not deliver 034. Installation, ownership, removal safety and Windows 10 are still open.
- Responsible PR: 035
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with legitimate software to install and remove
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-04"></a>

## E2E-04

- [060](STATUS.md#pr-060) · Loopback and parser checks cover direction and payload bounds. The complete Windows GUI workflow remains open.

- Related requirement: [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04)
- Source PR: plan 011, plan 029, and plan 031
- Current state: Partially verified. Plugin-level observation, topology, default-off discovery, zero untagged disk writes, risk-tagged capture, and Wireshark 4.6.10 PCAPNG export verified in `winstrata-strata-net`. Windows 11 GUI statistics were verified separately. Further interactions and the full end-to-end run remain open.
- Reason it is incomplete: Plan 031 verifies live loopback connection attribution, collection scope filtering, topology graph (`observed` vs `inferred` links + visibility gaps), authorized discovery guardrails, zero untagged disk writes, storage integration, and multi-packet `.pcapng` export via external `tshark`/`editcap` 4.6.10. The earlier 061 client encountered [ERR-098](ERRORS.md#err-098) when enabling StrataNet. In the [final local build](CLIENT_061.md), `/network` showed `flows=134` and `scans=0`. Raw capture returned `capture_inaccessible` with code `10013`. Further [GUI interactions](../roadmap/PLAN.md#pr-042), [elevated capture](#oi-034), [driver coverage](#oi-007) and a full run remain open.
- Responsible PR: 031 (core + `strata.net` engine), 042 (GUI presentation)
- Handoff owner: repository owner zemeng5208
- Verification environment: an authorized Windows network with the official desktop GUI running
- Acceptance criteria: the scenario text
- Close conditions: that end-to-end run is recorded

<a id="e2e-05"></a>

## E2E-05

- Related requirement: [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05)
- Source PR: plan 012
- Current state: not done
- Reason it is incomplete: The 061 accelerated GUI run exercised threshold changes, decline and explicit deletion of one test log. See [OI-059](#oi-059). Default-size thresholds, restart and index consistency still need one integrated run.
- Responsible PR: 030
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with enough collected data to cross the thresholds, using lower thresholds first if needed
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-06"></a>

## E2E-06

- Related requirement: [E2E-06](../roadmap/ACCEPTANCE.md#e2e-06)
- Source PR: the acceptance plan. Plugins are not implemented.
- Current state: not done
- Reason it is incomplete: Baseline lifecycle tests covered update, rollback, revocation and cleanup. [ERR-098](ERRORS.md#err-098) traced Windows error 32 to a transient sharing conflict during atomic replacement. After the fix, four runs of 30 live StrataNet toggle cycles passed. In the final GUI, switching StrataNet off and back on changed the active count from 7 to 6 to 7. The other six PIDs stayed unchanged. Market installation and the full replacement and rollback flow remain with 043. [ERR-131](modules/core.md#err-131) tracks the Windows regression after 077. Overlap an actual metric write with Net opt-out, check the saved selection and the other five instances, then recheck on Windows clients. The 078 candidate and main supplements passed. 079 also requires individual pause and resume, lost access, failure guidance and global release for the three monitors. Retain Windows 10/11 client checks.
- Responsible PR: 043
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with real plugins
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-07"></a>

## E2E-07

- Related requirement: [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07)
- Source PR: the acceptance plan
- Current state: not done
- Reason it is incomplete: Windows 11 now has official page evidence for all three script languages and live filter rules. See [OI-044](#oi-044), [OI-045](#oi-045) and [OI-053](#oi-053). The separate fallback tests do not cover the full script, filter and manual snapshot comparison flow from plan 038.
- Responsible PR: 027 for the workbench. Snapshots stay 038. Filter fallback stays 028.
- Handoff owner: repository owner zemeng5208
- Verification environment: the script workbench on Windows
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-08"></a>

## E2E-08

- [059](STATUS.md#pr-059) · Desktop launch samples cover one host process. Measure full Windows process trees and sensors on representative hardware.

- Related requirement: [E2E-08](../roadmap/ACCEPTANCE.md#e2e-08)
- Source PR: plan 007
- Current state: not done
- Reason it is incomplete: The 061 client displayed GPU, memory, health and budget readings. Separate pressure and pause tests were short. Authorized sustained load, SSD counters, unavailable devices and resource limits across the full workflow remain open. See [OI-046](#oi-046), [OI-051](#oi-051) and [OI-063](#oi-063).
- Responsible PR: 048
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows under an authorized load
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-09"></a>

## E2E-09

- Related requirement: [E2E-09](../roadmap/ACCEPTANCE.md#e2e-09)
- Source PR: plan 012
- Current state: not done
- Reason it is incomplete: 076 verifies desktop search on controlled inputs. The real client scenario must still trace an application across sources, timeline, relations, exports and side-effect-free playback. Plan 101 (U05-C [per-app archives](../architecture/APPS.md#app-archive), [shared DLL bidirectional links](../architecture/DEPENDENCY.md#app-archive) and [`/history/apps`](../architecture/FRONTEND.md#app-archive)) still requires post-rebase merge-candidate CI, real two-app shared DLL verification and real Windows client acceptance.
- Responsible PR: 041, 076 and U11 client acceptance
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows with a real application across sources
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-10"></a>

## E2E-10

- [059](STATUS.md#pr-059) · Linux lock, resume and journal preservation passed. Continue the Windows monitoring, backup and rotation matrix.

- Related requirement: [E2E-10](../roadmap/ACCEPTANCE.md#e2e-10)
- Source PR: plans 012 and 013
- Current state: not done
- Reason it is incomplete: The Windows 11 baseline covered backup, same-machine migration and rejected invalid restore targets. The final 061 client wrote pause and stop markers while locked and read them after unlocking ([OI-005](#oi-005)). The separate device, account, isolation and import scenarios remain open under [OI-003](#oi-003) and [OI-004](#oi-004). The 061 rotation result remains recorded in [OI-008](#oi-008).
- Responsible PR: 042
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with the vault locked during monitoring
- Acceptance criteria: the scenario text, and the four open items it depends on are closed or explicitly still excluded by the owner
- Close conditions: that run is recorded. The Core tests do not close it.

<a id="e2e-11"></a>

## E2E-11

- [059](STATUS.md#pr-059) · Both languages and all 12 routes passed on Chromium 156. Repeat the dialogs, startup panel and tray in native WebView2.

- Related requirement: [E2E-11](../roadmap/ACCEPTANCE.md#e2e-11)
- Source PR: plan 004 measured three components. UI Moments is [OI-009](#oi-009).
- Current state: not done
- Reason it is incomplete: The earlier Windows 11 client exercised all 12 routes in Chinese and English, three themes, narrow windows, edge layout, tray restore and live controls. After [ERR-098](ERRORS.md#err-098), the final local build switched to history, recorded `11 history` and stopped all seven instances. See [final client evidence](CLIENT_061.md) for [ERR-099](ERRORS.md#err-099). The full continuity, persistence and performance checks remain open. [088](STATUS.md#pr-088) retests isolated profiles, tray restore and full exit under [ERR-174](modules/desktop.md#err-174). [Plan 099](STATUS.md#pr-099) (U07-A) real Windows WebView2 tray hide suspension, six-step delayed/immediate WebView2 release, automatic idle-lock `uiResume` clearing, authenticated reopen and dual-OS `dist` hash parity remain pending final merge-candidate CI, client runs and post-merge `main` re-verification. The full standard-account client scenario stays open.
- Responsible PR: 016, 042
- Handoff owner: repository owner zemeng5208
- Verification environment: real Windows WebView2
- Acceptance criteria: the scenario text, including three themes
- Close conditions: that run is recorded

<a id="e2e-12"></a>

## E2E-12

- Related requirement: [E2E-12](../roadmap/ACCEPTANCE.md#e2e-12)
- Source PR: the acceptance plan
- Current state: not done
- Reason it is incomplete: local MCP product flows are later plans
- Responsible PR: 045
- Handoff owner: repository owner zemeng5208
- Verification environment: a real local agent on the same machine
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-13"></a>

## E2E-13

- Related requirement: [E2E-13](../roadmap/ACCEPTANCE.md#e2e-13)
- Source PR: the acceptance plan
- Current state: not done
- Reason it is incomplete: rescue is plan 047 and has not started
- Responsible PR: 047
- Handoff owner: repository owner zemeng5208
- Verification environment: an isolated Windows host with harmless targets
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-14"></a>

## E2E-14

- [060](STATUS.md#pr-060) · Catalog refusal and test-session cleanup do not establish real driver or service deployment.

- Related requirement: [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- Source PR: plan 008, [037](STATUS.md#pr-037) and [087](STATUS.md#pr-087)
- Current state: not done. 087 hosted checks cover the read-only UI, scope, real attribute changes, unavailable settings and exit recovery.
- Reason it is incomplete: The Windows 11 baseline exercised temporary named pipes, restart and read-only SCM and driver inventories. Real service installation, signed drivers, update, security and certificate checks remain open.
- Responsible PR: 036, 037, 087 and U11 for Windows 10/11 acceptance.
- Handoff owner: repository owner zemeng5208
- Verification environment: an authorized Windows host
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded, including real certificate changes, privilege levels, coverage gaps and checks for unintended system changes on authorized clients.

<a id="e2e-15"></a>

## E2E-15

- [060](STATUS.md#pr-060) · Repeated user-mode sampling measured descriptor lifetime. Long runs, abrupt termination and real driver resource use remain unverified.

- [059](STATUS.md#pr-059) · Repeated Linux desktop launches and unchanged polls measured. Full Windows workload and durability acceptance remain open.

- Related requirement: [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15)
- Source PR: plans 007 and 008
- Current state: not done
- Reason it is incomplete: Short queue-pressure, recovery and process-interruption tests passed on the Windows 11 baseline. They do not cover the sustained, burst, disk-full and abnormal-exit workflow as a whole.
- Responsible PR: 048
- Handoff owner: repository owner zemeng5208
- Verification environment: an authorized Windows host that can be driven into those conditions
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-16"></a>

## E2E-16

- [059](STATUS.md#pr-059) · Host and cross-target checks cover development only. Reconcile final packages, client runs and CI on merged main.

- Related requirement: [E2E-16](../roadmap/ACCEPTANCE.md#e2e-16)
- Source PR: the acceptance plan. Plan 000 checked the then-current 61 rules and 51 plans. That historical check is not this scenario.
- Current state: not done
- Reason it is incomplete: final release reconciliation has not been run. Main `a2471d5fc13f0a307ee39d2629c454aea4537809` failed Windows workspace checks. Plan 052 later passed them on `004974215e239f96160b47d3eef40a84c316e802`. See [ERR-005](modules/core.md#err-005).
- Responsible PR: 050
- Handoff owner: repository owner zemeng5208
- Verification environment: the exact merge candidate and actual main
- Acceptance criteria: the scenario text, including 65 rules after AG-64 and AG-65 are in effect
- Close conditions: that run is recorded on a main commit whose required checks are green

<a id="oi-036"></a>

## OI-036

- Related requirement: [REQ-19.01](../roadmap/REQUIREMENTS.md) and [REQ-19.15](../roadmap/REQUIREMENTS.md)
- Source PR: unmerged GitHub PR #21, `pr/016-desktop-gui`, head `64bd627c362ad025869905441bee7802dda19ac1`. Main `0accacb` has no GUI file.
- Current state: register matches this commit; E2E-19 still open
- Reason it is incomplete: This commit's source register matches the vendored files, including the UI Moments originals. Closed PR #21's `packages/ui/static/shell.js` and `packages/ui/static/themes.css` are not in this commit. WebView2 measurement remains [OI-009](#oi-009). E2E-19 has no implementation plan ID and is not plan 016 acceptance.
- Responsible PR: plan 016, on its existing row. Plan 053 does not add itself to that dependency cell and does not edit the branch.
- Handoff owner: repository owner zemeng5208
- Verification environment: the plan 016 change that merges official GUI files, compared with the upstream revisions
- Acceptance criteria: [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19) for files in that commit. The host-authored layout and paint are either replaced by the approved sources or recorded as an owner-approved gap.
- Close conditions: the source register rows match the files in the same commit. Not closed by this standards change.

<a id="oi-037"></a>

## OI-037

- Related requirement: [REQ-19.06](../roadmap/REQUIREMENTS.md) through [REQ-19.14](../roadmap/REQUIREMENTS.md)
- Source PR: the 2026-11-28 owner decision, recorded as proposed [AG-64](../../AGENTS.md#ag-64)
- Current state: unimplemented
- Reason it is incomplete: The built-in GUI shipped in plans 016/056/057. The frontend SDK, full replacement, independent monitoring and trusted-host prompts still require implementation and E2E-17/18.
- Responsible PR: no roadmap row. The owner assigns the follow-up. It is not plan 015 or plan 016.
- Handoff owner: repository owner zemeng5208
- Verification environment: real Windows, with the official GUI installed and one third-party GUI plugin
- Acceptance criteria: [E2E-17](../roadmap/ACCEPTANCE.md#e2e-17) and [E2E-18](../roadmap/ACCEPTANCE.md#e2e-18)
- Close conditions: those runs are recorded after the owner has approved the technical approach and assigned a roadmap row. Not closed by a static page.

<a id="oi-038"></a>

## OI-038

- Related requirement: [REQ-19.16](../roadmap/REQUIREMENTS.md)
- Source PR: the 2026-11-28 owner decision
- Current state: pending decision
- Reason it is incomplete: the owner required the technical approach to be researched and verified later. This change does not select Tauri, React, Vite, or any other stack.
- Responsible PR: no implementation plan ID. Plan 053 is the standards row immediately after 014. An implementation plan, if the owner adds one, is not another ID in this change.
- Handoff owner: repository owner zemeng5208
- Verification environment: the proposal's own measured evidence, recorded before implementation
- Acceptance criteria: [the proposal section](../roadmap/ACCEPTANCE.md#gui-proposal)
- Close conditions: the owner approves a verified proposal, or records that the capability is withdrawn. Not closed by naming a candidate.

<a id="oi-039"></a>

## OI-039

- Related requirement: [REQ-06.03](../roadmap/REQUIREMENTS.md) and [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02)
- Source PR: plan 020
- Current state: closed on Windows Server 2022 (Windows 10/11 client remains [OI-001](#oi-001); [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) remains open)
- Reason it is incomplete: closed for Windows Server 2022 CI: `plugins::env::tests::environment_is_in_process_and_linux_does_not_publish` passed under Administrator token on merged `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` ([run 46266963465 / job 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)) and PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75` ([run 46274462593 / job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)). Unelevated local Windows 11 write to HKLM stops at Win32 Error 5 (`OI-001`).
- Responsible PR: 049 for Windows 10/11 client verification.
- Handoff owner: repository owner zemeng5208
- Verification environment: GitHub Actions `windows-2022`, `cargo test --locked --workspace` (`job 141358973597` & `job 141382471227`).
- Acceptance criteria: `environment_is_in_process_and_linux_does_not_publish` passes on Windows and restores the prior PATH bytes.
- Close conditions: met for Windows Server 2022. Client OS coverage remains [OI-001](#oi-001) and end-to-end remains [E2E-02](#e2e-02).

<a id="oi-044"></a>

## OI-044

- Related requirement: [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07) and [REQ-16.03](../roadmap/REQUIREMENTS.md)
- Source PR: plan 027
- Current state: Three languages exercised in WebView2, review pending
- Reason it is incomplete: Beyond the plan 054 idle check, the earlier 061 official client exercised creation, a version 2 edit, diagnosis, highlighting, completion, enablement, execution, a breakpoint at line 2, step to line 3, continue, one manual trigger and disable for each language. TypeScript, Python and JavaScript returned 44, 42 and 43. The page reported zero presets. The host test separately checked the empty directory. This [ERR-095](modules/strata-script.md#err-095) run predates the [ERR-098](ERRORS.md#err-098) fix. A full repeat on the final candidate and owner review remain open.
- Responsible PR: 027
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with storage selected, `winstrata-strata-script` beside the runtime, the project Python and Node.js pins, and the official scripts page
- Acceptance criteria: create, edit, run, debug, trigger, and disable a script in each of Python, JavaScript, and TypeScript. Confirm the presets directory stays empty and the page does not enable the plugin by itself.
- Close conditions: that Windows page run is recorded. A Linux test is not this close. The plugin test is not this close. Not closed by the idle bridge response.

<a id="oi-045"></a>

## OI-045

- Related requirement: [REQ-16.03](../roadmap/REQUIREMENTS.md) and [plan 015 containment](../architecture/RUNTIMES.md)
- Source PR: plan 027
- Current state: Windows 11 host boundaries tested, review pending
- Reason it is incomplete: [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) and [Windows Server](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) passed at `c71a97c`. On Windows 11 the workbench passed 5 unit and 2 real host tests. External reads, private write revocation and preset protection were exercised. The [TypeScript regression](modules/strata-script.md#err-095) denied reads of the existing parent manifest during run and debug. Confirm fail-closed setup on the reviewed candidate. Page coverage is separate under [OI-044](#oi-044).
- Responsible PR: [061](STATUS.md#pr-061)
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows Server 2022 workbench and Windows 11 client.
- Acceptance criteria: a user script cannot read a path outside the granted prefix and plugin state, and cannot write the presets directory. The child is not started when containment cannot be installed.
- Close conditions: that Windows containment run is recorded. Linux Landlock evidence does not close it. Not closed by marking the Windows path as passed. The Windows plugin test on `a66da7b749ef5657d55f72cccd2d699783dd4a6f` does not close it.

<a id="oi-043"></a>

## OI-043

- Related requirement: [REQ-06.04](../roadmap/REQUIREMENTS.md), [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03), and [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- Source PR: plan 022
- Current state: closed on Windows Server 2022 ([ERR-021](modules/strata-services.md#err-021) resolved; Windows 10/11 client remains [OI-001](#oi-001); E2E-03 & E2E-14 stay open)
- Reason it is incomplete: closed for Windows Server 2022 CI after the NUL-terminator and `u64` buffer fix in `plugins/strata-services/src/windows.rs`: both `missing_image_probe_records_creation_start_type_and_deletion` and `service_control_manager_observes_a_driver_and_denies_a_restricted_token` passed on merged `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` ([run 46266963465 / job 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)) and PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75` ([run 46274462593 / job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)).
- Responsible PR: 049 for elevated Windows 10/11 client verification. E2E-03 and E2E-14 stay open.
- Handoff owner: repository owner zemeng5208
- Verification environment: GitHub Actions `windows-2022` Service Control Manager running `cargo test --locked --workspace` (`job 141358973597` & `job 141382471227`).
- Acceptance criteria: the Windows job observes at least one driver, an access-denied enumeration, creation, a start-type change, a failed start of the missing-image probe, and deletion of `WinStrata022Probe`, and records `service.stopped` only when a non-stopped state actually becomes stopped
- Close conditions: met for Windows Server 2022. Not a substitute for Windows 10/11 client verification ([OI-001](#oi-001)) or full E2E-03/E2E-14.

<a id="oi-046"></a>

## OI-046

- Related requirement: [REQ-08.01](../roadmap/REQUIREMENTS.md)
- Source PR: plan 024
- Current state: Windows 11 GPU and thermal zone sampled, review pending
- Reason it is incomplete: The 061 worktree replaced the plan 024 Windows GPU placeholder. PDH supplied utilization, dedicated usage and a thermal zone. D3DKMT supplied dedicated capacity. A release sample measured 163015 ppm, 1516486656 of 8476688384 bytes and 27850 millidegrees Celsius. The zone was not identified as CPU, so CPU temperature remains `no_counter`. Strict debug and release runs each passed 9 tests, and the official page showed real readings. The complete Windows workspace run and authorized sustained-load scenario remain separate. RAPL and perf counters are outside this result.
- Responsible PR: 024 for the Windows GPU, VRAM, and thermal readers. Plan 032 remains drive health. Plan 048 remains the authorized-load scenario.
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows 10 or 11 x64 with a GPU, running `cargo test --locked --workspace` and the pulse observe test
- Acceptance criteria: that run records measured CPU and memory. GPU utilization, VRAM, and temperature are measured from a named API, or `unsupported` because that API reported the counter absent. `reader_absent` does not remain for a counter the API can read.
- Close conditions: the Windows run is recorded and the reader no longer returns `reader_absent` for a counter that API read. This row does not close E2E-08 or plan 032.

<a id="oi-049"></a>

## OI-049

- Related requirement: [REQ-06.04](../roadmap/REQUIREMENTS.md), [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03), and [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- Source PR: plan 023
- Current state: the Windows Server 2022 probe is recorded for review head `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`
- Reason it is incomplete: The Linux authoring host cannot open Windows Run keys, startup folders, StartupApproved, shortcut local paths, or the Task Scheduler. Pid 1 is tini. That host's Linux test does not observe Windows startup. The result that meets this row is only the Windows workspace job on head `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`, image `windows-2022`, Windows Server 2022. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957334). At 2026-11-27T21:55:44Z (05:55:44 Asia/Shanghai) that log shows `windows_run_folder_link_and_task_changes_are_attributed ... ok`. The same job shows `real_startup_and_task_observation_releases_on_disable ... ok`. This item is OI-049. OI-043 and [ERR-021](modules/strata-services.md#err-021) stay with plan 022. [OI-001](#oi-001), [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03), and [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14) stay open. Head `67eeb5f48163574d60ea317a2172473623e8419e` is not this result.
- Responsible PR: 023 for recording the Windows workspace job. E2E-03 and E2E-14 stay open.
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows workspace job, Windows Server 2022, running `cargo test --locked --workspace`, including `windows_run_folder_link_and_task_changes_are_attributed`. Windows 10 and Windows 11 clients stay [OI-001](#oi-001).
- Acceptance criteria: that test passes on the review head. It must show a HKCU Run value added, changed, disabled through StartupApproved, and removed; a user Startup shortcut whose local path is `C:\Probe.exe`; and a scheduled task created, changed, and deleted. A Linux run does not close it.
- Close conditions: met for the Windows Server 2022 probe on review head `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`. The log is the job above, and this row records that result. A Linux run does not meet it. This does not close [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03), [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14), [OI-043](#oi-043), [ERR-021](modules/strata-services.md#err-021), or [OI-001](#oi-001). Windows 10 and Windows 11 stay OI-001.

<a id="oi-050"></a>

## OI-050

- Related requirement: [REQ-08.02](../roadmap/REQUIREMENTS.md) and PL-15
- Source PR: plan 026, `plugins/strata-budget`
- Current state: closed on Windows Server 2022 (Windows 10/11 clients stay [OI-001](#oi-001); [E2E-08](#e2e-08) remains open)
- Reason it is incomplete: closed for Windows Server 2022 CI: `pressure_adjusts_limits_pauses_resumes_and_marks_loss` and all `winstrata-strata-budget` unit tests passed on merged `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` ([run 46266963465 / job 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)) and PR #43 head `5acae798b051abdf4119467f8a809b2cbc971d75` ([run 46274462593 / job 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)). Unprivileged Windows 11 local run also passed all `winstrata-strata-budget` tests in PR 032.
- Responsible PR: 048 for sustained load and 049 for Windows 10/11 client coverage.
- Handoff owner: repository owner zemeng5208
- Verification environment: GitHub Actions `windows-2022` & local Windows 11 `cargo test --locked -p winstrata-strata-budget`.
- Acceptance criteria: `winstrata-strata-budget` passes `pressure_adjusts_limits_pauses_resumes_and_marks_loss` on Windows.
- Close conditions: met for Windows Server 2022 and Windows 11 unit/integration run; Windows 10 ([OI-001](#oi-001)) and [E2E-08](#e2e-08) remain open.

<a id="oi-051"></a>

## OI-051

- [061](STATUS.md#pr-061) · The launch snapshot and current-budget evaluation do not measure sustained load, delayed plugin starts or peak physical system memory.

- Related requirement: [REQ-08.02](../roadmap/REQUIREMENTS.md) and PL-15
- Source PR: plan 026, `plugins/strata-budget` (network accounting updated in plan 031, `plugins/strata-net`; disk budget/cooldown updated in plan 032, `plugins/strata-disk`)
- Current state: partially implemented (CPU/memory/attached-queue in 026, network budget pause/loss in 031, and disk SMART cooldown cache + budget pause/gap + threshold alerts in 032; storage cleanup throttling and GUI refresh budgets remain open)
- Reason it is incomplete: plan 026 regulates this process's CPU ppm and resident set, the attached bus queue plus the attached scheduler queue, and one running plugin's subscription backlog, plan 031 adds `strata.net` network budget pause/loss accounting (`budget_lost_count` and `net.gap`), and plan 032 adds `strata.disk` cooldown caching (`min_smart_interval_ms`), budget pause/loss (`disk.gap`), threshold warnings (`disk.warning`), and zero-self-write read-only queries (`self_plugin_written_bytes == 0`). Storage cleanup throttling and GUI refresh budgets remain unimplemented without fabricated zero readings. The 061 client checks covered visible-page refresh, health and budget readings and short pressure tests. No sustained GUI or storage throttling acceptance is implied.
- Responsible PR: 030 follow-up for storage budget throttling, and 016 and 042 for GUI refresh. Plan 048 owns sustained pressure. This update does not add those IDs to plan 026.
- Handoff owner: repository owner zemeng5208
- Verification environment: the later plan's own run, on the source that produces that budget
- Acceptance criteria: each remaining plan records the budget from its own source, or the owner narrows PL-15
- Close conditions: those records exist. Not closed by CPU, memory, queue, or network budget accounting alone. Not an exemption.

<a id="oi-052"></a>

## OI-052

- Related requirement: [REQ-13.01](../roadmap/REQUIREMENTS.md) and [REQ-13.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 028, `plugins/strata-filter`
- Current state: closed for the Windows Server 2022 job on head `bc009ea2ee3481ae8a9fea295c246380249cd32a`
- Reason it is incomplete: the Linux authoring host did not execute the Windows filter tests. Pid 1 is tini. A Linux pass of `gui_script_batch_io_and_self_recursion` is not a Windows pass. This item is OI-052 because OI-039 through OI-051 are already used. The result that meets this row is the Windows workspace job on that head, image `windows-2022`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784426136). At 2026-11-27T23:28:02Z that log shows `gui_script_batch_io_and_self_recursion ... ok`, and the filter library tests passed 4. The same job shows `filter_page_stays_idle_and_does_not_create_plugins_before_a_location ... ok`. That idle bridge test does not close [OI-053](#oi-053).
- Responsible PR: 028, on the Windows workspace job for this plan's review head
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows workspace job for this plan's review head, `cargo test --locked --workspace`
- Acceptance criteria: that job passes the `winstrata-strata-filter` tests, including `gui_script_batch_io_and_self_recursion`
- Close conditions: met for head `bc009ea2ee3481ae8a9fea295c246380249cd32a` by the job above. A Linux pass does not close it. This row does not close [OI-001](#oi-001), [OI-053](#oi-053), [E2E-04](#e2e-04), [E2E-05](#e2e-05), [E2E-07](#e2e-07), or [E2E-08](#e2e-08). It is not an exemption. Windows 10 and Windows 11 stay [OI-001](#oi-001).

<a id="oi-053"></a>

## OI-053

- Related requirement: [REQ-13.02](../roadmap/REQUIREMENTS.md) and [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07)
- Source PR: plan 028
- Current state: Windows 11 live rule and counters exercised
- Reason it is incomplete: Plan 054 checked only the idle page. In the earlier 061 build the official page saved a rule and queried `show`. The displayed `kept`, `avoided` and `overhead` were all zero for that session. The page sent `filter-apply` and did not issue a plugin enable or permission grant. The four baseline filter tests covered fallback separately. Repeat the rule workflow on the final candidate after [ERR-098](ERRORS.md#err-098).
- Responsible PR: 028
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with storage selected, `winstrata-strata-filter` beside the runtime and already running, and the official filter page
- Acceptance criteria: save an include or exclude rule, show kept, avoided, and overhead, and confirm the page does not send `enable` or grant a permission
- Close conditions: that Windows page run is recorded. A Linux test is not this close. The idle bridge response is not this close. Not closed by [OI-052](#oi-052).

<a id="oi-054"></a>

## OI-054

- Related requirement: [REQ-10.01](../roadmap/REQUIREMENTS.md) and PL-24
- Source PR: plan 029, `plugins/strata-tag`
- Current state: closed on Windows 11 (`10.0.26200` Edge WebView2 `158.0.4370.45`)
- Reason it is incomplete: satisfied on Windows 11 Home Chinese x64 (`10.0.26200`). Plan 054 opened `/tags` in live embedded Edge WebView2 `158.0.4370.45` (`windows_ordinary`), verified idle `safety: "none"`, `tag-apply` without `enable` or `grant`, and `tag_page_stays_idle_and_does_not_create_plugins_before_a_location` passing in `winstrata-desktop`.
- Responsible PR: 029, verified in 054
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows 10 or 11 x64, the official shell, with `strata.tag` not started by the page
- Acceptance criteria: the page shows the idle state, sends only `tag-apply`, and does not send `enable` or `grant`. A Linux bridge test does not close it.
- Close conditions: met on Windows 11 (`10.0.26200`). Does not close [OI-001](#oi-001) (Windows 10 deferred), [E2E-04](#e2e-04), [OI-055](#oi-055), or [OI-056](#oi-056).

<a id="oi-055"></a>

## OI-055

- Related requirement: [REQ-10.01](../roadmap/REQUIREMENTS.md) and PL-24
- Source PR: plan 029, `plugins/strata-tag`
- Current state: closed for the Windows Server 2022 job on head `a4f2edd6efd32a504723664f037677f294279592`
- Reason it is incomplete: the Linux authoring host did not execute `cargo test --locked --workspace` for `winstrata-strata-tag` on Windows. Pid 1 is tini. A Linux pass is not a Windows pass. The `x86_64-pc-windows-msvc` target is not installed on this host, so this row is not a type-check result either. This item is OI-055 because plan 028 holds OI-052 and OI-053. Those rows stay as plan 028 wrote them. [OI-054](#oi-054) is the Windows tag page. The result that meets this row is only the Windows workspace job on head `a4f2edd6efd32a504723664f037677f294279592`, image `windows-2022`, job 140790098053 in run 46084283846. That job completed success at 2026-11-27T23:47:48Z. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053). The log shows `manual_script_and_plugin_tags_keep_untagged_packets_off_disk ... ok` and `tag_stays_absent_until_the_binary_is_beside_the_runtime ... ok`. This is not a writing-host pass beyond that close condition. It is not a waiver. The same job does not close [OI-054](#oi-054) or [OI-056](#oi-056).
- Responsible PR: 029, on the Windows workspace job for this plan's review head
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows workspace job for this plan's review head, `cargo test --locked --workspace`
- Acceptance criteria: that job passes the `winstrata-strata-tag` tests, including `manual_script_and_plugin_tags_keep_untagged_packets_off_disk` and `tag_stays_absent_until_the_binary_is_beside_the_runtime`
- Close conditions: met for head `a4f2edd6efd32a504723664f037677f294279592` by job 140790098053. A Linux pass does not close it. A later head does not inherit this job. This row does not close [OI-001](#oi-001), [E2E-04](#e2e-04), [OI-054](#oi-054), or [OI-056](#oi-056). It is not an exemption. It is not a writing-host pass beyond that job. It does not close plan 028's OI-052.

<a id="oi-056"></a>

## OI-056

- Related requirement: [REQ-10.01](../roadmap/REQUIREMENTS.md) and PL-24
- Source PR: plan 029, `plugins/strata-tag`
- Current state: unimplemented
- Reason it is incomplete: the host would stamp actor `agent` only when the caller is `strata.mcp`. That plugin is not installed. Plan 029 does not fake an agent tag. Manual, script, and third-party plugin attribution are implemented. This item is OI-056 because plan 028 holds OI-052 and OI-053. Those rows stay as plan 028 wrote them.
- Responsible PR: 045
- Handoff owner: repository owner zemeng5208
- Verification environment: the plan 045 run, with `strata.mcp` installed and calling `tag.apply`
- Acceptance criteria: a call from `strata.mcp` records actor `agent`, `actor_id` `strata.mcp`, and `safety` `none`, and it still cannot persist an untagged packet
- Close conditions: that run is recorded. Not closed by the user, script, or plugin tags in plan 029. Not an exemption. It does not close plan 028's OI-053.

<a id="oi-057"></a>

## OI-057

- Related requirement: [REQ-12.02](../roadmap/REQUIREMENTS.md) and PL-25
- Source PR: plan 030, `plugins/strata-storage`; closed in plan 054 (`ERR-027`).
- Current state: closed on branch `pr/054-windows11-remediation`
- Reason it is incomplete: satisfied in `apps/desktop`. Plan 054 added `format_tray_tip`, wired `hide_to_tray` to query `/command` `storage-status`, and verified on Windows 11 (`10.0.26200`) via `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits` and `tray_tip_shows_pending_storage_categories_and_keeps_files` that hiding shows `"WinStrata — storage pending: logs"` while keeping data intact on disk.
- Responsible PR: 054
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows 11 Home Chinese x64 (`10.0.26200`), real Win32 host + WebView2 `158.0.4370.45`
- Acceptance criteria: the tray shows the pending category, and hiding the window does not delete data
- Close conditions: met on `pr/054-windows11-remediation`. Does not close [OI-024](#oi-024) or Windows 10 part of [OI-001](#oi-001).

<a id="oi-058"></a>

## OI-058

- Related requirement: [REQ-12.02](../roadmap/REQUIREMENTS.md), [REQ-12.03](../roadmap/REQUIREMENTS.md), and PL-25
- Source PR: plan 030, `plugins/strata-storage`
- Current state: closed only for head `2b4a20271a626607cdff60f1b97db62de930cda7` and Windows job 140822369803
- Reason it is incomplete: the Linux authoring host did not execute `cargo test --locked --workspace` for `winstrata-strata-storage` on Windows. Pid 1 is tini. A Linux pass is not a Windows pass. Attempt 1, job 140801875313, timed out in `plugins/strata-process` before this storage test ran. This plan does not change that package. Attempt 2, job 140803723177, completed 2026-11-28T00:35:38Z on `windows-2022` and panicked in `thresholds_survive_restart_and_confirmed_deletion_updates_indexes`. That defect is [ERR-025](modules/strata-storage.md#err-025). That failed job does not close this row. The close is Windows Server 2022 job 140822369803 in run 46094411828, completed success at 2026-11-28T01:44:07Z on head `2b4a20271a626607cdff60f1b97db62de930cda7`. The log shows `thresholds_survive_restart_and_confirmed_deletion_updates_indexes ... ok`. This item is OI-058 because OI-039 through OI-056 stay as already recorded. [OI-055](#oi-055) stays the plan 029 Windows job.
- Responsible PR: 030, on the Windows workspace job for this plan's review head
- Handoff owner: repository owner zemeng5208
- Verification environment: the Windows workspace job for this plan's review head, `cargo test --locked --workspace`
- Acceptance criteria: that job passes `thresholds_survive_restart_and_confirmed_deletion_updates_indexes`
- Close conditions: that job is recorded for the exact head. A Linux pass does not close it. A later head does not inherit the job. This row does not close [OI-001](#oi-001), [E2E-05](#e2e-05), [OI-024](#oi-024), [OI-057](#oi-057), [OI-059](#oi-059), or [OI-060](#oi-060). It is not an exemption.

<a id="oi-059"></a>

## OI-059

- Related requirement: [REQ-12.02](../roadmap/REQUIREMENTS.md) and PL-25
- Source PR: plan 030, `plugins/strata-storage`
- Current state: Windows 11 accelerated cleanup exercised
- Reason it is incomplete: Plan 054 checked the idle threshold and tray hint. Windows 11 GUI runs on 061 exercised threshold changes, pending usage, decline, cancellation and invalidation after editing a selection. Three disposable logs remained before confirmation, two after. The official client also returned success for an explicit `storage-confirm`. Keep these runs distinct from a single final-candidate replay, default-size data, restart and index verification under [E2E-05](#e2e-05).
- Responsible PR: 030
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows, with storage selected, and the official page at `/storage`
- Acceptance criteria: that session shows usage and the pending state, saves a threshold, declines once, and confirms a deletion only through the host command
- Close conditions: that session is recorded. The Linux idle test does not close it. It does not close [OI-001](#oi-001), [OI-024](#oi-024), or [OI-058](#oi-058). It is not an exemption.

<a id="oi-060"></a>

## OI-060

- Related requirement: [REQ-12.02](../roadmap/REQUIREMENTS.md) and PL-25
- Source PR: plan 030, `plugins/strata-storage`
- Current state: unimplemented
- Reason it is incomplete: scripts and MCP may configure and propose. The script path is implemented. `strata.mcp` is plan 045 and is not installed. Plan 030 does not fake an agent. This item is OI-060 because [OI-056](#oi-056) stays the plan 029 agent tag.
- Responsible PR: 045
- Handoff owner: repository owner zemeng5208
- Verification environment: the plan 045 run, with `strata.mcp` installed and calling the storage capabilities
- Acceptance criteria: an MCP caller can configure and propose, and a deletion still requires the trusted host confirmation
- Close conditions: that run is recorded. Not closed by the script path in plan 030. Not an exemption. It does not close [OI-056](#oi-056).

<a id="oi-062"></a>

## OI-062

- Related requirement: [REQ-21.02](../roadmap/REQUIREMENTS.md) and [REQ-21.03](../roadmap/REQUIREMENTS.md)
- Source PR: plan 054 (`ERR-028` discovered during Windows 11 expansion of plan 015 AppContainer tests)
- Current state: Win11 ordinary and restricted desktop tests pass. Dedicated service-session coverage remains open.
- Reason it is incomplete: Plan 054 recorded the original failure. Plan 058 exercises Python, JavaScript and TypeScript in real AppContainers. A Windows 11 Session 0 run on a dedicated host is still required for that environment. See [ERR-028](modules/core.md#err-028) and the [retest](STATUS.md#phase-2-review). The 061 Windows SDK suite passed 6 tests in each of the normal temporary and project directories, including the restricted desktop and unreadable parent manifest. See [ERR-095](modules/strata-script.md#err-095). These were interactive sessions.
- Responsible PR: 058 for the runtime fix. 049 for the client/service-session matrix.
- Handoff owner: repository owner zemeng5208
- Verification environment: interactive `WinSta0\Default` desktop and restricted/Session 0 desktop on Windows 11 x64 with Node.js 24.22.3
- Acceptance criteria: JavaScript and TypeScript language plugins execute inside Windows AppContainer without relaxing containment or tampering with host desktop ACLs, or the host explicitly documents a supported boundary
- Close conditions: verified test record and updated [ERR-028](modules/core.md#err-028) resolution.

<a id="e2e-17"></a>

## E2E-17

- Related requirement: [E2E-17](../roadmap/ACCEPTANCE.md#e2e-17)
- Source PR: the 2026-11-28 owner decision
- Current state: not done
- Reason it is incomplete: no third-party GUI plugin exists on main
- Responsible PR: no roadmap row
- Handoff owner: repository owner zemeng5208
- Verification environment: real Windows with one third-party GUI plugin and the official GUI still installed
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded. Plan 016's E2E-11 does not close it.

<a id="e2e-18"></a>

## E2E-18

- Related requirement: [E2E-18](../roadmap/ACCEPTANCE.md#e2e-18)
- Source PR: the 2026-11-28 owner decision
- Current state: not done
- Reason it is incomplete: the trusted-host prompts for a third-party GUI were not implemented
- Responsible PR: no roadmap row
- Handoff owner: repository owner zemeng5208
- Verification environment: real Windows, including an isolated host for rescue and deletion attempts
- Acceptance criteria: the scenario text
- Close conditions: that run is recorded

<a id="e2e-19"></a>

## E2E-19

- Related requirement: [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19)
- Source PR: the source register created with AG-64. The product table is empty at `0accacb`.
- Current state: not done
- Reason it is incomplete: The official GUI and its [source register](GUI_SOURCES.md) are present. The owner has yet to assign the full component and layout source audit to a roadmap row.
- Responsible PR: the change that adds the files. No new roadmap row.
- Handoff owner: repository owner zemeng5208
- Verification environment: the commit that contains the official GUI or official plugin presentation
- Acceptance criteria: the scenario text
- Close conditions: the register and the files match. Not closed by the empty table.

<a id="oi-047"></a>

## OI-047

- Related requirement: [REQ-08.02](../roadmap/REQUIREMENTS.md) and PL-13
- Source PR: plan 025, `plugins/strata-health` (drive health implemented in plan 032, `plugins/strata-disk`). This row was OI-040, then OI-044. It is OI-047 because [PR #34](https://github.com/zemeng5208/winstrata/pull/34) head `d90fb398e8d700e814e19f7737417f0336a988be` uses OI-044 and OI-045, and [PR #33](https://github.com/zemeng5208/winstrata/pull/33) head `e4f2eb637f7d575167ee587629999d81fa6dd0eb` uses OI-046. Main holds OI-043.
- Current state: partially addressed (drive health implemented in 032; unified service/driver/hybrid/GUI health stays open)
- Reason it is incomplete: The 061 official page displayed health faults and budget RSS from running plugins. The disk page reads volume capacities. Unified service and driver health data and hybrid storage aggregation remain open. Refresh and storage limits are tracked by [OI-051](#oi-051).
- Responsible PR: 022 for service and driver state, 030 for storage aggregation, and 042 for dashboard presentation. Plan 026 does not close this row. This plan does not edit `PLAN.md`.
- Handoff owner: repository owner zemeng5208
- Verification environment: the later plan's own run, on the source that produces that reading
- Acceptance criteria: that plan records the reading from its own source. E2E-08 and E2E-15 are not closed by plan 025.
- Close conditions: those records exist, or the owner narrows PL-13. Not closed by the plan 025 queue report.

<a id="oi-048"></a>

## OI-048

- Related requirement: [REQ-08.02](../roadmap/REQUIREMENTS.md) and [REQ-05.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 025. This row was OI-041, then OI-045. It is OI-048 because [PR #34](https://github.com/zemeng5208/winstrata/pull/34) head `d90fb398e8d700e814e19f7737417f0336a988be` uses OI-044 and OI-045.
- Current state: known limitation
- Reason it is incomplete: file and registry collectors keep the separate buses created by plan 009. StrataHealth and StrataBudget read only the bus and scheduler attached to `PluginHost`. Retargeting those collectors would change their delivery. Plan 026 does not retarget them.
- Responsible PR: no roadmap row. The owner assigns a follow-up if one bus must cover collector queues. Plan 026 does not receive that work.
- Handoff owner: repository owner zemeng5208
- Verification environment: a host where file or registry collection and StrataHealth run together
- Acceptance criteria: the health report includes that collector's queue and loss, or the owner records that those buses stay separate
- Close conditions: that evidence is recorded. Not closed by the attached-bus test in plan 025.

<a id="oi-042"></a>

## OI-042

- Related requirement: [REQ-08.02](../roadmap/REQUIREMENTS.md)
- Source PR: plan 025
- Current state: closed
- Reason it is incomplete: closed for Windows Server 2022. Head `4b152ccbaee5346a7f76f55b99ee1efa4c55d0c9` has tree `2fc04f89c529471eac56736c3f75c480393c68c6`. The pull request job checked out merge `cf6d7cee42c0f65f873e264713c8a4c137d4c26c`, whose parents are `ac37d400c338fe4364260db76a43eeea6226f792` and that head, and whose tree is the same. [Windows workspace checks](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734668243) ran `cargo test --locked --workspace` and passed `health_stays_absent_until_the_binary_is_beside_the_runtime`, `live_faults_queues_latency_and_loss_match_the_runtime`, and the three health unit tests. Windows 10 and Windows 11 clients remain [OI-001](#oi-001).
- Responsible PR: plan 049 for the client runs. This Server 2022 result does not close OI-001.
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows Server 2022, job 140734668243, `cargo test --locked --workspace`
- Acceptance criteria: that job passes the `winstrata-strata-health` tests, including the live fault, queue, latency and loss test
- Close conditions: met for that job. A Linux pass did not close it. This Server 2022 pass does not close OI-001.

<a id="oi-061"></a>

## OI-061

- Related requirement: [REQ-02.02](../roadmap/REQUIREMENTS.md), [REQ-02.03](../roadmap/REQUIREMENTS.md), and [AG-65](../../AGENTS.md#ag-65)
- Source PR: plan 055, [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md#section-2)
- Current state: implemented in Plan 050 draft (`toolchains/dev/src/isolation.rs`, `toolchains/dev/tests/isolation_gate.rs`, `cargo dev check-isolation` & `cargo dev verify`); closes upon owner review & merge to `main`
- Reason it is incomplete: plan 055 establishes the standard, implementation record, and mandatory active reading mechanism without editing build/packaging scripts. Automated `cargo tree` target-dependency assertions, deliverable file allowlist scans, PE/ELF foreign-binary/import checks, and non-runtime `docs/` exclusion checks are not yet implemented in `toolchains/dev` or CI packaging pipelines.
- Responsible PR: 050
- Handoff owner: repository owner zemeng5208
- Verification environment: Windows x64 and Linux x86_64 build/packaging runs on the PR 050 delivery candidate
- Acceptance criteria: machine-verifiable build and packaging checks pass and verify zero foreign-platform binaries, dependencies, assets, or non-runtime documentation in the deliverable, together with [ACCEPTANCE.md §10](../roadmap/ACCEPTANCE.md#section-10) performance and size measurements
- Close conditions: those automated checks and artifact inspection records exist on main before release acceptance. Not closed by reading `PLATFORM_ISOLATION.md`.

<a id="oi-063"></a>

## OI-063

- Related requirement: [REQ-08.03](../roadmap/REQUIREMENTS.md) and PL-19
- Source PR: plan 032, `plugins/strata-disk`
- Current state: Volume list exercised, SMART matrix open
- Reason it is incomplete: The 061 Windows 11 worktree supplies the `/disks` page with paged capacity data. Six targeted tests passed in each build profile, including local volume reads and pause behavior. Paging across 26 drives used generated inputs. The elevated NVMe and ATA pass-through, hardware bridge matrix and health display still require verification. Keep unavailable wear values null.
- Responsible PR: 042 for `/disks` GUI page, 048 for sustained disk overhead benchmarks, and 049 for elevated multi-controller physical drive verification.
- Handoff owner: repository owner zemeng5208
- Verification environment: elevated Windows 10/11 test hosts across NVMe, SATA SSD/HDD, and USB/virtual drives alongside the official `/disks` page
- Acceptance criteria: privileged pass-through telemetry, unavailable/USB/RAID `unsupported` boundaries, and GUI presentation are verified and recorded without fabricating zero wear values
- Close conditions: those environment verification records and `/disks` page close on `main`. Not closed by unprivileged loopback/ordinary-user probes.

<a id="oi-064"></a>

## OI-064

- Related requirement: AG-16, AG-27 and AG-48. [Merge gates](../architecture/MERGE_GATES.md).
- Source PR: 058, [ERR-037](ERRORS.md#err-037).
- Current state: Closed on merged main with PR #47. On protected main 7652bdf the automatic policy verified test merge 22b06887eefdaeebb7f109b380be790fd8146b5d and published failure / PR is in draft to b25031cd509e2975d257112dcadab9fc79d09fbb. [Notification](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [Automatic policy](https://github.com/zemeng5208/winstrata/actions/runs/48737531052).
- Retest history: On retargeting #47, the first evaluation could not verify the test merge and posted no status. Synchronizing the development branch with merged main produced the verified candidate. [Initial evaluation](https://github.com/zemeng5208/winstrata/actions/runs/48737336155).
- Responsible PR: 058 postmerge, before merging 033.
- Handoff owner: repository owner zemeng5208 and the 058 developer.
- Verification environment: the actual protected main and the next open PR against it.
- Acceptance criteria: a PR event completes the read-only notification, triggers the policy from main, and publishes the expected status on the actual current head. Confirm a missing predecessor or exact-head owner approval still blocks when applicable.
- Close conditions: record both hosted run URLs, the candidate SHA and the resulting status. Keep ERR-037 open through this observation.

<a id="oi-065"></a>

## OI-065

- [061](STATUS.md#pr-061) · Main integrated #47 at ad4a14f. The client, catalog and platform matrix remains open.

- Related requirement: PL-22 and [REQ-07.03](../roadmap/REQUIREMENTS.md).
- Source PR: Plan 033 preparation following 058.
- Current state: Eight Windows 11 host tests passed through the enabled native plugin, including long authorized paths, concurrent history and vault locking. Hosted and local evidence is recorded in [033 implementation](STATUS.md#pr-033-implementation).
- Reason it is incomplete: The owner has no local Windows 10 x64 machine. Run the same host tests in the client matrix under [OI-001](#oi-001). The 061 Windows 11 baseline also passed 9 Trust host tests. Client and catalog acceptance remain with the original matrix.
- Responsible PR: 033 for plugin behavior. E2E-03 and E2E-09 have separate downstream owners.
- Handoff owner: repository owner zemeng5208 and the plan 033 developer.
- Verification environment: Windows 10/11 x64 with local trust material, workspace CI and the current merge candidate. Client availability is tracked under [OI-001](#oi-001).
- Acceptance criteria: run the four signature cases through the enabled plugin, check local integrity, attribution, before/after data, unavailable results, authorized scope and cleanup. [Acceptance contract](../architecture/TRUST.md).
- Close conditions: record the implementation, tested commit and actual normal-entry-point results for the supported environments, with owner disposition of remaining environment gaps.

<a id="oi-066"></a>

## OI-066

- Related requirement: [REQ-07.03, PL-21](../roadmap/REQUIREMENTS.md)
- Source PR: [034](STATUS.md#pr-034) and [085](STATUS.md#pr-085)
- Current state: Hosted runs cover native queries, filtering and comparison in the built-in GUI on both platforms. Client and software lifecycle acceptance remain open.
- Reason it is incomplete: Linux observes loaded mappings. A hosted Windows Server job cannot establish client behavior, package ownership, unobserved imports or removal safety.
- Responsible PR: 034 for host evidence, 035 for install sessions, 049 for client acceptance and 085 for shared queries and GUI.
- Handoff owner: repository owner zemeng5208
- Verification environment: ordinary Windows 11 x64 account. Windows 10 remains a separate gap under [OI-001](#oi-001).
- Acceptance criteria: run the [two-program test](modules/strata-dependency.md), verify SCM service and driver configuration without modifying either, compare before and after a normal software session, and repeat lock, revoke, pause and stop with process and resource evidence.
- Close conditions: record actual client versions, selection, coverage, shared files, ambiguities and omissions. Preserve shared files. Keep missing client evidence and unsupported sources explicit until verified or the owner changes scope.

<a id="oi-067"></a>

## OI-067

- Related requirement: [U04](../roadmap/UPGRADE.md#collection), [PL-01, PL-04, PL-07, PL-08, PL-09, PL-10, PL-13, PL-15, PL-19, PL-21, PL-25, REQ-06.04, REQ-07.03, REQ-08.01, REQ-08.02, REQ-08.03, REQ-12.02, REQ-17.02, REQ-19.17 and REQ-20.02](../roadmap/REQUIREMENTS.md).
- Source PR: [080](STATUS.md#pr-080), [081](STATUS.md#pr-081), [083](STATUS.md#pr-083), [084](STATUS.md#pr-084), [085](STATUS.md#pr-085), [086](STATUS.md#pr-086), [087](STATUS.md#pr-087), [088](STATUS.md#pr-088), [089](STATUS.md#pr-089), [090](STATUS.md#pr-090), [091](../roadmap/PLAN.md#pr-091) and [092](../roadmap/PLAN.md#pr-092) · [095](STATUS.md#pr-095) · [096](STATUS.md#pr-096) · [097](STATUS.md#pr-097)
- Current state: Verified concurrent grouping, per-request checks, revocation and release for fixed Process and Apps views on both platforms. 083 shares Pulse measurements between Overview and Telemetry. 084 main verified first readings after resume on both pages under [ERR-160](modules/desktop.md#err-160). 085 reuses Process measurements for dependencies. [ERR-163](modules/core.md#err-163) passed on the candidate and main. Both 086 targeted runs cover readers in one group, paging, cancellation and revocation. Verified [ERR-169](modules/core.md#err-169) and [ERR-170](modules/core.md#err-170) on [086 candidate and main](STATUS.md#post-086). 087 shares Process for optional modules and keeps system-only checks independent. General subscriptions and acceptance for all eight families stay open. [088 candidate and main](STATUS.md#post-088) checked bounded service configuration reads and four concurrent graph readers. Keep the unknown cause of [ERR-176](modules/core.md#err-176) and repeat cold start and concurrency on clients. 089 shares a pending Process frame between authorized program lists and Activity, matching by full path. Standard client accounts and full event coverage remain open. 090 shares the Pulse frame and host counters for a preview without new reports, changes to limits or history points. A desktop without an attached bus shows missing counters. Sustained monitoring and full client load coverage remain open. 091 adds the shared read-only Disk, Pulse and Core storage threshold preview (`disk-preview`) across `/disks` and `/storage` without process scans, disk writes or enabling `strata.storage`. [Candidate and main](STATUS.md#post-091) each passed 89/89, including both GUI targets and the 25-plugin comparison. Client Windows, elevated SMART and sustained workloads remain open. 092 adds shared chunked Services and Startup delivery (`shared-persistence` on `/activity/security` with 24-row zero-resample pagination and 9 objective config flags, plus optional 7-key `shared-dependencies` on `/activity/dependencies` skipping duplicate Windows SCM scans). [Candidate and main](STATUS.md#post-092) each passed 102/102. Client and sustained workloads remain open. 095 exercises Windows native children and Startup reads with all 25 plugins. The eight U04 source groups still require separate acceptance. 096 covers network scope, process attribution and counts. Shared delivery to Tag and Rules, revocation and independent release still require verification. 097 reuses the process sampler and reads desktop detail on demand. Coverage of eight sources and standard-user verification remain open.
- Reason it is incomplete: 081 applies to one user, workspace, provider pair, field set and next-sample contract. 083 shares existing live readings only. Machine totals cannot stand in for Health and Budget process counters. Different precision levels, projections and other sources remain. Hard-link aliases remain distinct. Existing event sources are unchanged. Hosted Windows Server cannot establish client event coverage or device wear. Unknown allocation needs verification on a volume without allocation reporting.
- Responsible PR: 080 and 081 verify the first pair. 083 checks the two resource views. 085 checks shared dependencies. 086 checks grouping with equal access and selection, independent paging and cancellation. 087 checks independent security reads, in-scope loaded files and revocation. Subsequent U04 work verifies [eight source families](../roadmap/UPGRADE.md#collection), U07 checks wake and recovery, U11 consolidates results. 089 checks paired registration, separate projections, explicit display and independent revocation. 090 covers three-provider preview, independent diagnostics and budgeting, lock and separate exits. 091 covers shared read-only Disk/Pulse/Storage preview, SMART cooldown reuse, zero writes, `/disks` and `/storage` isolation, revocation and separate exits. 092 covers shared Services/Startup delivery to Security and Dependency, cross-consumer pairing, 24-row zero-resample pagination without renewing idle lock, independent reader release and last-reader `forget`, `services_generation`/`startup_generation` isolation, host `invoke_payload` blocks and zero duplicate Windows SCM scans.
- Handoff owner: repository owner zemeng5208.
- Verification environment: Windows 10/11 x64 standard users and separate workspaces, separate builds for each target. Run all 25 plugins for resource comparisons.
- Acceptance criteria: compare multiple consumers of the same objects and multiple accounts. Record requests, subscriptions, samples, deliveries and gaps by source. Check field projection, permission generations, precision, revocation, disconnect, wake and release at zero demand. Verify each UI and recovery path.
- Close conditions: equivalent real coverage for all eight families with isolated authorization and recorded changes. Release dedicated resources when idle. Preserve per-source sequence, comparison and rollback evidence. Verify unknown allocation on a volume that cannot report it.

<a id="oi-068"></a>

## OI-068

- Related requirement: [PL-01 · PL-25](../roadmap/REQUIREMENTS.md) · [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15)
- Source PR: [093](STATUS.md#pr-093) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · [095](STATUS.md#pr-095) · [096](STATUS.md#pr-096) · [097](STATUS.md#pr-097)
- Current state: Hosted checks passed on Windows Server 2022. Client and sustained measurements remain open. [093 candidate and main](STATUS.md#post-093) each passed 106/106. Short VM samples leave 24-hour application file writes unverified. [094 candidate and main](STATUS.md#post-094) each passed 108/108. [095](STATUS.md#pr-095) separates direct file writes from system traffic. See [ERR-218](ERRORS.md#err-218) for the one-hour read overrun. Short and long tray trials ran. Client verification remains open for the approved five-minute default and immediate option. 096 separates file writes, paging and VM disk completions. Client 24-hour writes and physical SSD figures remain unknown. [095 candidate and main](STATUS.md#post-095) each passed 111/111 including one hour of active polling. Full-day client, tray and device measurements remain open. 097 compares Process and dashboard CPU. Full-day, client and physical media measurements remain open. [096 candidate and main](STATUS.md#post-096) passed 114/114 each. Track 097 cold launch and interrupted close under [ERR-236](modules/desktop.md#err-236) and [ERR-246](modules/desktop.md#err-246). Client verification still includes closing and reopening during first launch.
- Reason it is incomplete: Short server runs do not cover a full day on client Windows.
- Responsible PR: U07 · U11
- Handoff owner: zemeng5208
- Verification environment: Windows 10/11 x64, standard user, disposable workspace and test disk.
- Acceptance criteria: Repeat all 24 desktop controls and reloads with isolated idle Rescue, three themes, cache checks, Pulse commits and recovery. Separate process I/O, system disk counters and directory growth.
- Close conditions: Keep both client traces and sustained comparison. Confirm unchanged permissions, no duplicate history or leftovers and retest any defects.
