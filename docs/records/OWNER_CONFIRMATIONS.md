# Consolidated Owner Confirmations, Missing Items, and Error Summary

[简体中文](../zh-CN/records/OWNER_CONFIRMATIONS.md) · [Open items](OPEN_ITEMS.md) · [Errors](ERRORS.md) · [Progress](STATUS.md) · [Roadmap](../roadmap/PLAN.md) · [Index](../INDEX.md)

This consolidated index records every pending owner decision, open or recently fixed confirmed error, missing/deferred capability, and end-to-end acceptance boundary as of **PR 057 (`Option A Style Studio + frameless Win11 chrome + ERR-033`)**, so the repository owner can review and confirm items sequentially without hunting across multiple ledgers ([AG-24](../../AGENTS.md#ag-24), [AG-60](../../AGENTS.md#ag-60), [AG-62](../../AGENTS.md#ag-62), [AG-63](../../AGENTS.md#ag-63), [AG-64](../../AGENTS.md#ag-64), [AG-65](../../AGENTS.md#ag-65)).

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
| **OI-027** | Formal support matrix for Windows 10/11 client versions, optional ARM64, and hardware scope | PR 049 | [OI-027](OPEN_ITEMS.md#oi-027) |
| **OI-033** | Manual closure / house-keeping of stale superseded GitHub PR #11 | Repository hygiene | [OI-033](OPEN_ITEMS.md#oi-033) |
| **OI-038** | Future external SDK, language runtime, and third-party dependency additions | Owner approval per [AG-08](../standards/DEPENDENCIES.md#ag-08) | [OI-038](OPEN_ITEMS.md#oi-038) |
| **AG-65 Gate** | Explicit `Approve gate policy at <full head SHA>` comment required whenever a PR modifies `PLAN.md` or `PLATFORM_ISOLATION.md` | Active on `PR 057` (`pr/057-style-studio-and-chrome`) & future platform PRs | [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md#section-3) |
| **PR Stack Order** | `PR 056` / GitHub PR #44 merged (`7be379a8245d77e448cc6e2b0f1304e602e9e254`); **PR 057** (`pr/057-style-studio-and-chrome`) is next in `PLAN.md` (`PR 033–050` remain planned) | Owner review queue | [STATUS.md](STATUS.md), [PLAN.md](../roadmap/PLAN.md) |

*(Resolved owner confirmations: [OI-023](OPEN_ITEMS.md#oi-023) closed on `2026-12-01` by owner P0 confirmation — `white-acrylic` initial default theme, OS locale auto-follow + persistent switcher, and full locked `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI primitives + `recharts` stack implemented in PR 056.)*

---

<a id="section-2"></a>

## 2. Confirmed Errors (Open vs Resolved in PR 032 / PR 056)

### 2.1 Open Confirmed Errors (Sole Remaining Open Defect)

| Error ID | Scope | Summary | Why Open / Impact | Reference |
|---|---|---|---|---|
| **ERR-028** | `winstrata-core` (`AppContainer`) | `node.exe` statically imports `USER32.dll`/`SHELL32.dll`/`ole32.dll` and exits `0xC0000142` (`STATUS_DLL_INIT_FAILED`) in zero-capability AppContainers under restricted desktop DACL (`AC` `CCDTCRRC` only) | JavaScript/TypeScript sandboxed plugins fail on Windows hosts/sessions lacking desktop initialization access; requires owner-approved desktop/runtime containment design (`OI-062`) | [ERR-028](modules/core.md#err-028), [OI-062](OPEN_ITEMS.md#oi-062) |

### 2.2 Resolved / Reconciled in PR 032 & PR 056

| Error ID | Scope | Summary | Resolution | Reference |
|---|---|---|---|---|
| **ERR-021** | `strata.services` | Earlier Windows Server 2022 CI failure (`service.start-type` 0 due to missing NUL in `wide` and byte-aligned config buffer) | Verified fixed in `plugins/strata-services/src/windows.rs` and passing `windows-2022` CI (`main` job `141358973597` & PR #43 job `141382471227`) | [ERR-021](modules/strata-services.md#err-021) |
| **ERR-031** | `winstrata-core` (`platform/windows.rs`) | `Anchor::open_child` moved `PrivateAccess` (`LocalFree` on `SecurityDescriptor`) before issuing the relaxed `NtCreateFile` call on `&attributes`, intermittently triggering `ERROR_UNKNOWN_REVISION` (`os error 1305`) | Changed `if let Some(access) = access` to `if let Some(access) = &access` + normalized `drive_path` in `Core::write_plugin_private`; verified on Windows 11 local and PR #43 `windows-2022` CI (`141382471227`) | [ERR-031](modules/core.md#err-031) |
| **ERR-032** | `winstrata-desktop` / `packages/ui` | Strict CSP `style-src 'self'` blocked `InkSwitch` Shadow DOM `<style>`, onboarding `step === 'language'` lacked a language selector, and `choose-location` did not persist language to `gui.json` or follow OS locale | Extracted `./moments.css` and `./shell.css` (preserving strict CSP), added Windows/Unix `systemLocale` auto-follow, top header `中文 / EN` toggle, Step 1 onboarding selector, and synchronized `gui.json` persistence in **PR 056** | [ERR-032](modules/desktop.md#err-032) |
| **ERR-033** | `winstrata-desktop` / `packages/ui` | `packages/ui/build.mjs` split tokens on `()` dropping Tailwind v4 `w-(--sidebar-width)` / `w-(--sidebar-width-icon)` utilities (causing sidebar overlap & vertical collapsed text clipping), `--radius` collided with Tailwind length utilities, opaque `SidebarInset` hid `.ws-backdrop`, and Win32 window showed white non-client titlebar | Fixed `candidatesFrom` parentheses handling, separated `--ws-radius-px` / `--radius` length units, made surfaces translucent, hid collapsed rail text cleanly, implemented Win11 `WM_NCCALCSIZE` + DWM Acrylic/transparent WebView2 chrome, and shipped Option A Style Studio in **PR 057** | [ERR-033](modules/desktop.md#err-033) |

*(Resolved historical defects `ERR-000`–`ERR-033` excluding `ERR-028` remain permanently indexed in [ERRORS.md](ERRORS.md).)*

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
| **OI-034 / OI-063** | Elevated non-loopback capture (`strata.net`) & elevated/hardware-specific SMART pass-through / RAID / USB bridges (`strata.disk`) | Ordinary user token tested; `ERROR_ACCESS_DENIED` (5) raw NVMe/SMART pass-through and missing RAID/USB bridge vendor tables remain explicit `inaccessible`/`unsupported` (`null`), awaiting elevated Windows testbed & `/disks` GUI page | PR 042 / PR 048 / PR 049 | [OI-034](OPEN_ITEMS.md#oi-034), [OI-063](OPEN_ITEMS.md#oi-063) |

### 3.2 Unimplemented / Partially Implemented Functional Items

| Category | Open Items | Current State Summary | Target PR |
|---|---|---|---|
| **Resource & Health Coverage** | [OI-046](OPEN_ITEMS.md#oi-046), [OI-047](OPEN_ITEMS.md#oi-047), [OI-048](OPEN_ITEMS.md#oi-048), [OI-051](OPEN_ITEMS.md#oi-051) | **PR 032** implements `strata.disk` drive health, SMART/wear decode, 3-way write accounting, and disk budget/cooldown/gap handling ([OI-050](OPEN_ITEMS.md#oi-050) closed on Server 2022/Win11); Windows GPU/thermal readers (`OI-046`), unified service/driver/hybrid/GUI health (`OI-047`), storage throttling (`OI-051`), and GUI refresh budgets (`OI-051`) remain open across plans `022/030/042/048`. | PR 030 / 042 / 048 |
| **Plugin Isolation & Runtimes** | [OI-015](OPEN_ITEMS.md#oi-015), [OI-019](OPEN_ITEMS.md#oi-019), [OI-020](OPEN_ITEMS.md#oi-020), [OI-045](OPEN_ITEMS.md#oi-045), [OI-062](OPEN_ITEMS.md#oi-062) | ETW/command-line capture, JS/TS Node AppContainer (`ERR-028`), runtime performance benchmarks, and Windows AppContainer isolation for `strata.script` children remain open. | PR 015 / 027 / 048 |
| **GUI Pages, Search, Timeline, MCP & Rescue** | [OI-005](OPEN_ITEMS.md#oi-005), [OI-009](OPEN_ITEMS.md#oi-009), [OI-035](OPEN_ITEMS.md#oi-035), [OI-036](OPEN_ITEMS.md#oi-036), [OI-044](OPEN_ITEMS.md#oi-044), [OI-053](OPEN_ITEMS.md#oi-053), [OI-054](OPEN_ITEMS.md#oi-054), [OI-056](OPEN_ITEMS.md#oi-056), [OI-059](OPEN_ITEMS.md#oi-059), [OI-060](OPEN_ITEMS.md#oi-060), [OI-063](OPEN_ITEMS.md#oi-063) | Remaining collectors (`PL-03..12,14,16,17,21..23`, plans `033–047`), customizable GUI pages (`/network`, `/disks`, `/filters`, `/tags`, `/storage`, `/scripts`), cross-source search (`040`), timelines (`041`), MCP (`045`), and rescue (`047`) remain planned (`OI-043` closed on Server 2022). | PR 033–047 |
| **Build Isolation & Packaging Gates** | [OI-008](OPEN_ITEMS.md#oi-008), [OI-010](OPEN_ITEMS.md#oi-010), [OI-011](OPEN_ITEMS.md#oi-011), [OI-061](OPEN_ITEMS.md#oi-061) | Automated `cargo tree` cross-target isolation assertions, deliverable allowlists, PE/ELF foreign-import checks, and non-runtime `docs/` exclusion gates remain assigned to PR 050. | PR 050 |
| **End-to-End Scenarios** | [E2E-01](OPEN_ITEMS.md#e2e-01) through [E2E-19](OPEN_ITEMS.md#e2e-19) | No full `E2E-*` scenario is closed yet until full UI, sustained load (`PR 048`), multi-version Windows (`PR 049`), and release candidate validation (`PR 050`) complete. | PR 033–050 |

---

<a id="section-4"></a>

## 4. How Owner Confirmations Are Recorded Going Forward

1. For each PR touching `PLATFORM_ISOLATION.md` (`AG-65`), confirm review on GitHub with:
   `Approve gate policy at <full head SHA>`
2. Any resolved architectural decision (`OI-022`..`OI-027`, `OI-038`) or closed environment check (`OI-001`..`OI-004`, `OI-063`) is recorded as an explicit P0 decision and updated in both languages of [OPEN_ITEMS.md](OPEN_ITEMS.md), [ERRORS.md](ERRORS.md), [STATUS.md](STATUS.md), and this summary.
