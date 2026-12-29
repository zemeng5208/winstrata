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

## Plan 061 · Windows 11 client checks

The Windows client checks used merge candidate `50c90af00775b928d98cb396fa262dd9d79811be`. The [platform standard](../../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a` under [AG-65](../../../AGENTS.md#ag-65). The first three checks used an isolated launcher with the candidate’s native window, WebView2 and Core, separate storage and no service connection. The fourth concerns the normal entry point.

<a id="err-091"></a>

## ERR-091

- Error ID: ERR-091
- Discovery time: 2026-12-12 09:06:18 UTC. Repeated at 09:06:33 UTC.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-091)
- Environment: Windows 11 x64 26200.9457, ordinary user, WebView2 · `50c90af`
- Reproduction method: Hide the window in the tray. Send the native tray callback `0x8001` for icon `1` with `WM_MOUSEMOVE` (`0x0200`) and no click.
- Evidence: The visibility probe changed from hidden to visible on both deliveries. The probe sent the Shell notification directly to the test window.
- Root cause: `window_proc` called `ShowWindow` for every tray message. Restoring left the old icon registered, so the next hide could reuse an outdated tooltip.
- Impact: Moving the pointer over a tray icon could interrupt work by opening the window.
- Fix plan: Check the icon ID and allow only primary-button release or selection by mouse or keyboard. Remove the icon on restore, refresh its tooltip on the next hide and retain a taskbar entry if the Shell cannot register the icon.
- Retest result: In the real Windows tray, hovering left the window hidden. A primary click and keyboard activation each restored it. The Windows host tests also rejected hover, right-button release and unrelated icon IDs.
- Current state: Windows client retested. Owner closure pending

<a id="err-092"></a>

## ERR-092

- Error ID: ERR-092
- Discovery time: 2026-12-12 08:59 UTC.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-092)
- Environment: Windows 11 x64 26200.9457, ordinary user, WebView2 · `50c90af`
- Reproduction method: Open Storage in White Acrylic, preview the test log `qa.log` and open the final deletion confirmation over the usage chart.
- Evidence: The WebView2 capture at 08:59:20 UTC showed the chart and threshold labels through the confirmation text. Cancelling retained both test files. A later explicit confirmation removed only `qa.log`.
- Root cause: The shared dialog used the shell’s transparent `--background` for its content surface.
- Impact: The background obscured the deletion warning and target at the final decision.
- Fix plan: Apply the existing `--popover` surface to `dialog-content` in `packages/ui/compose/shell.css`. Keep the same host confirmation and selection checks.
- Retest result: In two themes the real WebView2 confirmation was opaque. The warning and file name were legible and the controls worked. This check covers only those two themes.
- Current state: Retested in two themes. Owner closure pending

<a id="err-093"></a>

## ERR-093

- Error ID: ERR-093
- Discovery time: 2026-12-12 09:00 UTC.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-093)
- Environment: Windows 11 x64 26200.9457, ordinary user, WebView2 · `50c90af`
- Reproduction method: In a fresh workspace, select plugins in onboarding and look for an enable action. Save a filter rule, refresh counters, inspect presets and request a script diagnosis.
- Evidence: At 09:00:30–33 UTC the filter and script responses reported `enabled: false`. The script page had no run or debug controls. The four monitor processes seen later required prior Core setup outside the GUI.
- Root cause: Onboarding stored intent only. The desktop offered no trusted path to persist enablement. Filter and script commands opened new hosts without the live session.
- Impact: A first-time user could not start the chosen plugins, apply a rule to an active filter or run and debug a script from the desktop.
- Fix plan: Use the selection made in the official client as the single opt-in. The host checks the supported options and scope, persists the selection and reuses the live session for filter and workbench commands. Quick setup lets the user choose a folder in the Windows picker. The owner removed the second plugin prompt. Script actions remain limited to scripts created in this session without extra permissions.
- Retest result: Quick setup worked in the official client. Cancelling the system folder picker left the field unchanged. Confirming returned the selected folder. The seven supported options were exercised for Pulse, Disk, Net, Health, Budget, Filter and Script. An earlier run hit Windows error 32 on Net and in history. After [ERR-098](core.md#err-098), the [client](../CLIENT_061.md) passed seven-process activation, history and restart checks. The workbench results are in [ERR-095](strata-script.md#err-095). [OI-044](../OPEN_ITEMS.md#oi-044) and [OI-053](../OPEN_ITEMS.md#oi-053) remain separate.
- Current state: Quick setup and seven plugin options retested. See ERR-098. Owner closure pending

<a id="err-094"></a>

## ERR-094

- Error ID: ERR-094
- Discovery time: 2026-12-12 during the 09:00 UTC hour. Exact minute and second unknown.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-094)
- Environment: Windows 11 x64 26200.9457, ordinary user, `winstrata-desktop` · `50c90af`
- Reproduction method: Inspect the Windows entry point and launch the desktop with standard output captured privately. Check for the presence of an authenticated URL without recording its value.
- Evidence: On the candidate, `apps/desktop/src/main.rs` printed `Bridge::url()` before the platform branch. `apps/desktop/src/bridge.rs` includes the session token in that address. Whether anyone else saw the token is unknown.
- Root cause: The Windows entry point shared the URL output used to start the Linux development page.
- Impact: The console or redirected output could expose a live session credential.
- Fix plan: Use the Windows GUI subsystem and pass the address to the window in process. Keep console URL output only for the Linux development host.
- Retest result: The Windows PE header declares the GUI subsystem. A real desktop launch produced no terminal output or authenticated URL. Child console behavior is tracked separately in [ERR-097](#err-097).
- Current state: Windows GUI launch retested. Owner closure pending

<a id="err-097"></a>

## ERR-097

- Error ID: ERR-097
- Discovery time: 2026-12-12 around 17:28 UTC+8 (09:28 UTC). Exact time unknown.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-097)
- Environment: Windows 11 x64 26200.9457, ordinary user, official desktop. Under AG-65 the [platform standard](../../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`.
- Reproduction method: Open the official client from Explorer. Enable plugins, refresh monitoring and open the script workbench while watching for console windows.
- Evidence: The owner reported repeated terminal windows. The exact count and executable behind each window are unknown. Native plugin startup and interpreter probes used default console creation flags in `core/src/plugins/process.rs` and `language.rs`.
- Root cause: A Windows GUI process can allocate a new console for each console child. The desktop subsystem change in [ERR-094](#err-094) only covered the parent.
- Impact: Background plugin activity repeatedly interrupted foreground use.
- Fix plan: Apply `CREATE_NO_WINDOW` to native runtimes and interpreter probes on Windows. Retain the existing job limits, pipes and isolated launcher, which already sets this flag.
- Retest result: The real child in `background_child_keeps_pipes_without_a_console` confirmed a null console handle and exchanged data over pipes. Runtime lifecycle tests passed 5/5 and script tests 7/7. No terminal appeared during the repeat in the official Windows client.
- Current state: Child process and client retested. Owner closure pending

<a id="err-099"></a>

## ERR-099

- Error ID: ERR-099
- Discovery time: During a test before 09:44:59 UTC on 2026-12-12. Exact time unknown.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-099)
- Environment: Windows 11 x64 26200.9457, ordinary user, official client and WebView2. Under AG-65 the [platform standard](../../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`.
- Reproduction method: Start the official desktop and choose safe exit. After the process ends, check whether the WebView2 temporary profile created by that instance was removed.
- Evidence: A WebView2 cache remained after the official client (PID 14220) exited safely. The holder and release time of the last handle in that run are unknown.
- Root cause: A cache handle can outlive the WebView2 controller. The previous cleanup could end before the final handle was released. A controlled test reproduced that timing.
- Impact: Temporary browsing data could remain on the computer after a normal exit.
- Fix plan: Use bounded retries in `apps/desktop/src/host.rs`. Verify the directory identity before each removal and stop if the path was replaced. A missing child file counts as success only after verifying that the original directory is gone.
- Retest result: Desktop library tests passed 6/6. In `temporary_profile_retries_until_the_last_cache_handle_is_released`, cleanup succeeded after the test released a cache handle held for 900 ms. A separate test preserved a replacement directory. The official client exited normally at 10:04:09 and again after reopening at 10:05:01 UTC. Both times the cache directory for that process was gone. The older test directory was tracked separately.
- Current state: Controlled test and two safe exits after reopening passed. Owner closure pending

<a id="err-100"></a>

## ERR-100

- Error ID: ERR-100
- Discovery time: 2026-12-12, reported with an owner screenshot. Exact time unknown.
- Related PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [Global register](../ERRORS.md#err-100)
- Environment: Windows 11 x64 26200.9457, ordinary user, official client and WebView2. Under AG-65 the [platform standard](../../standards/PLATFORM_ISOLATION.md) was read at `5914428fec9d75fcb06fff69bd6d509efd24c44a`.
- Reproduction method: Use the official client with viewport widths of 1280 and 480 CSS pixels. Compare the root element width with the viewport and inspect the right edge and narrow title bar.
- Evidence: The owner screenshot showed a white strip at the right edge. In WebView2 the root measured 1270 pixels in a 1280-pixel viewport and 470 pixels in a 480-pixel viewport. Both lost 10 pixels.
- Root cause: `scrollbar-gutter: stable` on `html` reserved a scrollbar width even though the content scrolled independently.
- Impact: A white strip appeared at the right edge and left less room for title bar controls in a narrow window.
- Fix plan: In `packages/ui/compose/shell.css`, size the root to the viewport and reserve the scrollbar gutter inside the content area. Reduce the header padding and spacing and hide the language shortcut at narrow widths.
- Retest result: The root and backdrop reached the right edge at 1280 and 480 CSS pixels in all three themes. At 480 pixels the final title, theme and window controls fit on one line.
- Current state: Both viewport widths retested. Owner closure pending

<a id="err-104"></a>

## ERR-104

- Discovered 2026-12-14 02:30 UTC in [#79](https://github.com/zemeng5208/winstrata/pull/79), Windows Server 2022, head `097d2f6`.
- Reproduce with the desktop integration test `live_network_can_join_five_monitors_after_saving_scope`. With five monitors running, select a test log in the cleanup preview. [First job](https://github.com/zemeng5208/winstrata/actions/runs/49198619546/job/151350553502) returned HTTP 400 and Windows sharing violation 32 for `storage-propose` before confirmation. The metric-session tests passed.
- Impact and cause. The preview failed. The conflicting file and process are not identified. No evidence of a deletion or of a Pulse failure in this trace.
- Plan and retest. Reproduce on the same revision with the original assertions. Check [ERR-098](core.md#err-098) and directory handle lifetimes. Do not retry deletion or bypass confirmation.
- [Current state](../ERRORS.md#err-104) · Handle lifetime corrected and retested on Windows
- [Second run](https://github.com/zemeng5208/winstrata/actions/runs/49198619546/job/151352060504) failed the same test on a Net opt-in update with error 32. The session retained the strict workspace leaf handle between transactions. Removed all cached handles. Revalidate volume and directory identities with fresh anchors under each write lock. The exact OS call that returned 32 is unconfirmed. Added a directory rename and replacement regression on Windows as well as Linux. All 102 Linux Core tests and the Pulse suite passed.
- The [Windows retest](https://github.com/zemeng5208/winstrata/actions/runs/49199648230/job/151353935576) on `65afeb9` passed the original desktop scenario, directory replacement and remaining workspace checks.

<a id="err-107"></a>

## ERR-107

- Found 2026-12-14 02:37 UTC in plan 074. In [Windows Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49199460396), start live Pulse with a vault and stop from the desktop. The release marker was missing. A new Linux test reached the same missing file on pause with ordinary storage.
- Cause and impact. The desktop dropped the monitor host, which forcibly finished a live Pulse process without its stop request. Uncommitted samples could be lost on an orderly pause or stop.
- Fix and retest. During host teardown use the existing bounded stop exchange for live Pulse before process cleanup. Other plugins are unchanged. The Linux desktop test now verifies the release marker and additional history rows after both pause and stop. [Windows WebView2 retest](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) passed the marker check without plaintext history.
- [Current state](../ERRORS.md#err-107) · Corrected and retested. Forced termination can still lose pending data.

<a id="err-113"></a>

## ERR-113

- Found 2026-12-14 10:01 UTC on the plan 075 [Linux development host](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370311). Set `XDG_STATE_HOME` to a fresh absolute path, launch the official desktop and choose storage. OS error 2 blocked onboarding and Telemetry.
- [Precreating the directory](https://github.com/zemeng5208/winstrata/actions/runs/49260695910/job/151553633387) allowed setup. The desktop called `Core::open_at`, which expects its parent to exist. Reuse the checked component creation in `Core::open` at the default Linux location. Keep explicit open for custom parents and Windows.
- [Current state](../ERRORS.md#err-113) · [Fresh setup](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817997) passed location selection, permissions, vault start and sensor reading before ERR-114. The new isolated process test checks private modes and no custom parent creation. [The isolated test passed](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489).

<a id="err-114"></a>

## ERR-114

- Found 2026-12-14 10:07 UTC in the plan 075 [Linux Chrome capture](https://github.com/zemeng5208/winstrata/actions/runs/49261150235/job/151555168641) of Overview at 640 px. The temperature card displayed only its top half. Fixed heights and hidden overflow clipped time, source and controls even though the text was present. After the first correction the [English check at 1024 px](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817997) still found 293 px of content inside 243 px.
- Keep the existing grid and main pane scrolling. Allow rows to fit content and wrap VRAM and actions. Show the time above the thermometers. Missing values leave scales empty and temperatures keep their displayed precision. Check content bounds, footer visibility and screenshots at each breakpoint.
- [Current state](../ERRORS.md#err-114) · [Linux retest](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489) passed card dimensions and footer bounds at 480, 640, 780, 920, 1024 and 1340 px. That host lacked a sensor. Check time labels separately with a real source.

<a id="err-115"></a>

## ERR-115

- Found 2026-12-14 10:02 UTC in the plan 075 [Windows WebView2 probe](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370363). The metric row selector failed after navigation because it expected the address bar to follow the memory router. Use the actual heading, eight metric rows and refresh interaction. Keep both languages, three themes, five widths, reopen, stop and protection assertions.
- [Current state](../ERRORS.md#err-115) · [Passed on retest](https://github.com/zemeng5208/winstrata/actions/runs/49260695910/job/151553633702). Linux also uses a CJK font in runner temporary storage to check Chinese glyphs. No font ships with the product.

<a id="err-116"></a>

## ERR-116

- 2026-12-14 10:23 UTC, [075](../STATUS.md#pr-075) supplemental audit on Windows Server 2022. [The Git Bash step](https://github.com/zemeng5208/winstrata/actions/runs/49264288069/job/151565885514) passed all six first-use tests, then `node packages/ui/build.mjs` selected a tar that interpreted a Windows drive letter as a remote host. It failed unpacking the pinned React archive before comparison. The product and the main workflow were unaffected.
- [Retested](../ERRORS.md#err-116) on the same merge candidate using native PowerShell with `C:\Windows\System32\tar.exe`. [All checks](https://github.com/zemeng5208/winstrata/actions/runs/49264774177/job/151567537758) passed including six first-use tests, exact UI regeneration, the locked Release build, dependency trees, file manifest and PE imports. Keep the native shell for Windows asset rebuilds.
- 2026-12-15 14:52:28 UTC · The [078](../STATUS.md#pr-078) [supplementary script](https://github.com/zemeng5208/winstrata/actions/runs/49568309453/job/152626548175) again ran the build under Git Bash and reproduced this drive-letter error. [Switching to native PowerShell](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627670695) passed the build and real contention test. See [ERR-135](#err-135) for the subsequent GUI probe.

<a id="err-119"></a>

## ERR-119

- 2026-12-14 14:21 UTC · [076](../STATUS.md#pr-076), [isolated run](https://github.com/zemeng5208/winstrata/actions/runs/49307673446) on Ubuntu 24.04 and Windows Server 2022. `saved_history_requires_the_local_session_and_drops_expired_pages` stopped on the MCP step with “that onboarding step is not current”. The test used `enable_encryption` directly and left the wizard on its encryption step. No product operation failed.
- [Retest](../ERRORS.md#err-119) · Prepare the test through `enable_onboarding_encryption`, as the desktop does. [Both hosts](https://github.com/zemeng5208/winstrata/actions/runs/49307945659) passed the same locked, malformed, forward, gap, close and stale-page checks, plus four shared-index tests and the security regression.

<a id="err-120"></a>

## ERR-120

- 2026-12-14 14:30 UTC · [076](../STATUS.md#pr-076). In [Ubuntu Chrome](https://github.com/zemeng5208/winstrata/actions/runs/49309423306/job/151722647555) at 640 px, open Saved history and search under Black Acrylic in English. Each local date and time input needed 252 px inside a 239 px box. The two-column breakpoint left too little room for the native fields and sidebar. [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49309423306/job/151722646976) passed the six initial widths.
- [Correction](../ERRORS.md#err-120) · Keep the existing Input controls. Stack on narrow windows, use two columns from 1,024 px and four from 1,536 px. Retest both sides of the breakpoints, both languages and all themes.
- [Retested](https://github.com/zemeng5208/winstrata/actions/runs/49310611594) on both hosts at 480–1,590 px. Both language variants and all three themes passed the original overflow checks and date validation.

<a id="err-121"></a>

## ERR-121

- 2026-12-14 14:32 UTC · [076](../STATUS.md#pr-076) review of `packages/ui/compose/shell.css` and `shell.tsx`. Below 561 px both the sidebar and header search were hidden. The navigation button still toggled an invisible sidebar. The collapsed grid could leave the visible pane in a narrow column. Keyboard navigation alone was insufficient.
- [Correction](../ERRORS.md#err-121) · Use the original command dialog from the navigation button when the sidebar is hidden. Keep one content column in both sidebar states. Test Settings → Saved history at 480 px using visible controls.
- [Retested](https://github.com/zemeng5208/winstrata/actions/runs/49310611594) on both hosts. After collapsing the sidebar at 1,024 px, Settings → navigation menu → Saved history opened a clean view at 480 px in both languages and all themes.

<a id="err-123"></a>

## ERR-123

- 2026-12-15 04:30 UTC · [077](../STATUS.md#pr-077). In [Chrome on Linux](https://github.com/zemeng5208/winstrata/actions/runs/49324488844/job/151776491311) use White Acrylic in Chinese, open performance history, search and resize to 640 px. The final digit of a nine-digit fraction wrapped alone. The width test missed this because the text fitted within its cell. The stored value and displayed digits were intact.
- [Correction](../ERRORS.md#err-123) · Replace inherited character wrapping for both tables with a shared local time display. Keep the clock and fraction together. Recheck line boxes, raw values and overflow on both hosts.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · Checked the clock and fraction as one line in all 24 rows for every combination of 14 widths, 3 themes and 2 languages in Chrome and WebView2. The exact source times matched.

<a id="err-124"></a>

## ERR-124

- 2026-12-15 04:34 UTC · [077](../STATUS.md#pr-077). Review the [hosted Telemetry capture](https://github.com/zemeng5208/winstrata/actions/runs/49324488844) and `telemetry-page.tsx` at 8f5a3792. On both hosts the same fixed waveform appeared even when idle. A running process alone produced “Healthy”. Missing startup RSS showed a nonzero bar. Users could mistake a decoration for a measurement.
- [Correction](../ERRORS.md#err-124) · Reuse the Overview CPU trend, count measured indicators, identify the startup memory scale and leave missing bars empty. Check live, stopped and unavailable states.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · Both hosts drew a trend after at least two real updates, cleared it on a deliberately failed display request, repopulated it on recovery and removed it on stop. No console errors or warnings.

<a id="err-127"></a>

## ERR-127

- 2026-12-15 04:39 UTC · [077](../STATUS.md#pr-077). On either host, deselect Pulse or change scope before the next archive tick. At f7b140ed `apply_monitor_command` persisted the new scope first. The writer correctly rejected the now unauthorized batch, leaving previously collected points unsaved.
- [Correction](../ERRORS.md#err-127) · Stop accepting and drain under the old grant before updating the selection. Preserve unchanged scopes. Check deselection, fresh selection, scope editing and interrupted control.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · Both targets preserved the same scope, committed new totals before changing scope and before deselection, and returned to live-only on reselection. Child transport loss during revocation remains a fault-injection case under [E2E-15](../OPEN_ITEMS.md#e2e-15).

<a id="err-133"></a>

## ERR-133

- 2026-12-15 14:45:37 UTC · In the [first desktop check](https://github.com/zemeng5208/winstrata/actions/runs/49566685914) for [078](../STATUS.md#pr-078), Linux Chrome and Windows WebView2 both missed five running monitors. Fixture setup saved intent directly through Core and skipped desktop activation, preventing the UI toggle test.
- [Correction and retest](../ERRORS.md#err-133) · Start with no selection. Check Pulse, Health, Budget, Filter and Script in the market. Verify enablement before switching to Live. [Both hosts](https://github.com/zemeng5208/winstrata/actions/runs/49567173522) completed six Net cycles with five other PIDs unchanged. Product authorization stayed intact.

<a id="err-134"></a>

## ERR-134

- 2026-12-15 14:54:59 UTC · [078](../STATUS.md#pr-078) [Linux Chrome](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627669599), black acrylic, English, 1590 px. One plugin tile measured 116 px with 121 px of content. Long labels lacked a suitable break point.
- [Action](../ERRORS.md#err-134) · Keep the existing square grid, allow a break after Strata and wrap names to fit. Allow the shared filter tabs to wrap. Retest two languages, three themes and 14 widths.
- [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287606) and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287518) each passed all 84 combinations without overflow. The initial Linux host lacked Chinese glyphs. Retested with the [075](#err-115) temporary Noto CJK setup and inspected the 480 px Chinese screenshot.

<a id="err-135"></a>

## ERR-135

- 2026-12-15 14:56:25 UTC · [078](../STATUS.md#pr-078) [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627670695). With the onboarding file held, the probe did not find recovery guidance. The bridge assertions passed. The shared Alert has no `data-variant` attribute, so this locator could not establish the rendered result.
- [Correction](../ERRORS.md#err-135) · Locate the existing role, `data-slot` and destructive style. Keep the text, viewport, process, state and retry assertions.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49569429012/job/152630594492) located the real alert in all six combinations. Visual review found [ERR-136](#err-136).

<a id="err-136"></a>

## ERR-136

- 2026-12-15 15:01:31 UTC · [078](../STATUS.md#pr-078), Windows Server 2022 WebView2 131. Hold `onboarding.json` and deselect Net in the plugin market. [Screenshots](https://github.com/zemeng5208/winstrata/actions/runs/49569429012/job/152630594492) at 480 px in Chinese and 1340 px in English show an icon overlapping the first character. Checking the outer frame and message text missed overlap inside the grid.
- [Correction](../ERRORS.md#err-136) · Use the shell's existing text-only Alert and AlertDescription for unavailable workspaces. Omit the decorative icon. Verify each line against frame and icon bounds and inspect screenshots.
- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287518) · Each line fit in two languages, three themes and 14 widths. Narrow and wide screenshots showed the full first character. A successful retry after release cleared the alert.

<a id="err-142"></a>

## ERR-142

- 2026-12-16 06:42 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-142) · [WebView2 131](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216239899) / [Chrome 158](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216240422) · Windows Server 2022 / Ubuntu 24.04.
- Select Services in the market and scroll to Rescue at 480 pixels in the Chinese light theme. The shield obscured the start of the title, also visible at 1340 pixels in English dark mode. The previous check covered overflow only. Review of [ERR-136](#err-136) showed that `packages/ui/build.mjs` split `has-[>svg]`, losing the upstream Alert icon column and gap. Setup and close confirmation use the same layout.
- Preserve bracketed selectors. Retain the upstream layout and assert the icon column in shipped CSS. [Rebuild](https://github.com/zemeng5208/winstrata/actions/runs/49737990432) passed ten tests. Recheck text and icon bounds, screenshots and separate rescue authorization.

- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49738217997) · Six theme and language combinations per host. The title stayed to the right of the shield without clipping at every width. Checked screenshots at 480 and 1340 pixels. Resolved.

<a id="err-143"></a>

## ERR-143

- 2026-12-16 06:42 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-143) · [WebView2 131](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216239899) / [Chrome 158](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216240422) · Windows Server 2022 / Ubuntu 24.04.
- In the same narrow window Update and other tiles showed missing-glyph boxes and Tag differed in size and color across hosts. Text symbols depended on font coverage. Reuse the shell's existing Lucide SVGs with the names and states intact. Move focus to the selected details to keep the controls discoverable below the grid. Recheck all 24 tiles, focus, long names and screenshots on both hosts.

- [Retest](https://github.com/zemeng5208/winstrata/actions/runs/49738217997) · Each of 24 tiles rendered a visible SVG. Clicking focused the matching details. All 14 widths passed bounds checks. The Windows and Linux narrow screenshots confirmed the fix.

<a id="err-147"></a>

## ERR-147

- 2026-12-16 13:27:10 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [Register](../ERRORS.md#err-147) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49807052100/job/153453822058) · `20261213.394`.
- Head `27550362`, candidate `584e4f25`. Run `cargo test --locked --workspace`. Desktop `official_gui` passed 23 tests. The window test failed at line 1024. WebView2 requested the environment at 13:27:00.093 and the controller at 00.929. No attachment was observed by 10.106. The test did not reach the first authenticated state or tray assertions. Windows and aggregate checks blocked merge.
- No controller callback, error code or window exit was logged. Root cause unknown. Preserve the 10 s assertion, rerun the failed jobs on the same candidate and run the full desktop integration suite plus five more real window, resize, tray, restore and exit cycles on each of three independent hosted machines.
- [Three runners](https://github.com/zemeng5208/winstrata/actions/runs/49808139901) checked the tree and both parents. Each passed 24 desktop integration tests and five additional window tests. The log intervals from environment request to attachment were 5.170, 6.010 and 5.602 s on first launch, then 0.152–0.274 s across 15 more launches. The slower first launch repeated. The original failure did not. These observations cannot attribute the delay to a specific host or system component.
- Add Windows debug logs at request return and callback entry without paths, tokens, URLs or user data. Report observed time on success and whether the thread ended on timeout. Preserve the deadline and release code. Do not retry attachment.
- [Same-candidate rerun](https://github.com/zemeng5208/winstrata/actions/runs/49807052100/job/153457216619) passed 409 tests. Attachment followed the environment request after 5.232 s. Retain the original failure and repeat on the revised candidate and main.
- [Revised candidate](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153461311875) `479896a4` at head `3e70881f` reproduced this at 13:37:54 UTC. The controller request returned 0 at 13:37:45.106. The window thread was still live and no matching callback entry was logged. Another machine reproduced this twice in [separate checks](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153461835352) before [ERR-148](#err-148). Both image versions have passing and failing runs. Keep merge blocked.
- [Three full workspace controls](https://github.com/zemeng5208/winstrata/actions/runs/49810106337) passed. First request to attachment took 5.421–6.988 s. In the [disk comparison](https://github.com/zemeng5208/winstrata/actions/runs/49810535059) both ordinary builds passed. One machine still missed 10 s with Cargo incremental compilation disabled. Its C drive averaged about 40 MB/s of reads during startup, the build drive D was nearly idle and machine CPU averaged 10.15%. These VM counters cannot identify product writes or physical wear. Keep the original Cargo settings.
- 2026-12-17 · [Five Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/49936318779) exercised the same 10 s limit. In the isolated comparison, a read-only prefetch hint on the 283,060,800-byte WebView2 DLL took 1.80–4.21 s. Attachment took 4.63–7.36 s including the hint versus 4.98–6.25 s without it. System drive reads from the runtime marker through the startup log were about 308–312 MB. No demonstrated benefit. Do not ship the probe or change browser options.
- [Four independent stock workspaces](https://github.com/zemeng5208/winstrata/actions/runs/49937272002) passed. Environment request to attachment on base `41cdf998` took 7.589 and 6.304 s (400 tests each). On `479896a4` it took 8.420 and 7.550 s (409 each). Approximate VM system drive reads through startup were 311–312 MB per host. The [original Windows job rerun](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153916493456) observed attachment at 7.055 s before [ERR-149](core.md#err-149). Cold loading varied across hosts. The exact cause of the missed callback remains unproven. Keep both deadlines for the new tree, merged main and [Windows clients](../OPEN_ITEMS.md).

- 2026-12-18 02:53:23 UTC · [080](../STATUS.md#pr-080) [#88](https://github.com/zemeng5208/winstrata/pull/88) initial candidate `582da4a6` reproduced this on [Windows Server 2022 host 2](https://github.com/zemeng5208/winstrata/actions/runs/50212646038/job/154860677975) (`20261213.394.1`). The 24-test `official_gui` suite failed at line 1025. Environment requested at 02:53:13.454, controller creation returned 0 at 15.198. At 23.860 the window thread was live with no callback entry in the log. Authenticated state and tray checks were unreached. Five more attachments took 5.797, 0.303, 0.302, 0.303 and 0.303 seconds. The job preserved the original failure. Specific cause unknown. Keep both 10 s assertions and block merge for a repeat of the same job and independent main and candidate comparisons.
- [Same job repeated](https://github.com/zemeng5208/winstrata/actions/runs/50212646038/job/154862432277) on the original candidate with identical tests and deadlines. All 24 tests and five further launches passed. First attachment took 4.736 s. The other two original hosts took 9.873 and 6.247 s. The [regular Windows check](https://github.com/zemeng5208/winstrata/actions/runs/50212545885/job/154860346372) observed attachment at 6.248 s.
- [Four independent workspaces](https://github.com/zemeng5208/winstrata/actions/runs/50213263673) passed on Windows Server 2022 and WebView2 131.0.2903.86. Main `7110095b` passed 410 tests per host and took 7.561 and 6.097 s to attach. The candidate passed 413 tests per host and took 6.146 and 5.846 s. Each pair used one Xeon 8573C and one EPYC 7763 host, each with four logical CPUs and 17,174.36 MB. System disk intervals overlapping the environment request through startup logging show about 315–317 MB read and 6–9 MB written per VM, including other processes. This cannot establish product writes, SSD wear or the reason for the initial failure. No consistent regression attributable to this change was observed. Keep U01 client verification open and recheck the window with the original deadlines on the next commit.

- 2026-12-21 · [080 follow-up](../STATUS.md#post-080) verified 18 window launches each on the final candidate and merged main. Attachment, authentication, resize, tray and exit passed with the original deadlines. Retain the previous failure and U01 client checks.

- 2026-12-21 06:52:39 UTC · [083 / #92](https://github.com/zemeng5208/winstrata/pull/92) after merge on [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156592192224). Main `a10b3c06` matched the tree and parents of `23fe87af`. Run `cargo test --locked --workspace`. The desktop integration suite passed 23 tests. Attachment timed out at `official_gui.rs:1025` and the aggregate failed. Preserve the 10 s assertion.
- The environment request at 06:52:29.251 preceded the controller request at 29.879 and return code 0 at 29.974. Callback entry and attachment were logged at 39.527, about 10.275 s after the environment request. The window thread remained alive. Log and assertion print ordering cannot establish attachment within 10 s. The delay preceded first navigation. Root cause unknown. [Three candidate hosts](https://github.com/zemeng5208/winstrata/actions/runs/50744279171) ran six launches each with first attachments in 5.290, 5.696 and 4.735 s. Repeat the original job and test real windows, authentication, resize, tray and exit on [three independent main hosts](https://github.com/zemeng5208/winstrata/actions/runs/50747989441). Hold further merges pending verification.
- The [same commit rerun](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156597581442) failed the original assertion again at 07:05:20 UTC. Environment requested at 07:05:09.893, controller returned 0 at 10.435, callback at 20.211 and attachment logged at 20.224. [Three independent main hosts](https://github.com/zemeng5208/winstrata/actions/runs/50747989441) passed six launches each with first attachments at 5.895, 7.253 and 5.241 s. Preserve both failures and compare the same workspace command on four hosts split between the previous and merged versions.
- [Independent workspaces](https://github.com/zemeng5208/winstrata/actions/runs/50749044711) ran `cargo test --locked --workspace`. Two hosts on `f95ee21c` passed 414 tests each with first attachment at 5.204 and 5.790 s. Two on `a10b3c06` passed 416 tests each at 4.885 and 5.493 s. The [Official job](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156603614196) passed 416 tests at 4.785 s with the same commit and deadline. The comparison showed no consistent slowdown from 083. The reason for variable first attachment remains unknown. Keep client acceptance and unchanged regression deadlines.
- 2026-12-24 12:08:56 UTC · [088](../STATUS.md#pr-088) second version [first Windows Server 2022 launch](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159424713316) reproduced the timeout at `official_gui.rs:1025`. Environment requested at 12:08:46.504, controller requested at 47.934 and returned 0 at 50.903. The window thread was live but no controller callback was observed within 10 s. The new shutdown code had yet to run. Cause unknown. Preserve the deadline and repeat on the same commit and four additional hosts.
- [Original job retest](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345) passed 12/12 at `62c4c538`, first attachment 5.442 s. The final jobs on the three hosts passed 36/36. [Four additional hosts](https://github.com/zemeng5208/winstrata/actions/runs/51582242569) passed 96 launches with first attachments at 5.844, 5.506, 5.287, 7.006 s. [Final verification](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) after adding the message check passed 36/36 with first attachments at 4.535, 8.769, 5.646 s. Keep both 10 s deadlines, the original failure, the unresolved cause and [U01 client acceptance](../OPEN_ITEMS.md).
- 2026-12-25 15:00:06 UTC · [090 main](../STATUS.md#post-090) (`827a5b54`, [#100](https://github.com/zemeng5208/winstrata/pull/100)) reproduced the timeout on first cold launch of [Windows Server 2022 host 3](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160150617575) (`official_gui.rs:1025`). Environment requested at 14:59:56.728, controller requested at 57.249 and returned 0 at 57.343; window thread stayed live with no callback within 10 s (`OFFICIAL_FAILED 1`, remaining 23 tests and launches #2–#6 on the same host passed in 1.613 s and 201.8–402.8 ms). Cause unknown. Same-commit rerun ([job 160154183687](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160154183687)) passed 6/6 with unchanged 10 s deadlines, yielding 18/18 verified exits (browser release 253.5–355.3 ms, median 283.9 ms). Preserve the first failure and keep [U01 client acceptance](../OPEN_ITEMS.md) open.
- 2026-12-26 UTC · [091 candidate and merged main](../STATUS.md#post-091) each passed 89/89. The first controller callback in [160425999377](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160425999377) missed 10 seconds. Starts 2–6 passed. The same revision passed 6/6 on [160431619757](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160431619757). All 18 windows on each revision released the browser. The original failure, cold-start diagnosis and client verification remain open.

- The first [candidate hour attempt](https://github.com/zemeng5208/winstrata/actions/runs/52122688167/job/161170994869) stopped during the real GUI prerequisite at 14:29:34 UTC. WebView2 requested its environment at 14:29:24.482 and its controller 9.058 seconds later. The test did not observe attachment within 10 seconds. This repeats ERR-147 before the measurement window. The cause of the slow first attachment is unknown. The same SHA and unchanged checks were resubmitted.
- [Same candidate retry](https://github.com/zemeng5208/winstrata/actions/runs/52122688167/job/161172884946) and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/52194771276) passed the original attach limit and one-hour measurement. Retain Windows client coverage under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-148"></a>

## ERR-148

- 2026-12-16 13:38:33 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [Register](../ERRORS.md#err-148) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153461835352) · `20261207.389`.
- Third actual window launch on candidate `479896a4`. The controller attached after 2.719 s. The first authenticated state missed the 10 s bound at line 1041 of `official_gui.rs`. The fourth launch logged 8.847 s, followed by 1.771 and 1.758 s. The failed launch did not reach tray assertions. These logs cannot distinguish asset loading, page execution or startup log publication. Root cause unknown. Compare full workspace and isolated tests against runner I/O, retain both 10 s bounds and reverify.

- 2026-12-17 · [Same-candidate repeat](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153916613559) passed the entire desktop suite plus five more launches. Across all three hosts the 18 windows reached the authenticated state, resized, hid, restored and exited. First startup records took 7.098–8.696 s from bridge startup. The other 15 took 1.309–2.105 s. No retries in the window test, no replacement state requests. Keep the original evidence and repeat on the final tree.

- 2026-12-18 · ERR-142, 143, 147 and 148 passed the [main GUI retest](https://github.com/zemeng5208/winstrata/actions/runs/50208522133). Three Windows hosts launched six times each. Initial attachments took 4.836, 5.691 and 7.258 s. Interaction passed under the original 10 s bounds. Client cold-start variation still needs U01 acceptance. Its underlying variability remains unproven. [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` matched by tree and both parents. Both passed 410 Windows and 381 Linux tests and the aggregate check. See [retest evidence](../STATUS.md#post-079).

<a id="err-154"></a>

## ERR-154

- 2026-12-18 02:40:50 UTC · [080](../STATUS.md#pr-080) · [Index](../ERRORS.md#err-154) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636907). Start four instances of one program. The English view at 1340 px displayed “1 program files”. Both file and process counts used constant plurals. The counts were correct.
- `a8844f65` selects each noun by its actual count. Extend both desktop runs to cover four, one and zero processes, then a new instance. Check rows, text and clearing each time.

- 2026-12-18 · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50211408258/job/154856593035) and [Linux](https://github.com/zemeng5208/winstrata/actions/runs/50211408258/job/154856593556) passed the four, one, zero and one process sequence, singular and plural counts and clearing on revocation. [Final 080 candidate and main](../STATUS.md#post-080) passed.

<a id="err-157"></a>

## ERR-157

- 2026-12-21 01:11:23 UTC · [083](../STATUS.md#pr-083) · [Register](../ERRORS.md#err-157) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50705647993/job/156464428989) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50705647993/job/156464429265).
- The isolated `205f597e` probe selected Pulse, Health and Budget in Plugins, started live monitoring and returned to Overview, then missed the frame label. The nested JavaScript string consumed the digit escape. Both logs reported all three plugins running.
- Use `[0-9]+` in the `2bf6a2db` diagnostic while keeping the assertions, navigation and deadlines. [Both targets](https://github.com/zemeng5208/winstrata/actions/runs/50705953611) identified the Overview and Telemetry sequences. Each saw one frame across 24 rapid reads, with identical time and values. The later layout failure is [ERR-158](#err-158).

<a id="err-158"></a>

## ERR-158

- 2026-12-21 01:13:56 UTC · [083](../STATUS.md#pr-083) · [Register](../ERRORS.md#err-158) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50705953611/job/156465373439) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50705953611/job/156465372987).
- Open Overview and Telemetry, query Health and evaluate Budget in English with Black Acrylic. With the sidebar expanded on Ubuntu at 780 px the 546 px table exceeded the 510 px main area. On Windows at 761 px the 482 px table extended past the padded boundary. The shared table defaults to no wrapping and forced scrolling to reach the source column.
- Reuse the fixed layout from History and existing wrapping utilities on headers, readings, sources and diagnostic fields in all three telemetry tables. Retain every column. Rerun both languages, three themes, sidebar states, 14 widths, pause and revocation.
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551477) passed. On [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551563) at 06:22:04 UTC the tables fit but the fixed action group pushed Evaluate current budget beyond the heading at 561 px. Content measured 487 px in a 467 px main area. Let the existing flex container shrink and wrap. The [rebuild](https://github.com/zemeng5208/winstrata/actions/runs/50742656168) passed 12 tests and all eight asset hashes matched.
- [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878586) and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878968) passed the original checks in Chinese and English, all three themes, both sidebar states and 14 widths from 480 to 1590 px. Diagnostics, Budget, pause, resume and disable passed. Inspected real screenshots at 480 and 1340 px. Fixed and retested.

<a id="err-159"></a>

## ERR-159

- 2026-12-21 06:25:48 UTC · [083](../STATUS.md#pr-083) · [Register](../ERRORS.md#err-159) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50742817960/job/156581747436) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50742817960/job/156581747825).
- Run the two view jobs alone at `688d470e`. Both stopped while copying `pulse-view.mjs` because the file selector included only `view-seed.rs`. Neither exercised the product.
- Include both original scripts explicitly at `ddcfcf9f` and repeat the workflow with every assertion intact. [Both jobs](https://github.com/zemeng5208/winstrata/actions/runs/50742858724) exercised the real interface, layout and shutdown. Fixed and retested.

<a id="err-160"></a>

## ERR-160

- 2026-12-21 07:06:03 UTC · [083](../STATUS.md#pr-083) / [084](../STATUS.md#pr-084) · [Register](../ERRORS.md#err-160) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156597971648) · WebView2 131 · `a10b3c06`.
- Select manual dashboard refresh, enable Pulse, save an encrypted batch from Telemetry and wait for automatic lock. Readings and permissions cleared as expected. Unlock, resume in Service and return. No new sequence appeared and the unlock prompt was visible again on failure. Overview and both Linux routes passed.
- A user might miss the measurement after recovery. The original log cannot distinguish an empty first read, failed resume or another lock. Record request phases and frame availability without credentials or paths. Check normal and rapid returns within the original deadlines. Block merging pending verification.
- [Four-host diagnostic](https://github.com/zemeng5208/winstrata/actions/runs/50749270677) used actual main. Test output retained only success, lock and process state, sequence and row counts with relative times. At 109, 123 and 180 ms after resume, three initial reads succeeded with no sequence and zero rows, including one normal return. The new instance was running. Only state checks followed until the next lock. A fourth host got sequence 1 and eight rows at 266 ms and passed. Worker measurements can follow process readiness. The view ended the manual read on a successful empty frame and subsequent state checks did not request Pulse.
- Plan 084 reuses the query and timer on both views. Only an empty frame receives up to four more reads. Stop at the first sample. No extra sampling, history writes, saving grants or assertion time.
- [Unchanged main](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156605659862) missed the frame again at 07:23:03 UTC. Both views on Windows and Ubuntu passed the original lock scenarios in [084 preflight](https://github.com/zemeng5208/winstrata/actions/runs/50750240647). Four Windows hosts returned to each view at normal or rapid speed. Three saw an empty frame followed by sequence 1 and eight rows. The fourth received that sample immediately. No further read in 1.4 s. Saving stayed off. Verify the candidate and merged main.
- All six recovery paths passed on each of the [084 candidate](https://github.com/zemeng5208/winstrata/actions/runs/50752721968) and [main](https://github.com/zemeng5208/winstrata/actions/runs/50989135083). Four and two cases respectively started empty. All saw real measurements in at most two reads, then no more reads for 1.4 s. Confirmed replacement instances, saving off and the original lock assertions. Fixed and verified on main.

<a id="err-161"></a>

## ERR-161

- 2026-12-21 07:22:54 UTC · [084](../STATUS.md#pr-084) · [Register](../ERRORS.md#err-161) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50750240647/job/156605279542) · `2b8f95f9`.
- Launch an isolated desktop for a normal return to Telemetry. History setup succeeded and the desktop stayed alive. The test controller found no matching loopback page during 60 checks at 500 ms intervals. Unlock had not started. The diagnostic endpoint, window and navigation remain possible causes. Track separately from [ERR-147](#err-147) as these observations cannot measure controller attachment.
- This prevented verification of one normal return. [An unchanged repeat](https://github.com/zemeng5208/winstrata/actions/runs/50750240647/job/156608213454) completed recovery and stopped polling. The other three cases passed as well. Keep the original assertions and deadlines. Verify pages and windows on the candidate and main. On recurrence capture only stage and timing, excluding tokens, URLs and personal data. Client cold start remains open.
- All four Windows recovery hosts on each of the [candidate](https://github.com/zemeng5208/winstrata/actions/runs/50752721968) and [main](https://github.com/zemeng5208/winstrata/actions/runs/50989135083) found the page in 7,090–9,487 and 6,215–11,825 ms respectively. Discovery includes navigation and test polling. Keep these timings separate from window attachment under [ERR-147](#err-147). The original failure stage remains unknown.

<a id="err-162"></a>

## ERR-162

- 2026-12-22 06:40:21 UTC · [085](../STATUS.md#pr-085) · [Register](../ERRORS.md#err-162) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50992044928/job/157424671176) · `844cf19e`.
- In an isolated temporary workspace, select Process and Dependency, choose the folder containing the running test image, enable process observation and request programs with `shared-dependencies`. Pass the single returned path to `trace`. The list succeeded but HTTP 403 prevented inspection. [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50992044928/job/157424670864) passed 80 tests.
- The list reused the Apps canonical path. The host checks the original root before checking expanded roots and targets. Investigate Windows short and expanded directory names. Preserve both checks and assert that the selection passes the original scope and resolves to the same file. Block merging pending verification.
- The picker returned the canonical long name under a short authorized root. The original path passed the scope check while its expanded spelling failed that same initial check. Return the verified original name, still checking both spellings and file identity on inspection. Apps retains canonical grouping. [Windows 76 tests](https://github.com/zemeng5208/winstrata/actions/runs/50993768246/job/157430246220) and [Ubuntu 80 tests](https://github.com/zemeng5208/winstrata/actions/runs/50993768246/job/157430245720) passed, including same-file and authorization assertions, existing activity and dependency paths, pause and stale cursors. Candidate and main pending.
- 2026-12-23 · All 54 checks passed on both the [085 candidate and merged main](../STATUS.md#post-085). The live picker preserved both paths for same-name programs and excluded the third process.

<a id="err-168"></a>

## ERR-168

- 2026-12-23 06:59:31 UTC · [086](../STATUS.md#pr-086) · [Register](../ERRORS.md#err-168) · `825aa580` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51271108276/job/158375886329) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51271108276/job/158375885976).
- Run `dependency_selection_is_scoped_and_pages_end_when_the_source_pauses` in `plugin_activation`. Pass the same PID for both providers in the `shared-dependencies` programs request. Both systems denied access but returned HTTP 400 with `permission_denied`. The original assertion requires 403.
- Registration rejected equal PIDs before the host check. The bridge treated registration failures as input errors. Use the same denial response for permission, lock and provider errors as delivery. Preserve the 403 assertion and add checks for fabricated reader IDs, unauthorized pages and duplicate cleanup. Block 086 pending retest.
- [118 Windows tests](https://github.com/zemeng5208/winstrata/actions/runs/51271703284/job/158377795726) and [116 Ubuntu tests](https://github.com/zemeng5208/winstrata/actions/runs/51271703284/job/158377796121) passed on `14a9f50d`. Confirmed 403. Invalid reader IDs cannot read or clear a valid page. Candidate and main pending.
- [086 candidate and main](../STATUS.md#post-086) each passed 55/55 including the regression on both targets. Main `25ab95a4` matched the candidate tree and both parents.

<a id="err-173"></a>

## ERR-173

- 2026-12-24 06:38:15 UTC · [087](../STATUS.md#pr-087) · [Register](../ERRORS.md#err-173) · `2be85a7a` · [Windows Server 2022 / WebView2](https://github.com/zemeng5208/winstrata/actions/runs/51527977135/job/159247199832).
- Run the isolated `module-view.mjs` four-reader scenario as soon as the first result appears. Line 250 reported `undefined !== 200` with a null group. The only null return occurs when the next action is unavailable, before submitting that group. The page renders results before finishing the host refresh and re-enabling the button. The first failure did not capture the button text. [Ubuntu on the same version](https://github.com/zemeng5208/winstrata/actions/runs/51527977135/job/159247199225) passed.
- The probe skipped the normal action readiness check. Log initial button state and use the existing readiness predicate and deadline. Require a shared reading for four readers, both real PIDs, a separate sample for different targets and cleanup on navigation. Product and assertions unchanged. Retest both targets.
- The [same-product probe retest](https://github.com/zemeng5208/winstrata/actions/runs/51528471485) captured a disabled Checking… button on Windows. WebView2 and Ubuntu Chrome passed, including the prior distinct reading, one new reading for four requests, cleanup on navigation and all original desktop assertions.
- The matching regressions passed on the [087 candidate and main](../STATUS.md#post-087). Retain all attempts and client acceptance.

<a id="err-174"></a>

## ERR-174

- 2026-12-24 11:51:06 UTC · [087 main](https://github.com/zemeng5208/winstrata/pull/97) `8b15ab5c` · [088](../STATUS.md#pr-088) · [Register](../ERRORS.md#err-174) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11).
- On GitHub Windows Server 2022 run `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`. Attach, resize, hide to tray, restore, select exit, join the window thread and check its random profile directory.
- [Host 2 first launch](https://github.com/zemeng5208/winstrata/actions/runs/51578761582/job/159415265957) and [host 1 third launch](https://github.com/zemeng5208/winstrata/actions/runs/51578761582/job/159415265976) failed at `official_gui.rs:1130` with `WebView2 temporary profile retained (Uncategorized)`. Both logged WebView2 processes after failure. Those logs do not identify the handle owner. Preserve both failures alongside successful launches.
- Temporary browser data can survive normal exit. Recheck [ERR-085](#err-085) and [ERR-099](#err-099). Cleanup starts after COM teardown without confirming browser exit. The exact OS codes of the two failures are unknown. Capture raw errors in isolation and verify exit ordering, delayed release, replacement safety and real windows under the original deadline. Block subsequent merges through candidate and main verification.
- [Isolated diagnosis](https://github.com/zemeng5208/winstrata/actions/runs/51580176409) preserved the original order for six launches on each of three hosts. All 18 controller closes succeeded. All 18 cleanups encountered contention. The trace logged code 32 on 78 attempts and 145 once. The slowest successful cleanup took about 2,372 ms including traversal. Controller close alone does not establish that the browser released its folder. Early deletion can race cache writes. The exact blocking handles and release times of the original failures remain unknown.
- Follow [Microsoft profile guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf). Obtain a synchronization-only browser handle from the live WebView and wait on that instance. Retain identity checks and bounded retries if access is unavailable. Process wait and retries share the original 2,275 ms. On timeout retain the files still in use. Test deadlines and exit assertions are unchanged.
- The [First repair](https://github.com/zemeng5208/winstrata/actions/runs/51580799534/job/159422072496) waited on the bound process after STA teardown. Of 36 launches, 35 passed. Host 1 launch 5 returned 258 at 12:03:52 UTC after about 2,281 ms. The browser had not exited and the original assertion failed. Keep dispatching STA messages outside the main loop while waiting on the same handle within the original budget.
- The second version completed attachment, tray restore, exit and cleanup in 35 of 36 launches. One launch hit [ERR-147](#err-147) before cleanup. Retain the failure.
- After the [Original job retest](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345), 36/36 passed. [Four additional hosts](https://github.com/zemeng5208/winstrata/actions/runs/51582242569) each ran 24 launches. All 96 passed attachment, authenticated loading, resize, tray restore, exit and cleanup. The browser wait had median 282 ms, p95 385 ms and max 437 ms. [Final verification](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) at `2533bc12` added only a test marker and passed 36/36. Confirm preservation while busy, dispatch during wait, cleanup on release, 900 ms delayed unlock and replacement refusal. Keep original assertions on the candidate and main. Forced termination, restricted access or a persistent lock can still leave the current profile. Never scan old directories.
- 2026-12-25 UTC · [088 candidate and main](../STATUS.md#post-088) · Across both rounds 36 real exits confirmed browser release and directory cleanup within the original deadlines. Retain abnormal exit and persistent lock limits.

<a id="err-175"></a>

## ERR-175

- 2026-12-24 12:05:53 UTC · [087](../STATUS.md#pr-087) main `8b15ab5c` · [088](../STATUS.md#pr-088) · [Register](../ERRORS.md#err-175). GitHub Ubuntu 24.04, `pulse-lock-linux (telemetry)`.
- The [Original log](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159415000206) shows `apt-get download fonts-noto-cjk` preparing Chinese text. The 61.2 MB package took 13 min 37 s at a reported 75.0 kB/s. The 14-minute job ended after building the UI and before the live lock scenario. The reason for the mirror slowdown is unknown. This attempt provided no telemetry privacy evidence.
- Preserve the original logs, fonts, assertions and deadline. Rerun the single job on the same commit. Check font preparation in follow-up jobs. Keep the cancellation in the report.
- The [unchanged rerun](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159424757232) passed on the same commit and deadline. The same package downloaded in about one second. Automatic lock with manual refresh and independent recovery with saving off passed.

<a id="err-178"></a>

## ERR-178

- 2026-12-24 12:30:48 UTC · [088](../STATUS.md#pr-088) · [Register](../ERRORS.md#err-178) · [First Windows failure](https://github.com/zemeng5208/winstrata/actions/runs/51585126806/job/159436540517) · Windows Server 2022.
- For [ERR-176](core.md#err-176), add phase timings on two hosts each for `8b15ab5c` and `987f0a71`. The [Four-host comparison](https://github.com/zemeng5208/winstrata/actions/runs/51585126806) passed the first four-reader graph request. The new second iteration returned null on line 284 of the isolated script before sending a request.
- The existing graph changes the button to “Check again and compare”. The diagnostic looked for “Check dependencies”. Correct only the repeated action selector. Check advancing sequence, four deliveries, paging, individual releases and replay denial. The original candidate script did not perform this additional loop. Preserve the initial failures.
- [Repeated four-host check](https://github.com/zemeng5208/winstrata/actions/runs/51585805578) covered two hosts each for main and the candidate. The first and six subsequent graph checks per host passed. All 28 groups verified four readers, advancing process sequences, paging, release and replay denial. Use the button matching the current result state.

<a id="err-180"></a>

## ERR-180

- 2026-12-24 12:39:24 UTC · [Register](../ERRORS.md#err-180) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Rerun of the original job](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159440900112) · Windows Server 2022 · `987f0a71`.
- The [ERR-176](core.md#err-176) rerun returned 5 readers instead of 4 in the preceding list case at lines 255 and 266 of the isolated script. It never reached the first four-reader graph. The initial list and the next group were separated only by a 15 ms timer. That cannot establish that the host has sealed the first group. Five matching requests may legally join while pending.
- Require completion of the previous single list. Use a separate authorized graph while the four readers register. Also check the cold four-reader graph first. Keep the four-reader, ordering, paging, release and replay assertions and original deadlines. Retest both platforms and the merge candidate.
- [Corrected script](https://github.com/zemeng5208/winstrata/actions/runs/51587410695) and [After the SCM fix](https://github.com/zemeng5208/winstrata/actions/runs/51587935871) each passed on three Windows hosts and one Ubuntu host. Every job checked a cold four-reader graph, a separate single request, then a four-reader list and a four-reader graph. All eight verified order, complete pages, release and replay denial. Changes limited to the isolated script.
- 2026-12-25 UTC · [088 candidate and main](../STATUS.md#post-088) · Both targets passed a cold four-reader graph, a separate list, then four-reader lists and graphs. Checked paging, release and replay denial.

<a id="err-181"></a>

## ERR-181

- 2026-12-25 13:21:04 UTC · [Register](../ERRORS.md#err-181) · 090 · `pr/090-shared-resource-view` · `e3cf6b59` · [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51791176870/job/160112660840).
- After building the locked workspace, run desktop `plugin_activation` case `resource_preview_is_read_only_and_bound_to_three_providers`. Line 1382 unwrapped a missing PID before the preview call. The Health and Budget preview unit tests passed.
- The fixture only saved the selection in Core and skipped desktop `opt-in` activation. Start from an empty selection, enable three providers with the existing `choose` helper and assert running state before reading each PID. Preserve authorization, report count and identity assertions.
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/51791176870/job/160112661171) reproduced the same failure at 13:23:18 UTC. On [cf7ccb56](https://github.com/zemeng5208/winstrata/actions/runs/51791774962) all 264 Windows and 249 Ubuntu cases passed including three-instance binding, no report writes, cached reading counts and budget decision isolation. Hosted Windows Server 2022 and Ubuntu 24.04. Candidate and main rechecks remain.

<a id="err-182"></a>

## ERR-182

- 2026-12-25 13:35:35 UTC · [Register](../ERRORS.md#err-182) · 090 · `pr/090-shared-resource-view` · `9204dfbe` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51793100774/job/160118803133).
- Build the workspace and run desktop `plugin_activation` case `pending_resource_previews_share_only_during_continuous_authorization`. Line 1382 rejected encryption after the first stored record, before exercising shared delivery.
- `Fixture::select` had already built the baseline. Reused the archive test setup order. Select location, plugins and scope, enable encryption, then build the baseline. Preserved the encryption guard, 16-request bound, cross-workspace, pause, resume, revocation and lock assertions.
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51793100774/job/160118803694) reproduced the failure at 13:38:19 UTC. On [9114d0d2](https://github.com/zemeng5208/winstrata/actions/runs/51793510167) 265 Windows and 250 Ubuntu tests passed. Verified capacity, cancellation, shared delivery, late readers, another host, pause and resume for each provider, scope change, deselection, lock and release. Candidate and main rechecks remain.

<a id="err-184"></a>

## ERR-184

- 2026-12-25 15:23:39 UTC through 2026-12-26 02:53:47 UTC · [Register](../ERRORS.md#err-184) · [091](../STATUS.md#pr-091) · `pr/091-shared-disk-view` · [#101](https://github.com/zemeng5208/winstrata/pull/101) · Hosted Ubuntu 24.04 (Chrome 158) and Windows Server 2022 (WebView2 131).
- Run isolated Suite `i` (`module-view.mjs` on `/disks` and `/storage`; `module-privacy.mjs` for `disk` and `pulse`) against `b2ff5679` ([run 51806421743](https://github.com/zemeng5208/winstrata/actions/runs/51806421743)), `be3acca5` ([run 51884283476](https://github.com/zemeng5208/winstrata/actions/runs/51884283476)) and `d73a7ddb` ([run 51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380)).
- Evidence: (1) `module-view-linux (disks)` overflowed 4 px at 480 px (`area=458`, `content=462`) because `@media (max-width: 1060px)` in `shell.css` used `1fr` instead of `minmax(0, 1fr)`, and overflowed 5 px at 1024 px (`area=754`, `content=759`) on long Linux mount names (`/snap/snapd/28332`) in `disks-page.tsx` volume cards lacking `min-w-0 break-all`; (2) `module-view-* (storage)` and `module-privacy-* (disk)` emitted Recharts `console.warn` (`width/height should be greater than 0`) from `<ResponsiveContainer height="100%">` in `storage-page.tsx`, `disks-page.tsx` and `data-viz.tsx`; (3) clicking the cross-link from `/disks` to `/storage` triggered four `disk-query` requests because `<MotionEntrance key={pathname}>` in `shell.tsx` remounted the outgoing `DisksPage` during route transition before `<Outlet />` swapped; (4) `module-privacy.mjs` with `net_seed.rs` 8 s auto-lock and fixed `wait(2350)` raced Windows kill-recovery timing.
- Fix: change `@media` single-column tracks in `shell.css` to `minmax(0, 1fr)`; give `ResponsiveContainer` explicit pixel heights + `minWidth={1}` in `storage-page.tsx`, `disks-page.tsx` and `data-viz.tsx`; key `<MotionEntrance>` by `resolvedPathname` in `shell.tsx`, abort `DisksPage::loadAll` on unmount, and add `min-w-0 break-all` to `disks-page.tsx` volume card titles; adjust isolated `net_seed.rs` auto-lock to 12 s and wait on DOM exit guidance in `module-privacy.mjs` without relaxing any layout, zero-command, zero-write or zero-console-warning assertions.
- Retest: `d73a7ddb` passed `WinStrata CI` ([run 51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)) and 7/8 desktop/privacy Suite `i` jobs in [run 51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380); final `disks-page.tsx` long-mount fix awaits rebuilt `dist` and full 89-job candidate verification.
- 2026-12-26 UTC · [091 candidate and merged main](../STATUS.md#post-091) each passed 89/89. Rebuilt assets passed Disk and Storage checks on both targets, including narrow layouts, three themes, both languages, lock and individual exits.

<a id="err-187"></a>

## ERR-187

- [Register](../ERRORS.md#err-187) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:09:53 UTC · `511896f2` · [GitHub Windows and Linux](https://github.com/zemeng5208/winstrata/actions/runs/51894693683).
- Use the Activity links in the four page and six privacy jobs. All ten stopped at the route assertion. The Security heading was visible but `location.pathname` remained `/` because entry.tsx uses `createMemoryHistory`.
- Keep the same clicks, deadlines and functional assertions. Check the rendered destination heading in each language. Retest pending.
- All four GUI and six privacy and recovery jobs on development revision `85c44571` passed in [51895147044](https://github.com/zemeng5208/winstrata/actions/runs/51895147044).
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The in-memory router check passed against the actual destination headings.

<a id="err-190"></a>

## ERR-190

- [Register](../ERRORS.md#err-190) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:26:20 UTC · `a6dfec0e` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107376).
- Disable dashboard refresh, unlock, select Services, Startup and Security, start Live and check Services and Startup in Security. The page displayed a read failure and no sample identifiers. All three providers reported running. The job stopped before the idle lock assertion. Relationship to [ERR-189](core.md#err-189) unknown. Trace the original operation and verify lock, exit and reconnect in the real GUI.
- 2026-12-26 · [Second candidate retest](../STATUS.md#review-092) · Auto-lock, separate exits of all three providers and recovery passed. The individual cause on the failing runner remains unknown.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102. The Windows Security first read passed both retests. The cause of the individual failure is unknown.

<a id="err-195"></a>

## ERR-195

- [Register](../ERRORS.md#err-195) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 07:31:19 UTC · `34e3710b` / `efc3b0aa` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51915204930/job/160509378759) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51915204930/job/160509378995).
- Use an encrypted workspace with loopback selected and dashboard auto-refresh off. Open the live Network page, wait for a flow count and pause from the host. Both systems reported a stopped Net provider without a PID. The page did not disable its actions. The initial assertion stopped before checking the count after pause.
- Network missed host access polling. Its local result and selection also outlived the plugin instance. Reuse the Activity state check and bind the whole view to user, workspace, scope, vault, run state and Net instance. Discard the previous results on invalidation, without polling collection commands. Recheck pause, resume, lock and stop using the original settings.
- 2026-12-26 07:39:10 UTC · [51916446640](https://github.com/zemeng5208/winstrata/actions/runs/51916446640) passed 2/2 (`module-privacy-linux (net)` `160513348735` and `module-privacy-windows (net)` `160513348802`). Both targets verified bit-for-bit identical SHA-256 across all eight rebuilt `packages/ui/dist/*` files (`shell.js` `8df286ab6de03994...`, `stamp.json` `22afbe965cb69fa3...`), confirmed auto-lock cleared the live Net snapshot without extra sampling and confirmed Net pause, resume and stop cleared the active indication with dashboard auto-refresh off. Full PR #102 candidate and main verification pending.
- 2026-12-26 UTC · [Candidate and main](../STATUS.md#post-092) each passed 102/102, including pause, resume, stop and auto-lock in Network on both platforms.

<a id="err-196"></a>

## ERR-196

- Error ID: ERR-196 · [Register](../ERRORS.md#err-196) · Plan 093 (`pr/093-gui-write-storm-and-all-plugins`, base `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`).
- Discovery time: 2026-12-26 (`session_092` live Windows 11 profiling).
- Environment: Local Windows 11 Home Build 26200, i7-13650HX (20 logical cores), 15.6 GB RAM, WD PC SN560 1 TB, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` (run `51931341454`), `156.27 s` / 150 samples @ 1 Hz.
- Reproduction method: Run the shipped Release desktop GUI with live WebView2 polling on Windows 11 and sample process/physical-disk writes plus temporary profile cache file churn over ~156 s.
- Evidence: `msedgewebview2.exe` (6 instances) wrote `650.449 MB` logical (`151,263` ops, `99.3%` of total `654.887 MB`), `101.172 s` CPU (`73.9%`), peak `630.95 MB` group RSS / `750.47 MB` Private, with `481.22 MB` concurrent C-drive writes (`502.746 MB` whole-machine). Top churned files: `EBWebView\Default\Cache\Cache_Data\data_3` (`4.2 MB`, 28/28 scans, `117.7 MB` gross), `DawnGraphiteCache\cache.db-wal` (`20.6 MB` gross, 9 updates), `data_1`/`data_0` (28/28 scans), and `BrowserMetrics-spare.pma` (`1.31 MB`).
- Root cause: `apps/desktop/src/bridge.rs:2444-2472` (`write_page`/`write_header`) omitted `Cache-Control: no-store` / `Pragma: no-cache`; `apps/desktop/src/host.rs:780` passed `options = null_mut()` to `CreateCoreWebView2EnvironmentWithOptions`, leaving disk HTTP/media/GPU-shader caches and component updates enabled per temporary profile.
- Impact: Severe C-drive write amplification (~481 MB physical writes in ~2.6 min), high CPU consumption, and excessive WebView2 memory footprint.
- Fix plan: In PR 093, add `Cache-Control: no-store, no-cache, max-age=0` + `Pragma: no-cache` in `apps/desktop/src/bridge.rs` and implement Windows-only COM `ICoreWebView2EnvironmentOptions` in `apps/desktop/src/host.rs` passing `--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache --disable-background-networking --disable-component-update`.
- Retest result: [2026-12-26 14:49 UTC](https://github.com/zemeng5208/winstrata/actions/runs/51962987063) failed modification-time checks. InPrivate avoids the disk-backed HTTP cache on each poll. [093 development checks](../STATUS.md#pr-093) passed. [093 candidate and main](../STATUS.md#post-093) both passed.
- Current state: Client verification remains under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-199"></a>

## ERR-199

- Error ID: ERR-199 · [Register](../ERRORS.md#err-199) · Plan 093 (`pr/093-gui-write-storm-and-all-plugins`, base `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`).
- Discovery time: 2026-12-26 (`session_092` live Windows 11 inspection).
- Environment: Local Windows 11 Home Build 26200, i7-13650HX (20 logical cores), 15.6 GB RAM, WD PC SN560 1 TB, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` (run `51931341454`).
- Reproduction method: Open the official GUI Plugins view and attempt to select/enable and hot-reload all completed non-rescue official plugins.
- Evidence: Only 13 of 25 official plugins were wired in `apps/desktop/src/bridge.rs` (`MONITORS`) and `core/src/plugins/mod.rs` (`monitor_candidate`), permanently locking out 11 completed non-rescue plugins (`trace`, `registry`, `env`, `tag`, `storage`, `trust`, `update`, `snapshot`, `rules`, `timeline`, `mcp`). Of the 13 wired, 6 needed extra scope setup, leaving only 7 running (`pulse`, `net`, `disk`, `script`, `health`, `budget`, `filter`). No safe GUI hot-reload action existed for running plugins.
- Root cause: Static allowlists in `apps/desktop/src/bridge.rs` (`MONITORS`) and `core/src/plugins/mod.rs` (`monitor_candidate` / `set_monitor_enabled`) were not expanded as subsequent official plugins landed, and no `reload-plugin` bridge command or `PluginHost::reload` action was exposed in the GUI.
- Impact: First-time users cannot enable 11 completed official plugins through the official GUI (violating [AG-64](../../../AGENTS.md#ui-completion)) and cannot hot-reload running plugins from the GUI.
- Fix plan: In PR 093, expand `MONITORS`/`monitor_candidate`/`set_monitor_enabled` to all 24 non-rescue official plugins (including the 3 in-process collectors), add reviewed `"reload-plugin"` command + `PluginHost::reload` + GUI Reload button, while keeping `strata.rescue` strictly excluded and all existing 403 raw permission/enable blocks intact.
- Retest result: [093 development checks](../STATUS.md#pr-093) passed. [093 candidate and main](../STATUS.md#post-093) both passed.
- Current state: Client verification remains under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-200"></a>

## ERR-200

- Error ID: ERR-200 · [Register](../ERRORS.md#err-200) · Plan 093 (`pr/093-gui-write-storm-and-all-plugins`, base `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`).
- Discovery time: 2026-12-26 (`session_092` live Windows 11 audit).
- Environment: Local Windows 11 Home Build 26200, Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` (run `51931341454`), plus repository benchmark/GUI test suites.
- Reproduction method: Compare the benchmark coverage documented in [UPGRADE.md §1](../../zh-CN/roadmap/UPGRADE.md) (Plan 067) and `official_gui.rs` assertions against the live WebView2 disk-write and plugin-selection behavior observed in `session_092`.
- Evidence: Plan 067's benchmark (`all_live.rs`) ran headless without WebView2, leaving the `650.449 MB` WebView2 write storm ([ERR-196](#err-196)) undetected across plans 068–092. `official_gui.rs` lacked assertions for `Cache-Control: no-store`, WebView2 cache write ceilings, `history.jsonl` non-creation ([ERR-197](core.md#err-197)), desktop read ceilings ([ERR-198](core.md#err-198)), and all-24-plugin GUI activation/hot-reload ([ERR-199](#err-199)).
- Root cause: Headless-only benchmarking and missing automated assertions for HTTP cache headers, real disk I/O ceilings, and full non-rescue official plugin reachability in GUI tests.
- Impact: Severe real-user disk writes, CPU/memory overhead, and inaccessible official plugins escaped automated CI and benchmark gates until manual Windows 11 profiling.
- Fix plan: In PR 093, add automated assertions to `official_gui.rs` and update [ACCEPTANCE.md](../../roadmap/ACCEPTANCE.md) to require full-GUI (live WebView2 + polling), C:/D: write/read ceilings, and all-24-selectable-plugin verification on release/benchmark candidates. Queue a separate standalone AG-60 standards PR after PR 093 to codify these mandatory rules in `AG-18`/`AG-37` (`docs/standards/TESTING.md` is not modified inside PR 093).
- Retest result: [093 development checks](../STATUS.md#pr-093) passed. [093 candidate and main](../STATUS.md#post-093) both passed.
- Current state: Client verification remains under [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-202"></a>

## ERR-202

- [Register](../ERRORS.md#err-202) · 093 · 2026-12-26 13:52:23 UTC · [51956906373](https://github.com/zemeng5208/winstrata/actions/runs/51956906373) · GitHub Actions
- The Linux desktop pause test counted removed history.jsonl records. Reopen Hybrid and compare real committed points across pause, resume and stop. Verify both obsolete files stay absent.
- [Development retest](https://github.com/zemeng5208/winstrata/actions/runs/51960403533) passed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-203"></a>

## ERR-203

- [Register](../ERRORS.md#err-203) · 093 · 2026-12-26 13:53:30 UTC · [51956906373](https://github.com/zemeng5208/winstrata/actions/runs/51956906373) · GitHub Actions
- Windows returned 0x80070057 during environment creation. Supply valid browser version and language strings via COM. The separate cache and window timing checks follow below.
- [Development retest](https://github.com/zemeng5208/winstrata/actions/runs/51960403533) passed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-204"></a>

## ERR-204

- [Register](../ERRORS.md#err-204) · 093 · 2026-12-26 14:03:47 UTC · [51957977139](https://github.com/zemeng5208/winstrata/actions/runs/51957977139) · GitHub Actions
- The parallel Windows tests missed attachment. The original instance is unknown. Run 51959357991 observed zero new profiles after reading a ready snapshot. Require a dedicated profile, current handle and attachment within the original ten seconds. Keep the 512 KiB ceiling and detect file changes separately.
- [Window retest](https://github.com/zemeng5208/winstrata/actions/runs/51965928457) recorded 0 B. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-205"></a>

## ERR-205

- [Register](../ERRORS.md#err-205) · 093 · 2026-12-26 15:13:12 UTC · [51966295868](https://github.com/zemeng5208/winstrata/actions/runs/51966295868) · GitHub Actions
- The GUI probe searched ordinary tiles for Rescue, then missed the shared switch inside its shadow root in 51966597145. Inspect the independent switch in either shared implementation. Require it off, no Rescue tile, a 403 response to reload and unchanged permissions.
- [Development retest](https://github.com/zemeng5208/winstrata/actions/runs/51966914528) passed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-206"></a>

## ERR-206

- [Register](../ERRORS.md#err-206) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · 2026-12-26 15:33:15 UTC · [51968578892](https://github.com/zemeng5208/winstrata/actions/runs/51968578892) · GitHub Actions
- On Ubuntu the onboarding test saw a 49,850 millic sysfs.hwmon value from an earlier frame. Its numeric-value assertion only recognized measured rows. The 075 [live contract](../../architecture/PULSE.md) allows two cached temperatures. Check the exact IDs, source, unit, integer value and earlier observation time. For other rows retain the measured-only assertion and reject observation times. Leave history, exports and the 10 s deadline unchanged. The failed job also blocked the aggregate workspace check.
- Candidate `175a0a97` failed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-207"></a>

## ERR-207

- [Register](../ERRORS.md#err-207) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · 2026-12-26 15:35:43 UTC · [51968834571](https://github.com/zemeng5208/winstrata/actions/runs/51968834571) · GitHub Actions
- On Windows and Linux with a directory selected and no process scope, open Process, Apps or Dependency. Generic Settings text replaced the required action. The normal UI paths stopped before enabling monitoring ([more cases](https://github.com/zemeng5208/winstrata/actions/runs/51968940046)). Reuse the bilingual process switch label for this link and the monitoring scope label for other prerequisites. Keep the missing scope list, existing route, grants and the original UI checks.
- Candidate `175a0a97` failed. [093 candidate and main](../STATUS.md#post-093) both passed.

<a id="err-209"></a>

## ERR-209

- [Register](../ERRORS.md#err-209) · 094 · 2026-12-27 03:19:38 UTC · [52049663334](https://github.com/zemeng5208/winstrata/actions/runs/52049663334)
- On GitHub Windows Server 2022 the isolated meter observed 19 requests for 73,851 B when the fixture overwrote a 4,096 B file 18 times with 69,755 B. [Request flags](https://github.com/zemeng5208/winstrata/actions/runs/52049864494) alone could not distinguish retries. [Operation ends](https://github.com/zemeng5208/winstrata/actions/runs/52050315770) showed a 4,096 B request completed zero bytes with [STATUS_FLT_DISALLOW_FAST_IO](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-erref/596a1078-e883-4972-9bbc-49e60bebca55). Summing requests would overstate file traffic.
- Pair each request with its completion, report unsuccessful attempts separately and check for lost events. [Calibration](https://github.com/zemeng5208/winstrata/actions/runs/52050504639) matched 18 completed writes and 69,755 B on both sessions, no lost or unmatched events. This checks the meter only. Application attribution is separate.

<a id="err-210"></a>

## ERR-210

- [Register](../ERRORS.md#err-210) · 094 · 2026-12-27 03:28:30 UTC · [52050699260](https://github.com/zemeng5208/winstrata/actions/runs/52050699260)
- The independent validation branch generated an invalid workflow at 9cafe597. A replacement string interpreted the PowerShell regular expression terminator and quotation mark as a JavaScript substitution, duplicating later steps. GitHub rejected the file before allocating a runner. No application measurement was recorded.
- Insert the step through a callback. [52051063478](https://github.com/zemeng5208/winstrata/actions/runs/52051063478) started on Windows Server 2022, checked out the harness and passed the original file calibration. No changes to the project workflows.

<a id="err-211"></a>

## ERR-211

- [Register](../ERRORS.md#err-211) · 094 · 2026-12-27 03:37:26 UTC · [52051063478](https://github.com/zemeng5208/winstrata/actions/runs/52051063478)
- On GitHub Windows Server 2022, the 45 s GUI measurement used two Kernel-File sessions with different executable name filters. Each session reported the same 5,650 requests and 73 identical groups by interval, PID and category. The [second run](https://github.com/zemeng5208/winstrata/actions/runs/52051201372) also repeated its groups. Those filters did not separate this provider on these runners. Summing the two sessions would count the same file writes twice. The control passed in each session separately.
- One session now groups completed writes by fixture directory. [Calibration](https://github.com/zemeng5208/winstrata/actions/runs/52052132165) and two live 25-plugin runs passed ([52052203153](https://github.com/zemeng5208/winstrata/actions/runs/52052203153) / [52052208480](https://github.com/zemeng5208/winstrata/actions/runs/52052208480)). Each 120 s observation produced one stream with 18 control writes, 69,755 B, no losses, malformed events or unmatched requests. Unknown paths remain separate. No production changes.

<a id="err-212"></a>

## ERR-212

- [Register](../ERRORS.md#err-212) · 094 · 2026-12-27 03:44:08 UTC · [52051955411](https://github.com/zemeng5208/winstrata/actions/runs/52051955411/job/160944860300)
- On GitHub Windows Server 2022, run the workspace tests on #104 candidate `4f2f4a9b`. The `dependency_details_require_three_current_instances_and_one_sample` case got HTTP 400 and `unavailable` instead of a 200 activity response for three selected live instances. 24 of 25 activation cases passed. The workspace gate failed. The product tree equals 093 main. The HTTP code does not distinguish a failed sample, the two-second reader wait or the three-second activity budget. Root cause not yet established.
- The [unchanged Windows job](https://github.com/zemeng5208/winstrata/actions/runs/52051955411/job/160946912462) passed. [Main and candidate](https://github.com/zemeng5208/winstrata/actions/runs/52052657954) both passed three 25-case activation suites and five isolated repeats each. [Four instrumented suites](https://github.com/zemeng5208/winstrata/actions/runs/52053515266) passed on the same product sources with diagnostic output confined to the test branch. Eight paired responses took 249–548 ms. No test, timeout or runtime change in #104. The original failure did not recur. Its cause remains unknown. Keep watching both reader and activity deadlines during subsequent full runs.

<a id="err-213"></a>

## ERR-213

- [Register](../ERRORS.md#err-213) · 094 · 2026-12-27 03:50:43 UTC · [52052110463](https://github.com/zemeng5208/winstrata/actions/runs/52052110463/job/160945358611)
- On the GitHub Windows Server 2022 shared-release runner for #104, the checkout step exited 128 with `Could not resolve host: github.com`. The test binary did not start. The runner could not resolve the repository host. The upstream DNS cause is unknown.
- The [unchanged retry](https://github.com/zemeng5208/winstrata/actions/runs/52052110463/job/161052419128) checked the parents and tree of `4f2f4a9b` and passed all five 60 s phases with 25 plugins. It verified 1,586 actual memory points and reopened settings. No code or deadline changed.

<a id="err-214"></a>

## ERR-214

- [Register](../ERRORS.md#err-214) · 095 · 2026-12-27 03:56 UTC · [52053594020](https://github.com/zemeng5208/winstrata/actions/runs/52053594020)
- On 093 and 094, stop monitoring and open Overview without volume readings. The capture and log bars in `bento-widgets.tsx` showed fixed 12% and 18% values. `shell.tsx` showed zero loss in Chinese while live without a loss counter. The numbers could mislead the operator. The exact discovery minute is unknown. The timestamp above is the first recorded change.
- Use the observed bytes and armed threshold, leave unavailable bars empty and remove the unsupported loss claim. [Windows and Linux](https://github.com/zemeng5208/winstrata/actions/runs/52089907075) passed 72 layout combinations, real navigation and stopped-state comparisons with the backend. Client acceptance remains under OI-068.

<a id="err-215"></a>

## ERR-215

- [Register](../ERRORS.md#err-215) · 094 / #104 · 2026-12-27 09:23:03 UTC · [52087500828](https://github.com/zemeng5208/winstrata/actions/runs/52087500828)
- The external Ubuntu audit on candidate `8d9120ad` checked both languages for the literal SSD. The English rule requires appropriate device evidence for device wear and uses no acronym. The diagnostic stopped before policy tests.
- Check each approved sentence in its own language. The [same candidate](https://github.com/zemeng5208/winstrata/actions/runs/52087660190) passed both languages, 142 added links, 18 error records, 95 roadmap entries and nine policy tests. Repository content and thresholds were unchanged.

<a id="err-216"></a>

## ERR-216

- [Register](../ERRORS.md#err-216) · U07-A · 2026-12-27 09:40:52 UTC · [52089244870](https://github.com/zemeng5208/winstrata/actions/runs/52089244870)
- The Windows trial reopened the GUI during release. A new browser started while the prior one was still exiting. The old profile timed out, the retirement code counted failure as a successful release and the six-second cleanup assertion failed before measurement. The exact cause of the slow process exit remains unknown. This lifecycle is absent from 095.
- The [trial fix](https://github.com/zemeng5208/winstrata/actions/runs/52089859026) serializes reattachment after retirement, reports failure separately and retains at most one owned retry for shutdown. Seven fast reopen tests passed without changing the budget. Keep the issue open for paired workloads and the U07-A candidate and main.

<a id="err-217"></a>

## ERR-217

- [Register](../ERRORS.md#err-217) · 095 · 2026-12-27 09:42:56 UTC · [52089623058](https://github.com/zemeng5208/winstrata/actions/runs/52089623058)
- On GitHub Windows and Ubuntu the storage heading was visible, but the trial expected the browser pathname to equal `/storage`. The official shell uses memory history and the pathname remained `/`. This stopped the theme and width sweep.
- After the same click, verify the exact localized heading and rendered target content. Both [hosted jobs](https://github.com/zemeng5208/winstrata/actions/runs/52089907075) reached Storage and Telemetry, checked both fallback bars and completed all language, theme and width cases. The product and time limits did not change.

<a id="err-218"></a>

## ERR-218

- [Register](../ERRORS.md#err-218) · 095 · 2026-12-27 10:31:55 UTC · [52087868109](https://github.com/zemeng5208/winstrata/actions/runs/52087868109)
- GitHub Windows Server 2022, 25 plugins, active production WebView2, build `a950855dc8`. The 3,370–3,385 s interval reached 19,657,338 logical bytes. The original limit is 5,242,880. Other gates passed, including cleanup. This invalidates the long run for acceptance. The source of the repeated reads is under investigation.
- Open. Attribute reads by file class and time, remove redundant work without skipping measurements, then repeat the hour and check the candidate and main at the same limit.
- [Read attribution](https://github.com/zemeng5208/winstrata/actions/runs/52121092254) reproduced the full journal replay at 22,495,456 B. Validate the appended journal span under the existing checks, falling back to full recovery when required. [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/52122688167) and [main](https://github.com/zemeng5208/winstrata/actions/runs/52194771276) passed an hour with all 25 plugins. Maximum 15 s reads were 261,175 and 260,467 B against the original 5,242,880 B limit.

<a id="err-221"></a>

## ERR-221

- [Register](../ERRORS.md#err-221) · PR #105 · 095 · 2026-12-27 14:42:41 UTC · [52122731454](https://github.com/zemeng5208/winstrata/actions/runs/52122731454)
- GitHub Windows Server 2022, candidate 47f1057b, job 161171135800. Enable Services, Startup and Security, start live, then request both sources from Security with auto-lock active. The measured view reported no fresh reading despite three running providers. No sample was substituted. The initial cause is unconfirmed.
- Preserve the original paired deadline. [Timing probes](https://github.com/zemeng5208/winstrata/actions/runs/52125014497) passed on three hosted machines. The first Startup scan took 1.944–2.301 s and the first paired Startup request 39–225 ms. Check the exact candidate and main, including automatic clearing after lock.
- The unchanged 095 candidate passed on retry. [Main c03f73e3](https://github.com/zemeng5208/winstrata/actions/runs/52194811744), 2026-12-28 00:37:08 UTC, job 161402671117 returned `unavailable` (400 instead of 200) on the first valid `shared-persistence` request after the invalid-input matrix at `module-view.mjs:396`. Re-opened for 096. The individual sampler waits at most 2 s inside the 3 s view limit. Repeat both paths and time the first full task enumeration before closure.
- The same main job passed unchanged on retry (161410841228). [Three Windows runs](https://github.com/zemeng5208/winstrata/actions/runs/52197363039) passed with first Startup scans of 2.051–2.625 s. [Per-provider trace](https://github.com/zemeng5208/winstrata/actions/runs/52198043619), 2026-12-28 00:55:31 UTC, job 161413103283 reproduced the first authenticated open failure. **Services** timed out after 2,010,489 µs before the request reached Startup. Successful first Services scans on the other two machines took 1.388 and 1.765 s. This narrows the reproduced failure without assigning an unmeasured cause to the earlier failures.
- [Stage trace](https://github.com/zemeng5208/winstrata/actions/runs/52198632786) on 2026-12-28 at 00:59:44 UTC, job 161415002079, also caught the Startup wait at 2.013 s after Services succeeded. On three hosts, most of the first Services scan was driver enumeration (1.34–2.08 s). Each configuration pass took tens of milliseconds. Preserve both provider limits, the 3 s group limit and the full first measurement.
- [Six temporary workers and earlier startup](https://github.com/zemeng5208/winstrata/actions/runs/52199192578) passed on four hosts. [Earlier startup alone](https://github.com/zemeng5208/winstrata/actions/runs/52199775355) also passed on four hosts. Keep four existing workers and begin both authorized sources before their consumers. The latter first pair waited 832–1,423 ms for Services and 591–730 ms for Startup. Keep the original 2 s and 3 s limits. No old sample is reused. Hardware variability remains subject to full regression.

<a id="err-222"></a>

## ERR-222

- [Register](../ERRORS.md#err-222) · 095 · 2026-12-27 15:05 UTC · [52126751218](https://github.com/zemeng5208/winstrata/actions/runs/52126751218)
- Hosted Windows probe A, preflight only. With write-through enabled, 18 direct calls totaling 69,755 B to a 4,096 B range produced another 18 paging writes (73,728 B). Mixing them failed the original 18-call assertion. Matching disk completions by the open instance alone attributed 0 B in the control, so this result cannot establish device attribution.
- Open. Retain the original control, add an independent 16,384 B write-through file and correlate file keys. Verify exact control bytes, trace losses, closure and unknowns before interpreting the separate diagnostic. No product or test limit change.
- [One-hour retest](https://github.com/zemeng5208/winstrata/actions/runs/52195072568) passed the 69,755 B direct-write and 16,384 B disk controls with zero ETW loss. Virtual-disk completions were 405.282304 MB to measurement precision, including 1.288192 MB unmapped. See [the separate accounting](../STATUS.md#pr-096).

<a id="err-225"></a>

## ERR-225

- [Register](../ERRORS.md#err-225) · 095 · 2026-12-27 15:24 UTC · [52127682372](https://github.com/zemeng5208/winstrata/actions/runs/52127682372)
- GitHub Windows 2022, disk probe B, one workspace entry could not be counted during 601 directory samples. The counter did not retain the exception type. The initial and final sizes reconcile but the per-second deletion estimate for this run is incomplete.
- Do not use its directory sample stream as complete evidence. Keep the independent ETW record with both exact controls and no lost events. Report file churn from the separate zero-error run 52125629106 and recheck both counters on the next pilot.
- [Repeat with file events and directory checks](https://github.com/zemeng5208/winstrata/actions/runs/52196304994) passed both control files. The 661 samples had no directory errors. Removals measured by directory polling remain a lower bound because transient files may disappear between polls.

<a id="err-226"></a>

## ERR-226

- [Register](../ERRORS.md#err-226) · 096 · 2026-12-27 15:26 UTC · [52129660727](https://github.com/zemeng5208/winstrata/actions/runs/52129660727)
- GitHub Windows WebView2 and Ubuntu Chrome, English black acrylic at 834 px. Open Network from the sidebar after starting the selected monitors. The 564 px main column expanded to 655 and 708 px. Discovery status extended past the right boundary. The original action row used shrink-0 despite its wrapping layout.
- Allow the existing button group to shrink and wrap within the shared header. Retest both languages, three themes and six widths, including save, refresh and actual totals. Keep the original overflow assertion.
- [Real navigation](https://github.com/zemeng5208/winstrata/actions/runs/52194900308) passed 72 combinations on Windows WebView2 and Ubuntu Chrome, including the original 834 px width. The save and refresh actions and observed count were checked in both languages.

<a id="err-227"></a>

## ERR-227

- [Register](../ERRORS.md#err-227) · 096 · 2026-12-28 00:23 UTC · [52194327967](https://github.com/zemeng5208/winstrata/actions/runs/52194327967)
- With the action group fixed, the shared structured view still reported a 306 px JSON panel requiring 326 px in Chrome and 321 px in WebView2 at a 390 px window. Both layout checks failed at the original tolerance.
- Use the shared preformatted view, allow wrapping without changing payload text, then verify the expanded JSON parses and the full layout remains within bounds in both languages and all themes. Retest pending.
- [Expanded raw view](https://github.com/zemeng5208/winstrata/actions/runs/52194900308) passed at 390 px in all 12 platform, language and theme combinations. The original text remained parseable and fit the shared panel.

<a id="err-228"></a>

## ERR-228

- [Register](../ERRORS.md#err-228) · 096 · 2026-12-28 00:36 UTC · [52194021488](https://github.com/zemeng5208/winstrata/actions/runs/52194021488)
- Windows Server 2022. After 660 s of live polling with all 25 plugins, the first full-window tail test joined the window thread and requested net-stats-status with the old PID. host.rs calls stop_session when WM_CLOSE selects exit. The bridge correctly returned 403. The measurement did not reach the disk comparison.
- Read the expected in-memory value immediately before posting WM_CLOSE. Assert access is denied after close, then compare exact pre-close counts with the private file and verify the joined marker and all original gates. Leave authorization, clock and timeout checks intact. Retest pending.
- [Corrected measurement order](https://github.com/zemeng5208/winstrata/actions/runs/52196304994) passed all original gates and the additional checks. The closing count matched 332/332 and the stale PID returned 403.

<a id="err-232"></a>

## ERR-232

- [Register](../ERRORS.md#err-232) · 096 · #106 · 2026-12-28 05:39 UTC · [52233186495](https://github.com/zemeng5208/winstrata/actions/runs/52233186495)
- On candidate 3908c254, GitHub Linux job 161525455151 and [bilingual and governance verification](https://github.com/zemeng5208/winstrata/actions/runs/52233335744/job/161525938899) both failed at merge-policy.test.mjs:41. The English and Chinese roadmaps and the expected sequence contain 000 through 096. The exact count remained 96 instead of 97.
- Update only the fixed cardinality to 97, as in 095. Keep the exact sequence, duplicate rejection, real merge checks and policy code unchanged. Repeat the full suite on a new candidate and on main.

<a id="err-233"></a>

## ERR-233

- [Register](../ERRORS.md#err-233) · 096 · #106 · 2026-12-28 06:01 UTC · [52234115024](https://github.com/zemeng5208/winstrata/actions/runs/52234115024)
- [Job 161528384668](https://github.com/zemeng5208/winstrata/actions/runs/52234115024/job/161528384668) · On GitHub Windows Server 2022, the 300 s Release measurement of candidate `e1e21863` passed all 13 GUI and resource checks. The ETW file meter exited with code 5. Of 23,421 write requests, 21,252 completed, 2,165 took a fallback after the fast path declined, 2 otherwise failed and 2 had no matching completion. Event loss, buffer loss, malformed events and overflow were all zero. Both calibration writes matched 18 calls and 69,755 bytes per test. The affected files and reason for the missing completions are unknown.
- Exclude this entire attempt from projections. Keep zero unmatched requests as the gate. Rerun only the failed job on the same commit and retain the first log. [Repeat 161535170612](https://github.com/zemeng5208/winstrata/actions/runs/52234115024/job/161535170612) passed the same 13 gates and strict pairing. Retain this limit on the next candidate and main.
- 2026-12-29 09:16:20 UTC · 097 · PR #107 (`5b75801` / merge tree `82a940f4`) · [52478990493 attempt 1 / job 162348601990](https://github.com/zemeng5208/winstrata/actions/runs/52478990493/job/162348601990) (`codex/u04-096-gui-long` @ `7746c8c0`, `3,600.016 s` / `3,601` samples): all 13/13 product gates passed (`passed: true`, `failures: []`, graceful exit clean), and Debug `official_gui` passed `27/27` plus 24-plugin reload `1/1`. The ETW file meter exited with code `5` (`WS_EVENTS opens=5,561,022 writes=39,782 lost=0 buffers=0 malformed=0 requested=350,369,858 completed_ops=39,270 fast_io_declined=507 other_unsuccessful=3 unpaired=2 overflow=0 rc=0 consumer=0`), leaving `WS_DISKIO` missing (unknown). Exclude this entire attempt from 24-hour projections; first failure log retained and same-commit `--failed` rerun triggered.
- [097 repeat](https://github.com/zemeng5208/winstrata/actions/runs/52478990493/job/162385619957) passed the same gates with 39,672 completions, 658 fast-I/O refusals and three other failures from 40,333 requests. No missing pairs, lost events or overflows. Its file meter measures direct writes only. The separate [660 s run](https://github.com/zemeng5208/winstrata/actions/runs/52479006321) adds disk completion counters.

<a id="err-234"></a>

## ERR-234

- [Register](../ERRORS.md#err-234) · 096 · #106 · 2026-12-28 06:02 UTC · [52233547840](https://github.com/zemeng5208/winstrata/actions/runs/52233547840)
- [Job 161526596332](https://github.com/zemeng5208/winstrata/actions/runs/52233547840/job/161526596332) · The original `3908c254` candidate ran 26 activation tests in parallel on Windows Server 2022. The first `deliver_persistence` in `cross_consumer_persistence_and_dependency_share_one_sample` returned `unavailable` at plugin_activation.rs line 2772. The dependent reader could not verify its two sequences. The first log does not identify which provider failed. This test starts providers directly, outside the desktop activation ordering in ERR-221.
- Keep the failure. Capture separate provider timings on fresh hosts with the same concurrency, 2 s per provider and 3 s for the group. Recheck both delivery orders, GUI navigation, revocation and shutdown. [Original job rerun](https://github.com/zemeng5208/winstrata/actions/runs/52233547840/job/161664407606) passed 26/26. [Three fresh runners](https://github.com/zemeng5208/winstrata/actions/runs/52236778854) and [three with a separate Process pilot](https://github.com/zemeng5208/winstrata/actions/runs/52236825017) waited 96–188 ms for Services and 1,072–1,659 ms for Startup. No specific cause isolated. Keep observing on the merge candidate and main.

<a id="err-235"></a>

## ERR-235

- [Register](../ERRORS.md#err-235) · 096 · #106 · 2026-12-28 06:11 UTC · [52234226913](https://github.com/zemeng5208/winstrata/actions/runs/52234226913)
- [Job 161528739193](https://github.com/zemeng5208/winstrata/actions/runs/52234226913/job/161528739193) · On Windows Server 2022, candidate `e1e21863` matched an active flow count, then logged an empty string before Pause. [The unchanged check](https://github.com/zemeng5208/winstrata/actions/runs/52276553448) saw 35 flows on Windows and 44 on Ubuntu. [A trace](https://github.com/zemeng5208/winstrata/actions/runs/52276796968/job/161666939415) showed 34 flows disappearing after 135 ms. [Both browsers](https://github.com/zemeng5208/winstrata/actions/runs/52277410173) sent two net-query commands per visit with unchanged host, scope, protection and plugin instance. The Windows wrapper was replaced between the counts of 35 and 37. Linux sent the requests 44 ms apart. A request can reach the sampler before cancellation, inflating counters and writes. The original trace cannot establish how many historical counters were affected.
- ERR-184 protected the outgoing route. Using the later resolved URL to key MotionEntrance could still replace the new page after Outlet had already switched. Use the active route match for both the entrance and home wrapper. Keep pending navigation, plugin identity checks and clearing on pause, lock or revocation. Verify one observation per visit and unchanged counters across refresh and save.
- [Control](https://github.com/zemeng5208/winstrata/actions/runs/52277651976) sent 24 requests on 12 visits. [Corrected tracing](https://github.com/zemeng5208/winstrata/actions/runs/52277743169) confirmed a single mount on each platform. [The counter test](https://github.com/zemeng5208/winstrata/actions/runs/52278149865) observed exactly one net.observe and a unit increase on all 12 visits. Reading status, the failed save and its retry never increased the count. Check the same conditions on the exact candidate and on main.

<a id="err-236"></a>

## ERR-236

- [Register](../ERRORS.md#err-236) · 097 · GUI pilot · 2026-12-28 10:30 UTC · [52275964010](https://github.com/zemeng5208/winstrata/actions/runs/52275964010)
- [Job 161664196157](https://github.com/zemeng5208/winstrata/actions/runs/52275964010/job/161664196157) · The 25-plugin GUI pilot on Windows Server 2022 stopped at official_gui.rs line 1029 before performance measurement. The controller request returned at 10:30:37.805 UTC. The window thread was alive at the failure at 10:30:46.969. Its controller callback arrived at 10:30:46.984. Another live window in the suite attached and released. The delay before the callback has no identified cause. Page animation runs after controller creation.
- Keep the first failure and exclude the attempt from comparisons. Repeat the original job without changing the deadline and check cold starts, hide, reopen, exit and cleanup. [Same job](https://github.com/zemeng5208/winstrata/actions/runs/52275964010/job/161666736203) passed all 27 GUI tests and 13 performance checks. Repeat cold start and exit checks with the integrated build.
- [096 main](https://github.com/zemeng5208/winstrata/actions/runs/52428817294/job/162182895004) · 2026-12-29 01:56 UTC. The first controller request returned success at 01:55:58.471, then the same assertion failed with a live window thread and no callback by 01:56:08.019. A second controller attached. Exclude this run. Repeat all 27 tests at the same deadline and compare cold and warm starts with process timings. Further merges await verification.
- The [unchanged job](https://github.com/zemeng5208/winstrata/actions/runs/52428817294/job/162184328859) observed attachment after 5.543 s, releases after 412 and 217 ms, 27 tests passed and 25-plugin polling completed. [Four other Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/52429349468) attached on all 24 attempts. First opens took 5.089–6.902 s. The next 20 took 252–555 ms. This did not reproduce the startup failure. Its cause remains unknown. The same run reproduced a separate shutdown failure in [ERR-237](#err-237).
- 2026-12-29 · PR #107 exact candidate `fe160186` · [52440161563 Host 1 Iter 1](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220978948): the cold-start attach waited `12.32 s` (exceeding `10 s` at `official_gui.rs:1029`; environment requested at `03:22:16.467`, controller request returned `0x0` at `03:22:17.296`, test panicked at `03:22:27.149`, late callback arrived at `03:22:28.787`). Because the panicked test thread had no `Drop` guard, its leaked zombie `msedgewebview2` process tree contaminated the next test in the same process (`official_gui.rs:1781`). Keep the `10 s` assertion intact; a test-thread RAII `Drop` guard was added to prevent cross-test contamination. The initial attach delay cause remains unknown.
- 2026-12-29 · `19e4ebf6` · [Hour trial, initial job](https://github.com/zemeng5208/winstrata/actions/runs/52473872530/job/162331775601). The 10 s check failed at 07:36:27.195 UTC. The callback arrived 185 ms later. The guard then drained the browser in 703 ms and the next test passed. [Independent cold launch](https://github.com/zemeng5208/winstrata/actions/runs/52474536475/job/162333956697) missed the same deadline and exposed [ERR-246](#err-246). No prewarming, timeout adjustment or credit for failed attempts.
- 2026-12-29 12:44 UTC · [Main 6ebe8078](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162494213311) missed the first 10 s attachment at official_gui.rs line 1030. The guard released the browser in 1.661 s. The next live GUI case passed. A separate interrupted shutdown on the same VM is tracked in [ERR-237](#err-237). Retain the original deadlines.
- [Repeat on unchanged main](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162506165900) passed. Four hosts including that rerun took 4.329–6.854 s to attach cold. [Four additional hosts](https://github.com/zemeng5208/winstrata/actions/runs/52526903015) attached in 4.989–5.796 s. Keep the initial miss, ten-second gate and client checks in [OI-068](../OPEN_ITEMS.md#oi-068).

<a id="err-237"></a>

## ERR-237

- [Register](../ERRORS.md#err-237) · 096 · #106 · 2026-12-28 10:49 UTC · [52278979054](https://github.com/zemeng5208/winstrata/actions/runs/52278979054)
- [Job 161674216452](https://github.com/zemeng5208/winstrata/actions/runs/52278979054/job/161674216452) · Windows Server 2022 on candidate `ec42c0e9` ran the WebView2 polling check in official_gui.rs. Cache growth was zero and host reads were 5,024 B. The first window exited in 382 ms. The second browser handle was still unsignaled after 2.280 s. The owned temporary directory was retained. The exit assertion at line 1840 failed before full profiling. This is a further instance of [ERR-174](#err-174). The log does not identify what held up the browser.
- Exclude that run, repeat the identical job and exercise both native window tests repeatedly with the same deadlines. Preserve ownership checks. Never delete a live or unrelated profile. [Three Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/52279705490) performed 18 native tray cycles and 18 live polling cycles. All 36 released the browser and cleaned their own profile. Median 401 ms, P95 1,466 ms, maximum 1,689 ms. [Unchanged repeat](https://github.com/zemeng5208/winstrata/actions/runs/52278979054/job/161676267993) released the browsers in 416 and 230 ms and passed all 13 gates and event pairing. Initial delay unexplained.
- 2026-12-29 02:12 UTC · [096 main diagnostic](https://github.com/zemeng5208/winstrata/actions/runs/52429349468/job/162184685198) reached the original timeout in round 1 live polling and round 2 tray exit. The 250 ms process timeline still observed WebView2 at 02:12:38.142 and 02:12:45.515 respectively. The first group disappeared by 02:12:38.392, the second by 02:12:45.766. No unrelated or active profile was deleted. Across four machines 46 of 48 exits cleaned their profiles. The other two fail acceptance. Compare releasing the controller before stopping the desktop session with the original sequence. Preserve the time budget and profile identity checks.
- 2026-12-29 02:28 UTC · [Earlier controller close](https://github.com/zemeng5208/winstrata/actions/runs/52432956572/job/162196826577) before the session drain and parent destruction reduced the median successful exit to 246 ms. Four hosts released 63 of 64 browsers. In round 7 the tray test saw the process still running after 2.286 s. It kept the directory and failed. The stalled process was still visible at 02:28:35.346. Recheck explicit visibility shutdown before Close without changing deadlines.
- Hiding the controller before closing it passed [96](https://github.com/zemeng5208/winstrata/actions/runs/52433782995) and [128](https://github.com/zemeng5208/winstrata/actions/runs/52434471844) subsequent exits, with no release error or retained session profile. [Measurements](../STATUS.md#pr-097) exclude simulated handles. Preserve the failed observations and require the same checks on the candidate and main.
- 2026-12-29 · PR #107 exact candidate `fe160186` · [52440161563](https://github.com/zemeng5208/winstrata/actions/runs/52440161563) (4 Windows hosts × 16 rounds; Hosts 2 and 4 passed 16/16; all 4 hosts passed `temporary_profile_*` 3/3) reproduced two exits exceeding `2.275 s`: [Host 1 Iter 2](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220978948) (`browser released=false after 2.2716911s`, `msedgewebview2` PID `6012` exited ~`4.6 s` total) and [Host 3 Iter 13](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220979051) (`browser released=false after 2.2829464s`, PID `3600` exited ~`6.2 s` total). Both retained their owned profiles and failed `official_gui.rs:1135`.
- 2026-12-29 · Isolated 8-host 256-exit diagnostic [52442542138](https://github.com/zemeng5208/winstrata/actions/runs/52442542138) (Attempt 1 + Attempt 2 on `codex/pr097-err237-diag` `bf40cc26`, 8/8 PASS, `temporary_profile_*` 3/3 and probe self-check passed) observed `0/256 > 2.275 s`, `min=187 ms`, `p50=316 ms`, `p90=556 ms`, `p95=667 ms`, `p99=1,602 ms`, `max=2,037 ms`. H2 (stale `bridge` TCP workers) is ruled out (`bridge_workers=0` throughout 255/256 exits, including all four `1.60–2.04 s` tails), and STA message-pump starvation is ruled out (`msg_count=1..3`, `dispatched_count=0` in 251/256). The four `1.60–2.04 s` tails (`2,037 ms`, `1,912 ms`, `1,602 ms`, `1,597 ms`) reproduced the same two-phase `WV_TIMES` fingerprint (all 5 processes idle at 0 ms CPU for `>1 s`, child processes exiting together, main process exiting `0.1–1.23 s` later) and finished without `CoUninitialize()` or `drop(bridge)`, strongly supporting Edge/WebView2 two-phase shutdown tail (H3). Because `0/256` crossed `2.275 s`, H1 was not directly falsified past `2.275 s`.
- 2026-12-29 · Owner AG-24 approval ([OWNER_CONFIRMATIONS.md](../OWNER_CONFIRMATIONS.md#section-4)): split the verified browser `PROCESS_SYNCHRONIZE` handle exit wait in `apps/desktop/src/host.rs` to a strictly bounded `10 s` cap while retaining `PROFILE_RETRIES_MS` (`2.275 s`) for directory deletion retries, `file_identity` ownership verification, and fail-closed retention with zero force-killing. Pending new candidate CI and 4-host retest before closure.
- 2026-12-29 · [Four Windows hosts at `0b0730cf`](https://github.com/zemeng5208/winstrata/actions/runs/52447649720). All 128 exits passed. Median 271.066 ms, p95 663.493 ms, maximum 1,388.807 ms. The separate pre-attachment path remains under [ERR-246](#err-246).
- 2026-12-29 12:47:54 UTC · [Main 6ebe8078](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162494213311) completed 16 rounds. Closing during attachment at 0 and 55 ms took 2,129 and 4,175 ms. At 120 ms the verified browser did not exit within the 10 s bound. The host kept the owned directory. Five processes remained at 12:47:54.237, two at 12:47:55.254. No original OS-cause evidence. Preserve the limit, identity and refusal to remove live data. Retest on new machines and investigate the late exit.
- [Repeat including the affected job](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162506165900) and [four independent hosts](https://github.com/zemeng5208/winstrata/actions/runs/52526903015) passed 128 regular and 12 pre-attach closes per group. Longest pre-attach close took 1,377 and 1,913 ms respectively. No change to the 10 s verified-process budget, directory ownership checks or retention of live profiles. The initial browser delay remains unexplained.

<a id="err-239"></a>

## ERR-239

- [Register](../ERRORS.md#err-239) · 096 · #106 · 2026-12-28 11:08 UTC · [52279095956](https://github.com/zemeng5208/winstrata/actions/runs/52279095956)
- [Job 161674608765](https://github.com/zemeng5208/winstrata/actions/runs/52279095956/job/161674608765) · The Ubuntu Chrome 158.0.8127.88 test on ec42c0e9 started the desktop fixture and saved the seed. None of 60 probes at the original 500 ms cadence returned the local test page before the assertion at u01-gui.mjs line 29. The desktop was still running. Chrome output was suppressed in that harness. No product action had been performed. The cause remains unknown.
- [An unchanged rerun](https://github.com/zemeng5208/winstrata/actions/runs/52279095956/job/161685733068) passed the whole workflow. [Three new Ubuntu machines](https://github.com/zemeng5208/winstrata/actions/runs/52282536751) found the page in 10, 7 and 12 probes, completed the market flow and preserved the other monitors. Keep the first failure and repeat on main.

<a id="err-240"></a>

## ERR-240

- [Register](../ERRORS.md#err-240) · 098 · U05 · 2026-12-28 11:09 UTC · [52281997142](https://github.com/zemeng5208/winstrata/actions/runs/52281997142)
- [Job 161684299647](https://github.com/zemeng5208/winstrata/actions/runs/52281997142/job/161684299647) · During the isolated c3003c44 pilot, the existing live_network_can_join_five_monitors_after_saving_scope test failed at plugin_activation.rs line 1151 on Ubuntu and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52281997142/job/161684300022). The new plain history boundary stopped the collector before every scope edit. Adding a network interface then changed Pulse PID 4007 to 4111 and 1140 to 4560 respectively, losing continuity for an otherwise authorized source.
- Drain the old queue before changing authorization, resume the same permitted instance, and stop before revocation if draining fails. Keep the original identity assertion, add a check of the persisted tail and recheck both platforms. [Integrated retest](https://github.com/zemeng5208/winstrata/actions/runs/52282899721) passed 75 Windows and 81 Linux cases including the workspace build, original PID assertion and visibility of the prior scope's tail.

<a id="err-241"></a>

## ERR-241

- [Register](../ERRORS.md#err-241) · 096 · #106 · 2026-12-28 11:09 UTC · [52278938969](https://github.com/zemeng5208/winstrata/actions/runs/52278938969)
- [Job 161674082694](https://github.com/zemeng5208/winstrata/actions/runs/52278938969/job/161674082694) · The Windows Server 2022 Release run on ec42c0e9 stopped after 988 s. At measure_fullgui.py line 538, the process snapshot no longer contained all 22 expected external PIDs. The Rust-side timestamp assertion was secondary. The original trace cannot identify a process or distinguish an exit from an incomplete process list. No valid one-hour estimate can be derived from it.
- Keep this run excluded. Repeat with unchanged gates. In a separate trace retain read-only process handles to the 22 fixture processes, log the plugin identity and exit status on failure, and independently check the final process set. Require the original 3,601 observations, polling and cleanup. [Same job](https://github.com/zemeng5208/winstrata/actions/runs/52278938969/job/161686148720) and [independent trace](https://github.com/zemeng5208/winstrata/actions/runs/52282706013) passed 3,600 s, 3,601 observations and cleanup each. All 22 distinct processes were active in the independent final check. Initial failure unexplained. Keep the original test.

<a id="err-242"></a>

## ERR-242

- [Register](../ERRORS.md#err-242) · 098 · U05 · 2026-12-28 11:15 UTC · [52283106099](https://github.com/zemeng5208/winstrata/actions/runs/52283106099)
- [Job 161687938651](https://github.com/zemeng5208/winstrata/actions/runs/52283106099/job/161687938651) · During injected metadata failure on Linux and [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52283106099/job/161687938987), u01-gui.mjs line 393 found zero matches for the oldest record on the latest 50-row page. New measurements moved the boundary after the retry.
- The [unchanged product](https://github.com/zemeng5208/winstrata/actions/runs/52284009390) reproduced the moving boundary in all 12 runs. Query the same inclusive nanosecond bounds before and after recovery. All 50 timestamp and value pairs were identical each time. Additional exact-time reads found both endpoints exactly once. Record this as a test error. No missing or repeated measurement in this case.

<a id="err-243"></a>

## ERR-243

- [Register](../ERRORS.md#err-243) · 097 · controller lifetime · 2026-12-29 02:21 UTC · [52432054500](https://github.com/zemeng5208/winstrata/actions/runs/52432054500)
- [Job 162193786655](https://github.com/zemeng5208/winstrata/actions/runs/52432054500/job/162193786655) · In Windows Server 2022 round 7, the polling window ran first and released its browser. The next thread reported attachment after 3.2 microseconds at 02:21:58.391, before an environment was requested at 02:21:58.404. No new profile existed, failing official_gui.rs line 1037. The shared last-window snapshot stayed attached after destruction until reset by the next thread. This does not explain the separate slow browser exits.
- Clear the attachment flag and stale tray text when the matching native window closes. Keep the original attach deadline and profile assertions. Assert a detached snapshot immediately after joining either thread. Rerun both paths repeatedly in both languages where applicable.
- [Four Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/52432956572) each ran eight rounds. All 32 attachments had a dedicated profile. First attachment took 5.044–6.400 s and later ones 202–604 ms. The attachment and tray state cleared on all 64 exits. One separate browser wait failed under [ERR-237](#err-237), so the combined result is incomplete.
- The same [224 exits](../STATUS.md#pr-097) also passed the detached snapshot, new profile and original 10 s attachment assertions.

<a id="err-244"></a>

## ERR-244

- [Register](../ERRORS.md#err-244) · 096 · #106 · 2026-12-29 02:24 UTC · [52428850616](https://github.com/zemeng5208/winstrata/actions/runs/52428850616)
- [Job 162183005930](https://github.com/zemeng5208/winstrata/actions/runs/52428850616/job/162183005930) · The Ubuntu 24.04 runner on 84555c12 reported a 61.2 MB fonts-noto-cjk download at 02:11:04. The job was canceled at 02:24:51 with apt-get, mirror and HTTP workers still present. There was no font installation or build result. Network cause unknown. The product was not exercised.
- Keep the canceled job excluded. Repeat using the original timeout, exact tree and full Chinese glyph and privacy checks. Other operating system results cannot substitute.
- [Unchanged service rerun](https://github.com/zemeng5208/winstrata/actions/runs/52428850616/job/162196953492) passed the font and privacy checks. The [pending history GUI](https://github.com/zemeng5208/winstrata/actions/runs/52431349417/job/162191358982) job on fec42b2f was also canceled at 02:27:42 UTC with the same package in transit from the Azure Ubuntu mirror since 02:13:48. Exclude that attempt and repeat the same job.
- [The pending-view repeat](https://github.com/zemeng5208/winstrata/actions/runs/52431349417/job/162198824042) passed font setup and all 36 Linux language, theme and width combinations. For subsequent isolated diagnostics verify the exact Ubuntu package against the runner's signed apt index on HTTPS mirrors within the original job budget.

<a id="err-246"></a>

## ERR-246

- [Register](../ERRORS.md#err-246) · 097 · #107 · 2026-12-29 07:45 UTC · [52474536475](https://github.com/zemeng5208/winstrata/actions/runs/52474536475)
- [Job 162333956697](https://github.com/zemeng5208/winstrata/actions/runs/52474536475/job/162333956697) · Windows Server 2022, merge `19e4ebf6`. Start the unchanged native GUI suite on a fresh VM. The first window missed the 10 s attach assertion (ERR-236). The guard closed it during controller creation. The callback returned `0x80004004` at 07:45:08.014 and cleanup reported sharing error 32 at 07:45:10.370. The next live polling test passed. The failed job still counts as a failure.
- The parent window was destroyed before a controller could return a browser handle. The remaining directory retries could not prove shutdown. Test hiding the closing parent, receiving and closing a late controller without navigation, and waiting for the verified process within one 10 s budget. Keep the original 2,275 ms identity-checked directory retries and retain on uncertainty. Open pending cold launches, interrupted starts, ordinary exits and main verification. The source of the startup delay is unknown.
- On [two unmodified hosts](https://github.com/zemeng5208/winstrata/actions/runs/52476922622), requesting close 55 ms after directory creation left a profile on both. [Original startup order](https://github.com/zemeng5208/winstrata/actions/runs/52476389548) and [earlier environment creation](https://github.com/zemeng5208/winstrata/actions/runs/52476870894) each ran on eight fresh Windows Server 2022 VMs. Both passed 48 ordinary exits and 64 timed closes. In each group 58 close requests preceded attachment and six followed it. The six cold attachments per group had medians of 4.862 and 5.416 s. The comparison does not establish a benefit from creating the environment earlier. The original order stays.
- The retained implementation adds a unit case for a pending callback. A separate Windows test shares the cleanup guard, requests close at 0, 55 and 120 ms and checks the profile set each time. Pending merge-candidate and main verification.
- [Permanent regression on two Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/52477785528) passed as the first window test and after the unchanged 27-case GUI run. Each host passed all four temporary-profile unit tests. The final test also emits the measured timing for each close request.

<a id="err-248"></a>

## ERR-248

- [Register](../ERRORS.md#err-248) · 098 · U05 · 2026-12-29 08:21 UTC · [52480170396](https://github.com/zemeng5208/winstrata/actions/runs/52480170396)
- [Job 162352493949](https://github.com/zemeng5208/winstrata/actions/runs/52480170396/job/162352493949) · Windows Server 2022 WebView2, 098 pilot. Open the interval card through Settings, select one minute without applying it and refresh. The pressed button returned to five minutes while the configured and active values both stayed at 300 s. The status handler discarded the draft unconditionally. The same handler runs when visibility returns.
- Keep the selection in this page and bind it to the revision. Discard it on successful apply or an explicit change. Require a fresh selection if another session changes the revision. Verify refresh, manual save and application in both languages and three themes. Recheck real tray restore with 099. [Both systems](https://github.com/zemeng5208/winstrata/actions/runs/52481260901) passed 72 layouts, 24 checks that the choice survived a refresh or a manual save and 12 explicit applications. Keep native tray restoration for 099.

<a id="err-249"></a>

## ERR-249

- [Register](../ERRORS.md#err-249) · 099 · U07 · 2026-12-29 07:42 UTC · [52436321868](https://github.com/zemeng5208/winstrata/actions/runs/52436321868)
- [Job 162208184684](https://github.com/zemeng5208/winstrata/actions/runs/52436321868/job/162208184684) · Static review of the Windows trial `52d7b20c`. Restore while the original controller is still pending. The window became visible before its generation changed. A late callback could claim the restored window while the old directory was being retired. The linked original job tested an already attached page.
- Invalidate the old request before changing visibility. Check the current parent, generation and exact profile before navigation and transfer. Keep pending profiles intact and wait for release before opening another instance. Verify during creation, while hidden and on rapid reopen. [Hosted trial](https://github.com/zemeng5208/winstrata/actions/runs/52483128891) passed on Windows and Linux. Retain candidate and main verification for 099.

<a id="err-250"></a>

## ERR-250

- [Register](../ERRORS.md#err-250) · 099 · U07 · 2026-12-29 07:43 UTC · [52436321868](https://github.com/zemeng5208/winstrata/actions/runs/52436321868)
- [Job 162208183926](https://github.com/zemeng5208/winstrata/actions/runs/52436321868/job/162208183926) · Ubuntu 24.04 pilot `52d7b20c` reported a read-only setting but the authenticated command still wrote a valid delay. The old bridge test expected success on both platforms.
- Retain strict argument checks, reject writes where tray release is unavailable, and verify the stored settings and runtime delay are unchanged. Keep full Windows coverage and legacy preference loading. [Hosted trial](https://github.com/zemeng5208/winstrata/actions/runs/52483128891) passed on Windows and Linux. Retain candidate and main verification for 099.

<a id="err-253"></a>

## ERR-253

- [Register](../ERRORS.md#err-253) · 101 · U05 · 2026-12-29 12:45 UTC · [52522182158](https://github.com/zemeng5208/winstrata/actions/runs/52522182158)
- [Job 162494125306](https://github.com/zemeng5208/winstrata/actions/runs/52522182158/job/162494125306) · Ubuntu 24.04, 7216de04. The empty-workspace and lock workflow saw ConnectionReset at archive_gui.rs line 65. Static and end-to-end archive cases passed. The initial log lacks a step marker.
- Trace oversized and unauthorized requests separately. Confirm complete error responses while keeping the 16 KiB body limit, deadlines and all authorization checks.
- The [Ubuntu trace](https://github.com/zemeng5208/winstrata/actions/runs/52524958922/job/162503582808) reproduced a reset after a 17,486-byte POST. [Policy preview](https://github.com/zemeng5208/winstrata/actions/runs/52526250735) hit the same reset on both targets. The shared bridge sends 413 and closes its write side first, then drains at most 64 KiB already queued without blocking. The 16 KiB limit is unchanged. [Both policy targets](https://github.com/zemeng5208/winstrata/actions/runs/52526935582) passed eight socket checks per target and the real POST. [Archive Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921329) passed.
- [Both archive targets](https://github.com/zemeng5208/winstrata/actions/runs/52527833741) passed the authenticated oversize case and complete 413 body checks, then exercised subsequent valid commands and lock transitions.
- Plan 098 commit `c38af7c` (same product diff as remote `e8057450`) integrates this fix; [dual-target preflight `52529813403`](https://github.com/zemeng5208/winstrata/actions/runs/52529813403) (`6701eb12`) and [shared-read timing `52530995143`](https://github.com/zemeng5208/winstrata/actions/runs/52530995143) (`c19a4a02`) passed. PR 098 candidate CI and post-merge `main` retest remain pending.

<a id="err-254"></a>

## ERR-254

- [Register](../ERRORS.md#err-254) · 098 · 099 · 2026-12-29 12:49 UTC · [52523004714](https://github.com/zemeng5208/winstrata/actions/runs/52523004714)
- [Job 162496914987](https://github.com/zemeng5208/winstrata/actions/runs/52523004714/job/162496914987) · Ubuntu 24.04, Chrome, 981f0841, English black acrylic. Open Settings at 1,024 px after enabling the applicable test plugins. The location field measured 293 px for 311 px of content.
- Reuse the shared Textarea with soft wrapping for one path. Reject hard line breaks and explain the correction. Recheck both languages and three themes through 390 px including long paths.
- [098](https://github.com/zemeng5208/winstrata/actions/runs/52525984982) and [099](https://github.com/zemeng5208/winstrata/actions/runs/52525941016) each passed 72 storage layouts on Windows WebView2 and Ubuntu Chromium. Entering a long Unicode path kept the exact value. A newline blocked submission and showed a localized explanation. The guard recovered after the original value was restored.

<a id="err-257"></a>

## ERR-257

- [Register](../ERRORS.md#err-257) · 100 · U05 · 2026-12-29 13:22 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [Job 162519085972](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085972) · Ubuntu Chromium, 954de8d9, English black acrylic. Standard verification passed. Version actions, source editors and rule results overflowed at 390–1,024 px. Six-column defaults and fixed-width inputs exceed the available space.
- Reuse the same Table rows and localize field labels in responsive grids. Keep every action, check all tabs in both languages and themes on both targets.

<a id="err-258"></a>

## ERR-258

- [Register](../ERRORS.md#err-258) · 101 · U05 · 2026-12-29 13:22 UTC · [52529567156](https://github.com/zemeng5208/winstrata/actions/runs/52529567156)
- [Job 162519226857](https://github.com/zemeng5208/winstrata/actions/runs/52529567156/job/162519226857) · Ubuntu Chromium, cf619e00, English black acrylic. From and Through at width 1,024 received 165 px for 224 px content in a four-column row. The empty application, shared file and pin queries completed.
- Let the existing grid use fewer columns at intermediate widths. Check all three pages down to 390 px and keep both date controls.

<a id="err-259"></a>

## ERR-259

- [Register](../ERRORS.md#err-259) · 100 / 101 · U05 · 2026-12-29 13:24 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [Job 162519085480](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085480) · Windows WebView2, 954de8d9 and cf619e00. Both new GUI checks observed missing selected tab 1 after programmatic focus and click. Chromium reached subsequent pages. No mouse press was dispatched in the initial script.
- Repeat via real pointer press and release on the measured tab bounds. Preserve the selected-state assertion, content checks and all layout cases.

<a id="err-260"></a>

## ERR-260

- [Register](../ERRORS.md#err-260) · 100 · U05 · 2026-12-29 13:23 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [Job 162519085972](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085972) · Source review of 954de8d9, capture-policy-page.tsx lines 376–395. usePrivateView calls clearPrivateState on hide even when the shell holds an edited page in memory. It clears draft fields without a save. The layout job did not exercise this transition.
- Protect edits in memory only, cancel private requests, invalidate results and reconfirm the unlocked workspace and revision before revealing fields. Test hide, restore and revocation without sending drafts to storage.
