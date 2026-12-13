# Module record: strata-mcp

[简体中文](../../zh-CN/records/modules/strata-mcp.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/MCP.md)

## Active & resolved errors

None recorded.

## Verification notes

- Plan 045 implemented `plugins/strata-mcp` and `core/src/plugins/mcp.rs` with zero new third-party dependencies after reading `PLATFORM_ISOLATION.md` at `fc755d5` (`AG-65`).
- Host integration tests verify remote LAN/WAN rejection (`remote_rejected`), forbidden admin/shell tool rejection (`policy_rejected`), local loopback/stdio authentication, dynamic tool registration/unregistration, per-agent budget enforcement (`budget_exceeded`), immediate agent revocation, encrypted `Hybrid` history query summaries, vault lock gating, audit log recording, and `EventBus` projection.
