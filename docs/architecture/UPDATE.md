# StrataUpdate

[简体中文](../zh-CN/architecture/UPDATE.md) · [Plugin host](PLUGINS.md) · [036 status](../records/STATUS.md#pr-036) · [Module register](../records/modules/strata-update.md)

## Scope and interpretation

`strata.update` (`winstrata-strata-update`) is a read-only native built-in plugin (disabled by default) that observes Windows updates (KBs), optional features, driver packages, update errors, pending restart indicators, related changes, and update cache/residual disk usage without triggering Windows Update scans/downloads, modifying registry state, or deleting cache files.

| Area | Behavior |
|---|---|
| KBs & optional features | Read-only inspection of Windows Component Based Servicing (`CBS\Packages`) extracting `KBxxxxxxx` packages, states (`installed`, `staged`, `superseded`, `install_pending`, `uninstall_pending`), and feature/capability packages. |
| Drivers & errors | Read-only inspection of installed device class driver versions (`HKLM\SYSTEM\CurrentControlSet\Control\Class`) and non-zero Windows Update `Auto Update\Results\{Detect,Download,Install}` `LastError` HRESULTs. |
| Pending restart | Read-only check of `CBS\RebootPending`, `WindowsUpdate\Auto Update\RebootRequired`, and `Session Manager\PendingFileRenameOperations` (or `/var/run/reboot-required` on the Linux reserve). |
| Cache & residual size | Read-only bounded logical and actual (`GetCompressedFileSizeW` / `blocks()*512`) measurement of `%SystemRoot%\SoftwareDistribution\Download`, `%SystemRoot%\WinSxS\Temp`, and host-authorized directories, explicitly reporting `ok`, `missing`, `inaccessible`, or `unsupported` with zero deletion. |

## Host boundary and platform coverage

- Core (`core/src/plugins/update.rs`) enforces running/unpaused state, `history.read`, `storage.private`, unlocked vault, and canonicalized authorized scope on every `update.observe`, `update.items`, and `update.cache` call, rejecting symlinks/reparse points and out-of-scope cache directories.
- Replies stay strictly `<= 1,024` UTF-8 bytes via cursor pagination (`offset` / `next`), and deltas project `update.kb.detected`, `update.driver.detected`, `update.feature.changed`, `update.error.detected`, and `update.reboot.pending` onto `EventBus`.
- **Windows 10/11 x64**: Existing pinned `windows-sys = "=0.61.2"` (`Win32_Foundation`, `Win32_Storage_FileSystem`, `Win32_System_Registry`).
- **Linux technical reserve**: Zero extra crates (`src/linux.rs`), honestly marking Windows Update sources `unsupported` while supporting dual-platform CI verification (`AG-65`).
