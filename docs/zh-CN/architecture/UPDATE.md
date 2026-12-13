# StrataUpdate 系统更新观测插件

[English](../../architecture/UPDATE.md) · [插件宿主](PLUGINS.md) · [036 记录](../records/STATUS.md#pr-036) · [模块错误登记](../records/modules/strata-update.md)

## 范围与结果语义

`strata.update`（`winstrata-strata-update`）为默认禁用的只读原生内置插件，观测 Windows 更新（KB）、可选功能、驱动包、更新错误、待重启状态、相关变化与更新缓存/残留占用，绝不触发 Windows Update 扫描/下载/安装、绝不写注册表或删除缓存文件。

| 领域 | 行为说明 |
|---|---|
| KB 与可选功能 | 只读枚举 `CBS\Packages`，提取 `KBxxxxxxx` 补丁状态（`installed`/`staged`/`superseded`/`install_pending`/`uninstall_pending`）以及可选功能/能力包状态。 |
| 驱动与更新错误 | 只读枚举设备类驱动版本（`HKLM\SYSTEM\CurrentControlSet\Control\Class`）与 `WindowsUpdate\Auto Update\Results\{Detect,Download,Install}` 中的非零 `LastError` HRESULT。 |
| 待重启识别 | 只读检查 `CBS\RebootPending`、`WindowsUpdate\Auto Update\RebootRequired` 与 `Session Manager\PendingFileRenameOperations`（Linux 技术储备检查 `/var/run/reboot-required`）。 |
| 更新缓存与残留占用 | 只读有界统计 `%SystemRoot%\SoftwareDistribution\Download`、`%SystemRoot%\WinSxS\Temp` 及宿主授权目录的逻辑/物理实际占用，诚实标注 `ok`/`missing`/`inaccessible`/`unsupported`，零删除。 |

## 宿主边界与平台覆盖

- Core 宿主（`core/src/plugins/update.rs`）在每次 `update.observe`、`update.items` 与 `update.cache` 调用前后核验运行/未暂停、权限、保险库解锁与授权范围，拒绝符号链接、重解析点与越界缓存目录。
- 所有响应通过游标分页严格控制在 1,024 UTF-8 字节内，并将变更投影为 `update.kb.detected`、`update.driver.detected`、`update.feature.changed`、`update.error.detected` 与 `update.reboot.pending` 总线事件。
- **Windows 10/11 x64**：复用已锁定 `windows-sys = "=0.61.2"`（`Win32_Foundation`、`Win32_Storage_FileSystem`、`Win32_System_Registry`）。
- **Linux 技术储备**：零新增 crate（`src/linux.rs`），诚实标注 Windows Update 来源 `unsupported` 以支撑双平台 CI（`AG-65`）。
