# Filter plugin

[简体中文](../zh-CN/architecture/FILTER.md) · [Index](../INDEX.md) · [Plugin host](PLUGINS.md) · [Data policy](DATA.md#section-8) · [Script plugin](SCRIPT.md) · [Plan 028](../roadmap/PLAN.md#pr-028)

Plan 028 is the official plugin `strata.filter` in `plugins/strata-filter`. The display name is StrataFilter. The program is `winstrata-strata-filter`. The direct prerequisites are plans 021, 025, and 027. The process speaks the existing length-prefixed JSON frames. It does not add a frame operation, a permission name, or a crate from outside the workspace.

## Registration

`PluginHost::open` registers `strata.filter` only when `winstrata-strata-filter` is a regular file beside the runtime passed to the host. The seeded entry is builtin, version 1.0.0, and stays disabled until enabled. Its capability is `filter.apply`. Its permissions are `storage.private` and `plugin.call`. It declares no events, so it cannot publish a bus event that it would then observe. Third-party `install` still returns `builtin_closed`. `uninstall` still returns `builtin_retained`. Without the program, `enable` still returns `implementation_absent`.

Enable starts the filter process. Pause keeps the process and holds new items out of the buffer. Disable and stop reply, write the bytes `joined` to `released`, and exit 0.

## Baseline protection

`protect` drops every item whose actor is `self`. That covers ordinary internal writes, logs, and IPC, including a later observation of this plugin's own batch file. It also drops `packet.raw` when `tagged` is absent or false. An actor `other` with kind `outside` is kept by this baseline, including a change to a WinStrata settings or database path. `PluginHost::protect_observation` calls the same function and does not start the process. The private `batches` directory is not created until enable.

A script verdict cannot put a dropped self item or an untagged raw packet back into a batch. Those items are removed before the script sees the batch.

## GUI rules and batch script

`filter.apply` accepts one JSON object of at most 1,024 bytes and no control characters. `rule` adds an include or exclude for `process`, `app`, `path`, `event`, `protocol`, `ip`, `port`, or `iface`. A path rule that ends in `/` or `\` matches a prefix. Other rules match the whole field. Exclude wins. A non-empty include list for a field requires a match. `tune` sets deduplication, aggregation of consecutive non-critical metrics, a sample interval from 1 to 32, a buffer from 1 to 32, a flush interval up to 60,000 ms, compression, and archive `keep` or `drop-metric`. `script` stores one StrataScript id. An empty id clears it.

`apply` stages items that pass the baseline and the GUI rules. Deduplication, sampling, aggregation, and `drop-metric` happen before the script. `flush`, a full buffer, or an elapsed interval asks for one script run of the whole staged batch. The host writes that batch to the script private `batch.txt` and calls `script.workbench` once. The script prints one `keep` or `drop` line per staged row. A fault, a missing script, a length mismatch, or a script plugin that is not running is logged to `fallback.log` and the basic rules are written instead. The script still cannot restore a baseline drop.

## Batch writes and I/O

Kept rows are written as one `batches/bNNNN.wfb` file per flush. The file starts with `WFB1`. Identical consecutive rows are stored in a counted form when that form is smaller than the raw lines. The result reports `seen`, `kept`, `suppressed`, `excluded`, `sampled`, `deduped`, `aggregated`, `archived`, `scripted`, `avoided`, `overhead`, `raw`, and `stored`. `avoided` is the events that were not kept. `overhead` is the bytes of the batch files. The same numbers are in `stats.json`.

## Official page

The official page composes the existing shadcn-admin [Button](../../packages/ui/vendor/shadcn-admin/src/components/ui/button.tsx), [Input](../../packages/ui/vendor/shadcn-admin/src/components/ui/input.tsx), and [Badge](../../packages/ui/vendor/shadcn-admin/src/components/ui/badge.tsx). It does not add Fluent UI, Astryx, or a new visual system. It does not send `enable` or `grant`. The bridge command `filter-apply` forwards a payload only when the plugin is already running. Before a storage location is selected, the bridge returns kept, avoided, and overhead as zero and does not create a plugin directory.

## Outside this plan

Plans 029, 030, and 038 are outside this plan. Tag persistence, deletion, and snapshot comparison stay there. Disk, network, and storage budgets stay [OI-051](../records/OPEN_ITEMS.md#oi-051). The Windows Server 2022 workspace job on `bc009ea2ee3481ae8a9fea295c246380249cd32a` passed the filter tests. That closes [OI-052](../records/OPEN_ITEMS.md#oi-052) for that head. The [061 Windows 11 client](../records/CLIENT_061.md) later exercised a live filter rule and counters on the official page. See [OI-053](../records/OPEN_ITEMS.md#oi-053) for the acceptance boundary. [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04), [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05), [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07), and [E2E-08](../roadmap/ACCEPTANCE.md#e2e-08) stay open.

<a id="capture-policy"></a>

## 100 · Versioned capture policy and in-memory routing pipeline

U05-A (Plan 100; [UPGRADE pipeline](../roadmap/UPGRADE.md#pipeline)) adds Core's versioned capture and persistence policy store (`core/src/capture_policy.rs`) and deterministic 6-step pure in-memory routing pipeline (`core/src/pipeline.rs`). It leaves `strata.filter` (`filter-apply`, `batches/*.wfb`, `stats.json`) intact, never writes intermediate batch files, never touches `PluginHost`, and never enables any plugin.

### Protected control file (`capture-policy.json`)

- **Storage and OS protection**: Anchored to the active user's private directory via `Core::active` and `core/src/files.rs` (`read_json`, `encode_json`, `write_encoded` plus Windows `prepare_control`/`retry_control` protected DACL and reparse-point checks; Linux `0o600`, `O_NOFOLLOW`, and single-hard-link checks).
- **Hard ceilings**: Serialized file size `<= 64 KiB` (`MAX_JSON_BYTES`); `MAX_VERSIONS = 16` (when full, evicts the oldest version that is neither active, `last_healthy`, nor `official-default`); `MAX_RULES = 64` per version with `id <= 48 B`, `pattern <= 240 B`, version `name <= 64 B`, and zero control characters.
- **Compatibility, vault and concurrency gates**:
  - Existing workspaces without `capture-policy.json` return the read-only official default (`policy_id: "official-default"`, `revision: 0`, `persisted: false`) on `get`/`preview` without writing to disk.
  - Empty or unready workspaces (`StorageState != Ready`) return `unavailable` with zero files and zero `plugins/` created.
  - Unknown `schema_version != 1` returns `unsupported_version` and refuses overwrite.
  - When the vault is locked (`protection().locked == true`), every Core policy read, write, and preview returns `vault::locked_error()` (`locked`).
  - Official default v1 routes installs, process start/exit, startup, registry, security, and service changes to `Summary`, routes caches, high-frequency writes, repeated queries, and network flows to `Aggregate` (10 s clock-aligned minute windows; ordinary 5 min / 4 MiB, `strata.pulse` reuses the 5 min default `PULSE_HISTORY_DEFAULT_SECS`, other metrics 30 min), enforces baseline `actor_self` and untagged `packet.raw` drops, and excludes `strata.rescue`.
  - All 5 mutating actions (`save`, `activate`, `restore_official`, `rollback`, `import_portable(apply: true)`) require `expected_revision: u64`; mismatch returns `revision_conflict` carrying `current_revision`.
- **Portable redacted transfer**: `export_portable` strips `user`, workspace, local absolute paths, keys, authorizations, and monitoring data (`redacted: true`). `import_portable` caps `portable_json <= 12 KiB`, returns a dry-run diff (`rules_added`, `rules_changed`, `rules_removed`, `sources_changed`, `scope_warnings`, `protected_overrides_rejected` stripping any `strata.rescue`/`packet.raw`/`actor_self` overrides), and persists a new version only when `apply: true` with a matching `expected_revision`.

### Deterministic 6-step pure in-memory pipeline (`core/src/pipeline.rs`)

1. **`CollectionScope` + `protect` baseline**: Drops `actor_self == true` and untagged `raw_packet == true && !risk_tagged` (`protected_dropped`; persisted untagged raw-packet estimate stays `0`), while explicitly allowing external-process modifications to WinStrata paths (`actor_self == false` inside `CollectionScope`). No user or imported rule may revive a baseline-dropped item.
2. **Bounded exact deduplication**: Keys on `(device, provider, epoch, sequence)` with `MAX_DEDUP_ENTRIES = 65_536`; eviction increments `dedup_evicted` and sets `dedup_bounded = true`. Same-key records are compared field-for-field against the borrowed input without copying or persisting payloads: identical inputs increment `duplicate_delivery`, mismatched inputs increment `key_conflicts` and record up to 8 `conflict_keys` without overwriting the first record. Repeated real actions with distinct sequences are never collapsed.
3. **8-field indexed matching**: Evaluates `process`, `app`, `path`, `event`, `protocol`, `ip`, `port`, and `iface`. `Exclude` wins, same-field `Include` ORs, cross-field `Include` ANDs, and path rules reuse `crate::scope::under_root` (component boundary match preventing `C:\Cache` from hitting `C:\Cache2`).
4. **Priority + stable-ID routing and minimal field boundary**: Emits one route (`LiveOnly`, `Summary`, `Aggregate`, `Detail`, or `Exclude`) with `matched_rule_id` and `reason`. `Summary`/`Detail` strip `full_text` and `sensitive_args` and bound `diff_preview <= 256 B`; `critical == true` never auto-allows full text, sensitive arguments, or untagged raw packets. `LiveOnly` items never touch disk.
5. **10-second clock-aligned minute-window aggregation**: Computes `count`, `sum`, `min`, `max`, `first`, and `last` per non-empty bucket; empty windows emit nothing.
6. **Zero-pollution compression accounting**: Calls strictly and solely `crate::hybrid::compress_batch_block` (never `compress_record`, guaranteeing zero mutation of global `STAT_*` counters) to report `raw_bytes`, `after_filter_bytes`, `after_aggregate_bytes`, and `compressed_bytes` independently, with zero disk writes, zero temp files, zero error logs, and zero `Hybrid` commits.

### Deterministic `standard_10043` verification and UI boundary

The built-in `standard_10043` in-memory preset generates (falling back to deterministic virtual paths when `scope.roots` is empty, touching no disk) 10,000 cache writes (10,000 distinct sequences) + 2 identical-ID identical-fingerprint redeliveries + 40 excluded writes + 1 `startup.changed` (`total_input: 10043`), asserting `aggregated_input: 10000`, `duplicate_delivery: 2`, `excluded: 40`, `distinct_changes: 1`, `lost: 0`, and `key_conflicts: 0`. U05-A strictly respects [OI-024](../records/OPEN_ITEMS.md#oi-024) (no 24-hour lossy compaction and no automatic expiration deletion). See [policy-v1](PROTOCOLS.md#policy-v1) and [official Capture Policy UI](FRONTEND.md#capture-policy) (`/settings/capture-policy` and read-only link on `/filters`, both free of `"enable"` and `"grant"`). Hosted Windows/Linux CI and real desktop verification remain pending integration.
