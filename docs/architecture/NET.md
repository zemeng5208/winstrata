# Network plugin

[简体中文](../zh-CN/architecture/NET.md) · [Index](../INDEX.md) · [Plugin host](../../core/src/plugins/mod.rs) · [Plan 031](../roadmap/PLAN.md#pr-031)

Plan 031 is the official plugin `strata.net` in `plugins/strata-net`. The display name is StrataNet (`PL-02`). The program is `winstrata-strata-net`. It uses the existing native frame protocol: absolute `--manifest` and `--state` paths, one JSON frame at a time, and keeps raw packet bytes inside Core's `PacketLedger` without shipping packet payloads across plugin stdio frames.

## Registration and lifecycle

`PluginHost::open` registers `strata.net` only when `winstrata-strata-net` is a regular file beside `winstrata-runtime`. The seeded entry is `builtin`, version `1.0.0`, `rescue: false`, and stays disabled until enabled. Its capabilities are `net.observe`, `net.topology`, `net.discover`, `net.policy`, `net.tag`, and `net.export`. Its permissions are `event.publish`, `storage.private`, `history.read`, and `plugin.call`. It declares events `net.flow`, `net.interface`, `net.topology`, `net.discovery`, and `net.gap`. Third-party `install` still returns `builtin_closed`, `uninstall` returns `builtin_retained`, and when the binary is absent `enable` returns `implementation_absent`.

Enable starts the `winstrata-strata-net` child process. Pause and resume keep the process and honor host budget throttling. Disable and stop reply cleanly, write `joined` to the private `released` file, flush only aggregate `stats.json`, and exit 0. A `fault` frame exits with code 7 and is isolated from sibling plugins.

<a id="net-counters"></a>

## 096 · Network counters

Enable Net in Plugins, select an interface in Settings, start Live and open Network. Inspect the observation count, last reported save state and oldest unsaved time. Refresh status and Save now do not observe, change policy or initiate discovery. Check workspace access and free space on failure.

Use the ordinary [U05 persistence interval](../roadmap/UPGRADE.md) for fixed aggregate fields. A monotonic deadline starts with the oldest pending count and stays fixed for 300 seconds. Settings, authorized discovery counters, explicit save, pause and exit can commit sooner. Forced exit can lose pending counts. On failure, keep the in-memory totals and oldest time and suspend timer retries. Unconfirmed data may be lost if storage fails or the process closes.

The bridge accepts only the active process ID. With authorization, scope, nonempty interface selection and lock state checked, it maps `net-stats-status` and `net-save-stats` to fixed `net.observe` modes `stats_status` and `save_stats`. Counts and nanoseconds are strings. Workspace changes, locking, revocation and process replacement discard the old view.

The host supplies the allowed interfaces. A request can narrow a nonempty selection. The scope covers interfaces, routes, neighbors, DNS and connections. A scope change invalidates the old snapshot and topology. `Snapshot::process_owners` resolves names and start times for current endpoint PIDs. An empty set skips enumeration. No results are cached across observations or used to infer exit. Full Windows system sampling is unchanged.

Keep private `stats.json` v1 within 4,096 bytes. Only a missing file is initialized. Corrupt, unknown, inaccessible or unexpected contents block replacement. Sync a private temporary file in the same directory, check previous bytes and rename. Identical content requires verification only. No connection details, topology or raw packets are stored. [OI-025](../records/OPEN_ITEMS.md#oi-025) remains open.

The Net runtime takes an exclusive lock on the empty private `stats.lock` file before opening counters. It holds the lock until exit. A reload ends the previous instance before reopening under the original grants. Separate workspaces remain independent. Changes to the statistics file by other programs are still checked as content conflicts.

## Observation, attribution, and protocol classification

`net.observe` runs user-mode interface and IPv4/IPv6 TCP/UDP table collection via `winstrata_kernel::Observer::collect`, enriched with:

- **Process identity**: verified process ID, process start time, and executable image name (`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, `GetProcessTimes`, and `QueryFullProcessImageNameW` on Windows; `/proc/<pid>/stat` and `/proc/<pid>/comm` on Linux). Self-traffic from Core, the plugin host, or the `strata.net` process itself is suppressed intentionally (`suppressed_self`).
- **Host collection scope and visibility**: interface allowlist (`scope_interfaces` configured through `PluginHost::set_collection_scope`), system proxy state (`HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` on Windows; environment proxy variables on Linux), elevation and Windows Firewall profile visibility (`TokenElevation` and `HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy` on Windows; kernel `sysfs` and `/proc/net` on Linux).
- **Wire header classification (`proto.rs`)**: protocol labels (`dns`, `http`, `tls`, `quic`, `icmp`, `icmpv6`, `tcp`, `udp`, `plain`, `encrypted`) are derived strictly from packet/datagram headers and payload signatures. Port numbers (including `443` or `80`) never manufacture encryption or application protocol claims. Unaccessible raw sockets record explicit `capture_inaccessible` / `driver_image_absent` gaps.
- **Filter vs budget vs scope accounting**: intentional exclusion rules (`filtered_count`), out-of-scope interfaces (`unselected_count`), and resource budget pauses/drops (`budget_paused`, `budget_lost_count`, and `net.gap` events) are counted separately from self-suppression so intentional filtering is never misreported as collection loss.

## Topology and default-off authorized discovery

`net.topology` builds a bounded in-memory graph of local host, interfaces, routing/gateway entries (`GetIpForwardTable` on Windows; `/proc/net/route` on Linux), ARP/neighbor entries (`GetIpNetTable` on Windows; `/proc/net/arp` on Linux), and active remote endpoints. Every edge explicitly records confidence (`observed` vs `inferred`) and visibility gaps (`driver_image_absent`, `physical_switch_ports_unobservable`, `lan_broadcast_unobserved`, `capture_inaccessible`, `loopback_raw_capture_unavailable`).

`net.discover` is disabled by default (`discovery_disabled`) and does not perform background scanning. When explicitly enabled with an authorized private or loopback CIDR prefix (`>= /24`), discovery reads local ARP/neighbor tables and runs strictly bounded read-only probes (`<= 16` hosts/probes per cycle, `<= 4` TCP connect probe ports, short timeout), rejecting public/WAN ranges and performing zero packet injection or credential/exploit attempts.

## Zero untagged disk writes, selective capture, and PCAPNG export

Live raw packets remain strictly inside Core's bounded `PacketLedger` in RAM (default policy `memory_only`, opt-in `tagged_only`, configurable cap `256` to `16,777,216` bytes, default `262,144` bytes). `all` / `persist_all` requests are rejected (`policy_rejected`). Disabling tags does not enable full packet persistence.

Under [OI-025](../records/OPEN_ITEMS.md#oi-025), untagged raw packets and untagged connection metadata (`IP`, domain, process, ports, flow history, topology nodes/edges, and discovered devices) stay exclusively in memory and are never written to disk, including temporary files. The private plugin state file `stats.json` (created on Windows with the same explicit owner and protected DACL `O:<user>D:P(A;;FA;;;<user>)` Core uses for private files) persists only aggregate numeric counts and policy settings (`policy`, `cap_bytes`, `discovery_enabled`, and aggregate counters).

`net.tag` attaches a qualifying risk tag (`reason`, `source`, `confidence`, non-empty validated within 128 bytes without control characters) to an eligible complete packet in `PacketLedger` and commits it to Core `Hybrid` `captures` segments, integrating with Core capture byte accounting and [Storage plugin](STORAGE.md) confirmed cleanup. Too-late, truncated, dropped, memory-only, or invalid tags fail honestly without spilling untagged bytes. `net.export` and `Core::export_pcapng` write valid `.pcapng` files (`0x0A0D0D0A` SHB, per-linktype IDBs, and EPBs carrying `opt_comment` risk metadata) confined outside `<user>` with private DACL.

## Boundaries and open items

- [OI-025](../records/OPEN_ITEMS.md#oi-025) stays open until the owner decides whether lightweight untagged connection metadata may ever be persisted optionally under log budgets.
- Signed WFP/NDIS kernel driver `strata-net.sys` remains [OI-007](../records/OPEN_ITEMS.md#oi-007). User-mode non-loopback TLS capture in elevated/CI environments remains tracked in [OI-034](../records/OPEN_ITEMS.md#oi-034).
- [061](../records/CLIENT_061.md) connects `/network` to a running Net instance with a selected folder and interface. The page reads a passive snapshot on entry and supports manual refresh. Discovery status cannot start a scan. Windows 11 reported 134 flows and zero scans in one sample. Raw capture returned 10013 for the ordinary user.
- The full page and customizable dashboard widgets remain under [PR 042](../roadmap/PLAN.md#pr-042), MCP exposure remains [PR 045](../roadmap/PLAN.md#pr-045), sustained performance measurement remains [PR 048](../roadmap/PLAN.md#pr-048), and full end-to-end [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) remains open.

## Verification

The evidence is in the [engineering record](../records/STATUS.md#pr-031-verification).
