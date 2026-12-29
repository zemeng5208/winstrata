# Frontend design standard

[简体中文](../zh-CN/architecture/FRONTEND.md) · [Index](../INDEX.md)

<a id="section-9"></a>

## Required upstream sources

Reuse the owner-specified upstream projects. Do not invent or rewrite existing UI components, and do not introduce an unapproved design system. The table states approved uses. It does not record completed integration. The built-in themes remain the three listed below.

| Project | Approved use |
|---|---|
| [Amicro — Micro transitions](https://github.com/Subhan-code/Amicro--Micro-transitions-) | Reuse existing components and micro-interactions. |
| [Glasswork](https://github.com/kubai087/glasswork) | Reuse its Liquid Glass-style buttons, glass materials, and frosted effects. |
| [shadcn-admin](https://github.com/satnaing/shadcn-admin) | Use its app shell and layout conventions for navigation, header, content, dashboard, tables, and settings. Minor layout adaptations for WinStrata are permitted. |
| [UI Moments](https://github.com/guanmo-ai/ui-moments) | Additional source for existing interactive components and motion: original controls and loaders, and applicable component examples only after license and version review. Site: [guanmo-ai.github.io/ui-moments](https://guanmo-ai.github.io/ui-moments/). Designation does not approve Fluent UI or Astryx as product dependencies. |

Amicro, Glasswork, and shadcn-admin publish MIT license metadata. UI Moments is a hands-on gallery of interactive UI and motion maintained by 观默 (Guanmo). Its project code is MIT. Some component examples are built on third-party libraries, so the gallery is not MIT-only. Before inclusion, verify the selected revision's license, third-party materials, and transitive licenses, and preserve copyright and notices.

The categories, counts, and credits below come from [README.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/README.md), [README.zh-CN.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/README.zh-CN.md), and [CREDITS.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/CREDITS.md) on default-branch commit `c9eece0fe425ee7dfe97d162d39d1665c3bf9368`, read on 2026-11-27. The first release has 884 live examples. Names in this document are the English README's names. The Simplified Chinese document uses the Chinese README's names where those labels differ, including English “Code Shake” and Chinese “验证码输入”.

| Category | Examples named upstream |
|---|---|
| Core controls | Ink Switch, Detent Dial, Hold to Confirm, Odometer Stepper, Leaf Tabs, Tide Progress |
| Visual interactions | Magnet Grid, Jelly Cube, Merge Drops, Ripple Pad, Bloom Toggle |
| Gestures and physics | Swipe to Confirm, Pull to Refresh, Elastic String, Domino Row, Rocker Switch, Scrub Wave, Snap Grid, Radial Menu, Step Track, Breath Orb |
| Action feedback | Copy Button, Like Burst, Paper Plane Send, Download Ring, Code Shake, Bell Toggle |
| Form inputs | Stroke Checklist, Pebble Rating, Notch Slider, Strength Meter, Chip Input, Plan Picker |
| Color controls | Hue Orbit, Pull Cord Lamp, Flip Coin |
| Original loaders | Paper Fold, Signal Return, and 16 other loaders. Parameters can be adjusted. Export HTML or JSX. |
| Component examples | 830 live examples covering drawers, forms, menus, data grids, charts, schedules, code editors, and more, built on third-party libraries |

| Work | Attribution and version | License |
|---|---|---|
| Original controls, loaders, site, and integration examples | 观默 (Guanmo) | MIT |
| Fluent UI React | Microsoft, pinned to `@fluentui/react-components@9.75.2`. The examples use system fonts. | Package and upstream licenses under `gallery/fluent-ui/vendor/` |
| Meta Astryx | Meta Platforms, Inc. Core, the Neutral theme, and the CLI are pinned to 0.7.17. Charts, Lab, and Vega retain 0.7.17-canary.g72f2d7c. | MIT |
| Geist / Geist Mono | Vercel, bundled Latin variable fonts | OFL 1.1 |

The Fluent UI and Astryx names are attribution only. UI Moments is unaffiliated with Microsoft and Meta. Inspect the real source, applicable components, reuse method, WebView2 compatibility, performance, and dependencies, then submit specific versions and an integration plan. Do not treat upstream demo pages or unverified APIs as ready-to-use components. Concrete versions, extra dependencies, and out-of-scope changes still require approval under [AG-08](../standards/DEPENDENCIES.md#ag-08) and [AG-39](../standards/DEPENDENCIES.md#ag-39). The plan 004 trials cover Amicro, Glasswork, and shadcn-admin only. UI Moments, Fluent UI, and Astryx have not received that verification. See the [platform report](PLATFORM_FEASIBILITY.md).

## Built-in themes

| Theme | Requirement |
|---|---|
| White Acrylic | Light backgrounds, rounded acrylic surfaces, and consistent controls. |
| Black Acrylic | Dark backgrounds and rounded acrylic surfaces with readable text, boundaries, and states. |
| Liquid Glass | Glasswork-style buttons with frosted panels. |

Apply all themes to the main window, dashboard, official plugin pages, settings, market, onboarding, and dialogs. Share components and theme resources, persist the selection, and switch at runtime. As confirmed by the owner on 2026-12-01 (`OI-023`), the initial default theme when no user preference has been saved yet is **White Acrylic** (`white-acrylic`), while explicit theme selection persists across restarts. As further confirmed by the owner on 2026-12-02 (Option A component slot registry across the four locked MIT sources), the built-in official GUI and its Settings Style Studio allow selecting among verified MIT slot variants (default preset: frameless Win11 chrome `1C` with native desktop backdrop `desktop`, `2C` inset collapsible rail, `3C` / `4C` / `5C` theme surfaces, `6C` hairline cards, `7C` grid telemetry table, `8A` standard controls, `fade-in` entrance, `card-hover` interaction, `ink-switch`, `dialog` confirmation, `signal-return` loader, `radiusPx: 14`, `blurPx: 18`, `opacityPct: 68`) persisted in `Preferences.ui_style`. Store one home layout independently of theme.

## Implementation and acceptance

<a id="shared-ui"></a>

**One shared implementation.** Under [AG-64](../../AGENTS.md#ui-completion), compose official pages and plugin views from the existing `packages/ui` shell, slots, controls, theme tokens and localized copy. Extend the shared component once for a reusable variant. Never fork it into a plugin or use local CSS, hard-coded visual values or a second dependency to imitate it. Approved additions belong in the shared library and [source register](../records/GUI_SOURCES.md). The third-party replacement GUI contract remains unchanged.

**Visual consistency.** Choose the closest existing page or dialog as a reference. Follow the shell and layout rules in `packages/ui/compose`, including the sidebar, header, content grid and responsive breakpoints. Use the dashboard’s Bento grid for dashboard widgets. Match the reference’s type hierarchy, spacing, alignment, control sizes and visual density. Group related content, emphasize the primary action and keep secondary detail out of its way. Reflow at narrow widths without shrinking text or hiding essential actions.

Keep the common action visible with a working default. Put optional detail under advanced controls, guide multi-step tasks, and show progress, success, empty, unavailable and error states with recovery actions where applicable. Check the [actual user path](../roadmap/ACCEPTANCE.md#ui-completion).

Reuse existing upstream primitives for buttons, forms, dialogs, navigation, transitions, and other baseline components. Combine components, bind backend state, add business adapters and necessary theme parameters, and adapt shadcn-admin spacing, density, or layout within the source design. If a required component is missing or fails functionality, security, compatibility or performance, show evidence and seek approval for an alternative. Official plugin pages inside the official GUI use its shared themes and registration. Centralize those sources and theme resources. Avoid duplicate component libraries across official plugins. A third-party GUI may replace presentation under [AG-64](../../AGENTS.md#ag-64). It is not required to reuse these four sources.

UI Moments adds a source for existing interactive components and motion. Original controls and loaders still need revision, license, WebView2, performance, and dependency review. Component examples also need license and version review before use. This designation does not approve Fluent UI or Astryx as product dependencies.

Validate glass blur, refraction and transitions on real Windows WebView2. Bound CPU, GPU, memory and I/O and suspend offscreen animation. Verify theme switching, persistence and restore, behavior across themes, live plugin pages, resizing, readable translations, and performance. Record upstream sources and changes in the [GUI source register](../records/GUI_SOURCES.md). Approval is required before dropping a theme capability.

## Replaceable GUI

[AG-64](../../AGENTS.md#ag-64) is the rule. Plan 053 records it and does not select a stack or implement the GUI.

Official and third-party plugins may extend, modify, or replace the GUI. A plugin may change global theme, color, material, fonts, motion, and interaction; change layout, navigation, sidebar, header, and dashboard; replace shared components and another plugin's presentation; and supply a complete interface. Install, enable, disable, update, uninstall, and restore the default interface through the existing market. One complete GUI and renderer runs at a time.

The official default GUI is built in, cannot be uninstalled, and is the default and the recovery interface. The four sources, three shared themes, and shadcn-admin layout bounds above apply to that GUI and to official plugins. They do not apply as a visual system to a third-party GUI plugin. That plugin still meets the security, compatibility, and performance contracts.

The GUI stays decoupled from Core, business plugins, storage, collection services, and kernel drivers. Replacing it does not stop background monitoring, restart unrelated services, or lose data. Permission, isolation, rescue authorization, and deletion confirmation stay on the trusted host. A third-party GUI does not forge those authorizations. Authorized capabilities, data, and events come through one frontend SDK and API.

The concrete approach is researched, verified, and proposed for owner approval before implementation. [E2E-11](../roadmap/ACCEPTANCE.md#e2e-11) remains the official-default-GUI scenario. [E2E-17](../roadmap/ACCEPTANCE.md#e2e-17), [E2E-18](../roadmap/ACCEPTANCE.md#e2e-18), and [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19) are the new scenarios. They have no implementation plan ID. An empty interface, a fake plugin, a fake theme switch, or a static page is not completion.

## User flows

[059](../records/STATUS.md#pr-059) keeps edits through unchanged polls, skips hidden-page polling and refreshes on return. Unobserved capacity and plugin readings show an unavailable state. The storage editor uses measured thresholds and separates the preview from the status summary. Editing the selection invalidates confirmation. The UI shows log names and segment IDs and the trusted host revalidates the proposal. Dialog scroll locking uses external CSS under the existing content security policy. [Startup diagnostics](BUDGET.md#desktop-startup) require no enabled plugins.

Separate backend behavior and state from presentation. Use actual backends and honest status states. Provide complete Simplified Chinese and English, English fallback, plugin language resources, and runtime switching.

First launch chooses language, valid location, enabled plugins, collection scope, retention (indefinite default), start at boot (off), optional encryption, MCP, and the initial baseline. Allow skipping nonessential steps and resuming. Exclude rescue from batch enablement. Keep preset scripts and automatic snapshots off. Baseline only the selected scope and start only selected sources.

Plan 017 connected the guided flow to one Core session. Missing locations remain explicit and a reconstructed baseline retains the label `reconstructed`. The original tests used Linux loopback. The [061 client record](../records/CLIENT_061.md) tracks Windows WebView2 checks separately. Dashboard drag remains plan 042.

The single customizable dashboard supports adding, removing, dragging, resizing, arranging, settings and refresh frequency for dynamic plugin widgets. Auto-save and reset its layout. Keep background collection independent of offscreen rendering. The same market supplies plugins and scripts.

Search software, paths, registry, processes, PIDs, IP/domain/port, and combine regex, time and type filters. Show shared object profiles, relationships, timeline, source navigation and confidence. Use dedicated plugin-management views.

On window close, offer tray continuation or full exit with flushing and safe resource release. Store an optional preference and allow changing it. Monitor only while authorized and active. Support runtime switching to historical analysis, stopping capture and safely unloading unnecessary drivers, flushing pending data and recording gaps. Carry authorized historical data, snapshots, captures, app profiles and queries including MCP. Provide global and per-plugin pause and resume and live configuration of disk, path, file type, process, software, registry and interface scope. Distinguish pause, disable, failure, and loss. Report loading, empty, permission, unsupported, offline, and storage states accurately.

### [061](../records/STATUS.md#pr-061) desktop behavior

**First use.** Quick setup takes a storage directory and a folder to monitor. The Windows folder picker only fills in a path. One button submits the location and language, checks the returned workspace, selects Pulse, Health and Budget, sets the folder scope, starts live monitoring and opens Telemetry. It proceeds only at the plugin step with no previous selections. It keeps indefinite local retention and skips boot startup, encryption, MCP and baseline creation. Network and scripts remain off. The eight-step custom flow remains available for encryption before the first record, a baseline and other options. A failed step stops the sequence and refreshes the actual setup state.

**Plugin selection.** One checkbox submits `opt-in` to the trusted host. During setup it records intent. On completion the host [enables eligible selections](PLUGINS.md#desktop-monitors). A later click can retry a saved selection that has yet to take effect. The UI reads `supportedMonitors` from `/state`. Choose a non-rescue tile on Plugins, follow the scope guidance, enable it and start Live on Service. Return to plugin details and select Reload. Check the running state and new PID or in-process label. Their list applies to this desktop control. Third-party installation, authorization and general lifecycle APIs remain independent. The host checks the installed binary, built-in manifest and existing grants. Pending permissions block activation. The selector cannot grant permissions, run rescue or bypass deletion review. Routine selections have no second prompt. Destructive storage cleanup still requires confirmation of the current proposal.

[078](../records/STATUS.md#pr-078) · A Windows sharing or file lock conflict on `opt-in` returns HTTP 400 with the original `error` and `code` set to `control_busy`. Refresh the actual selection. Show the shared Alert between the switch and rescue sections and scroll it into view. Ask the user to wait for release, check the current selection and retry. Never resubmit consent or switch automatically. Keep the market tiles, allow a break after Strata and wrap filters to fit.

<a id="sampler-controls"></a>

[079](../records/STATUS.md#pr-079) · In the plugin market select Process, Services or Startup, check scope and enable it. Start Live under Service & Modes and return to the market. The details panel shows the real successful count and source state. Choose Pause this plugin, verify a steady count, then Resume this plugin and check that it advances. The PID stays fixed. Leaving the panel cancels status requests. Disable, lock, revocation and global pause follow the [host lifecycle](PLUGINS.md#sampler-controls). Reuse the market Checkbox, Button, Link, text, spacing and all three themes.

**Live state.** The host saves selections outside live mode. During live monitoring it applies a change to the affected instance, keeping unrelated instances running. A monitored root is required and Net additionally requires a selected interface. Losing scope stops the affected instance. Pause, history, stop, locking and exit release the monitoring session. An already authorized encrypted writer can finish pause and stop records while locked. History and resume still require unlocking. The bridge handles up to 16 concurrent requests with a two-second input deadline.

**Data and layout.** Pulse displays up to eight readings from memory. Overview and Telemetry reuse the thermometer, badge and table to mark the [last sensor reading](PULSE.md#sensor-cadence) in local time. Show an unavailable field before the first scan and remove old values on failure or missing support. Refresh never triggers a hardware scan. Disk displays paged volume capacities. Both refresh at the chosen interval, support manual refresh and suspend on hidden pages. Network reads one passive snapshot per running instance on entry, updates aggregate statistics and offers manual refresh. Discovery status cannot initiate a scan. Health reports and budget evaluation are manual. Changing an instance clears its old values. The [script workbench](SCRIPT.md) operates on drafts from the live session. WebView2 fills the client area. A fixed header, independently scrolling main content and sidebar, and themed dialogs use the [registered shell](../records/GUI_SOURCES.md). At widths up to 560 CSS pixels the header hides its language shortcut to keep window controls together. The language selector stays available in Settings.

[075](../records/STATUS.md#pr-075) · Overview reuses the cards, grid, thermometers, labels and scrolling main pane. Rows fit their content. VRAM and footer labels can wrap. Temperatures retain one decimal place and missing values leave the scale empty. The GPU bar reports utilization. The Linux development host uses Core to create private directories at first use only at the default state path.

<a id="saved-history"></a>

### [076](../records/STATUS.md#pr-076) · Saved history

Open Saved history from the sidebar or command menu. When the sidebar is hidden the top-left navigation button opens the same menu. Select storage and unlock first. Leave filters blank to browse, or search by text, type and source. Local time bounds include the last minute. Time limits apply to events and gaps, keeping matching objects with no events. Source matches the object or a provider within the interval. Select an object for provenance, original attributes, two levels of links and events across all providers in range. Collection gaps lists recorded gaps by time and source. Both event views open at the last page. Refresh obtains a new snapshot. Leaving the route releases it.

Reuse the [registered shell and controls](../records/GUI_SOURCES.md). Authenticated `POST /command` accepts just `command: "history-v1"` and `request`. Actions are `open`, `page`, `detail`, `events`, `gaps` and `close`. Limit text to 128 UTF-8 bytes, type and source to 256 each and page size to 1–50. Time bounds are decimal nanosecond strings. Preserve exact timestamps and sequences and return opaque page edges unchanged. Show only safe failure codes and recovery steps. Clear results on lock, scope change or expiry.

### [077](../records/STATUS.md#pr-077) · Performance history

Enter from Telemetry & Budget or Saved history. Reuse the same cards, buttons, select, time filters, pagination and unlock recovery. Choose from 21 metrics. The default is used memory. Search opens the most recent page, with 24 readings per page in increasing time order. Peak covers the visible page. Keep the clock and nine fractional digits together and retain exact raw nanoseconds and integer values. Telemetry and Overview share a [live trend](PULSE.md#live-frame) of up to 24 observed CPU samples. Repeated reads of a frame add no points. Telemetry labels refresh-based display for legacy collectors. Historical peaks use stored measurements only. Both views show the initial wait and direct users to Refresh in Telemetry if the frame remains unavailable.

`history-v1` adds `pulse` for a metric, time range and page size, and `pulse_page` for snapshot, direction and boundary. Transfer nanoseconds, values and commit numbers as decimal strings. New queries replace old snapshots. Refresh includes new commits. Keep `pulse-query` read only. The separate `pulse-archive-v1` accepts only the current `pid` and boolean `enabled`. Request [per-session encrypted saving](PULSE.md) for a selected, running official instance in an unlocked workspace. Show pending state, measurement count, commit, first unconfirmed time, recovered gaps and retry guidance when saving stops.

### [068](../records/STATUS.md#pr-068) · Settings → Self-monitoring

Open Settings and select Self-monitoring, or search for the page with Ctrl+K. Select CPU cores, summed RSS or logical write rate to rank processes. Refresh twice at least 100 ms apart and no more than 20 s apart for rates. Automatic updates follow the dashboard interval. Pause updates freezes the display without pausing plugins. Refresh retries a failed read. Unlock in Settings if prompted. Leaving or hiding the page stops polling.

The authenticated `self-usage` command accepts no arguments. It reads the host and its current descendants, without querying arbitrary PIDs or separate services. CPU seconds and logical I/O accumulate over each process lifetime. One core means one CPU second per second. RSS can count shared pages more than once. Decimal MB uses 1,000,000 bytes. Pipes contribute to logical writes. SSD media writes remain unknown. A dash marks incomplete coverage or an unavailable rate. Compression figures apply to records handled by the host.

### 080 · Running apps in scope

Open the [shared view](PLUGINS.md#shared-activity) from Activity or the Process or Apps details in Plugins. Select a program directory in Settings and enable process observation or list process names. Enable both plugins and start live monitoring. Request a sample. Check sequence, time, precision, path, file sizes and process details. Resample, clear or cancel explicitly. Reuse the existing cards, tables, badges, buttons, breadcrumbs and themes in the [source register](../records/GUI_SOURCES.md). Read the request count next to the sample sequence. Views in the same group share one actual sample. A full queue shows a retry hint.

[085 Program dependencies](DEPENDENCY.md#shared-modules) lives at `/activity/dependencies`. Reuse the Activity heading, plugin details, scope settings, prerequisite guidance, layout and status checks. Discover programs on request. Checkboxes and typed paths use the same selection. The graph supports filtering, comparison and clearing within this page. Clear on pause, lock, scope or process change.

[086](DEPENDENCY.md#dependency-readers) reuses the Activity request count in both languages for shared lists and results. Existing cancel and clear actions release the current reader. Other readers can still request the remaining pages.

[087 Security status](SECURITY_PLUGIN.md#live-security) at `/activity/security` uses plugin details, Activity navigation, the shared card and all three themes. Start with system entries, optionally choose up to four files or folders and include in-scope loaded files. Check again, filter by category, text and differences and inspect previous evidence. Reuse the request count and private view cleanup. Missing permissions, instances or scope lead to Settings, Plugins or Service.

While visible, the page refreshes only host state every second. Lock checks remain active with manual dashboard refresh. Hide, navigate, lock, pause or change scope or instances to clear results. After unlocking, follow the Service & Modes guidance if no providers are connected. If one exits, turn only that plugin off and on in Plugins.

[088](../records/STATUS.md#pr-088) retains the existing close choices. Hiding to the tray keeps the window alive. On full exit, close the controller and continue dispatching messages in the same STA. Follow [Microsoft profile guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf) for this window’s browser before releasing the STA. Clean only its newly created temporary directory after checking its identity. Preserve replacements, reparse points and files still in use. Never terminate the browser or scan old directories.

[089](DEPENDENCY.md#program-details) adds **Show sizes and PIDs** next to **List running programs** in Program dependencies. Use the existing Plugins link to enable or restart StrataApps. Reuse the Activity size display, checkbox list, filters, graph and three themes. Clear a pending request and the extra fields on loss of Apps. Keep manual selection and the independent graph available while their providers remain authorized.

[090](PLUGINS.md#resource-preview) adds **Preview resource usage** and **Clear preview** in Telemetry & Budget. Shared activation guidance links to Settings, Plugins or Service. The preview separates Pulse time from diagnostic time and labels the system and host values. Hiding the page, navigating away, locking or losing a provider clears the result. Existing Pulse, Health and Budget actions stay separate.

[091](PLUGINS.md#disk-preview) mounts one shared `<DiskReading />` preview (**Preview disk & storage** / **Clear preview**) on both `/disks` and `/storage`, with cross-links among `/disks`, `/storage` and `/telemetry`. It reuses the registered `shadcn-admin` Card, Badge and Button primitives, shared `providerStep` recovery links (Settings, onboarding, Plugins, Service), `usePrivateView`, all three themes and both languages under `style-src 'self'`. On `/storage` the preview is strictly button-triggered with zero automatic mount requests and no `enable` or `grant` literals. It displays Disk sample time, Pulse sample time, check time and shared request count separately, keeps missing OS write, SMART write, temperature and wear values honest, and aborts and clears on hide, navigation, lock (with 1 s visible state checks when automatic refresh is off), scope change, PID change or provider exit.

[092](PLUGINS.md#shared-persistence) adds an independent `<PersistenceReading />` card on `/activity/security`, extends `<DependencyReading />` on `/activity/dependencies`, and adds direct links to `/activity/security` and `/activity/dependencies` in the `/plugins` detail drawer when `strata.services` or `strata.startup` is selected. All surfaces reuse registered `shadcn-admin` Card, Badge, Button, Checkbox and Table primitives, `cardSurface`, `providerStep`, `usePrivateView`, `eventTime`, `requestCount`, all three themes, both languages and 14 widths (480–1590 px) under `style-src 'self'`, with zero `enable`/`grant` literals and zero heuristic malware wording. On `/activity/security`, users optionally select running `StrataServices` and/or `StrataStartup`, switch categories (`all`/`service`/`driver`/`startup`/`task`), toggle the objective flagged-only filter (reset to `false` on every fresh `open`), paginate 24 rows per page without resampling or renewing the idle lock, and clear or cancel explicitly (including late-response `{ sample, reader }` cleanup on hide/unmount and immediate clearing on lock, scope change or PID change). On `/activity/dependencies`, optional `StrataServices` and `StrataStartup` checkboxes start unchecked (preserving 5-key 085/086/089 queries), display service/startup sequences and associated `startup`/`task` rows when enabled, and clear only the affected optional binding if Services or Startup pauses or exits.

[ERR-195](../records/modules/desktop.md#err-195) · Network reuses Activity’s read-only host check once per second. Pause, lock and stop remain visible with dashboard refresh off. This check never polls the network collector. A change in user, workspace location, protection, scope, selection, provider identity or run state discards observations, filters, inspector selection and manual query results.

<a id="idle-dashboard"></a>

## 095 · Dashboard activity and storage thresholds

The sidebar uses existing icons for standby, live, paused and history states. Loaders indicate navigation or active setup. The UI makes no zero-loss claim without a counter. Overview retains its shared cards and finite motion. Animations pause on hidden pages. Without volume data, the two capture and log bars use actual usage divided by the armed threshold, clamped to 0–100%. An unavailable denominator leaves the bar empty. Storage and Disk still open from the card.

<a id="controller-exit"></a>

## 097 · Exit and reattachment

Continuing in the tray keeps the session alive. Confirmed exit clears the matching window's attachment flag and tray text. The next window waits for its own controller callback. Dashboard levels display the new reading directly and retain the shared themes and page motion.

The Windows thread takes the controller reference while the parent is valid. It hides and closes the view before requesting session shutdown, so browser exit can overlap the last batch. Unexpected destruction still releases any remaining reference. [Temporary profile cleanup](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf) keeps its browser process and directory identity checks. A browser timeout retains the folder. See [verification](../records/STATUS.md#pr-097).

<a id="tray-release"></a>

## 099 · Tray hide suspension, auto-release of WebView2, and authenticated reopen

**Suspend rendering immediately on hide.** When the Windows close action is set to tray (`close: "tray"`) and the window hides to the notification area, `apps/desktop/src/host.rs` immediately calls `ICoreWebView2Controller::put_IsVisible(0)` before `ShowWindow(hwnd, SW_HIDE)`, records `hidden_at`, marks the hide epoch in `TrayLifecycle`, and switches `trayRelease.webviewState` to `hidden_paused`. In `packages/ui/compose/shell.tsx`, a `visibilitychange` listener synchronizes `<html data-window-hidden="true">` (removing the attribute when visible), pauses offscreen `liquidGlass()` / `rAF` work, and suppresses `set-ui-resume` writes while hidden; `packages/ui/compose/shell.css` pauses animations/transitions and disables heavy glass filters (`backdrop-filter: none`, `filter: none` on `.ws-shell-glass`, `.ws-card-glass`, `.glass`) under `html[data-window-hidden='true']` with strict `style-src 'self'` (zero inline `style=`).

**Two-phase page-ready confirmation and conservative edit preservation.** A hidden page is eligible for WebView2 release only after `shell.tsx` verifies `!edited && canReleaseHiddenPage()` and confirms the current hide epoch through authenticated `tray-hide` and `tray-ready` commands. `canReleaseHiddenPage()` (`packages/ui/compose/api.ts`) holds the page open whenever a mutating/decision command is in flight (`pendingDecisions > 0`) or any modal, busy region or `data-tray-hold="true"` surface is active (including `OverviewPage` dashboard customization and `PulseBuffer` in `packages/ui/compose/telemetry-page.tsx` with `data-tray-hold={!!choice || changed || busy}`). User input (`input`, `change`, `compositionstart`, `paste`) or clicking `[role="switch"]`, `[role="checkbox"]`, `[role="radio"]`, `[role="combobox"]`, or `[contenteditable="true"]` sets `edited = true`, which is conservatively retained until the route (`pathname`) changes—even after saving or canceling on the same page—so in-progress edits are never discarded.

**Six-step delay, stale-callback protection, and non-blocking WebView2 release.** `Preferences` (`gui.json` v1, backward compatible via `#[serde(default)]`) stores `tray_release_secs: Option<u32>` in `{0, 60, 300, 900, 1800}` and `tray_release_immediate: bool` (mutually exclusive; exposed on the wire as six options: `'immediate'`, `60`, `300` default when unset, `900`, `1800`, and `0` keep-in-memory), supporting hot updates while hidden. When the confirmed delay elapses on a still-hidden window (and no `retry_at_exit` profile is pending), the host increments `webview_generation`, closes and releases `ICoreWebView2Controller` via single-ownership `std::mem::replace`, and moves the temporary `WebViewProfile` into `retiring_profiles` drained non-blockingly on the 200 ms STA timer using `WaitForSingleObject(..., 0)` and the PR 088 `file_identity` + non-reparse-point directory check (never terminating the browser process or scanning old directories; at most one timed-out/failed profile is held in `retry_at_exit` and handed to `exit_profiles` on `WM_DESTROY` before `CoUninitialize`). On reopen from tray (`restore_from_tray`), if `controller` is null (`reopen_after_cleanup`), `host.rs` increments `webview_generation` **before** retiring any unfinished `active_profile` and before any reentrant `ShowWindow` call so late async attach callbacks cannot mount onto a retiring profile. `Bridge`, `Core`, `PluginHost` and background plugins continue collecting without interruption while WebView2 is released.

**Authenticate before restore and clear on manual or automatic lock.** Reopening from the tray creates a fresh `WebViewProfile` with an independent nonce and navigates using only the in-process authenticated `url` (`GET /?token=...`, never written to stderr/logs, window titles, tray tips, `WM_PAINT` fallback text or `gui.json`) to obtain a fresh session cookie. On first paint, `shell.tsx` reads `GET /state` to verify authentication, permissions, `Ready` storage, completed onboarding and unlocked vault state before consuming `uiResume` once to restore an allowlisted static route from `OFFICIAL_ROUTES` (19 static routes in `entry.tsx`, excluding query strings, dynamic paths, search terms or credentials), `sidebarCollapsed` and `pluginFilter`. `uiResume` is strictly in-memory (never persisted to disk). Explicit `vault-lock`, `choose-location`, non-`Ready` storage, or an **automatic idle vault lock** detected on `check_monitor`, `GET /state` or `set-ui-resume` immediately clears `ui_resume = None` and returns `uiResume: null` (HTTP 403 on writes while locked).

**Shared UI entry (AG-64).** `TrayReleaseControl` in `shell.tsx` (mounted on `/settings` and with an `Open Settings` link on `/self-usage` in `telemetry-page.tsx`) reuses registered `shadcn-admin 2.2.1` Card, Badge, Button and Alert primitives, `cardSurface`, all three themes and both languages under `style-src 'self'` with zero `enable`/`grant` literals. It renders all six options (`Immediately`, `1 min`, `5 min`, `15 min`, `30 min`, `Keep in memory`), live WebView2 status (`attached`, `hidden_paused`, `releasing`, `released`, `unavailable` or `unsupported`), session release count, last release time, the conservative edited-page note, and the uninterrupted background-monitoring notice (read-only unsupported notice on non-Windows where `set-tray-release` is also gated by `!cfg!(windows)`). See [wire contracts](PROTOCOLS.md#tray-release) and the [GUI source register](../records/GUI_SOURCES.md).

<a id="app-archive"></a>

### Plan 101 (U05-C) · Per-app archives, shared files and pin preview

`/history/apps` (`packages/ui/compose/archive-page.tsx`, registered in `entry.tsx`) is reachable through the command menu (`Ctrl+K` in `shell.tsx`), a top switch link on Saved history (`/history`, `history-page.tsx`), and a read-only link in Program dependencies (`/activity/dependencies`, `dependency-reading.tsx`).

- **Three integrated tabs on `/history/apps`**:
  1. **App archives**: folded 1–2 line bilingual summary per application formatted from structured `summary_facts` (`archive-query.ts`), explicit `saved`/`pending`/`gap` and `observed`/`inferred`/`unknown` badges, expandable sessions (`boot_id`, `pid`, `started_unix_ns`), UTC half-open segments with amendment indicators, key facts, and separate `exclusive_bytes` vs `shared_referenced_bytes` (labeled as counted once globally).
  2. **Shared files & DLLs**: single global byte accounting (`global_shared_logical_bytes`, `global_shared_actual_bytes`), forward/reverse bidirectional inspection (`file_relations`), and preserved deleted/stale reference badges (`deleted`, `stale_deleted`).
  3. **Pin protection**: lists active, expired and released pins (`pin_list`) with explicit release confirmation (`pin_release`, reporting `deleted_history_records: 0` under [OI-024](../records/OPEN_ITEMS.md#oi-024)).
- **Shared `<PinPreviewDialog />`** (`packages/ui/compose/pin-preview-dialog.tsx`): mounted on both `/history/apps` and `/history` object details. Step 1 invokes read-only `pin_preview` (zero disk writes) and displays affected object/relation/event/segment counts, `saved_bytes`, `pending_bytes`, `estimated_bytes`, overlap, `truncated`, `unauthorized_excluded`, and two explicit notices stating that pinning cannot recover dropped or `live_only` data and grants neither deletion nor packet-capture authority ([OI-025](../records/OPEN_ITEMS.md#oi-025)). Step 2 requires explicit user confirmation to submit `pin_create` with `preview_hash` and `expected_revision`, surfacing honest recovery guidance for `stale_preview`, `revision_conflict`, `resource_limit`, `unsupported_version`, `locked` and `unavailable`.
- **AG-64, CSP and privacy compliance**: composes only already-registered `shadcn-admin 2.2.1` primitives (`Card`, `Tabs`, `Table`, `Select`, `Badge`, `Button`, `Input`, `Label`, `Alert`, `Dialog`, `Checkbox`, `Separator`), `cardSurface`, `usePrivateView`, `copyFor`, all three themes and both locales. Enforces zero inline `style=` (`style-src 'self'`) and zero `"enable"`/`'enable'`/`"grant"`/`'grant'` literals across `archive-page.tsx`, `pin-preview-dialog.tsx`, `archive-query.ts` and `dependency-reading.tsx`. `shell.tsx` includes `/history/apps` in 1 s visible `checkLock` polling even when `refreshMs === 0`, immediately clearing sensitive state on hide, route leave or vault lock, and staying side-effect-free in empty workspaces.
