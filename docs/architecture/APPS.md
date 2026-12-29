# StrataApps

[简体中文](../zh-CN/architecture/APPS.md) · [Plugin host](PLUGINS.md) · [035 status](../records/STATUS.md#pr-035) · [Module register](../records/modules/strata-apps.md)

## Scope and interpretation

`strata.apps` (`winstrata-strata-apps`) is a read-only native built-in plugin (disabled by default) that observes software lifecycles across host-authorized local directories and read-only OS software inventories without executing observed programs, modifying system files, or performing automated cleanup.

| Area | Behavior |
|---|---|
| Baseline & reconstructed history | The first scan establishes a baseline and explicitly marks pre-existing software as `provenance: "reconstructed"` with confidence. Later scans compare state to detect observed `install`, `run`, `update`, and `uninstall` transitions. |
| Automatic & manual sessions | `apps.observe` detects lifecycle changes automatically across consecutive scans. `apps.session` (`begin` / `end` / `cancel` / `status` / `diff`) targets an authorized installer, script, executable, or directory and compares before/after files, OS uninstall keys, and `PATH` entries independently of `StrataSnapshot`. Changes with only timing overlap and no path, target-dir, registry, or slug causal link are explicitly marked `ambiguous` (`timing_overlap_only`) and excluded from size deltas. |
| Software profiles & remnants | `apps.profile` (`summary`, `usage`, `remnants`, `artifacts`) reports confirmed paths, version/publisher, installer kind (`msi`, `msix`, `exe`, `portable`, `scripted`, `unknown`), running PIDs (reusing `winstrata-kernel::capture`), registry/env/shell hints, shared/system ownership, and read-only post-uninstall remnants with evidence and confidence. General cleaning and forced uninstall remain out of scope. |
| Distributed disk usage | Attributes bytes across all 9 categories (`program`, `config`, `cache`, `logs`, `user_data`, `updates`, `downloads`, `remnants`, `shared`), separating `logical` vs `actual` bytes. Hard links are deduplicated by volume/inode identity (`hardlink_saved`), and sparse/compressed allocations report `sparse_saved`. Cross-app shared files preserve `shared` ownership. |

## Host boundary and platform coverage

- Core (`core/src/plugins/apps.rs`) enforces running/unpaused state, `history.read` (and `plugin.call` for cross-plugin callers), `storage.private`, unlocked vault, and canonicalized authorized roots before and after each call, rejecting symlinks, reparse points, and out-of-scope targets.
- All replies stay strictly within the 1,024-byte `PluginFrame` text bound via cursor pagination (`offset` / `next`), and lifecycle transitions project version-1 protocol events (`app.installed`, `app.updated`, `app.running`, `app.uninstalled`, `app.session.started`, `app.session.finished`, `app.remnant.detected`) onto the shared `EventBus` when not budget-paused.
- **Windows 10/11 x64**: Read-only `HKCU`/`HKLM` Uninstall + `WOW6432Node` + MSIX `Packages` + `HKCU\Software\Classes` shell hints via existing pinned `windows-sys = "=0.61.2"`, plus `GetFileInformationByHandle` hard-link identity and `GetCompressedFileSizeW` actual sparse/compressed size.
- **Linux technical reserve**: Read-only authorized roots + XDG `.desktop` entries, `MetadataExt::blocks() * 512` actual size, and `(dev, ino)` hard-link deduplication for dual-platform CI coverage (`AG-65`).

<a id="shared-activity"></a>

## 080 · Running apps in scope

The [shared view](PLUGINS.md#shared-activity) groups processes by canonical executable path for this sample. Inspect only program files verified by the host. No second process or directory scan. View mode skips saved installation inventory and leaves software sessions untouched. Show namesakes at distinct paths separately. Running a program alone does not establish installation ownership. Hard-link aliases can form separate groups. All requests in a group use this single file inspection.

On Windows reuse read-only attribute handles, reject reparse points and query [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info) for file length and allocation. Show unknown if allocation is unavailable. The Linux reserve reuses reported block counts. These measurements describe current file space. They cannot establish process writes or SSD wear.

In [089](DEPENDENCY.md#program-details), a pending Apps view can share the next Process observation with the Dependency program list. Only Apps measures the files and groups the PIDs. Its result stays private to authorized Activity readers and explicit requests for details. Keep a missing allocation unknown. Do not infer installation, I/O or ownership from the list.

<a id="app-archive"></a>

## Plan 101 (U05-C) · Per-app archives, multi-session folding and identity boundaries

Per-app archive storage (`core/src/app_archive.rs`) extends the existing `Hybrid` `ObjectRecord` (`<= 256 KiB` JSON body), `Relation(from, kind, to)` and `Event` records without changing any `Hybrid` binary format (`WSJ1`/`WSS1`/`WSR1`/`WSD1`/`WSZ1`/`WSE1`), rebuilding user stores, or editing `core/src/platform/*`. Legacy index queries (`core/src/index.rs`) reuse `ArchiveScope` so search, profiles and graphs enforce identical canonical-anchor and revocation boundaries.

### Strict identity boundaries and anti-false-merge rules

Every `app-archive` is isolated by both the current `(device, user, workspace)` boundary and `CollectionScope`. Archive identity (`kind = "app-archive"`, `id = "app:<archive_id>"`) follows strict precedence:

1. Explicit installer package ID (`package_id`, such as MSIX Family, MSI ProductCode or Uninstall registry key) → `identity_confidence = "observed"`;
2. Installation instance ID (`install_instance_id` = canonical `install_root` + primary executable `(volume_serial, file_id_128)` read via existing `core::file_identity` only on `SearchScope`-authorized read-only handles) → `identity_confidence = "observed"`;
3. Path or process name only, lacking package or file-identity evidence → stored separately and explicitly marked `identity_confidence = "inferred"` or `"unknown"`.

Automatic merging is prohibited across all ambiguous boundaries:

- **Same name under different install roots or packages**: distinct `archive_id` values; never merged.
- **Uninstall + reinstall or path reuse**: when `install_instance_id` or the primary executable's `(volume_serial, file_id_128)` changes without verified upgrade evidence (same `package_id`), create a new `archive_id`. Software versions are retained only as history entries (`versions: [{version, first_seen_ns, last_seen_ns, evidence}]`).
- **Process sessions and PID reuse**: each `app-session` (`kind = "app-session"`, `id = "appsess:<session_id>"`) is keyed strictly by `(boot_id, pid, started_unix_ns)`. Reused PIDs with a different `started_unix_ns` or `boot_id` always start a new session.
- **Child process attribution**: a child is linked to its parent application via `Relation(parent_sess, "spawned_child", child_sess)` only when `(parent_boot_id, parent_pid, parent_started_unix_ns)` matches the observed parent session; otherwise it remains separate and marked `inferred` or `unknown`.

### One visible app entry backed by appended segments

- **Short runs vs long runs**: short sessions seal once on process exit (`sealed = true`); long sessions append compact `app-segment` records (`kind = "app-segment"`, `id = "appseg:<session_id>:<window_start_ns>:<seq>"`) over UTC half-open intervals `[window_start_ns, window_end_ns)` with `monotonic_duration_ms: u64`, linked via `Relation(app_id, "has_segment", seg_id)` and `Relation(session_id, "has_segment", seg_id)`, instead of rewriting a monolithic JSON document.
- **Structured segment fields**: each segment records `app_id`, `session_id`, `window_start_ns`, `window_end_ns`, `monotonic_duration_ms`, `action_category`, `count`, `read_bytes`, `write_bytes`, `outcome` (`normal` | `error`, keeping failures separate from normal activity), `peak_or_delta`, bounded `key_fact_refs` (at most 32 references to standalone important `Event`/`ObjectRecord` entries, with excess counted in `overflow_ref_count`), `policy_version`, `precision_ns` and `gap_reason`, omitting meaningless nulls and forbidding unbounded `"other"` detail lists.
- **Late and out-of-order corrections**: facts arriving after sealing never overwrite sealed segments; they append an amendment segment (`is_amendment = true`, `amendment_of = Some(prior_seg_id)`) carrying source and evidence, folded at query time with `amendment_count`.
- **Same-generation pending-tail folding**: `ArchiveTailView` mirrors the U05-B `RecordStatus` wire values (`saved` | `pending` | `gap`) and merges committed `Hybrid` segments with same-generation uncommitted U05-B `PendingTailSnapshot` objects, relations and events (deduplicated strictly by `id` and `(device, provider, epoch, sequence)` so counts do not double across commits or pages), yielding structured `summary_facts` for 1–2 line bilingual UI summaries.

### Five ObjectRecord authorization anchors (`SearchScope` fail-closed compatibility)

All five U05-C `ObjectRecord` kinds freeze an explicit `"path"` authorization anchor in `body`, and `SearchScope::allows` (`core/src/index.rs`) reuses `ArchiveScope` (rechecking canonical anchors against current canonical roots and linked endpoints) so legacy `index-search`, `object-profile`, `relation-graph` and `history-v1` readers fail closed and never leak out-of-scope or revoked records:

| ObjectRecord kind | Required authorization fields | Authorization enforcement |
|---|---|---|
| `shared-file` | `path` (canonical absolute path), `volume_serial`, `file_id_128`, `lifecycle_gen`, `source`, `confidence`, `evidence` | Both `app_archive` and legacy `SearchScope::allows` enforce `admits_file` and canonicalized parent-directory anti-traversal (walking to the nearest surviving parent for deleted files). |
| `app-archive` | `name`, `install_root`, optional `exe_path`, fixed `path = exe_path` (fallback `install_root`) | `app_archive` requires `admits_directory(install_root)`, `admits_software(name)` and matching `(user, workspace)`; legacy readers gate on `path`. |
| `app-session` / `app-segment` | `app_id`, inherited `path` from the owning `app-archive` | `app_archive` rechecks that the owning `app-archive` remains inside current `SearchScope`; legacy readers gate on `path`. |
| `relation-fact` | `from_id`, `to_id`, `path` (target shared file path) | `app_archive` and `pin_preview` enforce dual-endpoint authorization `allows(from_obj) && allows(to_obj)`; revoking or missing either endpoint filters the relation and increments `unauthorized_excluded`. |

See [shared DLL bidirectional links](DEPENDENCY.md#app-archive), [data boundaries](DATA.md#app-archive), [pin protection](STORAGE.md#pin-protection), [`archive-v1` protocol](PROTOCOLS.md#archive-v1) and [`/history/apps` UI](FRONTEND.md#app-archive).
