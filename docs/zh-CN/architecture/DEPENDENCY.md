# StrataDependency 依赖追踪

[English](../../architecture/DEPENDENCY.md) · [插件宿主](PLUGINS.md) · [034 验证](../records/STATUS.md#pr-034) · [OI-066](../records/OPEN_ITEMS.md#oi-066)

## 如何看结果

从“进程与活动”打开“程序依赖”，也可从插件中心的 StrataProcess 或 StrataDependency 详情进入。按提示选择程序目录和进程观察范围，启用这两个插件并开始实时监控。选择“列出运行程序”后勾选 1 至 8 个，或按完整路径添加已关闭的本机程序。点击“检查依赖”。该操作不会启动程序。

选择“仅看共享”或输入库文件名。程序编号和路径一起区分同名文件。正常关闭一个程序，保留选择，点击“重新检查并对比”，核对已加载关系与上次同目录文件的变化。权限不足、程序未运行和覆盖不完整分别提示。可随时清除选择和结果。

| 证据 | 含义 |
|---|---|
| 程序镜像 | 按请求中的路径顺序从 0 编号。观察数量为 0，只说明采样时没看到相符实例。不能仅凭名称匹配进程。 |
| 进程 | 本次采样内的编号把完整镜像路径、PID 和启动时间关联起来。缺启动时间时标记为不完整。 |
| 模块 | 按报告的完整路径分配编号。只返回文件名、图内进程编号及去重后的程序编号。两个不同程序使用同一路径才标为共享。同一程序开 12 个实例也只算一个程序。 |
| 同名冲突与运行时提示 | 不同路径的同名文件提示可能冲突，名称也可能提示运行时家族。单凭这些信息无法确定兼容性、发布者、版本或安装归属。文件证据另查 [StrataTrust](TRUST.md)。 |
| 服务或驱动 | 同次采样的 PID 关联服务与进程。Windows 另采 SCM 配置，按完整二进制路径匹配镜像，包括已停止的服务和驱动条目。状态和时间单独记录，不代表独占归属。 |
| 上次映射 | 选择不变且文件类型不受限时，下次采样只核对先前已加载且与程序同目录的文件属性。仅文件不存在返回 `missing`，拒绝访问、链接或非普通文件返回 `unknown`。仍在磁盘上且选定程序没有使用的文件仅列为可能残留，其他用户或软件仍可能需要。没有删除操作。 |

采集器不解析或加载目标程序。未在运行中观察到的依赖、静态导入、版本兼容、安装来源和全机删除安全性都不能据此推断。软件会话属于计划 035。对比只在内存中保留上一次采样。

## 宿主契约

沿用 `PluginHost::call` 的 `dependency.inspect` 能力。原生程序 `strata.dependency` 默认禁用。调用方与提供方都须运行并持有 `history.read`，跨插件还需要 `plugin.call`。宿主每次核验工作区解锁状态、根目录、文件类型、进程选择及更严格的临时范围。目标必须是本机已存在的普通文件。复用 [033 的核验边界](TRUST.md)，返回前后比较文件身份、大小和修改时间。文件身份字段不外发，由宿主填入实际调用方。

1. 发送 `{"op":"trace","paths":[...]}`，提供 1 至 8 条不重复的绝对路径。转发时加上宿主内部上下文也须满足 1,024 字节的 UTF-8 上限。
2. 读取 `rows`、`sample`、`sampledNs`、`source`、`services`、`partial`、`total` 和 `next`。时间和采样标识均为字符串。每页不超过 1,024 字节。若 `next` 非空，使用相同顺序的路径和返回的偏移量发送 `{"op":"page","paths":[...],"sample":"…","offset":N}`。翻页不重新采样。
3. 新查询会替换旧游标。跨插件重新授权或调用进程重启后必须从新基线开始。暂停、禁用、发现范围变化、失去授权或发现程序被替换都会使对应缓存失效。收到 `missing` 后重新核验并发起新查询。工作区锁定时拒绝访问。关系图不写入磁盘。

宿主只保留本次查询的一份有序选择。调用方翻页时仍应发送路径、采样标识和偏移量。Core 重新核验规范路径、Windows 别名、调用方、同目录文件策略和文件代次。发给提供方的内部翻页请求只含核验后的调用方、采样标识和偏移量。提供方再对照当前图核验调用方和采样标识。接近请求上限的查询也能继续翻页，双向 1,024 字节上限不变。见 [ERR-087](../records/modules/strata-dependency.md#err-087)。

当前调用方或提供方失去所需权限时，旧查询失效。调整其他插件的授权，或拒绝其他插件的未授权请求，不会打断当前查询。核验时如果选定文件已移走，放回同一文件也必须重新查询。旧采样标识过期不会使较新的结果页失效。见 [ERR-088](../records/modules/strata-dependency.md#err-088) 和 [ERR-089](../records/modules/strata-dependency.md#err-089)。

## 资源上限与平台覆盖

复用[内核进程采样](SERVICE-KERNEL.md)，每个进程至多 64 个模块。保留最多 64 个匹配进程、256 条不同的模块路径、256 条同目录关联和 512 行结果。超过 160 字节的模块名称和过大的行会省略并标明不完整。解读时同时看完整性和服务覆盖字段。Linux 精确匹配路径，Windows 统一本机盘符前缀并忽略 ASCII 大小写。Windows 还匹配宿主已核验的原始短路径及同目录项。其余别名及非 ASCII 大小写变体可能分开显示。

Linux 复用 procfs 的 cgroup 归属，仅见活动服务单元，无法推出已配置的驱动路径。Windows 独立调用仍在释放进程快照后才用 [StrataServices](SERVICES.md) 读取服务和驱动配置，跳过未加引号且含义不清的路径。不提权、不注册服务、不加载驱动、不持久化关系图、不发起网络请求，也没有后台轮询。

<a id="shared-modules"></a>

## 085 · 使用 Process 的下一次实测

桌面只通过当前用户的宿主请求已选择的 Process 和 Dependency。保留原生调用的独立采样路径，兼容已有调用者。桌面不再让 Dependency 另取整机快照。列表和检查是两次独立的用户操作，列表取下一次开始的采样，检查可使用请求后才完成的[进行中采样](PROCESS.md#module-projection)。通过 `processSequence` 和 `sampledNs` 标识检查所用的真实快照。Windows 配置证据仍有独立采集时间。

Windows 共享路径通过[内部准备请求](PROTOCOLS.md)并行读取服务配置。Dependency 先确认登记，宿主随即向 Process 请求模块。Dependency 在原线程复用 StrataServices 读取一次 SCM，仅保留本次选择匹配的有限配置行和覆盖状态，释放完整清单。它不接收整机进程表。配置时间可能早于进程采样完成时间。选择不同、失败、清除、暂停或重建时丢弃准备结果。见 [ERR-163](../records/modules/core.md#err-163)。

- [授权和命令](PLUGINS.md#shared-dependencies)要求同一用户、工作区、监测范围、已同意的清单和两个正在运行的实例。范围还包括文件类型、软件名和实际进程名。勾选范围中有短路径时保留已核验的原始拼写，检查时仍核对原始和展开后的目标。见 [ERR-162](../records/modules/desktop.md#err-162)。 同一目录下多个短名先匹配完整文件别名，再处理同目录的库，见 [ERR-166](../records/modules/strata-dependency.md#err-166)。
- [过程投影](PROCESS.md#module-projection)只向依赖分析提供所选进程、模块索引和相关服务。普通插件不能自行提供快照、调用方、比较标志或传输分块。继续由 Dependency 计算共享关系、同名冲突、运行时提示、同目录文件变化和服务配置。表格只显示库名，不展示任意模块路径。
- 每页都核对实例、文件身份、范围、锁定、序号、时间和图游标。续页不发起采样，也不延长解锁时间。前端只展示完整接收的图，保留采集本身的部分覆盖标志。切页、隐藏、取消、锁定或重建实例后丢弃旧响应。清除携带原图标识，不能清掉后来生成的图。仅相同顺序及身份的下一次查询可比较，改变选择后重新建立基线。

<a id="dependency-readers"></a>

## 086 · 同批读者与独立释放

沿用 [081 读者登记](PLUGINS.md#activity-readers)。身份、授权和传输约束见[桌面协议](PROTOCOLS.md#dependency-readers)。一个宿主最多有 16 张待处理票，活动、程序列表、依赖图合计。登记程序列表时只匹配两个实例和操作。登记依赖图还要匹配相同的有序请求内容。不同顺序、别名、大小写分别处理。每份请求限原来的 1,024 字节。登记不会检查目录、执行文件或授予权限。

- 程序列表直到发送 `take` 之前还可以加入读者。依赖图在准备服务配置和采样之前固定本批。新读者须取得新的实测。Windows 只做一次服务核对，继续保留实际配置时刻。流程沿用原串行边界，登记锁内没有路径操作和插件调用。
- 每次领取都核验宿主、权限、范围和运行实例。只保留原插件的一张图。其他读者从该图重新领取第 0 页，逐页核对路径、文件身份、序号和时间。各自选择偏移，释放后不能继续翻页。未领取的登记在原 3 秒内有效。最后一位领取者离开时清理图。如剩下的票全部放弃，在下一次宿主状态检查或读取时清理，退出时也释放。
- 改选、重新采样、锁定、撤权、暂停或实例更换会使相关旧结果失效。读者号用于区分同一可信桌面会话里的请求，不能跨用户授权。保持普通插件和直接查询的现有行为。 对 Process 或 Dependency 取消选择时更新授权代次，旧页不能因重选恢复。无关插件的选择和其他读者的错误偏移不会撤销有效页。

<a id="program-details"></a>

## 089 · 可选的程序占用和进程号

普通列表、手动输入和依赖图仍只需要 Process 和 Dependency。[查看详情](PROTOCOLS.md#program-details)还需 Apps。一次操作同时登记两份视图。宿主分别授权，进程序号、采样时刻、请求数一致才一起返回。不一致时本次请求两份都不交付。

按完整路径匹配，区分不同目录的同名程序。无法取得分配量时保留未知，缺少详情时标为部分结果。普通列表不能取得 Apps 字段。Apps 退出后只清除附加字段，独立依赖图仍可使用。后续模块和服务检查仍按各自的实测时刻与选择核验。

<a id="shared-persistence"></a>

## 092 · 可选复用共享服务与启动项来源

[共享持久化视图](PLUGINS.md#shared-persistence) 100% 保留原有 5 键 `shared-dependencies` `op: "trace"`，新增可选 7 键形态附加 `servicesPid: u32 | null` 与 `startupPid: u32 | null`（至少一项非空且与 `sourcePid`/`dependencyPid` 互异）。`/activity/dependencies` 上的两项可选复选框默认不勾选，保持 085/086/089 既有行为不变。

- `servicesPid` 非空时，Windows **跳过 `prepare`**（彻底消除 `strata.dependency` 内部第二次 `winstrata_strata_services::capture()` SCM 枚举），由宿主经 `services-v1/<chunk>` 投递共享 `ServiceSample`。若同时存在同 `servicesPid` 的 `shared-persistence` 请求，跨消费者配对使两侧从单次 SCM 扫描共享同一 `servicesSequence`。
- `startupPid` 非空时，宿主经 `startup-v1/<chunk>` 投递共享 `StartupSample`。Windows 与 Linux 均严格按引号或非空白边界解析可执行路径（绝不猜测含空格的无引号路径），生成 `kind: "startup" | "task"` 关联行。
- `Graph::page(offset)` · 保留原有 640 B 单行与 680 B 分页打包上限。三种序号、时间、来源与覆盖状态均取最长表示时，包含 640 B 行的满页仍在 1,024 B 帧内。
- 宿主 `invoke_payload` 拦截公开 `services-v1/` 与 `startup-v1/` 调用（返回 `permission_denied`）。`services_generation` 与 `startup_generation` 独立于纯进程 `graph_generation`，Services 或 Startup 暂停、撤权或退出仅失效绑定对应可选源的依赖图，不破坏纯 Process+Dependency 查询。详见[协议](PROTOCOLS.md#shared-persistence)。

<a id="app-archive"></a>

## Plan 101 (U05-C) · 共享 DLL 单对象版本、双向带元关系与全局单次计费

当多个应用加载或引用同一 DLL 或共享文件时，U05-C（`core/src/app_archive.rs`）在零修改 `Hybrid::Relation` 与平台层的前提下，持久化单一对象版本与带方向、来源、时间的双向关系：

- **单一共享文件对象版本**：同一物理文件 `(volume_serial, file_id_128, lifecycle_gen)`（仅对已通过 `SearchScope` 校验的授权路径打开只读句柄并调用既有 `core::file_identity(&file)` 读取）无论被 2 个还是 N 个应用引用，均只存一份 `shared-file` `ObjectRecord`（`id = "file:<vol_hex>:<file_id_hex>:<lifecycle_gen>"`）。记录规范 `path`、`path_aliases`（硬链接/路径迁移记录，上限 16）、`volume_serial`（16-hex）、`file_id_128`（32-hex）、`lifecycle_gen: u32`、`logical_bytes: u64`、`actual_bytes: Option<u64>`、`file_state`（`present` | `deleted` | `unknown`）、`deleted_at_ns: Option<i64>`、`runtime_hint`、`source`、`confidence` 与 `evidence`。
- **防 `file_id` 复用误合并**：旧文件标记 `deleted` 后，若同路径重建或同卷同 `file_id` 再次出现新生命周期证据，递增 `lifecycle_gen` 生成新对象版本，绝不与已删历史版本误并。
- **双向带元关系**：每个应用到文件的关联写入拓扑边 `Hybrid::Relation { from: app_id, kind: verb, to: file_obj_id }`（`verb` 明确区分 `creates_file`、`uses_shared_file`、`modifies_file`、`deletes_file`，同端点不同动作绝不混淆），并配对 `relation-fact` `ObjectRecord`（`id = "relfact:<fnv1a_16hex>"`，通过 `rel_evidence`/`rel_target` 关联）精确保存 `from_id`、`to_id`、`verb`、按查询视角自动投影的 `direction`（`out` | `in`）、`source`、`first_seen_ns`、`last_seen_ns`、`action_count: u64`、`state`（`active` | `stale_deleted`）、`confidence`、`evidence` 及目标 `"path"` 锚点。所有查询均强制执行双端授权复核 `allows(from_obj) && allows(to_obj)`。
- **正反双向可查**：正查应用（`app_detail`）可见其创建、使用、修改、删除的全部文件及 `shared`、`shared_app_count`、`exclusive_bytes` 与 `shared_referenced_bytes`；反查共享 DLL（`shared_files` / `file_relations`）可列出所有关联应用（AppA、AppB…）及各自的来源、起止时间、次数与生效/失效状态。
- **全局占用只计一次**：跨应用汇总（`global_shared_logical_bytes`、`global_shared_actual_bytes`）严格按 `(volume_serial, file_id_128, lifecycle_gen)` 去重，被多应用共用的 DLL 全局**仅计 1 次**（所有字节数落在 `0..=Number.MAX_SAFE_INTEGER`）；单应用分列 `exclusive_bytes` 与 `shared_referenced_bytes`（明确标注共享引用全局仅计一次）。
- **已删失效历史引用保留**：共享文件删除时将 `shared-file.file_state` 更新为 `"deleted"` 并记录 `deleted_at_ns`，同时将关联 `relation-fact.state` 更新为 `"stale_deleted"`，不删历史对象与边，正反查询均保留可追溯的失效历史引用。
- **官方只读入口**：程序依赖页（`packages/ui/compose/dependency-reading.tsx`）仅追加 1 个只读 `<Link to="/history/apps">` 直达[按应用归档档案与共享文件页](FRONTEND.md#app-archive)，不新增自动命令，不含 `enable`/`grant` 字面量。
