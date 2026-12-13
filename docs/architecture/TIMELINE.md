# StrataTimeline Plugin (Plan 041)

[简体中文](../zh-CN/architecture/TIMELINE.md) · [Index](../INDEX.md) · [Plugins](PLUGINS.md) · [Plan 041](../roadmap/PLAN.md#pr-041)

`strata.timeline` (`winstrata-strata-timeline`, `PL-14`) provides multi-track historical timelines, zoom bucketing, explicit gap and confidence markers, provenance source jumps, strictly analysis-only historical playback (`system_side_effects: 0`), and authorized JSON/CSV range exports.

## Capabilities & Host Boundary

| Capability | Operations | Invariants |
|---|---|---|
| `timeline.query` | `load`, `page`, `jump` | Core opens `Hybrid` under `trust_unlocked()` and stages the authorized `[start_ns, end_ns]` event window (`<= 1,024` records) into private plugin state. Preserves `Record::Gap` markers, `observed`/`inferred`/`unknown` confidence, zoom bucket counts, and exact provenance jump pointers. |
| `timeline.playback` | `start`, `step`, `seek`, `status` | Strictly analysis-only cursor over historical records (`analysis_only: true`, `system_side_effects: 0`). Never mutates processes, files, registry, or system state. |
| `timeline.export` | `range` (`json` / `csv`) | Core verifies `dest_path` inside authorized `CollectionScope` roots (rejecting traversal, symlinks, and Windows reparse points). Writes deterministic JSON or RFC-4180 CSV range exports. |

## Events

Projected onto Core's shared `EventBus` with monotonic `timeline_sequence`: `timeline.queried`, `timeline.exported`.
