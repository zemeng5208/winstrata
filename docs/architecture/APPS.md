# StrataApps

[简体中文](../zh-CN/architecture/APPS.md) · [Plugin host](PLUGINS.md) · [035 status](../records/STATUS.md#pr-035) · [Module register](../records/modules/strata-apps.md)

## Scope and interpretation

`strata.apps` (`winstrata-strata-apps`) is a read-only native built-in plugin (disabled by default) that observes software lifecycles across host-authorized local directories and read-only OS software inventories without executing observed programs, modifying system files, or performing automated cleanup.

| Area | Behavior |
|---|---|
| Baseline & reconstructed history | The first scan establishes a baseline and explicitly marks pre-existing software as `provenance: "reconstructed"` with confidence. Later scans compare state to detect observed `install`, `run`, `update`, and `uninstall` transitions. |
| Automatic & manual sessions | `apps.observe` detects lifecycle changes automatically across consecutive scans. `apps.session` (`begin` / `end` / `cancel` / `status` / `diff`) targets an authorized installer, script, executable, or directory and compares before/after files, OS uninstall keys, and `PATH` entries independently of `StrataSnapshot`. Changes with only timing overlap and no path, target-dir, registry, or slug causal link are explicitly marked `ambiguous` (`timing_overlap_only`) and excluded from size deltas. |
| Software profiles & remnants | `apps.profile` (`summary`, `usage`, `remnants`, `artifacts`) reports confirmed paths, version/publisher, installer kind (`msi`, `msix`, `exe`, `portable`, `scripted`, `unknown`), running PIDs (reusing `winstrata-kernel::capture`), registry/env/shell hints, shared/system ownership, and read-only post-uninstall remnants with evidence and confidence. General cleaning and forced uninstall remain out of scope. |
| Distributed disk usage | Attributes bytes across all 9 categories (`program`, `config`, `cache`, `logs`, `user_data`, `updates`, `downloads`, `remnants`, `shared`), separating `logical` vs `actual` bytes. Hard links are deduplicated by volume/inode identity (`hardlink_saved`), and sparse/compressed allocations report `sparse_saved`. Cross-app shared files preserve `shared` ownership. |

## Host boundary and platform coverage

- Core (`core/src/plugins/apps.rs`) enforces running/unpaused state, `history.read` (and `plugin.call` for cross-plugin callers), `storage.private`, unlocked vault, and canonicalized authorized roots before and after each call, rejecting symlinks, reparse points, and out-of-scope targets.
- All replies stay strictly within the 1,024-byte `PluginFrame` text bound via cursor pagination (`offset` / `next`), and lifecycle transitions project version-1 protocol events (`app.installed`, `app.updated`, `app.running`, `app.uninstalled`, `app.session.started`, `app.session.finished`, `app.remnant.detected`) onto the shared `EventBus` when not budget-paused.
- **Windows 10/11 x64**: Read-only `HKCU`/`HKLM` Uninstall + `WOW6432Node` + MSIX `Packages` + `HKCU\Software\Classes` shell hints via existing pinned `windows-sys = "=0.61.2"`, plus `GetFileInformationByHandle` hard-link identity and `GetCompressedFileSizeW` actual sparse/compressed size.
- **Linux technical reserve**: Read-only authorized roots + XDG `.desktop` entries, `MetadataExt::blocks() * 512` actual size, and `(dev, ino)` hard-link deduplication for dual-platform CI coverage (`AG-65`).

<a id="shared-activity"></a>

## 080 · Running apps in scope

The [shared view](PLUGINS.md#shared-activity) groups processes by canonical executable path for this sample. Inspect only program files verified by the host. No second process or directory scan. View mode skips saved installation inventory and leaves software sessions untouched. Show namesakes at distinct paths separately. Running a program alone does not establish installation ownership. Hard-link aliases can form separate groups. All requests in a group use this single file inspection.

On Windows reuse read-only attribute handles, reject reparse points and query [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info) for file length and allocation. Show unknown if allocation is unavailable. The Linux reserve reuses reported block counts. These measurements describe current file space. They cannot establish process writes or SSD wear.

In [089](DEPENDENCY.md#program-details), a pending Apps view can share the next Process observation with the Dependency program list. Only Apps measures the files and groups the PIDs. Its result stays private to authorized Activity readers and explicit requests for details. Keep a missing allocation unknown. Do not infer installation, I/O or ownership from the list.
