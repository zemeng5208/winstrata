# StrataDependency

[简体中文](../zh-CN/architecture/DEPENDENCY.md) · [Plugin host](PLUGINS.md) · [034 tests](../records/STATUS.md#pr-034) · [OI-066](../records/OPEN_ITEMS.md#oi-066)

## What a result means

Open Program dependencies from Processes & Activity or from StrataProcess or StrataDependency details in Plugins. Choose the program folder and process scope, enable both plugins and start live monitoring. Select List running programs, choose 1 to 8 files or add a stopped local program by full path. Select Check dependencies. The check never launches these programs.

Use Shared only or enter a library name. Program numbers and paths distinguish files with the same name. Close one program normally without changing the selection. Select Check again and compare to inspect loaded links and changes to previous same-folder files. The page distinguishes access problems, missing running instances and incomplete coverage. Clear the selection and results at any time.

| Evidence | Interpretation |
|---|---|
| Image | The zero-based application index follows the requested path order. Zero observed instances means no matching image was visible at the sample time. A matching name alone cannot identify a process. |
| Process | A sample-local ID binds an exact image path to a PID and observed start time. A missing start time makes the record partial. |
| Module | Each distinct reported path gets an ID. The reply exposes its leaf name, process IDs within the graph and distinct application indices. Two programs using the same path count as shared. Twelve instances of one program still count as one user of the module. |
| Collision and runtime hint | Equal names at different paths are a possible conflict. Names suggest a runtime family. Neither proves incompatibility, publisher, version or installation ownership. Consult [StrataTrust](TRUST.md) separately for file evidence. |
| Service or driver | A same-snapshot PID links a service to a process. A separate Windows SCM sample links an exact configured binary to an image, including stopped services and driver entries. Its state and timestamp are independent. Neither implies exclusive ownership. |
| Prior mapping | With an unchanged selection and unrestricted file types, the next trace checks metadata only for previously loaded direct siblings of the image. Only file-not-found yields `missing`. Denial, links and non-files yield `unknown`. A present file absent from the selected processes may be a remnant. Other users and other software can still need it. There is no deletion operation. |

No executable is parsed or loaded by the collector. Dependencies never seen at runtime, static imports, version compatibility, installation provenance and system-wide removal safety cannot be inferred. Plan 035 covers software sessions. The current comparison is in memory and covers one preceding sample.

## Host contract

Use the existing `PluginHost::call` capability `dependency.inspect`. The native `strata.dependency` program is disabled by default. Both caller and provider must be running with `history.read`. A different caller must also hold `plugin.call`. The host checks the unlocked workspace, selected roots, file types, process selection and any tighter live scope before each call. Each selected path must be an existing regular local file. The host reuses the [033 inspection boundary](TRUST.md) and checks file identity, length and modification time before and after the reply. It never forwards the identity fields. The collector receives the actual caller from the host.

1. Send `{"op":"trace","paths":[...]}` with one to eight distinct absolute paths. The payload, including the host's private context on the forwarded request, must fit 1,024 UTF-8 bytes.
2. Read `rows`, `sample`, `sampledNs`, `source`, `services`, `partial`, `total` and `next`. Times and the opaque sample token are strings. Each reply fits 1,024 bytes. When `next` is not null, send `{"op":"page","paths":[...],"sample":"…","offset":N}` using the same ordered paths and that offset. A page never triggers a new system sample.
3. A new trace replaces the cursor. Cross-plugin reauthorization and caller restart require a fresh baseline. Pause, disable, a detected scope change, lost authorization or a detected image replacement invalidate the cached selection. Reauthorize and start a new trace after `missing`. A locked vault rejects requests. No graph history is written to disk.

The host retains one ordered selection for a trace. For every page the caller must still send the paths, sample and offset. Core checks the same canonical paths, any Windows aliases, caller, sibling policy and file generations again. The internal request sent to the provider contains only the verified caller, sample token and offset. The provider rechecks the caller and token against its current graph. This keeps a trace near the request limit pageable without changing either 1,024-byte limit. [ERR-087](../records/modules/strata-dependency.md#err-087).

Losing a required grant on the caller or provider ends the sample. Changing an unrelated plugin’s grants or denying its request leaves the current query intact. If verification finds a selected image missing, restoring that same file requires a fresh trace. Rejecting an older token leaves the newer sample available. See [ERR-088](../records/modules/strata-dependency.md#err-088) and [ERR-089](../records/modules/strata-dependency.md#err-089).

## Limits and platform coverage

Reuse [kernel process samples](SERVICE-KERNEL.md) with at most 64 modules per process. Keep up to 64 matching processes, 256 unique module paths, 256 local associations and 512 rows. Names over 160 bytes and oversized rows are omitted with the partial flag. Consult both the partial flag and the service coverage field before drawing conclusions. Paths are compared exactly on Linux and with local drive prefix normalization and ASCII case folding on Windows. Windows also matches the original short path validated by the host and its direct siblings. Other aliases and non-ASCII case variants can remain distinct.

Linux reuses the cgroup mapping from procfs for active service units. It cannot derive configured driver paths. On Windows the standalone path releases its process snapshot before reading service and driver configuration with [StrataServices](SERVICES.md). Ambiguous unquoted paths are skipped. No elevated helper, service registration, driver load, persistence, network request or background polling is involved.

<a id="shared-modules"></a>

## 085 · Read the next Process sample

The desktop requests only selected Process and Dependency instances through the current user's host. Existing native callers retain standalone capture. The desktop no longer asks Dependency for a second machine snapshot. Listing programs and checking dependencies are separate user actions, with a new scan for the list and the option to join an [in-flight scan](PROCESS.md#module-projection) completing after the check starts. The graph identifies its actual snapshot by `processSequence` and `sampledNs`. Windows configuration evidence keeps its own timestamp.

The Windows shared path uses an [internal preparation request](PROTOCOLS.md) to overlap configuration reading with process sampling. Dependency acknowledges the selection and the host immediately requests modules from Process. Dependency reads SCM once on its existing thread via StrataServices, retains bounded matching rows and coverage, then releases the full catalog. It never receives the full process table. Configuration time can precede process scan completion. Discard staged results on mismatch, failure, clear, pause or replacement. See [ERR-163](../records/modules/core.md#err-163).

- [Authorization and commands](PLUGINS.md#shared-dependencies) require the same user, workspace, monitoring scope, accepted manifests and two running instances. File types, software names and real process names apply. Preserve the verified original spelling under short roots. Recheck the original and expanded targets on inspection. See [ERR-162](../records/modules/desktop.md#err-162). Match complete aliases before using a sibling directory for libraries. See [ERR-166](../records/modules/strata-dependency.md#err-166).
- The [projection](PROCESS.md#module-projection) gives the analyzer selected processes, module references and associated services. Ordinary plugins cannot supply snapshots, callers, comparison flags or transfer chunks. Dependency still computes shared use, name collisions, runtime hints, same-folder changes and configuration links. The table shows library names without exposing arbitrary module paths.
- Every page checks providers, file identity, scope, lock, sequence, time and graph cursor. Paging neither samples nor renews the idle lock. Display only a fully received graph with its original partial-coverage flag. Discard responses after navigation, hiding, cancellation, lock or replacement. Clear by graph identity so an old page cannot clear a newer sample. Compare only files selected in the same order with matching identities. A changed selection starts a new baseline.

<a id="dependency-readers"></a>

## 086 · Independent readers in one group

Reuse the [081 registry](PLUGINS.md#activity-readers) and [desktop contract](PROTOCOLS.md#dependency-readers). At most 16 outstanding registrations per host cover Activity, program lists and dependency graphs together. Match the operation and both instances for lists. For graphs also require identical ordered request content. Different order, alias spelling or case creates a separate group. Each request retains the 1,024-byte limit. Registration does not inspect files, run programs or grant privileges.

- A program list admits readers until immediately before `take`. A graph fixes its group before preparing services and requesting modules. Later groups require another real observation. Windows checks the configuration once and keeps its actual timestamp. File checks and plugin calls stay inside the host boundary and outside the registration lock.
- Recheck host, permissions, scope and running instances for every recipient. Keep one graph in the original provider. Each additional reader obtains page zero from that graph. Check paths, file identity, sequence and timestamp on every page. Readers have separate offsets and cannot continue after release. Unclaimed tickets retain the original three-second budget. Clear the graph after the final reader releases it. If all remaining tickets are abandoned, the next host status check or read clears it. Shutdown also releases it.
- Changes to the selection, a new measurement, lock, revocation, pause or instance replacement invalidate affected results. A reader number distinguishes requests inside a trusted desktop session. It conveys no access across users. Preserve direct queries and ordinary plugin calls. Deselecting Process or Dependency advances the authorization generation. Reselecting cannot revive old pages. Unrelated plugin choices and an invalid offset from another reader preserve valid pages.

<a id="program-details"></a>

## 089 · Optional program sizes and PIDs

The normal program list, manual path and graph work with Process and Dependency alone. [Requesting details](PROTOCOLS.md#program-details) also needs Apps. One action registers both views together. The host independently authorizes each and requires the same Process sequence, sampling time and reader count before returning both. A mismatch delivers neither view to that caller.

Match by full path. Keep distinct directories separate. Preserve unknown allocation and mark missing details as partial. The list cannot expose the Apps projection to a plain reader. An Apps exit discards its extra fields without releasing the separate graph. Continue to validate later module and service queries against their own observation times and selections.

<a id="shared-persistence"></a>

## 092 · Optional shared Services and Startup sources

[Shared persistence](PLUGINS.md#shared-persistence) keeps the existing 5-key `shared-dependencies` `op: "trace"` 100% unchanged and adds an optional 7-key form carrying `servicesPid: u32 | null` and `startupPid: u32 | null` (at least one non-null and distinct from `sourcePid`/`dependencyPid`). Both optional checkboxes default to off on `/activity/dependencies` so 085/086/089 behavior stays intact.

- When `servicesPid` is non-null, Windows **skips `prepare`** (eliminating the duplicate `winstrata_strata_services::capture()` SCM enumeration inside `strata.dependency`) and receives the shared `ServiceSample` via host-only `services-v1/<chunk>`. When a concurrent `shared-persistence` request targets the same `servicesPid`, cross-consumer pairing delivers the exact same `servicesSequence` to both consumers from one SCM capture.
- When `startupPid` is non-null, the host delivers the shared `StartupSample` via host-only `startup-v1/<chunk>`. Both Windows and Linux parse executable paths strictly by quoted or non-space token boundaries (never guessing unquoted paths containing spaces) to emit `kind: "startup" | "task"` association rows.
- `Graph::page(offset)` · Keep the existing 640 B row and 680 B page packing limits. A full page containing a 640 B row fits a 1,024 B frame even with maximum-width timestamps, three sequences, source and coverage fields.
- Host `invoke_payload` blocks public `services-v1/` and `startup-v1/` calls (`permission_denied`). `services_generation` and `startup_generation` stay separate from pure-process `graph_generation`, so pausing, revoking or losing Services or Startup invalidates only graphs bound to that optional source and leaves pure Process+Dependency queries intact. See [protocol](PROTOCOLS.md#shared-persistence).

<a id="app-archive"></a>

## Plan 101 (U05-C) · Shared DLL single version, bidirectional relations and single global accounting

When multiple applications load or reference the same DLL or shared file, U05-C (`core/src/app_archive.rs`) persists one canonical object version and directed metadata relations over the existing `Hybrid` format (zero changes to `Hybrid::Relation` or `core/src/platform/*`):

- **Single shared object version**: one `shared-file` `ObjectRecord` (`id = "file:<vol_hex>:<file_id_hex>:<lifecycle_gen>"`) per physical file identity `(volume_serial, file_id_128, lifecycle_gen)` obtained via existing `core::file_identity(&file)` strictly on `SearchScope`-authorized read-only handles. It stores canonical `path`, `path_aliases` (hard links / path moves, cap 16), `volume_serial` (16-hex), `file_id_128` (32-hex), `lifecycle_gen: u32`, `logical_bytes: u64`, `actual_bytes: Option<u64>`, `file_state` (`present` | `deleted` | `unknown`), `deleted_at_ns: Option<i64>`, `runtime_hint`, `source`, `confidence` and `evidence`.
- **Anti-`file_id`-reuse separation**: after a file is marked `deleted`, creating a new file at the same path or reusing `(volume_serial, file_id_128)` with new lifecycle evidence increments `lifecycle_gen` so the new file forms a distinct object version and never merges into historical deleted versions.
- **Bidirectional directed metadata relations**: each app–file link writes a topological edge `Hybrid::Relation { from: app_id, kind: verb, to: file_obj_id }` with distinct verbs `creates_file`, `uses_shared_file`, `modifies_file` and `deletes_file` (same endpoints performing different actions are never conflated), paired with a `relation-fact` `ObjectRecord` (`id = "relfact:<fnv1a_16hex>"`) linked via `rel_evidence` and `rel_target`. Each `relation-fact` records `from_id`, `to_id`, `verb`, perspective-projected `direction` (`out` | `in`), `source`, `first_seen_ns`, `last_seen_ns`, `action_count: u64`, `state` (`active` | `stale_deleted`), `confidence`, `evidence` and the target `"path"` anchor. Every read enforces dual-endpoint authorization `allows(from_obj) && allows(to_obj)`.
- **Forward and reverse lookup**: querying an application (`app_detail`) lists every created, shared, modified and deleted file with `shared`, `shared_app_count`, `exclusive_bytes` and `shared_referenced_bytes`; reverse lookup on a shared DLL (`shared_files` / `file_relations`) returns every associated application (AppA, AppB, …) with independent source, timestamps, action count and active/stale state.
- **Single global byte accounting**: cross-app totals (`global_shared_logical_bytes`, `global_shared_actual_bytes`) deduplicate strictly by `(volume_serial, file_id_128, lifecycle_gen)` so a shared DLL used by N apps is counted **once** globally (all byte values stay within `0..=Number.MAX_SAFE_INTEGER`). Each application entry separately reports `exclusive_bytes` and `shared_referenced_bytes` clearly labeled as shared references counted once globally.
- **Deleted target preservation**: deleting a shared DLL updates `shared-file.file_state = "deleted"`, sets `deleted_at_ns`, and transitions associated `relation-fact.state = "stale_deleted"` without removing objects or edges, preserving stale historical references for both forward and reverse queries.
- **Built-in navigation**: Program dependencies (`packages/ui/compose/dependency-reading.tsx`) adds one read-only `<Link to="/history/apps">` to inspect persisted [per-app archives and shared files](FRONTEND.md#app-archive) without automatic commands or `enable`/`grant` literals.
