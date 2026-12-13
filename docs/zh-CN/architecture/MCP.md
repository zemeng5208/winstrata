# StrataMCP 本机 MCP 插件（计划 045）

[English](../../architecture/MCP.md) · [索引](../INDEX.md) · [插件契约](PLUGINS.md) · [计划 045](../roadmap/PLAN.md#pr-045)

`strata.mcp`（`winstrata-strata-mcp`，`PL-16`）提供仅限本机的 MCP 接入与查询能力：分别校验本机传输（仅 `stdio` 或环回 `127.0.0.1`/`::1`）与本地代理 PID/令牌、拦截局域网及公网调用（`remote_rejected`）、动态注册与撤回授权工具（禁止通用管理员/Shell 工具）、执行按代理配额与全量审计，并保证监测数据留在本机、外部模型凭据不进入 WinStrata。

## 能力与安全边界

| 能力 | 操作 | 不变量 |
|---|---|---|
| `mcp.auth` | `register`、`revoke`、`list` | 独立校验本机传输与 PID/令牌；所有非环回来源返回 `remote_rejected`；撤销立即生效。 |
| `mcp.tools` | `register`、`unregister`、`list` | 动态注册与注销工具；拒绝 `shell`、`powershell`、`cmd`、`bash`、`exec_admin` 等通用命令工具（`policy_rejected`）。 |
| `mcp.call` | `invoke`、`audit` | 核验本机来源、未撤销身份、工具授权、调用预算（`budget_exceeded`）与保险库解锁（`locked`）；Core 在本地注入 `Hybrid` 历史摘要并全量审计成功与拒绝记录。 |

## 事件投影

通过宿主单调 `mcp_sequence` 向共享 `EventBus` 投影：`mcp.connected`、`mcp.revoked`、`mcp.tools-updated`、`mcp.called`、`mcp.denied`。
