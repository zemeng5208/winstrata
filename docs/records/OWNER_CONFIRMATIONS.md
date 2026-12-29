# Consolidated Owner Confirmations, Missing Items, and Error Summary

[简体中文](../zh-CN/records/OWNER_CONFIRMATIONS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md) · [Progress](STATUS.md) · [Roadmap](../roadmap/PLAN.md) · [Index](../INDEX.md)

After merging [060 in #49](https://github.com/zemeng5208/winstrata/pull/49) as `552b3dc`, the owner requested [synchronization and verification](STATUS.md#pr-033-after-060) of the then-draft #47. On 2026-12-12 the owner merged [033 in #47](https://github.com/zemeng5208/winstrata/pull/47) as `ad4a14f`.

[Plan 061 in #50](https://github.com/zemeng5208/winstrata/pull/50) is under review. The [Windows 11 client report](CLIENT_061.md) separates the original candidate, the local corrections and the measurements for [034 in draft #51](https://github.com/zemeng5208/winstrata/pull/51). The owner retains authority to approve the policy at the current commit, close errors and merge.

> **Authority boundary**: [OPEN_ITEMS.md](OPEN_ITEMS.md), [ERRORS.md](ERRORS.md), [modules/](modules/core.md), and [PLAN.md §19](../roadmap/PLAN.md#section-19) remain the canonical source registers. This file indexes and groups their current status for owner review and confirmation.

---

<a id="section-1"></a>

## 1. Pending Owner Decisions & Policy Confirmations

| Item / Area | Topic Requiring Owner Decision | Blocking / Target Plan | Reference |
|---|---|---|---|
| **OI-022** | Formal repository trademark/domain verification (`winstrata` vs `winstrata.com`) | Before public release | [OI-022](OPEN_ITEMS.md#oi-022) |
| **OI-024** | Default cleanup target/selection, log size units, and retention expiration confirmation | PR 030 / PR 042 | [OI-024](OPEN_ITEMS.md#oi-024), [STORAGE.md](../architecture/STORAGE.md) |
| **OI-025** | Whether untagged network connection metadata (endpoints/ports/processes without raw payload) may persist beyond memory-only | Before any metadata persistence (Owner decision) | [OI-025](OPEN_ITEMS.md#oi-025), [NET.md](../architecture/NET.md) |
| **OI-026** | Representative hardware/workload benchmark matrix & hardware-overhead budget sign-off | PR 048 | [OI-026](OPEN_ITEMS.md#oi-026) |
| **OI-027** | Formal support matrix for Windows 10/11 x64 client versions and hardware scope | PR 049 | [OI-027](OPEN_ITEMS.md#oi-027) |
| **OI-038** | Verified technical proposal for a fully replaceable GUI and its SDK | Owner assigns a roadmap row before implementation | [OI-038](OPEN_ITEMS.md#oi-038) |
| **AG-65 Gate** | Review platform and roadmap changes at each candidate commit. Local tests confer no approval for a commit. | 061, 034 | [AG-65](../standards/PLATFORM_ISOLATION.md#section-3) |
| **PR Stack Order** | Merged through 033. The owner approved 061 before 034. Revalidate 034 on the actual candidate after 061 merges. | 058 → 059 → 060 → 033 → 061 → 034 | [Plan](../roadmap/PLAN.md#pr-061), [sequence and evidence](STATUS.md#pr-061) |

*(Resolved owner confirmations: [OI-023](OPEN_ITEMS.md#oi-023) closed on `2026-12-01` by owner P0 confirmation — `white-acrylic` initial default theme, OS locale auto-follow + persistent switcher, and full locked `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI primitives + `recharts` stack implemented in PR 056.)*

---

The owner closed the superseded [PR #11](https://github.com/zemeng5208/winstrata/pull/11) on 2026-11-27. Plan 058 reconciled [OI-033](OPEN_ITEMS.md#oi-033).

<a id="section-2"></a>

## 2. Confirmed errors and verification

### 2.1 Windows runtime retests

| Error ID | Scope | Summary | Why Open / Impact | Reference |
|---|---|---|---|---|
| **ERR-028**, **ERR-034**, **ERR-035**, **ERR-036** | Core / Node | Desktop initialization, SDK paths, profile ownership and process cleanup | Win11 and Server 2022 verified all four fixes, including both failed-launch paths. | [Core register](modules/core.md#err-028), [PR #46](https://github.com/zemeng5208/winstrata/pull/46) |

### 2.2 Resolved / Reconciled in PR 032 & PR 056

| Error ID | Scope | Summary | Resolution | Reference |
|---|---|---|---|---|
| **ERR-021** | `strata.services` | Earlier Windows Server 2022 CI failure (`service.start-type` 0 due to missing NUL in `wide` and byte-aligned config buffer) | Verified fixed in `plugins/strata-services/src/windows.rs` and passing `windows-2022` CI (`main` job `141358973597` & PR #43 job `141382471227`) | [ERR-021](modules/strata-services.md#err-021) |
| **ERR-031** | `winstrata-core` (`platform/windows.rs`) | `Anchor::open_child` moved `PrivateAccess` (`LocalFree` on `SecurityDescriptor`) before issuing the relaxed `NtCreateFile` call on `&attributes`, intermittently triggering `ERROR_UNKNOWN_REVISION` (`os error 1305`) | Changed `if let Some(access) = access` to `if let Some(access) = &access` + normalized `drive_path` in `Core::write_plugin_private`; verified on Windows 11 local and PR #43 `windows-2022` CI (`141382471227`) | [ERR-031](modules/core.md#err-031) |
| **ERR-032** | `winstrata-desktop` / `packages/ui` | Strict CSP `style-src 'self'` blocked `InkSwitch` Shadow DOM `<style>`, onboarding `step === 'language'` lacked a language selector, and `choose-location` did not persist language to `gui.json` or follow OS locale | Extracted `./moments.css` and `./shell.css` (preserving strict CSP), added Windows/Unix `systemLocale` auto-follow, top header `中文 / EN` toggle, Step 1 onboarding selector, and synchronized `gui.json` persistence in **PR 056** | [ERR-032](modules/desktop.md#err-032) |
| **ERR-033** | `winstrata-desktop` / `packages/ui` | `packages/ui/build.mjs` split tokens on `()` dropping Tailwind v4 `w-(--sidebar-width)` / `w-(--sidebar-width-icon)` utilities (causing sidebar overlap & vertical collapsed text clipping), `--radius` collided with Tailwind length utilities, opaque `SidebarInset` hid `.ws-backdrop`, and Win32 window showed white non-client titlebar | Fixed `candidatesFrom` parentheses handling, separated `--ws-radius-px` / `--radius` length units, made surfaces translucent, hid collapsed rail text cleanly, implemented Win11 `WM_NCCALCSIZE` + DWM Acrylic/transparent WebView2 chrome, and shipped Option A Style Studio in **PR 057** | [ERR-033](modules/desktop.md#err-033) |

The [global error register](ERRORS.md) preserves the historical results for ERR-000 through ERR-037. The [059 review](STATUS.md#pr-059) adds ERR-047 through ERR-057. Merged #47 covers ERR-038 through ERR-046 and integration regressions ERR-058 through ERR-060. The [kernel records for ERR-061 through ERR-067](modules/kernel.md#err-061), [services records for ERR-068 through ERR-070](modules/services.md#err-068) and [earlier 061 checks](STATUS.md#pr-061) retain their own environments and results. ERR-080 through ERR-084 and ERR-087 through ERR-090 belong to the separate #51 preview.

### 2.3 Plan 061 Windows 11 client retests

On 2026-12-12 the client ran as an ordinary user on Windows 11 25H2 x64 `26200.9457`. Under AG-65 the [platform standard](../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`. The #50 baseline `4a449f2` matched the tree of preview `50c90af`. Original CI predates the local fixes. The [client report](CLIENT_061.md) records the procedure and limits. Owner closure remains pending for these errors.

| Record | Retest result |
|---|---|
| [ERR-091](ERRORS.md#err-091), [ERR-092](ERRORS.md#err-092), [ERR-094](ERRORS.md#err-094), [ERR-097](ERRORS.md#err-097), [ERR-100](ERRORS.md#err-100) | Tray hover left the window hidden. Click and keyboard activation restored it. The light and dark deletion dialogs were legible. No console appeared. Tests visited 12 pages in each language. All three themes reached the right edge at 1280 and 480 pixels. |
| [ERR-093](ERRORS.md#err-093), [ERR-095](ERRORS.md#err-095), [ERR-098](ERRORS.md#err-098) | Checks covered quick setup, custom encrypted setup and folder cancellation. TypeScript, Python and JavaScript returned 44, 42 and 43 in the workbench. Seven monitors ran together. Toggling Net left the other six processes unchanged. History mode released all seven. |
| [ERR-096](ERRORS.md#err-096), [ERR-099](ERRORS.md#err-099) | History stayed hidden while locked. Pause, resume, stop and history markers survived restart and unlock. Two safe exits returned 0 and removed each instance’s cache. A pre-fix cache was counted separately. |

The baseline passed 148 targeted tests in 17 groups. The 90 integrated checks after the fixes overlap with earlier results. Core passed 103/105 library tests. Two machine registry writes were denied to this account. No elevation was used. The separate 034 preview `a04ff74` passed eight checks each in debug and release and three client scenarios. The Spooler PID could not be independently verified.

---

<a id="section-3"></a>

## 3. Missing, Deferred, and Environment-Limited Items (`OI-*` & `E2E-*`)

### 3.1 Windows Testbed & Hardware/Privilege Deferrals (Owner Bench Constraints)

| ID | Gap | Reason Deferred / Boundary | Target PR | Reference |
|---|---|---|---|---|
| **OI-001** | Windows 10 x64 client verification | Windows 11 26200 tested locally; no Windows 10 machine locally | PR 049 | [OI-001](OPEN_ITEMS.md#oi-001) |
| **OI-002** | ReFS filesystem volume verification | Local host uses NTFS only; `FILE_PERSISTENT_ACLS` + 128-bit ID path untested on live ReFS | PR 049 | [OI-002](OPEN_ITEMS.md#oi-002) |
| **OI-003 / OI-004** | Multi-machine history merge & second local OS account isolation | No second physical machine; creating local OS accounts prohibited on dev host | PR 049 | [OI-003](OPEN_ITEMS.md#oi-003), [OI-004](OPEN_ITEMS.md#oi-004) |
| **OI-007 / OI-012 / OI-014** | Signed kernel drivers (`strata-*.sys`, HVCI), Linux-only `cross-probe`, live Windows SCM service registration | No kernel signing/HVCI modification or live service registration permitted on dev host | PR 008 / PR 050 | [OI-007](OPEN_ITEMS.md#oi-007), [OI-012](OPEN_ITEMS.md#oi-012), [OI-014](OPEN_ITEMS.md#oi-014) |
| **OI-034 / OI-063** | Elevated non-loopback capture and hardware-specific SMART access | The 061 client showed 134 flows and no active scans. Raw capture returned Windows 10013. The volume page used the user quota. Missing SMART values stayed empty. Earlier pass-through returned access denied (5). Elevated and RAID/USB bridge coverage remains open. | PR 042 / PR 048 / PR 049 | [OI-034](OPEN_ITEMS.md#oi-034), [OI-063](OPEN_ITEMS.md#oi-063) |

### 3.2 Unimplemented / Partially Implemented Functional Items

| Category | Open Items | Current State Summary | Target PR |
|---|---|---|---|
| **Resource & Health Coverage** | [OI-046](OPEN_ITEMS.md#oi-046), [OI-047](OPEN_ITEMS.md#oi-047), [OI-048](OPEN_ITEMS.md#oi-048), [OI-051](OPEN_ITEMS.md#oi-051) | Plan 032 added disk health, SMART decoding, three-way write accounting and budget controls. [OI-050](OPEN_ITEMS.md#oi-050) closed on Server 2022 and Windows 11. Plan 061 sampled GPU and thermal zone data. This machine supplied no CPU-specific temperature counter. Health integration, sustained budgets and GUI refresh limits remain open. | PR 030 / 042 / 048 |
| **Plugin Isolation & Runtimes** | [OI-015](OPEN_ITEMS.md#oi-015), [OI-019](OPEN_ITEMS.md#oi-019), [OI-020](OPEN_ITEMS.md#oi-020), [OI-045](OPEN_ITEMS.md#oi-045), [OI-062](OPEN_ITEMS.md#oi-062) | Plan 058 exercised ordinary and restricted Windows 11 desktops. In 061 all six language tests passed in each location, including a parent with `package.json`. Out-of-scope reads were denied. Host isolation awaits review. ETW, command lines, Session 0 and sustained performance still need coverage. | PR 015 / 027 / 061 / 048 |
| **GUI Pages, Search, Timeline, MCP & Rescue** | [OI-005](OPEN_ITEMS.md#oi-005), [OI-009](OPEN_ITEMS.md#oi-009), [OI-035](OPEN_ITEMS.md#oi-035), [OI-036](OPEN_ITEMS.md#oi-036), [OI-044](OPEN_ITEMS.md#oi-044), [OI-053](OPEN_ITEMS.md#oi-053), [OI-056](OPEN_ITEMS.md#oi-056), [OI-059](OPEN_ITEMS.md#oi-059), [OI-060](OPEN_ITEMS.md#oi-060), [OI-063](OPEN_ITEMS.md#oi-063) | 033 merged StrataTrust. Plan 061 observed 16 implementations among 25 catalog identities, with seven supported by the live controls. Windows 11 checks covered the workbench, live filter counters, volume list, cleanup and encrypted history. [OI-054](OPEN_ITEMS.md#oi-054) closed after an idle-state tags check. Full page coverage, remaining adapters, search, timelines, the market, MCP, rescue and complete GUI replacement remain open. | PR 061 / 034–047 |
| **Build Isolation & Packaging Gates** | [OI-010](OPEN_ITEMS.md#oi-010), [OI-011](OPEN_ITEMS.md#oi-011), [OI-061](OPEN_ITEMS.md#oi-061) | Automated `cargo tree` cross-target isolation assertions, deliverable allowlists, PE/ELF foreign-import checks, and non-runtime `docs/` exclusion gates remain assigned to PR 050. | PR 050 |
| **End-to-End Scenarios** | [E2E-01](OPEN_ITEMS.md#e2e-01) through [E2E-19](OPEN_ITEMS.md#e2e-19) | Partial client checks leave all 19 scenarios open. Outstanding coverage includes full UI, sustained load (048), multiple Windows versions (049) and release candidate validation (050). | PR 061 / 034–050 |

[OI-008](OPEN_ITEMS.md#oi-008) records interrupted rotation recovery as closed on the 061 branch. [OI-043](OPEN_ITEMS.md#oi-043) closed on Server 2022. [OI-065](OPEN_ITEMS.md#oi-065) has Windows 11 Trust host evidence. Windows 10 still requires verification.

---

<a id="section-4"></a>

## 4. How Owner Confirmations Are Recorded Going Forward

1. For a PR that changes `PLATFORM_ISOLATION.md`, the owner may confirm the gate changes on GitHub after reviewing the full current head SHA.
   `Approve gate policy at <full head SHA>`
2. That comment applies to that commit alone. For decisions on OI-022 through OI-027 and OI-038 and closure of environment checks such as OI-001 through OI-004 and OI-063, record the owner’s explicit decision and tested scope separately. Access to a test environment alone does not establish acceptance. Follow [AG-60](../../AGENTS.md#ag-60) and [AG-62](../../AGENTS.md#ag-62) where applicable and synchronize both languages of [open items](OPEN_ITEMS.md), [errors](ERRORS.md), [progress](STATUS.md) and this summary.

On December 11 the owner confirmed cf95c28 and merged [#46](https://github.com/zemeng5208/winstrata/pull/46) at 7652bdf, then authorized 033 implementation after the [OI-064 retest](OPEN_ITEMS.md#oi-064).

On December 11 the owner explicitly approved repairing and regression-testing the shared hybrid commit and recovery paths in PR #47 after an acknowledged metric disappeared on reopen. Plan 033 includes the Core, vault and backup interactions needed to preserve plugin and Core commits. The owner retains merge authority. [ERR-039](modules/core.md#err-039).

On December 12 the owner approved the [061 sequence, internal Windows AppContainer launcher and SCM entry point](STATUS.md#pr-061) and requested simpler setup and use of authorized plugins. The owner permitted temporarily renaming the original preferences in place for the client test. All three original files matched their SHA-256 digests after restoration. Only test data was used. No service or driver was installed. The host still enforces new permissions, scope, rescue authorization and deletion confirmation. Cleanup policy and network metadata persistence still await [OI-024](OPEN_ITEMS.md#oi-024) and [OI-025](OPEN_ITEMS.md#oi-025).

On 2026-12-29, after reviewing PR #107 candidate `fe160186` results ([52440161563](https://github.com/zemeng5208/winstrata/actions/runs/52440161563) and the 256-exit diagnostic [52442542138](https://github.com/zemeng5208/winstrata/actions/runs/52442542138)), the owner approved Option 1 under AG-24: independently bounding the verified browser `PROCESS_SYNCHRONIZE` handle exit wait in `apps/desktop/src/host.rs` to `10 s` while retaining `PROFILE_RETRIES_MS` (`2.275 s`) for directory deletion retries, `file_identity` ownership verification, and fail-closed retention with no force-killing, plus adding an RAII `Drop` guard to the `official_gui.rs` window test thread without relaxing the `10 s` cold-start attach assertion or any existing assertion. [Four-host retest](https://github.com/zemeng5208/winstrata/actions/runs/52447649720) passed. [ERR-246](modules/desktop.md#err-246) tracks a subsequent interrupted start. See [ERR-236](modules/desktop.md#err-236) and [ERR-237](modules/desktop.md#err-237) for follow-up.

**[098](STATUS.md#pr-098) · Performance history interval.** After three one-hour trials with all 25 plugins at one, five and 30 minutes, the owner chose five minutes to balance writes and the risk to uncommitted data on power loss. Unencrypted desktop Pulse also offers one and 30 minutes. Existing lossless encoding and compression settings remain in use.
