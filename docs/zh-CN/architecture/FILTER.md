# 过滤插件

[English](../../architecture/FILTER.md) · [索引](../INDEX.md) · [插件宿主](PLUGINS.md) · [数据策略](DATA.md#section-8) · [脚本插件](SCRIPT.md) · [计划 028](../roadmap/PLAN.md#pr-028)

计划 028 是 `plugins/strata-filter` 中的官方插件 `strata.filter`。显示名称是 StrataFilter。程序是 `winstrata-strata-filter`。直接前置是计划 021、025 和 027。进程使用现有的长度前缀 JSON 帧。它不新增帧操作、权限名或工作区以外的 crate。

## 登记

只有传给宿主的运行时旁边存在普通文件 `winstrata-strata-filter` 时，`PluginHost::open` 才登记 `strata.filter`。种子项是内置、版本 1.0.0，并且在启用前保持禁用。能力是 `filter.apply`。权限是 `storage.private` 和 `plugin.call`。它不声明事件，因此不能发布一条自己随后又观察到的总线事件。第三方 `install` 仍返回 `builtin_closed`。`uninstall` 仍返回 `builtin_retained`。没有该程序时，`enable` 仍返回 `implementation_absent`。

启用会启动过滤进程。暂停保留进程，并且不把新项目放进缓冲。禁用和停止会回答，把字节 `joined` 写入 `released`，并以 0 退出。

## 基础保护

`protect` 丢掉每个 actor 为 `self` 的项目。这包括普通的内部写入、日志和 IPC，也包括随后对本插件自己的批量文件的观察。`tagged` 缺失或为 false 时，它也丢掉 `packet.raw`。actor 为 `other` 且 kind 为 `outside` 的项目由这层基础保护保留，包括对 WinStrata 设置或数据库路径的修改。`PluginHost::protect_observation` 调用同一函数，并且不启动进程。私有 `batches` 目录直到启用才创建。

脚本结论不能把已经丢掉的自身项目或未标记原始包放回批次。这些项目在脚本看到批次之前就被移除。

## GUI 规则和批量脚本

`filter.apply` 接受一个最多 1,024 字节且不含控制字符的 JSON 对象。`rule` 为 `process`、`app`、`path`、`event`、`protocol`、`ip`、`port` 或 `iface` 增加包含或排除。以 `/` 或 `\` 结尾的路径规则按前缀匹配。其他规则匹配整个字段。排除优先。某字段的包含列表非空时必须命中一项。`tune` 设置去重、连续非关键指标的聚合、1 到 32 的采样间隔、1 到 32 的缓冲、最长 60,000 毫秒的刷新间隔、压缩，以及归档 `keep` 或 `drop-metric`。`script` 保存一个 StrataScript 标识。空标识会清除它。

`apply` 暂存通过基础保护和 GUI 规则的项目。去重、采样、聚合和 `drop-metric` 发生在脚本之前。`flush`、缓冲已满或间隔到达时，对整个暂存批次请求一次脚本运行。宿主把该批次写入脚本私有目录的 `batch.txt`，并调用一次 `script.workbench`。脚本为每一行打印 `keep` 或 `drop`。故障、缺失的脚本、长度不一致，或脚本插件没有在运行，都会写入 `fallback.log`，然后改写基础规则的结果。脚本仍然不能恢复基础保护已经丢掉的项目。

## 批量写入和 I/O

保留的行在每次刷新时写成一个 `batches/bNNNN.wfb` 文件。文件以 `WFB1` 开头。连续相同的行在这种形式比原始行更小时按计数存放。结果报告 `seen`、`kept`、`suppressed`、`excluded`、`sampled`、`deduped`、`aggregated`、`archived`、`scripted`、`avoided`、`overhead`、`raw` 和 `stored`。`avoided` 是没有保留的事件。`overhead` 是批量文件的字节数。同样的数字写在 `stats.json`。

## 官方页面

官方页面组合现有的 shadcn-admin [Button](../../../packages/ui/vendor/shadcn-admin/src/components/ui/button.tsx)、[Input](../../../packages/ui/vendor/shadcn-admin/src/components/ui/input.tsx) 和 [Badge](../../../packages/ui/vendor/shadcn-admin/src/components/ui/badge.tsx)。它不加入 Fluent UI、Astryx 或新的视觉体系。它不发送 `enable` 或 `grant`。桥命令 `filter-apply` 只在插件已经运行时转发载荷。尚未选择存储位置时，桥返回的 kept、avoided 和 overhead 都是 0，并且不创建插件目录。

## 本计划之外

计划 029、030 和 038 不在本计划内。标记持久化、删除和快照比较仍留在那些计划。磁盘、网络和存储预算仍是 [OI-051](../records/OPEN_ITEMS.md#oi-051)。头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 上的 Windows Server 2022 工作区作业通过了过滤测试。这关闭该头上的 [OI-052](../records/OPEN_ITEMS.md#oi-052)。后续 [061 Windows 11 客户端](../records/CLIENT_061.md)在官方页面实测了实时过滤规则和计数器。验收边界见 [OI-053](../records/OPEN_ITEMS.md#oi-053)。[E2E-04](../roadmap/ACCEPTANCE.md#e2e-04)、[E2E-05](../roadmap/ACCEPTANCE.md#e2e-05)、[E2E-07](../roadmap/ACCEPTANCE.md#e2e-07) 和 [E2E-08](../roadmap/ACCEPTANCE.md#e2e-08) 仍待完成。

<a id="capture-policy"></a>

## 100 · 版本化采集策略与纯内存分流流水线

U05-A（计划 100；见 [UPGRADE 分流流水线](../roadmap/UPGRADE.md#pipeline)）新增 Core 的版本化采集与保存策略存储（`core/src/capture_policy.rs`）和确定性 6 步纯内存分流流水线（`core/src/pipeline.rs`）。不改动既有 `strata.filter`（`filter-apply`、`batches/*.wfb`、`stats.json`），不写中间批次副本，不触碰 `PluginHost`，且不自动启用任何插件。

### 受保护控制文件（`capture-policy.json`）

- **存储与系统级保护**：通过 `Core::active` 锚定当前用户私有目录，复用 `core/src/files.rs`（`read_json`、`encode_json`、`write_encoded`，以及 Windows `prepare_control`/`retry_control` 受保护 DACL 与重解析点校验；Linux `0o600`、`O_NOFOLLOW` 与单硬链接校验）。
- **硬性上限**：磁盘序列化大小 `<= 64 KiB`（`MAX_JSON_BYTES`）；`MAX_VERSIONS = 16`（满时淘汰最旧且既非当前活跃、非 `last_healthy`、亦非 `official-default` 的版本）；单版本 `MAX_RULES = 64`，单规则 `id <= 48 B`、`pattern <= 240 B`、版本 `name <= 64 B`，禁止控制字符。
- **兼容、保险库与并发门禁**：
  - 既有工作区尚无 `capture-policy.json` 时，`get`/`preview` 只读返回官方默认（`policy_id: "official-default"`、`revision: 0`、`persisted: false`），不写盘。
  - 空工作区或未就绪状态（`StorageState != Ready`）返回 `unavailable`，零文件创建、零 `plugins/` 创建。
  - 遇到未知 `schema_version != 1` 返回 `unsupported_version` 并拒绝覆盖。
  - 保险库锁定时（`protection().locked == true`），Core 全部策略读写与预览入口统一返回 `vault::locked_error()`（`locked`）。
  - 官方默认 v1 将安装、进程起止、启动项、注册表、安全与服务变更默认归入 `Summary`，将缓存、高频写入、重复查询与网络流归入 `Aggregate`（10 秒对齐整分钟窗；普通 5 分钟 / 4 MiB、`strata.pulse` 复用 5 分钟默认 `PULSE_HISTORY_DEFAULT_SECS`、其余性能指标 30 分钟），硬编码前置丢弃 `actor_self` 与未标记 `packet.raw`，并排除 `strata.rescue`。
  - 全部 5 个写动作（`save`、`activate`、`restore_official`、`rollback`、`import_portable(apply: true)`）强制校验 `expected_revision: u64`；不匹配时返回 `revision_conflict` 并附带 `current_revision`。
- **脱敏便携导入导出**：`export_portable` 剥离 `user`、工作区、本机绝对路径、密钥、授权与监测数据（`redacted: true`）；`import_portable` 限制 `portable_json <= 12 KiB`，先返回差异预览（`rules_added`、`rules_changed`、`rules_removed`、`sources_changed`、`scope_warnings` 与 `protected_overrides_rejected`，自动剥离并计数针对 `strata.rescue`/`packet.raw`/`actor_self` 的覆盖企图），仅在显式 `apply: true` 且 `expected_revision` 匹配时保存为新版本。

### 确定性 6 步纯内存分流流水线（`core/src/pipeline.rs`）

1. **`CollectionScope` + `protect` 前置保护**：丢弃 `actor_self == true` 与未标记 `raw_packet == true && !risk_tagged`（计入 `protected_dropped`，未标记原始包落盘估算恒为 `0`），同时显式放行外部进程对 WinStrata 路径的修改（`actor_self == false` 且在 `CollectionScope` 内）。任何用户或导入规则均不可复活前置拒绝项。
2. **有界精确去重**：按 `(device, provider, epoch, sequence)` 建键，上限 `MAX_DEDUP_ENTRIES = 65_536`；超限淘汰时显式递增 `dedup_evicted` 并置 `dedup_bounded = true`。同键记录直接借用当批输入逐字段精确比对（不复制或落盘原文）：内容一致计 `duplicate_delivery`，内容不一致计 `key_conflicts` 并记录至多 8 项 `conflict_keys` 且不覆盖首条记录；不同序号的真实重复动作绝不误并。
3. **8 字段索引匹配**：覆盖 `process`、`app`、`path`、`event`、`protocol`、`ip`、`port` 与 `iface`；`Exclude` 优先，同字段 `Include` 取或，跨字段 `Include` 取且；路径规则复用 `crate::scope::under_root`（组件级比对，防 `C:\Cache` 误命中 `C:\Cache2`）。
4. **优先级 + 稳定 ID 路由与最小字段边界**：产出唯一路由（`LiveOnly`、`Summary`、`Aggregate`、`Detail` 或 `Exclude`）及 `matched_rule_id`/`reason`。`Summary`/`Detail` 剥离 `full_text` 与 `sensitive_args` 并将 `diff_preview` 限制在 `<= 256 B`；`critical == true` 绝不自动放行全文、敏感参数或未标记原始包。`LiveOnly` 绝不落盘。
5. **10 秒对齐整分钟窗聚合**：按非空桶汇总 `count`、`sum`、`min`、`max`、`first` 与 `last`，空窗不产出。
6. **零污染压缩核算**：`compressed_bytes` 严格且仅调用 `crate::hybrid::compress_batch_block`（严禁调用 `compress_record`，保证全局 `STAT_*` 计数零污染），独立报告 `raw_bytes`、`after_filter_bytes`、`after_aggregate_bytes` 与 `compressed_bytes`，全程零落盘、零临时文件、零错误日志、零 `Hybrid` 提交。

### 确定性 `standard_10043` 验算与官方界面边界

内置 `standard_10043` 纯内存演示批次在内存中确定性构造（当 `scope.roots` 为空时安全回退至确定性虚拟路径，不触碰磁盘）10,000 次缓存写（10,000 个递增序号）+ 2 次同 ID 同指纹重投 + 40 次命中排除写 + 1 条 `startup.changed`（`total_input: 10043`），精确断言 `aggregated_input: 10000`、`duplicate_delivery: 2`、`excluded: 40`、`distinct_changes: 1`、`lost: 0` 与 `key_conflicts: 0`。U05-A 严守 [OI-024](../records/OPEN_ITEMS.md#oi-024)（不做 24 小时有损精简，不做自动过期删除）。详见 [`policy-v1`](PROTOCOLS.md#policy-v1) 与[官方采集策略界面](FRONTEND.md#capture-policy)（`/settings/capture-policy` 及 `/filters` 只读入口链接，两页均零 `"enable"`/`"grant"` 字面量）。双端托管 CI 与真实桌面验证待集成后执行。
