# StrataApps module error register

[简体中文](../../zh-CN/records/modules/strata-apps.md) · [Global errors](../ERRORS.md) · [Open items](../OPEN_ITEMS.md) · [StrataApps](../../architecture/APPS.md)

This register tracks errors specific to `plugins/strata-apps` and `core/src/plugins/apps.rs` under [AG-63](../../../AGENTS.md#ag-63).

No confirmed unresolved errors are recorded for Plan 035 (`strata.apps`). Local Windows 11 x64 integration tests (`4/4` in `plugins/strata-apps/tests/host.rs`) passed covering reconstructed baseline, real executable install/run/update/uninstall, read-only remnant evidence, manual sessions with anti-timing-overlap attribution, hard-link & sparse-file logical vs actual disk usage, shared ownership, and host vault/scope/pause/revocation boundaries. Remaining Windows 10, elevated installer matrix, and full E2E-03/E2E-09 flows stay tracked in [OPEN_ITEMS.md](../OPEN_ITEMS.md).
