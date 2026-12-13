# StrataMCP Plugin (Plan 045)

[简体中文](../zh-CN/architecture/MCP.md) · [Index](../INDEX.md) · [Plugins](PLUGINS.md) · [Plan 045](../roadmap/PLAN.md#pr-045)

`strata.mcp` (`winstrata-strata-mcp`, `PL-16`) provides a strictly local-only MCP bridge authenticating local agent processes (`stdio` or loopback `127.0.0.1`/`::1` only), rejecting LAN/WAN callers (`remote_rejected`), managing dynamic authorized tools (prohibiting general admin/shell tools), enforcing per-agent call budgets, and auditing local history queries while keeping all monitored data and external credentials strictly local.

## Capabilities & Security Boundary

| Capability | Operations | Invariants |
|---|---|---|
| `mcp.auth` | `register`, `revoke`, `list` | Verifies local-only transport (`stdio` / loopback) separately from PID + token. Rejects all non-loopback peers with `remote_rejected`. Immediate revocation takes effect on the next call. |
| `mcp.tools` | `register`, `unregister`, `list` | Dynamic tool discovery and revocation. Rejects `shell`, `powershell`, `cmd`, `bash`, `exec_admin`, and any general admin tool names with `policy_rejected`. |
| `mcp.call` | `invoke`, `audit` | Checks local peer, active agent PID/token, tool authorization, per-agent budget (`budget_exceeded`), and Core vault unlock (`locked`). Core injects bounded `Hybrid` history summaries locally; every call and denial is audited. |

## Events

Projected onto Core's shared `EventBus` with monotonic `mcp_sequence`: `mcp.connected`, `mcp.revoked`, `mcp.tools-updated`, `mcp.called`, `mcp.denied`.
