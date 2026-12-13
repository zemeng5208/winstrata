# Module record: strata-rules

[简体中文](../../zh-CN/records/modules/strata-rules.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/RULES.md)

## Active & resolved errors

None recorded.

## Verification notes

- Plan 039 implemented `plugins/strata-rules` and `core/src/plugins/rules.rs` with zero new third-party dependencies after reading `PLATFORM_ISOLATION.md` at `a4d02be` (`AG-65`).
- Host integration tests verify zero presets, strict read-only rejection (`read_only_violation`), numeric thresholds + cooldowns, multi-source distinct-source correlation windows, local notification queue + acknowledgment, authorized JSON export/import, vault lock, restart persistence, permission revocation, and `EventBus` projection.
