# StrataRules 只读规则引擎插件（计划 039）

[English](../../architecture/RULES.md) · [索引](../INDEX.md) · [插件契约](PLUGINS.md) · [计划 039](../roadmap/PLAN.md#pr-039)

`strata.rules`（`winstrata-strata-rules`，`PL-12`）以严格只读方式运行用户自定义可视化规则、多源关联窗口、数值/字符串阈值、冷却防抖与本机通知队列，且零内置预设（`presets: 0`）。

## 能力与只读契约

| 能力 | 操作 | 不变量 |
|---|---|---|
| `rules.manage` | `create`、`list`、`get`、`toggle`、`delete`、`export`、`import` | 零内置预设。创建和导入时均严格拒绝任何非只读动作（`kill`、`delete`、`exec`、`block`、`rescue` 等，返回 `read_only_violation`）。导入导出路径由 Core 核验位于已授权根目录内，禁止路径穿越与重解析点。 |
| `rules.eval` | `ingest` | 对事件前缀、条件比较（`eq`/`neq`/`contains`/`gt`/`gte`/`lt`/`lte`）、滑动时间窗多源关联（`min_hits`、`window_sec`、`distinct_sources`）和冷却时间求值。严格只读（`system_writes: 0`）。 |
| `rules.notify` | `list`、`ack`、`summary` | 分页查看并确认 `notify` 规则产生的本机通知队列（响应严格 `<= 1,024` 字节）。 |

## 事件投影

通过宿主单调 `rules_sequence` 向共享 `EventBus` 投影：`rules.updated`、`rules.triggered`、`rules.notified`。
