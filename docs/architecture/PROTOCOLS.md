# Public observation protocol v1

[简体中文](../zh-CN/architecture/PROTOCOLS.md) · [Rust library](../../protocols/src/lib.rs) · [Plan 005](../roadmap/PLAN.md#pr-005)

Core, collectors and plugins can exchange the same event, object reference and diagnostic types. The JSON representation is the reference for cross-language compatibility. PR 008 owns service framing, authenticated identity, authorization and auditing. A source ID or an observed user in a record confers no permissions.

## Reading and writing

Call `Event::from_json` and `Event::to_json`, or the matching methods on `ProtocolError`. Version 1.0 writers emit JSON objects. Readers accept later 1.x minor versions with optional additive fields, ignore fields they do not recognize and reject unknown record kinds or gap reasons. Breaking required semantics need a new major version. The JSON entry point reads the version before interpreting the record so an incompatible major consistently yields `unsupported_version`.

A 1.0 writer rejects a future minor version. An intermediary that needs lossless forwarding must retain the original message. Explicitly creating a new 1.0 projection keeps only the fields understood by 1.0. Consumers should branch on stable error codes and retain the domain with any native code. Available decoder codes are `invalid_json` (syntax or truncation), `invalid_record` (shape, scalar or invariant), and `unsupported_version`. The diagnostic excludes input values. Additional application-defined codes, such as `source.access_denied`, can be read even when newer than the consumer.

```json
{"version":{"major":1,"minor":0},"code":"source.access_denied","detail":"Cannot open this event channel","native":{"domain":"win32","code":"5"}}
```

## Identity, time and incomplete observations

| Field | Producer and consumer contract |
|---|---|
| `source` and `sequence` | An event key is (device, provider, epoch, sequence). The producer supplies stable device and provider IDs, starts a new unique epoch on sequence reset, and issues increasing positive sequence numbers within that stream. Consumers order by sequence within the same source instance. Separate streams have independent sequence spaces. |
| `time` | `unix_ns` is signed nanoseconds since the UTC Unix epoch. A source can report positive `precision_ns` when known. Omit an unknown precision. Clock adjustments can move an observation's time backwards. Units alone give no accuracy guarantee. |
| `subject`, `user`, `process` | Object references use (device, object kind, stable ID). Source-specific record IDs must include any channel or generation needed for uniqueness. User identities are scoped to their device. A process instance uses device, boot identity, PID and process start time. When only a PID is available, attach the PID observation as evidence and omit the unresolved process identity. |
| Attribution and completeness | `observed` and `inferred` carry an evidence reference. Use `unknown` when there is no attribution. Completeness is `complete` for the declared observation scope, or `partial` with a reason. Optional IDs may be absent. Producers must preserve the distinction between unavailable and observed values. |
| Scalars | Sequences, gap bounds and known precision are positive unsigned 64-bit values. Times are signed 64-bit values. JSON carries these as canonical decimal strings for JavaScript precision. Use `BigInt` for arithmetic. Zero is represented by `"0"` for signed time. Numeric literals, leading zeroes, a plus sign, negative zero and overflow are invalid. Identifiers contain 1–256 UTF-8 bytes, with no surrounding whitespace or control characters. Interior spaces and original Unicode spelling are preserved. |

In this illustrative observation the PID was available and the process start time was unknown. The observation preserves the PID evidence and records the missing identity information.

```json
{
  "version": {"major": 1, "minor": 0},
  "source": {"device": "example-device", "provider": "example.events", "epoch": "run-a"},
  "sequence": "11",
  "time": {"unix_ns": "1799999999000000000"},
  "record": {
    "kind": "observation", "event_type": "process.observed",
    "subject": {"kind": "pid_observation", "id": "sample-11"},
    "attribution": {"kind": "observed", "evidence": "sample-11:pid=321"},
    "completeness": {"kind": "partial", "reason": "process_start_unavailable"}
  }
}
```

## Source gaps

The following illustrative marker reports that sequences 12 through 14 were lost, inclusive. Both endpoints refer to the marker's source instance and precede the marker itself.

```json
{
  "version": {"major": 1, "minor": 0},
  "source": {"device": "example-device", "provider": "example.events", "epoch": "run-a"},
  "sequence": "16",
  "time": {"unix_ns": "1800000000000000000"},
  "record": {"kind": "gap", "reason": "lost", "range": {"first": "12", "last": "14"}}
}
```

Use `filtered`, `sampled`, `paused`, `source_failure` or `lost` according to the observed cause. Omit `range` if its bounds are unknown. A single marker cannot establish the coverage of another source, and the decoder does not invent missing records from a clock change. The Core runtime reconciles an open sequence hole and applies bounded backpressure when it accepts an event. See the [Core runtime](CORE-RUNTIME.md).

## 085 · Internal process module messages

[Program dependencies](DEPENDENCY.md#shared-modules) keeps the 1,024-byte native payload limit. Only the authorized official host and native pair exchange the [selection and projection](../../protocols/src/process_modules.rs). The host validates one to eight ordered files. Process returns an observation with sequence, completion time and coverage via `activity-v1/modules`, at most 384 × 1,023 bytes. The host validates it and forwards `modules-v1/` chunks at UTF-8 boundaries. Reject invalid indices, duplicate PIDs, unreferenced modules and unrelated services. Keep the original sequence, time and graph ID on every page. Messages grant no capabilities and introduce no event or history format.

For a shared Windows query the host first sends internal `prepare` with the verified ordered selection. `accepted` acknowledges registration only. `shared` must match the selection and supply the current Process projection. Each configuration is consumed once. Ordinary `dependency.inspect` rejects `prepare`, `shared` and module chunks.

<a id="dependency-readers"></a>

## 086 · Concurrent desktop requests

[Shared program queries](DEPENDENCY.md#dependency-readers) retain the `shared-dependencies` command and single-reader behavior. Program lists add the registered count `requests`. For graphs with two or more readers the desktop adds `requests` and `reader` to every page. Numbers run from 1 through the registered count and are never reassigned within the group. Both fields must match page zero. Send `reader` with the original `sample` on `page` and `clear` only when returned. Reject reader IDs on initial registration. Stale pages return `missing`. Duplicate releases are harmless. Invalid provider identity still returns 403. Native plugin messages, storage and the external SDK are unchanged.

<a id="security-view"></a>

## 087 · Internal security reading

Built-in desktop command `security-view` takes exactly four fields. Alongside the command, `securityPid` is the active positive instance ID, `sourcePid` is explicit `null` or a distinct Process instance ID, and `paths` contains zero to four ordered absolute paths, each at most 1,024 UTF-8 bytes. Responses include both IDs, grouped `requests`, the system check time `observedNs`, source, elevation, partial flag and up to 512 `items`. Nanoseconds and sequences are decimal strings. Without modules, `processSequence` and `sampledNs` are both `null`. Identify up to 32 module rows by `PID@start-nanoseconds` and path.

`protocols/src/security_view.rs` defines internal `Modules`, `Inspection` and `Observation`. The host sends authorized scope to Process and rechecked targets and optional projection to Security. Reuse `activity-v1/` limits of 64 KiB per request, 1,024 bytes per frame and 384 × 1,023 bytes per response. Reject excess, identity mismatch and invalid targets without substituting a different reading. The private projection is omitted from desktop serialization. The [native interface](SECURITY_PLUGIN.md#live-security) and external SDK remain separate.

<a id="program-details"></a>

## 089 · Program list with Activity

Authenticated desktop command `shared-dependencies` adds `op: "activity"`. Accept exactly `command`, `op`, `sourcePid`, `dependencyPid` and `appsPid`. Require distinct positive IDs for the active Process, Dependency and Apps instances. Reject caller-supplied reader numbers and paths. Return `list` and `activity` using the [program list](#dependency-readers) and [Activity](PLUGINS.md#shared-activity) projections. Require identical `sourcePid`, decimal strings `sequence` and `sampledNs`, and integer `requests` from 2 to 16. The ordinary `programs` response omits Activity. Plugin protocols, external SDK and storage formats are unchanged.

<a id="resource-preview"></a>

## 090 · Resource preview

The desktop accepts only `resource-preview` and three distinct positive instance IDs named `sourcePid`, `healthPid` and `budgetPid`. Clients cannot supply paths, counters, limits or a payload. The response contains these IDs, `requests`, `sequence`, `sampledNs`, `checkedNs` and selected `health` and `budget` fields. Sequence, nanoseconds, usage and counts are decimal strings. Missing values use `absent`. An initial CPU comparison uses `baseline`. A full registry reports `busy`. Mismatched identities are denied.

The [host](PLUGINS.md#resource-preview) reads Pulse through `live-v1`. Private Health `preview-v1/measured/cached/snapshot` and Budget `preview-v1/used,total/pressure` reuse existing fields and bounds. If the byte pair is unavailable, send `absent`. Only the keep form of every limit is accepted. No SDK, platform adapter or history format changes.

<a id="disk-preview"></a>

## 091 · Disk preview

The desktop accepts `disk-preview` with exactly three fields: `command: "disk-preview"`, `sourcePid` (`strata.disk`) and `pulsePid` (`strata.pulse`), where both IDs are distinct positive integers. Clients cannot supply paths, counters, limits or extra fields. Invalid shapes, zero or equal PIDs, cross-host credentials, mismatched PIDs, `locked` or `permission_denied` return HTTP 403 `{"error":"forbidden"}`. A full queue returns HTTP 400 `{"error":"busy"}`, a paused provider or budget pause returns HTTP 400 `{"error":"paused"}` and a missing initial Pulse frame or expired three-second budget returns HTTP 400 `{"error":"unavailable"}`.

Successful HTTP 200 `camelCase` responses carry `sourcePid`, `pulsePid`, `requests` (`1..=16`), canonical decimal strings `diskSequence` (`u64 > 0`), `diskSampledNs` (`i64 >= 0`), `pulseSequence` (`u64 > 0`), `pulseSampledNs` (`i64 >= 0`) and `checkedNs` (`i64 >= 0`), plus three read-only sections:

- `pulse`: `storage` (`pending` | `saved` | `live_only` | `failed` | `gap` | `unknown`), `measured` (`0..=8`), `cached` (`0..=2`) and `unavailable` (`0..=8`) with `measured + cached + unavailable === 8`.
- `disk`: `drives` (`0..=64`), `volumes` (`0..=64`), decimal strings `volTotalBytes`, `volFreeBytes` (`<= volTotalBytes`), `wsLogicalBytes` and `hybridBytes`, booleans `smartCached` and `vaultLocked`, `osWrite` (`ok` | `inaccessible` | `unsupported`, decimal string `value` only when `ok`, otherwise `null`), `smartWrite` (`ok` | `cached` | `inaccessible` | `unsupported`, decimal string `value` only when `ok`/`cached`, otherwise `null`), nullable `maxTempC` (`-100..=300`) and `maxWearPct` (`0..=100`), and deduplicated `warnCodes` from the seven existing Disk warning constants.
- `storage`: decimal strings `captureUsageBytes`, `captureArmedBytes` (`u64 >= 1`), `logsUsageBytes` and `logsArmedBytes` (`u64 >= 1`), plus booleans `capturePending`, `logsPending`, `pending` (`capturePending || logsPending`) and `hasProposal`. `proposal_id`, proposal paths, log filenames and `os_err` are omitted.

The [host](PLUGINS.md#disk-preview) sends private raw payload `preview-v1` to `strata.disk` via `invoke_raw` (worst-case compact internal JSON ~565 B `<= 940 B` `MAX_FRAME_JSON_BYTES`) and reads `strata.pulse` via `live-v1`. Public `PluginHost::call` rejects `preview-v1`. No external SDK, platform adapter or history format changes.

<a id="shared-persistence"></a>

## 092 · Shared persistence and optional dependency sources

Authenticated desktop command `shared-persistence` enforces exact key counts per operation:

- `op: "open"` (**6 keys**): `{ command, op: "open", securityPid, servicesPid, startupPid, kind }`. `reader` and `flaggedOnly` are forbidden on `open`; every `open` initializes `flaggedOnly = false`. At least one of `servicesPid` or `startupPid` must be non-null, and all non-null PIDs must be distinct positive integers. `kind: "service" | "driver"` requires `servicesPid != null` and `kind: "startup" | "task"` requires `startupPid != null` (otherwise HTTP 400 `invalid_input`).
- `op: "page"` (**9 keys** single-reader / **10 keys** multi-reader with `reader`): `{ command, op: "page", securityPid, servicesPid, startupPid, sample, kind, flaggedOnly, offset, reader? }`. Zero-resample server-side pagination (24 rows per page); paging calls `trust_access(false)` and never renews the idle lock.
- `op: "clear"` (**6 keys** single-reader / **7 keys** multi-reader with `reader`): `{ command, op: "clear", securityPid, servicesPid, startupPid, sample, reader? }`. Duplicate clears are harmless and return `{"ok":true}`.
- **Error mapping**: invalid key counts or fields, zero/duplicate/all-null PIDs, `reader` on `open`, cross-host credentials, PID mismatch, `locked`, `permission_denied` or `not_running` return **HTTP 403** `{"error":"forbidden"}`; a full 16-slot registry returns **HTTP 400** `{"error":"busy"}`; `paused`, `unavailable`, `missing`, `invalid_input`, `resource_limit` and `invalid_record` return **HTTP 400** `{"error":"<code>"}`.

Successful `PersistencePage` responses (`PAGE_LIMIT = 24`, 20 top-level keys for a single reader or 22 with `reader` (`1..=16`) and `requests` (`2..=16`) when grouped) return `sample` (`<= 80 B`), `servicesPid`, `startupPid`, `securityPid`, nullable canonical decimal strings `servicesSequence`/`servicesSampledNs` and `startupSequence`/`startupSampledNs` (`u64 > 0`, `i64 > 0`), `servicesCoverage` (`complete` | `active_only` | `partial`), `startupCoverage` (`windows` | `host_files` | `partial`), `checkedNs`, `partial`, `counts` (`services`, `drivers`, `startup`, `tasks`, `flagged`), `kind` (`all` | `service` | `driver` | `startup` | `task`), `flaggedOnly`, `total`, `matched`, `offset`, `nextOffset` and up to 24 `rows` (`PersistenceRow`). Row `flags` are restricted to **9 objective configuration flags** (never heuristic or malware verdicts): `auto_start`, `non_system_path`, `unquoted_spaces`, `config_unavailable`, `exit_nonzero`, `binary_absent`, `disabled`, `partial_read` and `machine_scope`.

`shared-dependencies` retains the existing 5-key `op: "trace"` unchanged and adds an optional **7-key** `op: "trace"` with `servicesPid: u32 | null` and `startupPid: u32 | null` (at least one non-null and distinct from `sourcePid`/`dependencyPid`). `page` and `clear` request shapes stay unchanged while the host revalidates bound optional providers on every page. Graph pages may add `servicesSequence`, `startupSequence`, `startup` coverage and `kind: "startup" | "task"` rows. Keep the existing 640 B row and 680 B page packing limits. A full page containing a 640 B row fits a 1,024 B frame even with maximum-width timestamps, three sequences, source and coverage fields.

Internal contracts live in `protocols/src/persistence_view.rs` (`#[serde(deny_unknown_fields)]` across `ServiceSample`, `ServiceFact`, `StartupSample`, `StartupFact`, `PersistenceRow` and `PersistencePage`). Because real Windows inventories (500–800 items, ~80–130 KiB) exceed the 64 KiB `MAX_SCOPE` path, the [host](PLUGINS.md#shared-persistence) transfers samples via `plugins/activity_transfer.rs` (`wire::Transfer`, `<= 1,024 B` per frame, `MAX_TRANSFER = 384 × 1,023 = 392,832 B`): `activity-v1/{take,next,clear}` from Services/Startup, `persistence-v1/{services/<chunk>,startup/<chunk>,build,page/<json>,next,forget,clear}` to Security (`<= 32` frames per 24-row page), and `services-v1/<chunk>` / `startup-v1/<chunk>` to Dependency. Host `invoke_payload` blocks all internal prefixes from public `PluginHost::call`. No external SDK or storage format changes.

## Verification and dependencies

Run `cargo test --locked -p winstrata-protocols` from the workspace with the pinned Rust and Node.js tools. A Rust observer launches a real Node peer and verifies its actual PID across the JSON round trip. Deterministic replay covers PID reuse, clock rollback and a new source epoch. The Windows-only test reads one live System log record and independently queries its record ID to check its provider and timestamp after serialization. The test uses a temporary device alias and logs no event message or user identity. [Interop tests](../../protocols/tests/interop.rs) · [Windows source test](../../protocols/tests/windows_event.rs)

A Linux x64 release microbenchmark repeatedly decoded and encoded one freshly observed 447-byte process record through the public entry points. Three batches of 10,000 round trips took 36.252, 33.771 and 36.215 ms, a median of about 3.62 µs per round trip. The run used Rust 1.100.0, a Xeon Platinum 8573C and compiler optimization barriers. It measured one in-memory sample and excluded collection, transport and persistence.

The workspace pins serde 1.0.229 with derive and serde_json 1.0.154. Cargo locks 11 registry packages including build-time macros. On 2026-11-27 their crates.io versions, checksums and withdrawal status were verified, and an OSV query for each exact version returned no listed vulnerability. Both direct crates offer MIT or Apache-2.0. The locked closure also includes memchr (Unlicense or MIT), unicode-ident (MIT or Apache-2.0, together with Unicode-3.0) and zmij (MIT). Retain applicable notices when packaging. [Cargo lockfile](../../Cargo.lock) · [serde](https://crates.io/crates/serde/1.0.229) · [serde_json](https://crates.io/crates/serde_json/1.0.154) · [OSV query](https://google.github.io/osv.dev/post-v1-querybatch/)

<a id="reload-plugin"></a>

## 093 · `reload-plugin`

Authenticated desktop sessions use `POST /command` with exactly `{"command":"reload-plugin","plugin":"strata.pulse"}`. The selected non-rescue plugin must be in scope, enabled and running or individually paused. Global pause, lock, missing grants, extra fields and Rescue block the request. HTTP 200 returns `{ok:true,plugin}`. Refresh state to confirm the instance. Access and state refusals return 403, unavailable runtimes 503 and other invalid requests 400. On failure read state again before retrying.

<a id="tray-release"></a>

## 099 · Tray release, page-ready confirmation, and in-memory UI resume

`apps/desktop` extends persisted desktop preferences (`gui.json` v1, retaining `#[serde(deny_unknown_fields)]`) with two mutually exclusive optional fields (`#[serde(default)]`):

- `tray_release_secs: Option<u32>` restricted to `{0, 60, 300, 900, 1800}` seconds (`None` with `tray_release_immediate: false` defaults to `300` for backward compatibility with older `gui.json`; any other integer including `u32::MAX` is rejected with `InvalidInput`).
- `tray_release_immediate: bool` (`skip_serializing_if = "Not::not"`). Setting `tray_release_immediate: true` together with `tray_release_secs: Some(...)` is rejected as an ambiguous mode (`InvalidInput` on `save`, `InvalidData` on `load`). Internally `TRAY_IMMEDIATE = u32::MAX` is confined to host atomic scheduling and is never serialized to `gui.json` or wire responses.

`GET /state` adds two read-only top-level fields:

- `trayRelease` (**exact 6 keys**): `{ delaySecs, configured, supported, webviewState, releaseCount, lastReleasedUnixMs }`
  - `delaySecs`: `"immediate" | 0 | 60 | 300 | 900 | 1800` representing the effective release mode (`0` keeps WebView2 in memory after hide-pause).
  - `configured`: boolean (`tray_release_immediate || tray_release_secs.is_some()`).
  - `supported`: boolean (`true` on Windows; `false` on non-Windows/Linux).
  - `webviewState`: Windows lifecycle state in `"attached" | "hidden_paused" | "releasing" | "released" | "unavailable"`; fixed `"unsupported"` on non-Windows/Linux.
  - `releaseCount`: non-negative integer count of completed tray WebView2 releases in the current desktop session.
  - `lastReleasedUnixMs`: canonical unsigned decimal millisecond timestamp string (`string | null`, no leading zeroes or `+` sign, validated against `u64::MAX`), aligned with this document's scalar precision rules.
- `uiResume`: `null` when unset, locked (manual or automatic idle lock), or storage is not `Ready`; otherwise **exact 3 keys** `{ route, sidebarCollapsed, pluginFilter }` (`pluginFilter` defaults to `"all"` when omitted on `set-ui-resume`; non-destructive read consumed once on authenticated reopen).

Authenticated `POST /command` (requiring a valid session cookie and preserving the existing `enable`/`grant`/`rescue` HTTP 403 denylist) adds four commands:

- `tray-hide` (**exact 1 key**: `command`): `{ "command": "tray-hide" }`. Requires `!close_pending && cfg!(windows)` and an unconfirmed hidden epoch; returns **HTTP 200** `{"epoch":"<decimal u64>"}`, otherwise **HTTP 403** `{"error":"forbidden"}`.
- `tray-ready` (**exact 2 keys**: `command`, `epoch`): `{ "command": "tray-ready", "epoch": "<canonical decimal u64>" }`. Requires `!close_pending && cfg!(windows)` and exact match to the current unconfirmed hide epoch; marks the hidden page ready for delayed/immediate release and raises `delay_dirty` (**HTTP 200** `{"ok":true}`), otherwise **HTTP 403** `{"error":"forbidden"}`.
- `set-tray-release` (**exact 2 keys**: `command`, `delaySecs`): `{ "command": "set-tray-release", "delaySecs": "immediate" | 0 | 60 | 300 | 900 | 1800 }`. Invalid `delaySecs` values return **HTTP 400** `{"error":"invalid_record"}`; non-Windows hosts (`!cfg!(windows)`), unauthenticated requests, missing keys or extra keys return **HTTP 403** `{"error":"forbidden"}`. On Windows, persists `preferences.tray_release_secs` / `preferences.tray_release_immediate` to `gui.json`, updates `TrayLifecycle.delay_secs` and raises `delay_dirty` so hidden windows reschedule immediately.
- `set-ui-resume` (**exact 3 keys** without `pluginFilter` or **exact 4 keys** with `pluginFilter`): `{ "command": "set-ui-resume", "route": "<OFFICIAL_ROUTES>", "sidebarCollapsed": bool, "pluginFilter"?: "all" | "implemented" | "planned" | "opted_in" }`. Stored strictly in process memory (never written to disk). `route` must match the static allowlist `OFFICIAL_ROUTES` (19 static routes from `packages/ui/compose/entry.tsx`: `/`, `/analytics`, `/history`, `/history/pulse`, `/plugins`, `/activity`, `/activity/shared`, `/activity/dependencies`, `/activity/security`, `/telemetry`, `/network`, `/disks`, `/service`, `/self-usage`, `/settings`, `/scripts`, `/filters`, `/tags`, `/storage`), rejecting query strings, dynamic paths, search text, passphrases or snapshot tokens.
- **Lock-state clearing and error mapping**: Explicit `vault-lock`, `choose-location`, non-`Ready` storage, or an automatic idle vault lock observed in `Shared::check_monitor()`, `GET /state` or `set-ui-resume` (`!core.protection().is_ok_and(|p| !p.locked)`) immediately clears `ui_resume = None` so `GET /state` returns `"uiResume": null`. Calling `set-ui-resume` while locked, while storage is not `Ready`, unauthenticated, or with missing/extra keys returns **HTTP 403** `{"error":"forbidden"}`; invalid route, non-boolean `sidebarCollapsed` or invalid `pluginFilter` values return **HTTP 400** `{"error":"invalid_record"}`.

Native plugin wire frames, the external SDK and Core storage formats are unchanged. See [Frontend tray release behavior](FRONTEND.md#tray-release).

<a id="archive-v1"></a>

## Plan 101 (U05-C) · Authenticated `archive-v1` desktop command

Authenticated `POST /command` accepts `{"command":"archive-v1","request":{...}}` (`apps/desktop/src/archive.rs`, `#[serde(deny_unknown_fields)]`) for [per-app archives](APPS.md#app-archive), [shared DLL bidirectional lookups](DEPENDENCY.md#app-archive) and [pin protection](STORAGE.md#pin-protection). No fake data injection action is exposed, and no external SDK, plugin frame limit or `Hybrid` binary format changes.

### HTTP boundary and error codes

- Missing session cookie → HTTP `403`.
- Request payload `> 16 KiB` → HTTP `413`.
- Malformed JSON, unknown fields or unknown `action` → HTTP `400 {"error":"invalid_record"}`.
- Valid requests → HTTP `200`: success `{"ok":true,"result":{...}}`; rejection `{"ok":false,"code":"unavailable"|"locked"|"permission_denied"|"invalid_input"|"not_found"|"revision_conflict"|"stale_preview"|"unsupported_version"|"resource_limit"|"busy", ...}` (`revision_conflict` always includes `"current_revision": u64`).
- Empty workspace (`StorageState != Ready`) returns `unavailable` with zero `pins.json` and zero `plugins/` creation; locked vault (`protection().locked == true`) rejects all 9 actions with `locked`; unknown `pins.json` `schema_version != 1` returns `unsupported_version` with zero overwrite across all actions.

### Frozen scalar encoding

- **Canonical signed `i64` decimal string** (permits negative values and `"0"`, strictly requires `ns.to_string() == raw`, rejecting leading zeroes, whitespace and `+`): all `*_ns` timestamps (`min_unix_ns`, `max_unix_ns`, `first_seen_ns`, `last_seen_ns`, `started_unix_ns`, `ended_unix_ns`, `deleted_at_ns`, `expires_at_ns`, `created_at_ns`, `released_at_ns`, `precision_ns`).
- **Canonical unsigned `u64` decimal string** (`v.to_string() == raw`): `commit`, `sequence`.
- **Hexadecimal string**: `volume_serial` (16-hex), `file_id_128` (32-hex), `preview_hash` (16-hex).
- **Non-negative safe integer `number` (`0..=Number.MAX_SAFE_INTEGER`)**: all byte sizes (`primary_bytes`, `read_bytes`, `write_bytes`, `exclusive_bytes`, `shared_referenced_bytes`, `logical_bytes`, `actual_bytes`, `global_shared_logical_bytes`, `global_shared_actual_bytes`, `saved_bytes`, `pending_bytes`, `estimated_bytes`) and counts, depths, revisions, durations and generations (`revision`, `current_revision`, `monotonic_duration_ms`, `lifecycle_gen`, `app_count`, `depth`, etc.). Global shared bytes deduplicate once per `(volume_serial, file_id_128, lifecycle_gen)`; frontend `archive-query.ts` validates `Number.isSafeInteger(v) && v >= 0`.

### Nine `archive-v1` actions

| Action | Request fields & bounds | Key response fields |
|---|---|---|
| `apps_list` | `text?` (`<= 128 B`), `confidence?`, `status?` (`saved` \| `pending` \| `gap`), `min_unix_ns?`, `max_unix_ns?`, `cursor?` (`<= 256 B`), `limit` (`1..=50`) | `commit`, `pending_included`, `pending_count`, `global_shared_file_count`, `global_shared_logical_bytes`, `global_shared_actual_bytes`, `unauthorized_excluded`, `next_cursor`, `apps[]` (identity, `identity_confidence`, session/segment/action/byte totals, `exclusive_bytes`, `shared_file_count`, `shared_referenced_bytes`, `first_seen_ns`/`last_seen_ns`, `status`, `pinned`, structured `summary_facts`) |
| `app_detail` | `app_id` (`<= 256 B`), `sessions_cursor?`, `sessions_limit` (`1..=50`), `facts_limit` (`1..=50`) | `commit`, `pending_included`, `profile` (`versions[]`, `active_pin_ids`, identity & bytes), `sessions_next_cursor`, `sessions[]` (`boot_id`, `pid`, `started_unix_ns`, `ended_unix_ns`, `monotonic_duration_ms`, `sealed`, parent/child IDs, `segments[]` with `is_amendment`/`amendment_of`/`overflow_ref_count`), `key_facts[]`, `files[]` (per-file `verb`, `direction`, `file_state`, `relation_state`, `shared`, `shared_app_count`) |
| `shared_files` | `text?` (`<= 128 B`), `shared_only: bool`, `include_deleted: bool`, `cursor?`, `limit` (`1..=50`) | `commit`, `pending_included`, `global_shared_file_count`, `global_shared_logical_bytes`, `global_shared_actual_bytes`, `unauthorized_excluded`, `next_cursor`, `files[]` (`file_obj_id`, `path`, `path_aliases`, `volume_serial`, `file_id_128`, `lifecycle_gen`, `logical_bytes`, `actual_bytes`, `file_state`, `deleted_at_ns`, `runtime_hint`, `app_count`, `shared`, `active_ref_count`, `stale_ref_count`, `status`, `pinned`) |
| `file_relations` | `file_obj_id` (`<= 256 B`), `direction?` (`both` \| `in` \| `out`), `verb?`, `include_stale: bool`, `cursor?`, `limit` (`1..=50`) | `commit`, `pending_included`, `file` (single shared object metadata + `pinned`), `next_cursor`, `relations[]` (`rel_fact_id`, `app_id`, `app_name`, `verb`, `direction`, `source`, `first_seen_ns`, `last_seen_ns`, `action_count`, `state: active\|stale_deleted`, `confidence`, `evidence`, `status`) |
| `pin_list` | `{action:"pin_list"}` | `schema_version: 1`, `revision`, `persisted`, `active_count`, `expired_count`, `released_count`, `pins[]` (`PinRecord`) |
| `pin_preview` | `root_id` (`<= 256 B`), `depth` (`0..=3`), `relation_kinds` (`<= 8`, each `<= 32 B`), `min_unix_ns?`, `max_unix_ns?`, `expires_at_ns?` | Read-only: `preview_hash` (16-hex), `root_id`, `root_kind`, `root_label`, `depth`, `matched_*`, `total_records`, `saved_bytes`, `pending_bytes`, `estimated_bytes`, `already_pinned_overlap`, `truncated`, `unauthorized_excluded`, `cannot_recover_dropped: true`, `does_not_grant_delete_or_capture: true`, `sample_items[]` |
| `pin_create` | `expected_revision`, `preview_hash` (16-hex), `root_id`, `depth`, `relation_kinds`, `min_unix_ns?`, `max_unix_ns?`, `expires_at_ns?`, `note?` (`<= 120 B`) | `created_pin_id`, `store` (`PinStoreView`); enforces `preview_hash` (`stale_preview`), `expected_revision` (`revision_conflict`), `MAX_PINS = 32` and `<= 60 KiB` pre-write check (`resource_limit`) |
| `pin_release` | `expected_revision`, `pin_id` (`<= 64 B`) | `released_pin_id`, `deleted_history_records: 0`, `store` (`PinStoreView`) |
| `pin_inspect` | `record_id` (`<= 256 B`) | `record_id`, `pinned`, `active_pin_ids[]`, `nearest_expiry_ns` |

When integrated with U05-B, `Core::archive_*` feeds `pending_tail_for_hybrid(&hybrid, None)` into `ArchiveTailView` without duplicating `write_buffer.rs`, exposing live `pending_included` and per-item `saved`/`pending`/`gap` states.
