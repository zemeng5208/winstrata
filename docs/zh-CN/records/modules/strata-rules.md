# 模块记录：strata-rules

[English](../../../records/modules/strata-rules.md) · [全局错误登记](../ERRORS.md) · [架构文档](../../architecture/RULES.md)

## 活动与已解决错误

暂无错误记录。

## 验证说明

- 计划 039 在按 `AG-65` 主动阅读 `a4d02be` 版本 `PLATFORM_ISOLATION.md` 后实现 `plugins/strata-rules` 与 `core/src/plugins/rules.rs`，未引入任何新增第三方依赖。
- 宿主集成测试已验证零内置预设、严格只读拦截（`read_only_violation`）、数值阈值与冷却窗、多源去重关联窗口、本机通知队列与确认、授权 JSON 导入导出、保险库锁闭、重启持久化、权限撤回及 `EventBus` 投影。
