# 磁盘插件（`strata.disk`）

[English](../../architecture/DISK.md) · [文档索引](../INDEX.md) · [原生插件](PLUGINS.md) · [资源限额](BUDGET.md) · [数据策略](DATA.md) · [工程进度](../records/STATUS.md)

计划 032 交付内置驱动器健康、SMART 遥测、逐进程 I/O 归因与工作区逻辑写入监测插件 **`strata.disk`**（`StrataDisk`，`PL-19`），以独立原生进程 `winstrata-strata-disk` 运行。

---

## 1. 注册与进程隔离

- 仅当同级可执行文件 `winstrata-strata-disk`（Windows 为 `winstrata-strata-disk.exe`）位于 `winstrata-runtime` 同目录旁边时，Core 才自动登记 `strata.disk`；缺席时状态报告 `implementation_absent`。
- 采集进程通过标准第 1 版 stdin/stdout `PluginFrame` 帧协议与 Core 协同，调用 `Core::plugin_workspace_footprint`、`Core::commit_plugin_metrics` 与 `Core::write_plugin_private`。默认只读探测 **零磁盘写入**（`self_plugin_written_bytes == 0`）。
- 对外能力：`disk.observe`、`disk.smart`、`disk.io`、`disk.budget`。
- 总线事件：`disk.health`、`disk.io`、`disk.warning`、`disk.gap`（限额暂停时输出 `GapReason::Lost`）。

---

## 2. 三类写入区分与诚实状态口径

`StrataDisk` 严格区分三类写入口径；当底层计数器缺失、协议不支持或遇到权限拒绝（如 Windows Error 5）时，**显式返回 `unsupported` / `inaccessible` 与 `null`，绝不编造 `0`**：

1. **`ws_logical_w`（WinStrata 工作区逻辑写入占用）**：由 `Core::plugin_workspace_footprint` 只读统计当前用户目录内受管数据（`databases`、`events`、`metrics`、`captures`、`snapshots`、`indexes` 与保存的 `logs/`），查询过程不建新目录也不触发 `Hybrid::open`。
2. **`os_write`（操作系统逻辑写入）**：来自物理盘性能计数（Windows `IOCTL_DISK_PERFORMANCE`；Linux `/proc/diskstats` 扇区），带明确 `FieldState` 与 `os_err`。
3. **`smart_write`（设备 SMART 物理闪存写入）**：解析 NVMe 健康日志页（`0x02`）与 ATA SMART 属性（`241` 等）以及温度（`StorageDeviceTemperatureProperty` / sysfs `hwmon`）。虚拟盘、USB 桥接、未提权拒绝或 Linux 非特权 sysfs 缺失指标均如实标注 `unsupported` 或 `inaccessible`。

逐进程 I/O 归因采用 Win32 `CreateToolhelp32Snapshot` + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `GetProcessIoCounters`（Linux 为 `/proc/<pid>/io`），无权限打开的进程计入 `proc_denied`。由于系统层 `GetProcessIoCounters` 会把插件向宿主发送标准输出匿名管道响应也计入 `WriteTransferCount`，插件实际落盘写字节另以 `self_plugin_written_bytes` 独立计量。

---

## 3. 冷却缓存、阈值告警与限额暂停

- **SMART 冷却缓存**：`min_smart_interval_ms` 默认 `15_000` 毫秒，在冷却窗口内高频轮询复用缓存的 SMART 结果并标记 `smart_cached: true`，也可通过 `force_smart: true` 或 `disk.budget` 强制刷新。
- **预算暂停与缺口**：宿主传入 `budget_paused: true` 或通过 `disk.budget { "pause": true }` 暂停后，跳过底层盘与进程采样，累加 `budget_lost` 并向总线发出 `disk.gap`（`GapReason::Lost`）。
- **阈值告警**：支持通过 `disk.budget` 配置 `logical_warn_bytes`、`wear_warn_pct`、`temp_warn_c`、`free_warn_pct`，超限即触发 `disk.warning`。
- **混合指标落盘与保险库边界**：显式传入 `"persist": true` 时通过 `Core::commit_plugin_metrics` 写入混合指标序列；遇到锁定保险库（`vault.wsv`）时跳过落盘并返回 `vault_locked: true`、`metrics_now: 0`，不影响正常观测。

---

## 4. 遗留边界

[061](../records/CLIENT_061.md) 将 `/disks` 接入运行中的磁盘插件。自动刷新通过固定的 `volumes_only` 选项调用 `disk.observe`，分页读取最多 26 个卷，可用空间以调用者配额为准。页面隐藏时暂停自动刷新。自动刷新不探测 SMART 或进程 I/O，可单独手动查询 SMART、I/O 和预算状态。缺失的读数保持为空。

提权 Windows 物理机 NVMe/ATA 透传、USB/RAID 桥接限制及 [PR 042](../roadmap/PLAN.md#pr-042) 完整页面仍见 [OI-047](../records/OPEN_ITEMS.md#oi-047)、[OI-051](../records/OPEN_ITEMS.md#oi-051) 与 [OI-063](../records/OPEN_ITEMS.md#oi-063)。
