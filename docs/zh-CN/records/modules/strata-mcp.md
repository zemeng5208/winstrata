# 模块记录：strata-mcp

[English](../../../records/modules/strata-mcp.md) · [全局错误登记](../ERRORS.md) · [架构文档](../../architecture/MCP.md)

## 活动与已解决错误

暂无错误记录。

## 验证说明

- 计划 045 在按 `AG-65` 主动阅读 `fc755d5` 版本 `PLATFORM_ISOLATION.md` 后实现 `plugins/strata-mcp` 与 `core/src/plugins/mcp.rs`，未引入任何新增第三方依赖。
- 宿主集成测试已验证局域网/公网调用拦截（`remote_rejected`）、禁止通用管理/Shell 工具（`policy_rejected`）、本机环回/stdio 认证、动态工具注册与注销、按代理调用配额（`budget_exceeded`）、即时撤销、加密 `Hybrid` 历史摘要查询、保险库锁闭拒绝、全量审计与 `EventBus` 投影。
