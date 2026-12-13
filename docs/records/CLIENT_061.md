# Plan 061 · Windows 11 client verification

[简体中文](../zh-CN/records/CLIENT_061.md) · [Progress](STATUS.md#pr-061) · [Errors](ERRORS.md#err-091) · [Open items](OPEN_ITEMS.md)

## Scope and revisions

2026-12-12. Windows 11 25H2 x64 26200.9457, ordinary user token, WebView2, Rust 1.100.0, Node.js 24.22.3 and pnpm 11.25.0. Main `ad4a14f` includes [#47](https://github.com/zemeng5208/winstrata/pull/47). Work started from [#50](https://github.com/zemeng5208/winstrata/pull/50) at `4a449f2`, with the same tree as merge preview `50c90af`. The [original CI](https://github.com/zemeng5208/winstrata/actions/runs/48917449602) predates these local corrections. Under AG-65 the [platform standard](../standards/PLATFORM_ISOLATION.md) was read at `7ffd7d9370da83e6773dfa56b54712047d3cf564` on main, `5914428fec9d75fcb06fff69bd6d509efd24c44a` for 061 and `dee25f8482aaa5c72dd34c0f7f2a163326181e1b` for the separate 034 measurement.

The owner requested working plugins, simpler setup and permissions, and fixes for console windows and the right edge. The existing market and third-party contracts remain in place. Selecting a supported plugin changes its state using existing grants. The host still enforces scope, new grants, rescue authorization and deletion confirmation. [ERR-091 through ERR-100](ERRORS.md#err-091) remain subject to owner closure.

## Procedure and results

With owner approval the original preferences were renamed in place after checking for an idle client and user service. Only new test workspaces and fixtures were used. Windows Shell opened the development build of the official `winstrata-desktop.exe` via its default Open action. Tests used local WebView2 mouse and keyboard input and native Windows folder picker controls. No physical Explorer double-click was performed. Tray tests sent native callbacks to this window. Only sanitized results are recorded here. Raw screenshots, account paths and credentials stay outside the repository.

| Scenario | Actions and observations |
|---|---|
| First use | Exercised custom encrypted setup and quick start. Cancelling the picker kept the previous value. After both folders were selected, quick start completed the remaining steps and displayed live performance. Only Pulse, Health and Budget were selected by default. |
| Scripts and extensions | With both process interpreter overrides cleared, the workbench ran TypeScript, Python and JavaScript with results 44, 42 and 43. All six Windows language tests passed in each of two locations, including a parent with `package.json`. Access outside the permitted directory remained blocked. Script sessions end on exit. |
| Metrics and volumes | CPU and GPU changed between refreshes. One sample showed GPU 7.6% and dedicated memory 1.38 / 7.89 GiB. The 27.9 °C thermal zone is reported separately. No CPU-specific temperature counter was available. Local volume space reflects the caller's quota. Missing SMART readings stay empty. |
| Actions and deletion | Ordinary actions and toggles used existing grants without repeat prompts. A cleanup proposal for the test file `qa.log` was cancelled once. A separate proposal deleted it after confirmation. The unselected `keep.log` remained. Light and dark dialogs were checked. |
| Window | Visited 12 pages in each language. With all three themes at 1280 and 480 pixels, the root and backdrop reached the right edge without horizontal overflow in the main area. Hover kept the tray window hidden. Left click and keyboard activation restored it. |
| Live monitoring | Enabled Pulse, Health, Budget, Net, Disk, Filter and Script together. Turning Net off and on changed the process count from seven to six and back to seven. The other six PIDs stayed unchanged. Network reported 134 flows and zero active scans. Raw packet capture returned Windows 10013 on this token. Switching to history released all seven processes. Four separate runs of 30 Net cycles also passed with five other monitors active. |
| Encrypted workspace | An incorrect password was rejected. Verified pause (7) and stop (9) while locked, resume (8) after unlocking, and history (11). History stayed hidden while locked. After safe exit, the client opened locked, showed the same markers after unlock and started all seven after a live request. |
| Exit and recovery | Two consecutive safe exits at 10:04:09 and 10:05:01 UTC returned 0. No visible console events were observed. Each instance removed its own WebView2 cache. A pre-fix test cache was counted separately. An intermediate copy of test preferences inherited the wrong directory permissions and was rejected. The client then created its own preferences and reopened the encrypted directory through custom setup. No access check was disabled. Restored all three original files with matching SHA-256 digests and verified that no WinStrata process or service was left running. |

## Checks and remaining coverage

- The 061 baseline passed 148 targeted non-GUI tests across 17 groups. These include storage, service and kernel boundaries, plugin lifecycle, file and process events, health and budget. Tests used short thresholds, temporary endpoints and user-mode fixtures.
- Local changes passed the locked build and Windows workspace check with warnings denied. In the integrated run, desktop passed 35 tests, runtime 11, filter 5, Pulse 9 with a required GPU sample, Disk 8, Script 7, Trust 9 and the UI 6. These 90 checks overlap with earlier tests. The first integration attempt exposed a sharing issue and an open handle during replacement. Both were fixed before rerunning.
- Core library tests passed 103 of 105. The two remaining registry and environment tests require machine-level writes denied to this account. No elevation or weaker assertion was used. No services or drivers were installed. A missing service is reported explicitly. No full workspace verification, privileged packet capture, Windows 10, fresh Linux build, cross-account migration, sustained load or release packaging claim is made here.
- Separate [#51](https://github.com/zemeng5208/winstrata/pull/51) preview `a04ff74` passed eight dependency checks each in debug and release and three additional client scenarios. The 12-process run completed 96 queries across 576 pages with no partial responses. The Spooler PID could not be independently confirmed. Repeat on the candidate after 061 merges. These results do not add the 034 plugin to 061.
- The official catalog lists 25 identities, with 16 implementations observed and seven wired to these live controls. Other entries retain their own routes or an explicit unavailable state. The new switches do not implement the remaining market, full GUI replacement or pending adapters. See [open items](OPEN_ITEMS.md) for individual acceptance criteria.

## Final local build

At 10:13–10:15 UTC the rebuilt debug executable had SHA-256 `B695CE581831E963A9AF8ABB93EBC643EADBB029C0D4D6FDAB6428019ACE02F9`. This identifies the local executable only. With an empty profile, two native folder selections and one quick-start click started three monitors. Checking Filter, Script and Disk, saving the loopback interface and selecting Net brought the count to seven. The first three PIDs stayed unchanged. Discovery showed zero scans. History recorded the second marker and released all seven processes. All 25 command responses captured during this run returned HTTP 200. Safe exit returned 0, with no observed visible console events and no remaining cache for the process. All three original preference hashes matched after restoration.

The strict workspace check and the 90 integrated checks passed again after formatting. All nine merge-policy tests passed separately. Local link validation covered both languages, including the cross-references between each new error and its module record. `cargo fmt --all -- --check` still reports differences. The isolated baseline had 258 reported differences across 33 files and the updated tree had 253 across 32. The baseline snapshot included an additional local test launcher. The counts describe the two checks and do not prove that all remaining differences predate the changes. Clippy was unavailable in the pinned toolchain.

## Reproducing the targeted checks

Use a clean developer shell with the [pinned tools](../architecture/DEVELOPMENT_TOOLCHAIN.md) selected. Keep the interpreter overrides in that test shell. For the separate GUI run, use the application-local tool layout without these overrides. The version check, initial setup, asset build and targeted tests ran at different points during the investigation.

```powershell
cargo dev doctor
cargo dev init
node packages/ui/build.mjs
cargo dev build
$env:RUSTFLAGS = '-Dwarnings'
cargo check --locked --offline --workspace --all-targets
$env:WINSTRATA_REQUIRE_PULSE_GPU = '1'
$env:WINSTRATA_PYTHON = (Get-Command python.exe).Source
$env:WINSTRATA_NODE = (Get-Command node.exe).Source
foreach ($name in 'desktop','runtime','strata-filter','strata-pulse','strata-disk','strata-script','strata-trust') {
    cargo test --locked --offline -p "winstrata-$name" -- --test-threads=1
    if ($LASTEXITCODE) { throw "winstrata-$name" }
}
node --test packages/ui/tests/first-use.test.mjs
node --test --test-isolation=none .github/scripts/merge-policy.test.mjs
```

The desktop integration tests need the built runtime and plugin executables in the same output directory. For manual verification use separate test data and a new profile. Only approve a deletion after verifying the displayed path belongs to the test fixture. The command group excludes machine-wide registry writes. A separate Core run included them and is recorded above.
