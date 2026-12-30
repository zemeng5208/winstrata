# 资源限额

[English](../../architecture/BUDGET.md) · [文档索引](../INDEX.md) · [插件宿主](../../../core/src/plugins/mod.rs) · [计划 026](../roadmap/PLAN.md#pr-026)

计划 026 在实测压力下调整 CPU、内存和队列限额，暂停并恢复 `emit`，并标记丢失。程序是 `winstrata-strata-budget`。它使用现有的原生帧协议：绝对 `--manifest` 和 `--state` 路径，一次一帧 JSON。它不新增帧操作、权限，也不新增工作区以外的 crate。Windows 读数使用已固定的 `windows-sys` 0.61.2 特性 `Win32_System_ProcessStatus`，与 StrataPulse 已经链接的 crate 版本相同。

## 登记

只有该程序是宿主所给运行时同一目录中的普通文件时，`PluginHost::open` 才登记 `strata.budget`。条目是内置的，版本 1.0.0，并且禁用。它唯一的授权是 `storage.private`。它声明 `budget.regulate`，不声明事件。第三方 `install` 仍返回 `builtin_closed`。`uninstall` 仍返回 `builtin_retained`。没有该程序时，`enable` 仍返回 `implementation_absent`。

启用会启动调节进程。宿主不授予 `event.subscribe` 或 `event.publish`。插件帧的暂停和恢复保持进程。帧暂停返回 `action=keep`，不追加调节行，也不应用新限额。禁用和停止会回复，把字节 `joined` 写入 `released`，并以 0 退出。新的宿主从不暂停开始。暂停标志不写入 `host.json`。

## 限额

计划 007 的天花板保持不变。本计划不提高工作者、队列、订阅、准入或批量。可调整限额不能超过 1,000,000 CPU ppm、4,194,304 KiB 内存，或 65,536 个排队事件。这三个默认值等于天花板，因此普通进程保持运行。零是有效的收紧限额。

`budget.regulate` 的调用方可以发送 `cpu_ppm`、`mem_kib`、`queue`、`plugin` 和 `plugin_queue`。空载荷保持当前限额。`plugin=none` 清除那一个插件目标。`plugin=<id>` 配合 `plugin_queue=<n>` 保存一个插件的队列限额。`keep` 和 `none` 是哨兵，不是插件 id。调用方带来的测量键是 `invalid_input`。高于天花板的值是 `invalid_limit`。补零的数字会被拒绝。

## 压力

宿主用一份最多 1,024 字节的快照替换调用方载荷。它读取本进程，不采用调用方提供的数字。Linux 上驻留集是 `/proc/self/status` 的 `VmRSS`，CPU 时间是 进程时钟 `CLOCK_PROCESS_CPUTIME_ID` 返回的纳秒数。Windows 上驻留集是 `GetProcessMemoryInfo` 的 `WorkingSetSize`，CPU 时间是 `GetProcessTimes` 的 100 纳秒单位。其他操作系统把这些读数报为 absent。缺席的读数不用 0 代替。

第一次 CPU 采样是基线，不触发暂停。之后的采样是经过的墙上时间的百万分比。测得值不截断到 1,000,000，因为可以有多个线程同时运行。限额天花板仍是 1,000,000。队列压力是已附着总线队列和已附着调度器队列在该来源存在时的和。缺失的总线或调度器保持 absent，并且不进入这个和。一个插件的限额是该插件的订阅积压，并且只在该插件正在运行时读取。

调节程序把快照和已保存的限额比较。队列压力优先，然后是内存，然后是 CPU，然后是那一个插件的积压。存在的读数高于限额就暂停。进入这次暂停时 `loss=1`。同一次暂停而总线丢失计数没有变化时 `loss=0`。调节程序仍处于暂停、总线丢失增加时，`loss` 再次为 1。每一个存在的读数都在限额内时，正在生效的暂停会恢复，否则动作是 hold。同一行追加到私有状态目录的 `regulation.jsonl`。达到 1 MiB 时，下一次追加之前把日志改名为 `regulation.prev.jsonl`，并只保留上一代。

丢失标记由宿主发布。插件不发布。标记是协议 `Record::Gap`，原因 `GapReason::Lost`，没有 range，设备是 `local-plugin-host`，提供者是 `strata.budget`，epoch 是宿主的 epoch，序列从 1 开始。重复暂停不再造一个洞。另一来源上较早的溢出缺口仍是 `Lost`。宿主在暂停时设置 `budget_paused`，在 hold 或恢复时清除它。该标志置位时，`emit` 在授权检查之前返回 `budget_paused`。`EventBus::publish` 不因此停止。恢复之后，这个插件的 `emit` 仍返回 `permission_denied`，因为清单不声明 `event.publish`。

## 本计划不做的事

计划 026 未实现磁盘 I/O、网络、存储和 GUI 刷新限额。后续[网络](NET.md)和[磁盘](DISK.md)各自计账，统一限额仍待完成。这个缺口是 [OI-051](../records/OPEN_ITEMS.md#oi-051)。本计划不读取另一个进程的 CPU 或驻留集。服务和驱动快照、磁盘健康和界面页不在本计划中，见 [OI-047](../records/OPEN_ITEMS.md#oi-047)。文件和注册表采集器仍使用计划 009 的独立总线。本计划不附着那些总线。[OI-048](../records/OPEN_ITEMS.md#oi-048) 保持开放。持续压力仍属于计划 048。[061 快速设置](FRONTEND.md)会选择预算监测。手动发起 `budget-query` 时，宿主在运行实例上调用 `budget.regulate`。[桌面启动采样](#desktop-startup)独立于该评估。E2E-08 和 E2E-15 未完成。

## 验证

Linux 编写主机没有运行 Windows 测试。后续 Windows Server 2022 结果满足 [OI-050](../records/OPEN_ITEMS.md#oi-050)。[061 Windows 11 实测](../records/CLIENT_061.md)覆盖了桌面实时控件。[OI-001](../records/OPEN_ITEMS.md#oi-001) 仍待完成。

<a id="desktop-startup"></a>

## 桌面启动

[桌面宿主](../../../apps/desktop/src/startup.rs)在首次经认证的状态请求时采样一次。即使插件全部停用，性能页也能显示结果。工作区可用后，宿主通过 Core 向 `<所选根目录>/<用户标识>/logs/desktop-startup.log` 追加一行 JSON。选择目录前仅在内存保留，选择成功后保存。未选择目录就退出会丢弃样本。写入失败时界面提示，刷新不会重复追加。此文件计入日志阈值，遵循确认清理流程。它是仅含数值和时间戳的本地明文诊断，与加密监测载荷分开。

版本 1 记录 Unix 毫秒时间、从桥接初始化至备好首份状态的微秒数、进程累计 CPU 微秒、驻留和峰值驻留 KiB，以及逻辑读写字节数。缺测值为 null。耗时包含等候浏览器打开页面的时间，无法代表首屏绘制。范围仅含桌面宿主，不含独立 WebView、服务和插件进程。[完整性能验收](../roadmap/ACCEPTANCE.md#section-10)仍需覆盖整个进程树和代表性负载。见[前后对照](../records/STATUS.md#pr-059)。

已选工作区时，如在首次状态请求或位置选择前正常关闭，记录 `closedBeforeStateUs` 并将 `elapsedUs` 置空。这个时长包含关闭过程，不纳入成功启动耗时统计。首次采样前被强制终止可能无法记录。[回归记录](../records/modules/desktop.md#err-057)。

[061](../records/STATUS.md#pr-061) · 原启动记录新增可空字段 `treeProcesses`、`treeGaps`、`treeRssKiB`、`treeCpuUs`、`treeReadBytes`、`treeWriteBytes`、`serviceRssKiB`、`serviceCpuUs`。仅单列已连接的服务。进程树上限 512 项，进程表上限 65,536 项。无法确认的合计留空。工作集相加可能重复计算共享页。记录只代表启动采样瞬间，不覆盖后启动的进程，不含进程身份。

[092 · ERR-194](../records/modules/core.md#err-194) · 已确认身份的成员若缺少 RSS、CPU 或任一读写计数，或求和溢出，每个进程计一次缺口。缺失项留空。其他完整合计保留。身份无法确认时整树合计仍留空。

另一个会话持有独占锁时，新窗口提示工作区被占用，启动样本暂存内存。原窗口完全退出后，下一次刷新或正常关闭会经 Core 尝试保存原始计数。若关闭时仍被占用，则不能写入，也不会改写到其他目录。见 [ERR-086](../records/modules/desktop.md#err-086)。

## 090 · 按当前限额预估

[资源诊断预览](PLUGINS.md#resource-preview)在当前限额、暂停状态和丢失标记的副本上复用原决定函数。宿主 CPU、驻留内存和队列参与预估。整机内存使用率只供对照。预览单独记录 CPU 基线，正式评估仍可独立建立首个基线。预览不变更限额、调度、报告编号、丢失标记或持久数据。

<a id="u07b-plugin-budgets"></a>

## 102 · U07-B 每插件资源预算与分级降级

`core/src/plugins/budget_policy.rs`（`#![forbid(unsafe_code)]`，零后台线程）通过受保护控制文件 `plugin-budgets.json`（`<= 64 KiB`，`schema_version: 1`，复用 `files::write_json`）持久化可选单插件限额；遇到未知版本直接返回 `unsupported_version` 且零覆写。

- **字段与硬上限**：`PluginBudget { cpu_ppm, mem_kib, io_bytes_per_sec, queue_limit, max_retries, sleep_idle_secs }`。各项严格不超过计划 026 天花板（`1_000_000` ppm、`4_194_304` KiB、`65_536` 队列），并约束 `io_bytes_per_sec <= 10 GiB/s`、`max_retries` ∈ `1..=20`、`sleep_idle_secs` ∈ `1..=86_400`（默认 `None`，自动休眠关闭）。严格排除 `strata.rescue`（`rescue_excluded`）。
- **单 PID 计数器**：`core/src/resources.rs` 新增 `ProcessResources::for_pid(pid)`，Windows 复用既有 `windows-sys = "=0.61.2"` 的 `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`，Linux 补纯 std `/proc/<pid>/{status,stat,io}` 只读储备；不可用严格返回 `None`，绝不伪造 `0`。
- **单插件分级降级**：达阈值 `80%` 进入 `Warn`（仅累加告警计数）；超过 `100%` 进入 `Pause`（仅暂停该插件 `emit()` 并以该插件 `provider` 发一次 `GapReason::Lost`，不触发全局 `budget_paused`，不连坐兄弟插件）；连续超限 `>= 3` 次且显式配置了 `sleep_idle_secs` 时尝试转入休眠，不暗降采样精度。
