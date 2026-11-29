# StrataDisk 模块记录（`plugins/strata-disk`）

[English](../../../records/modules/strata-disk.md) · [全局错误](../ERRORS.md) · [Core 模块记录](core.md) · [未验收事项](../OPEN_ITEMS.md) · [工程进度](../STATUS.md) · [架构设计](../../architecture/DISK.md)

本文件为 `plugins/strata-disk`（`strata.disk` / `PL-19`，计划 032）的模块级缺陷与边界台账。

## 摘要

| 编号 | 当前状态 | 说明 |
|---|---|---|
| [OI-047](../OPEN_ITEMS.md#oi-047) | 部分落实 | `strata.disk` 已完成磁盘健康与磨损采集；服务/驱动/混合容量统一快照与健康页面仍在后续计划 |
| [OI-051](../OPEN_ITEMS.md#oi-051) | 部分落实 | `strata.disk` 已落实磁盘预算暂停/冷却/告警与丢失计账；存储清理节流与 GUI 刷新限额仍在后续计划 |
| [OI-063](../OPEN_ITEMS.md#oi-063) | 开放（环境与未来界面） | 普通用户下受限 SMART 通道（`inaccessible`）、USB/RAID 桥接及 [PR 042](../../roadmap/PLAN.md#pr-042) `/disks` 页面 |
| [ERR-031](core.md#err-031) | 已解决（PR 032 于 Core 修复） | Windows `Anchor::open_child` 提前释放 `PrivateAccess` 引发 `os error 1305` 已在 `core/src/platform/windows.rs` 修复 |

*（截至 PR 032 送审，本模块自身无未解决缺陷。）*
