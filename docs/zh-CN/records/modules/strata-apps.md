# StrataApps 模块错误登记

[English](../../../records/modules/strata-apps.md) · [全局错误](../ERRORS.md) · [未验收事项](../OPEN_ITEMS.md) · [StrataApps](../../architecture/APPS.md)

本登记表依据 [AG-63](../../AGENTS.md#ag-63) 记录 `plugins/strata-apps` 与 `core/src/plugins/apps.rs` 相关缺陷。

计划 035（`strata.apps`）当前无未解决的已确认缺陷。本机 Windows 11 x64 集成测试（`plugins/strata-apps/tests/host.rs` `4/4` 通过）覆盖重建基线、真实可执行程序安装/运行/更新/卸载、只读残留证据、手动会话防时间重合误归因、硬链接与稀疏文件逻辑/物理占用分离、跨应用共享所有权及宿主加密锁定/范围/暂停/撤权边界。剩余 Windows 10、提权安装包矩阵及完整 E2E-03/E2E-09 流程继续在 [OPEN_ITEMS.md](../OPEN_ITEMS.md) 追踪。
