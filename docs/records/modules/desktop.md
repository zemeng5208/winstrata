# Desktop error register

[简体中文](../../zh-CN/records/modules/desktop.md) · [Global register](../ERRORS.md) · [Open items](../OPEN_ITEMS.md)

Authoritative error records for `apps/desktop`. [AG-63](../../../AGENTS.md#ag-63) requires these fields. STATUS.md is not a substitute.

<a id="err-027"></a>

## ERR-027

- Error ID: ERR-027
- Discovery time: 2026-11-28, during Windows 11 local verification of `apps/desktop` after main `4f257ae`
- Related PR: plan 054, branch `pr/054-windows11-remediation` (source behavior from plans 016 and 030)
- Environment: Windows 11 Home Chinese x64 (10.0.26200, build 26200, ordinary unelevated user), Microsoft Edge WebView2 Runtime 158.0.4370.45 and Visual Studio Build Tools x64 `WebView2Loader.dll` 1.0.2903.40
- Reproduction method: inspect and run `apps/desktop/src/host.rs` (`run_window`) and `cargo test --locked -p winstrata-desktop`
- Evidence: (1) `find_loader` checked only the executable directory and `%ProgramFiles(x86)%\Microsoft\EdgeWebView\Application` (where EdgeWebView runtime binaries do not expose a standalone `WebView2Loader.dll`), missing VS/BuildTools-shipped x64 `WebView2Loader.dll` via `vswhere.exe`; (2) `invoke_controller` failed to call `AddRef` on `ICoreWebView2Controller` and discarded the pointer on return; (3) `WM_SIZE` was unhandled and `WM_PAINT` delegated directly to `DefWindowProcW` without showing the fallback page address; (4) `WM_DESTROY` leaked `WindowData` instead of closing/releasing the controller and reclaiming the box; (5) `hide_to_tray` hardcoded `szTip` to `"WinStrata"` instead of reflecting pending storage alerts ([OI-057](../OPEN_ITEMS.md#oi-057)).
- Root cause: incomplete COM reference management, missing Visual Studio/SDK `WebView2Loader.dll` discovery, missing resize/paint/destroy handlers, and unimplemented storage-status tray tooltip formatting in `apps/desktop/src/host.rs` and `prefs.rs`.
- Impact: embedded WebView2 attachment, client-area resizing, fallback URL rendering, resource teardown, and pending-storage tray notifications failed or remained unimplemented on Windows 11.
- Fix plan: implemented `format_tray_tip` in `apps/desktop/src/prefs.rs` and re-exported it in `lib.rs`; updated `apps/desktop/src/host.rs` to verify x64 PE machine `0x8664` and discover `WebView2Loader.dll` via `vswhere.exe` (`CREATE_NO_WINDOW`), `AddRef`/store/close/`Release` `ICoreWebView2Controller`, handle `WM_SIZE`, draw `origin` in `WM_PAINT` when unattached, reclaim `WindowData` in `WM_DESTROY`, and query `storage-status` to set pending-category tray tooltips before hiding. Added tests in `apps/desktop/tests/official_gui.rs`.
- Retest result: `cargo test --locked -p winstrata-desktop` passed all 11 integration tests with `RUSTFLAGS="-Dwarnings"`, including `tray_tip_shows_pending_storage_categories_and_keeps_files` and `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`.
- Current state: resolved on branch `pr/054-windows11-remediation`

<a id="err-032"></a>

## ERR-032

- Error ID: ERR-032
- Discovery time: 2026-12-01, reported by owner on `main` (`1cea6963225f72a93056bdb78758ac637d80a44c`) while opening and using the official desktop GUI
- Related PR: plan 056, branch `pr/056-official-gui-refactor` (source behavior from plans 016 and 017)
- Environment: Windows 11 Home Chinese x64 (10.0.26200) embedded Edge WebView2
- Reproduction method: open the desktop app or navigate to Settings / first-launch onboarding under the CSP header in `packages/ui/dist/index.html` (`style-src 'self'`)
- Evidence: (1) `packages/ui/compose/moments.tsx` injected `<style>...</style>` inline inside `InkSwitch`'s Shadow DOM, which was blocked by strict CSP `style-src 'self'`, breaking the only Settings language control; (2) first-launch onboarding `step === 'language'` in `packages/ui/compose/shell.tsx` rendered only a storage path input without any Chinese/English selector and sent `language: state.language ?? 'en'`; (3) `apps/desktop/src/bridge.rs` did not persist `choose-location`'s language to `gui.json` or report OS locale (`systemLocale`), so Chinese Windows always started in English; (4) `shell.tsx` did not refresh `/state` immediately after `set-language`.
- Root cause: strict CSP inline-style block on Shadow DOM `InkSwitch`, missing onboarding & header language controls, missing OS locale fallback, and incomplete persistence sync between `gui.json` and Core onboarding state.
- Impact: users on Simplified Chinese Windows could not select or launch WinStrata in Simplified Chinese.
- Fix plan: emit external `moments.css` and `shell.css` in `packages/ui/build.mjs` (preserving strict `style-src 'self'`), add `Win32_Globalization` `GetUserDefaultLocaleName` / Unix `LANG` `system_locale()` in `apps/desktop/src/prefs.rs`, sync `choose-location`/`set-language`/`state_response` in `bridge.rs`, and provide always-visible `中文 / EN` header buttons, Step 1 onboarding selector, Settings buttons, and CSP-clean `InkSwitch` with `resolveLanguage` auto-matching `zh*` OS locales.
- Retest result: verified by `cargo test --locked -p winstrata-desktop` and live DOM/WebView2 verification in PR 056.
- Current state: resolved on branch `pr/056-official-gui-refactor`

<a id="err-033"></a>

## ERR-033

- Error ID: ERR-033
- Discovery time: 2026-12-02, reported by owner during visual inspection of `winstrata-desktop.exe` on merged PR 056 (`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9` / `main` `7be379a8245d77e448cc6e2b0f1304e602e9e254`)
- Related PR: plan 057, branch `pr/057-style-studio-and-chrome`
- Environment: Windows 11 Home Chinese x64 (10.0.26200) embedded Edge WebView2 (`1280×840`)
- Reproduction method: launch `winstrata-desktop.exe`, expand or collapse the left navigation rail, switch across the 3 built-in themes, and inspect window chrome
- Evidence: (1) expanded sidebar occluded the left edge of the main content area; (2) collapsing the sidebar shrunk the rail to icon width without hiding/wrapping nav item labels, producing clipped vertical glyphs; (3) unitless `--radius: 18` overrode Tailwind length radii and opaque `body`/`SidebarInset` backgrounds covered `.ws-backdrop`, reducing visual distinction across themes; (4) Win32 `WS_OVERLAPPEDWINDOW` displayed a white non-client titlebar strip above the web shell.
- Root cause: `packages/ui/build.mjs` `candidatesFrom` split class tokens on parentheses `()`, dropping Tailwind v4 parenthesized CSS-variable width classes `w-(--sidebar-width)` and `w-(--sidebar-width-icon)` from `packages/ui/dist/layout.css`; `shell.css` assigned unitless `--radius: 18`, lacked collapsed label hiding and translucent `SidebarInset`, and `apps/desktop/src/host.rs` lacked `WM_NCCALCSIZE`/DWM Acrylic & transparent WebView2 composition.
- Impact: sidebar occluded main workspace, collapsed state was illegible, three themes appeared flat/opaque, and a white OS titlebar framed the acrylic shell.
- Fix plan: preserve parentheses in `packages/ui/build.mjs` `candidatesFrom` so `--sidebar-width` / `--sidebar-width-icon` layout classes compile; separate `--ws-radius-px` from length `--radius`; make surfaces translucent; hide collapsed sidebar labels and footers cleanly; implement frameless Win11 `WM_NCCALCSIZE` + `WM_NCHITTEST` + `DwmExtendFrameIntoClientArea` / `DWMSBT_TRANSIENTWINDOW` Acrylic + `ICoreWebView2Controller2::put_DefaultBackgroundColor(0)` + custom header `— □ ×` controls; and add the Option A MIT component slot registry & Settings Style Studio (`1C/2C/3C/4C/5C/6C/7C/8A`, `desktop`, `14/18/68`).
- Retest result: verified on branch `pr/057-style-studio-and-chrome`: `node packages/ui/build.mjs` exited `0` (`layout.css` `96870 B` containing `--sidebar-width` / `sidebar-width-icon`, `moments.css` `27000 B`); `RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-desktop -- --nocapture` passed **17/17** in `2.23s` (including `layout_css_compiles_sidebar_width_utilities`, `ui_style_persists_validates_and_window_commands_respond`, and live Windows 11 WebView2 `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`); live headless Edge CDP probe confirmed expanded sidebar `sbRight=256 <= mainLeft=256` / `headerLeft=268`, collapsed sidebar `sbWidth=66 <= 84` / `sbRight=66 <= mainLeft=72` / `labelWidth=0`, Style Studio slot switch (`1B`, `paper-fold`) persisted to `gui.json` and reset cleanly, 3 themes & 12 routes verified, `480×700` layout fit (`480 <= 480`), and `0` runtime/console/CSP errors.
- Current state: resolved on branch `pr/057-style-studio-and-chrome`

<a id="err-047"></a>

## ERR-047

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 017, 056 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

Scope edits disappeared on refresh. Saving an empty scope advanced the wizard and later hid the editor. Enter a folder and extension, wait for the next two-second poll, then save. The form copied each new response into the draft and Core accepted an empty list.

Keep the draft until the saved scope changes, require an initial root and keep settings accessible after clearing.

Fixed and retested on [059](../STATUS.md#pr-059). The folder and *.txt survived two polls. Empty setup stayed on Scope. After setup, clearing stopped monitoring and the editor could restore the folder. A malformed onboarding file also stayed unchanged on reselection.

<a id="err-052"></a>

## ERR-052

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 016, 030, 056 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

The dashboard reported healthy, zero-byte storage before a workspace existed. Open a fresh profile. Missing protection, plugin and capacity observations fell through to default values and the plugin filter treated unobserved entries as implemented.

Distinguish unobserved data from observed zero values. Hide charts without samples and use the reported plugin status.

Fixed and retested on [059](../STATUS.md#pr-059). An empty profile showed neither healthy capacity nor zero bytes. No unobserved entries passed the Implemented filter. A configured host reported 15 ready and zero enabled. Unit checks distinguish zero and missing samples.

<a id="err-053"></a>

## ERR-053

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 030, 056 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

The thresholds editor showed defaults after navigation and an old cleanup proposal survived selection changes. Logs were omitted from the deletable count. Set 12345 bytes, leave Storage and return. The form showed 1000000000 although the host returned 12345. After proposing one selection, edit the IDs. The confirmation remained bound to the first ID. Local defaults and a single cached response replaced the host summary. This risks confirming an unintended selection.

Use measured thresholds and separate the reviewed proposal from live status. Invalidate it on edit, refresh, lock or ID mismatch. Display the actual targets, count logs and keep confirmation disabled for an empty proposal.

Fixed and retested on [059](../STATUS.md#pr-059). The 12345-byte threshold survived navigation and restart. On two disposable logs, cancel retained both, editing invalidated the preview, and a fresh confirmation removed only the reviewed log.

<a id="err-054"></a>

## ERR-054

Found 2026-12-11 UTC during [059](../../roadmap/PLAN.md#pr-059) review of 016, 030, 056 on `7652bdf`, Debian 13 x86_64 as an ordinary user. [Global register](../ERRORS.md)

Modal scroll styles were refused under the official content security policy. Open Quick Search or a cleanup confirmation in Chromium 156. Each open inserted a style element and raised a style-src violation. The upstream scrollbar helper relied on an inline rule for background scroll locking.

Keep the upstream lock counter, focus handling and event handlers. Supply the lock through shell.css and omit just that dynamic stylesheet at bundle time. Preserve the strict policy.

Fixed and retested on [059](../STATUS.md#pr-059). Quick Search locked the root scroll area at 1100 and 1366 px and Escape restored it. Search and cleanup showed zero CSP errors with the original policy.

<a id="err-057"></a>

## ERR-057

2026-12-11 UTC, [059](../../roadmap/PLAN.md#pr-059) at `24ebd10`, Debian 13 x86_64, ordinary user. [Register](../ERRORS.md)

With a previously selected workspace, closing the desktop before the first authenticated state request left no resource sample. One early close followed by a normal launch produced one entry for two starts. Recording depended on the page reaching the host.

On orderly shutdown the bridge now samples once if no request has done so. Core reuses the selected location without supplying a default. An interrupted startup has `closedBeforeStateUs` and null `elapsedUs` so it cannot be counted as a completed startup. A forced termination before sampling cannot run this cleanup.

Fixed and retested on [059](../STATUS.md#pr-059). The regression was red with one entry. It now finds two distinct records and no log or location selection on an unconfigured profile.

<a id="err-071"></a>

## ERR-071

- Error ID: ERR-071
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Linux / Windows
- Reproduction method: Keep multiple HTTP requests incomplete and close the desktop.
- Evidence: The old accept loop detached a thread per socket. A valid JSON prefix could execute after early EOF.
- Root cause: No worker limit, join or complete-body check.
- Impact: Resource growth, late actions and partial preference updates.
- Fix plan: Bound workers at 16, require complete requests, close sockets and join before recording exit.
- Retest result: The regression rejects a truncated theme change and an excess client. All 16 sockets close in under one second.
- Current state: Fixed and checked locally

<a id="err-072"></a>

## ERR-072

- Error ID: ERR-072
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061)
- Environment: Linux Chromium
- Reproduction method: Select a previously enabled plugin, start live mode and request its status.
- Evidence: Every query created a fresh host whose live process map was empty.
- Root cause: The desktop discarded the owner of the process between requests.
- Impact: Counters were always idle.
- Fix plan: Share a session host for approved disk, network, health and budget plugins. Restrict query inputs and release on lifecycle changes.
- Retest result: Real plugin PIDs remained stable on refresh and disappeared on pause, history and stop. Discovery stayed off with zero scans. Opt-in alone and custom mutation payloads remained blocked.
- Current state: Fixed and checked locally

<a id="err-075"></a>

## ERR-075

- Error ID: ERR-075
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows Server 2022 · [150419093957](https://github.com/zemeng5208/winstrata/actions/runs/48908963922/job/150419093957)
- Reproduction method: Run the real onboarding and saturated socket shutdown tests.
- Evidence: 92363af returned WSAECONNRESET during the walkthrough. Closing the bridge waited for the two-second read timeout.
- Root cause: The acceptor counted thread termination instead of socket lifetime, and shutting down a duplicate socket did not reliably interrupt a blocked read.
- Impact: Commands could lose their reply and slow connections delayed exit.
- Fix plan: Use the original socket throughout, track socket ownership, check stop every 100 ms within the two-second total deadline, and identify failing commands without logging arguments.
- Retest result: All 19 Linux GUI tests passed in three consecutive runs. Windows all-target desktop check passed.
- Current state: Corrected, native results on PR

<a id="err-078"></a>

## ERR-078

- Error ID: ERR-078
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows Server 2022 · [run](https://github.com/zemeng5208/winstrata/actions/runs/48909902258)
- Reproduction method: Run the native WebView2 lifecycle test at `c71a97c`.
- Evidence: Job 150422301366 exceeded the 10 s controller limit. Job 150423490479 passed at the identical revision.
- Root cause: Unknown. The retry did not reproduce the timeout. See the separate lifetime finding ERR-079.
- Impact: Windows CI stopped before the remaining tests.
- Fix plan: Keep the limit. Report loader, profile and COM failures without session details.
- Retest result: The same-revision retry passed all 293 Windows tests. Monitor subsequent native runs.
- Current state: Passed on retry, cause unknown

<a id="err-079"></a>

## ERR-079

- Error ID: ERR-079
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows x64 · `apps/desktop/src/host.rs`
- Reproduction method: Follow both COM callback registrations through success and synchronous failure, then inspect the idle timer.
- Evidence: Both initial callback references began at one and remained owned after submission. The timer cloned two strings every 200 ms.
- Root cause: Missing caller releases and an unpaired successful COM initialization. Only quit needs the two strings.
- Impact: Callback allocations survived window close. Idle windows made avoidable allocations.
- Fix plan: Balance registration and apartment lifetimes, cache the verified loader, skip string copies until quit and reject late callbacks.
- Retest result: Windows MSVC cross-check passed with the reference count regression. Native lifecycle and callback tests run on #50.
- Current state: Corrected, native results on PR

<a id="err-085"></a>

## ERR-085

- Error ID: ERR-085
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Windows x64 · `apps/desktop/src/host.rs`
- Reproduction method: Follow a normal WebView2 window launch through tray restore and full exit.
- Evidence: At `849c46e` the loader creates `winstrata-official-gui-<pid>` under the temporary directory. Controller and COM teardown have no corresponding directory cleanup.
- Root cause: The profile had no owner beyond the WebView initialization call. A later process could reuse a PID-based directory.
- Impact: WebView cache and session data could accumulate across ordinary starts. The historical disk cost was not measured.
- Fix plan: Use an independent random name and an exclusive create. On full exit release COM first and verify the original directory handle against its current volume and file ID before each bounded cleanup attempt. Leave unexplained replacements and prior profiles alone.
- Retest result: MSVC x64 all-target checks passed. The native identity test swaps two current temporary directories. The window test requires a real first state, one startup record and removal on exit. Forced termination and persistent file locks can still leave a directory.
- Current state: Corrected, native results on PR

<a id="err-086"></a>

## ERR-086

- Error ID: ERR-086
- Discovery time: 2026-12-12 UTC
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- Environment: Linux x86_64 · Debian 13 · `5914428`
- Reproduction method: Start a second window while the first holds the workspace. Read status in both, then close the first and close the second before its next refresh.
- Evidence: Seven real launches produced six lines. The focused integration test failed with a missing log. The blocked window showed a generic directory error.
- Root cause: The shutdown path returned whenever a sample existed. An in-memory sample can still be pending if another session held the exclusive Core lock.
- Impact: One launch was missing despite the workspace being available by shutdown. The generic message suggested checking permissions.
- Fix plan: Retry acquiring the normal exclusive session once on orderly close for a pending sample, preserving its original counters. Never bypass an active lock or retry ambiguous writes. Use the existing localized alert with a busy-workspace message.
- Retest result: Seven starts produced seven matching lines including a handoff without polling. A separate test closes the blocked window first and verifies it writes nothing. Chromium reproduced the busy alert in both languages, then recovered the original directory and recorded both launches after handoff.
- Current state: Corrected, native results on PR
