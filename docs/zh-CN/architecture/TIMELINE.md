# StrataTimeline 多轨时间线与回放插件（计划 041）

[English](../../architecture/TIMELINE.md) · [索引](../INDEX.md) · [插件契约](PLUGINS.md) · [计划 041](../roadmap/PLAN.md#pr-041)

`strata.timeline`（`winstrata-strata-timeline`，`PL-14`）提供多轨历史时间线、缩放分桶、显式缺口与置信度标注、来源溯源跳转、仅供分析的历史回放（`system_side_effects: 0`）以及受授权范围约束的 JSON/CSV 区间导出。

## 能力与宿主边界

| 能力 | 操作 | 不变量 |
|---|---|---|
| `timeline.query` | `load`、`page`、`jump` | Core 在 `trust_unlocked()` 门禁下读取 `Hybrid` 并将 `[start_ns, end_ns]` 授权窗口（上限 `1,024` 条）写入插件私有状态；保留 `Record::Gap` 缺口标记、`observed`/`inferred`/`unknown` 置信度、缩放分桶与精确来源跳转指针。 |
| `timeline.playback` | `start`、`step`、`seek`、`status` | 严格仅供分析的历史游标回放（`analysis_only: true`、`system_side_effects: 0`），绝不修改进程、文件、注册表或系统状态。 |
| `timeline.export` | `range`（`json` / `csv`） | Core 核验导出路径位于授权根目录内（拦截路径穿越、符号链接与 Windows 重解析点），输出 JSON 或 RFC-4180 CSV 区间导出。 |

## 事件投影

通过宿主单调 `timeline_sequence` 向共享 `EventBus` 投影：`timeline.queried`、`timeline.exported`。
