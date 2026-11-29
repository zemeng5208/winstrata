# StrataDisk Module Record (`plugins/strata-disk`)

[简体中文](../../zh-CN/records/modules/strata-disk.md) · [Global errors](../ERRORS.md) · [Core errors](core.md) · [Open items](../OPEN_ITEMS.md) · [Progress](../STATUS.md) · [Architecture](../../architecture/DISK.md)

Authoritative defect, boundary, and verification register for `plugins/strata-disk` (`strata.disk` / `PL-19`, Plan 032).

## Summary

| Error / Item | State | Notes |
|---|---|---|
| [OI-047](../OPEN_ITEMS.md#oi-047) | Partially addressed | Drive health telemetry implemented in `strata.disk`; unified service/driver/hybrid/GUI health page stays open |
| [OI-051](../OPEN_ITEMS.md#oi-051) | Partially addressed | Disk budget throttling/cooldown/warnings implemented in `strata.disk`; storage cleanup & GUI refresh budgets stay open |
| [OI-063](../OPEN_ITEMS.md#oi-063) | Open (environment & future UI) | Ordinary-user raw NVMe/SMART denial (`inaccessible`), USB/RAID bridges, and GUI `/disks` page (PR 042) remain open |
| [ERR-031](core.md#err-031) | Resolved (in Core during PR 032) | Windows `Anchor::open_child` `PrivateAccess` early drop causing `os error 1305` fixed in `core/src/platform/windows.rs` |

*(No unresolved `winstrata-strata-disk`-specific defect is open at PR 032 submission.)*
