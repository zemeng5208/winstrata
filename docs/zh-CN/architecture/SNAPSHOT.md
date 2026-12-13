# StrataSnapshot 快照插件（计划 038）

[English](../../architecture/SNAPSHOT.md) · [索引](../INDEX.md) · [插件契约](PLUGINS.md) · [计划 038](../roadmap/PLAN.md#pr-038)

`strata.snapshot`（`winstrata-strata-snapshot`，`PL-11`）提供受授权范围约束的手动全量与增量快照、结构化差异视图、带完整性校验的授权导入/导出（含加密工作区明文转换显式确认），以及默认关闭且零内置预设的用户自定义自动化策略。

## 能力与宿主边界

| 能力 | 操作 | 边界与不变量 |
|---|---|---|
| `snapshot.capture` | `create`（`full` / `incremental`）、`list`、`get`、`delete` | 仅扫描宿主注入的已授权根目录（上限 `2048` 条、`600 ms` 时间预算，超限时诚实标记 `partial`）。符号链接仅记录元数据不跟随。增量快照仅存储变更项与删除墓碑，并拒绝删除仍被依赖的基线（`has_dependents`）。 |
| `snapshot.diff` | `compare`（`from_id`、`to_id`、`offset`） | 确定性还原全量/增量快照链，并在 1,024 字节帧上限内分页输出 `added`、`modified`（含 SHA-256 `hash_changed`）与 `removed` 差异。 |
| `snapshot.transfer` | `export`、`import` | 宿主核验目标/源路径位于已授权根目录内（拒绝 `..`、符号链接与 Windows 重解析点）。加密工作区明文导出必须显式传入 `confirm_plaintext: true`（否则返回 `authorization_required`）。导入必须显式 `confirm_import: true`，逐条校验路径防穿越（`traversal_denied`）并核验 FIPS 180-4 SHA-256 完整性（`checksum_mismatch`）。 |
| `snapshot.policy` | `get`、`set_auto`、`add_rule`、`remove_rule` | 自动化默认严格关闭（`auto_enabled: false`、`presets: 0`、`rules: []`），零内置预设，零后台轮询线程。 |

## 事件投影

在预算未暂停且具备 `event.publish` 权限时向共享 `EventBus` 投影：`snapshot.created`、`snapshot.diffed`、`snapshot.exported`、`snapshot.imported`、`snapshot.deleted`、`snapshot.policy`。
