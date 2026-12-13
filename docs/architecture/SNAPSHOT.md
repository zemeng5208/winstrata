# StrataSnapshot Plugin (Plan 038)

[简体中文](../zh-CN/architecture/SNAPSHOT.md) · [Index](../INDEX.md) · [Plugins](PLUGINS.md) · [Plan 038](../roadmap/PLAN.md#pr-038)

`strata.snapshot` (`winstrata-strata-snapshot`, `PL-11`) provides manual scoped full and incremental snapshots, structured difference views, authorized integrity-checked import/export (including explicit plaintext conversion consent for encrypted workspaces), and default-off user-defined automation policy with zero bundled presets.

## Capabilities & Host Boundary

| Capability | Operations | Boundary & Invariants |
|---|---|---|
| `snapshot.capture` | `create` (`full` / `incremental`), `list`, `get`, `delete` | Scans only Core-injected authorized roots (`<= 2048` entries, `600 ms` budget, honest `partial` flag). Symlinks are recorded without following. Incremental snapshots store only delta entries + removed tombstones and reject deletion of a referenced base (`has_dependents`). |
| `snapshot.diff` | `compare` (`from_id`, `to_id`, `offset`) | Materializes full/incremental chains deterministically and returns paginated `added`, `modified` (with SHA-256 `hash_changed`), and `removed` items within the 1,024-byte frame contract. |
| `snapshot.transfer` | `export`, `import` | Host validates paths inside authorized roots (rejecting `..`, symlinks, and Windows reparse points). Plaintext export of an encrypted workspace requires explicit `confirm_plaintext: true` (`authorization_required`). Import requires `confirm_import: true`, validates every entry path against traversal (`traversal_denied`), and verifies exact FIPS 180-4 SHA-256 integrity (`checksum_mismatch`). |
| `snapshot.policy` | `get`, `set_auto`, `add_rule`, `remove_rule` | Automation is strictly OFF by default (`auto_enabled: false`, `presets: 0`, `rules: []`). Zero bundled presets. Zero background polling threads. |

## Events

Published onto Core's shared `EventBus` when not budget-paused: `snapshot.created`, `snapshot.diffed`, `snapshot.exported`, `snapshot.imported`, `snapshot.deleted`, `snapshot.policy`.
