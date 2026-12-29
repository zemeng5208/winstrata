# 脉冲计数器

[English](../../architecture/PULSE.md) · [采集进程](../../../plugins/strata-pulse/src/main.rs) · [宿主](../../../core/src/plugins/mod.rs) · [计划 024](../roadmap/PLAN.md#pr-024)

计划 024 在 `plugins/strata-pulse` 中运行 StrataPulse。程序名是 `winstrata-strata-pulse`。它使用现有的原生帧协议：绝对路径 `--manifest` 和 `--state`，一次一帧 JSON。它不新增帧操作、协议权限或依赖。

直接前提 010、012、014 和 016 已在 main。本计划不实现 020、021、022、023、025、026、027 或 032。

## 登记

<a id="plugin"></a>

只有 `winstrata-strata-pulse` 是宿主收到的运行时同目录中的普通文件时，`PluginHost::open` 才登记 `strata.pulse`。条目是内置插件，版本 1.0.0，并且禁用。授权是 `event.publish` 和 `storage.private`。第三方 `install` 仍返回 `builtin_closed`。`uninstall` 仍返回 `builtin_retained`。没有这个相邻文件时，`enable` 仍返回 `implementation_absent`。

`strata.process` 仍使用自己的相邻文件检查。`strata.registry` 仍在进程内运行。启用脉冲不会启动这些采集器，它们的采样路径也不变。

## 采样

采集进程在 `ws-pulse` 线程上大约每 200 毫秒采样一次。一条读数是 `measured`、`baseline`、`unsupported` 或 `failed` 之一。

测得的读数带有整数值和来源。基线表示计数器已经出现一次，但还没有差分。不支持表示这台主机没有该来源，或这个采集器没有该 API 的读取器。失败表示来源存在，但读取或计算没有得到值。基线、不支持和失败都没有数值。缺失的计数器不记成 0。

CPU 利用率是忙时计数差分除以总计数差分，单位是百万分之一。忙时不包含 idle 和 iowait。第一次采样是基线。内存在 Linux 上来自 `MemAvailable`，在 Windows 上来自 `GlobalMemoryStatusEx`。只有两个值都读到，且可用内存不超过总量时，已用内存才是总量减去可用量。`SwapTotal` 存在时记录交换区总量，包括真实的 0。`/proc/loadavg` 存在时，负载是一分钟平均负载的毫单位。

频率、CPU 温度、hwmon、电池容量、电池功率和 RAPL 能量在对应 sysfs 文件存在时读取。频率文件里的 0 不当作测量。GPU 忙碌百分比和显存来自存在的 DRM sysfs。报告 0% 的空闲 GPU 是测得值。缺失的 DRM 计数器是不支持，原因是 `no_counter`。

硬件性能计数器通过 `perf_event_open` 读取 cycles 和 instructions。采集器先尝试每个在线 CPU，再尝试本进程的一个计数器。拒绝访问是 `perf_denied`。其他打开失败是 `perf_unavailable`。第一次成功读取是基线，之后保存差分。只打开部分 CPU 时来源是 `perf.cpu.partial`，并记录打开的 CPU 数。

采样文档保留进程数、RSS 最高的八个进程，以及 CPU 时间差分最高的八个进程。逐进程行不是指标序列。进程 CPU 的第一次采样是基线。读不到 RSS 的进程不进入 RSS 列表，并且该采样标为 limited。这个采集器不发布 `process.started` 或其他进程生命周期事件。

Windows 用 `GetSystemTimes`、`GlobalMemoryStatusEx`、`CallNtPowerInformation`、`GetSystemPowerStatus`，以及 Toolhelp、`GetProcessTimes` 和 `GetProcessMemoryInfo` 填写同一份文档。061 通过 PDH 读取 GPU 引擎利用率、专用显存用量和热区温度，通过 D3DKMT 按适配器 LUID 查询专用显存容量。普通热区归入传感器读数，只有明确对应 CPU 的来源才会提供 CPU 温度。负载、交换区、RAPL 和 perf 保持不支持，原因是 `reader_absent`、`no_loadavg` 或 `no_swap`。`reader_absent` 表示这个采集器没有调用该 API，不是设备报告计数器不存在。电池百分比 255 和无电池标志保持不支持，并且没有数值。[OI-046](../records/OPEN_ITEMS.md#oi-046) 追踪 Windows 的 GPU、显存和温度读取器。

驱动 SMART、逻辑和物理写入以及磨损属于计划 032 的 `strata.disk`（见[磁盘插件](DISK.md)）。这个采集器不读取它们，也不编造它们。

<a id="sensor-cadence"></a>

### [075](../records/STATUS.md#pr-075) · 低频温度和电池

Linux 开发宿主的每个采集会话至多有一轮温度和电池扫描。首次采样用 Rust 标准库线程启动原有热区、[hwmon](https://docs.kernel.org/hwmon/sysfs-interface.html) 和电源读取。200 毫秒循环用 [is_finished](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html#method.is_finished) 检查完成状态，不等待硬件。按单调时钟从收回结果起至少间隔十秒，不追补。暂停及停用时收回正在进行的扫描，形成最后一帧，沿用原有提交和确认期限。创建线程失败或线程异常以 `failed` 和 `sensor_worker` 报告。Windows 保留原有计数器和频率。

每轮结果只并入一个采样帧。`unix_ns` 记录采样器接收这组读数并开始构造该帧的时间，不估算单个设备的内部测时。未扫描的帧省略这四个字段。仅实测值计入测量数、峰值与 Hybrid。即使连续两轮数值相同也分别保留。实时摘要单独保留最近两项温度。失败和不支持替换旧值，不填零。

`summary` 沿用不超过 1,024 字节的六列行。当前读数仍是标识、状态、值、单位、来源及原因。间隔帧中的上次实测温度标为 `cached`，末列为原始帧纳秒时间的十进制字符串。桌面仅接受两项温度的此类读数，将时间转成整数毫秒 `observedAtMs`。总览和性能页以本地时间标出上次测量。旧桌面忽略未知状态的数值，新桌面兼容旧采集器。该状态不进入采样帧、历史文件、指标或导出。

<a id="live-frame"></a>

## 总览和性能页怎样识别同一次实测

[083](../records/STATUS.md#pr-083) 沿用运行中的 Pulse 及 `pulse.observe` 授权。请求 `live-v1` 读取最多 1,024 字节的 JSON 数组 `[序号, 采样纳秒, 保存状态, 读数行]`。采样线程用原有历史计数器给每帧编号。序号、时间与最多八行读数在同一把锁下读出。保存状态表示查询时的进度，无法证明这一帧已保存。第一帧前序号和时间为零，读数为空。暂停时清空实时行与温度缓存，并拒绝实时请求。恢复后沿用计数。

桌面核对运行实例、字段、单位和状态。桥接返回 `sourcePid` 与 `sample`，其中 `sequence` 和 `sampledNs` 为十进制字符串。旧版返回计数或新帧超长返回 `too_wide` 时，沿用 `summary` 与 `storage`，不生成序号。格式错误的帧拒收。

从总览进入“性能、自检与预算”，可按序号和本地时间核对读数。两页共用最近看到的最多 24 个 CPU 点。同一实例的同一帧只记一次，相等的数值或时间可以来自不同采样。跳过的帧不补点。旧响应按刷新作图，性能页另有提示。离开两个页面、隐藏、锁定、暂停、停用、切换实例或查询出错时释放曲线。手动刷新模式下，启用了自动锁定的保险库仍每秒检查宿主状态。界面不会回写样本。自检与预算继续读取各自的宿主进程指标。

[084](../records/STATUS.md#pr-084) · 启动或恢复时，进程就绪可能早于第一次实测。只有同一实例成功响应且 `sample` 为 `null`、`readings` 为空数组时，才按 200、400、800、1,000 毫秒的间隔补读已有帧。共用原定时器，至多四次。出现第一帧就结束，包括 CPU 仍为基线的情况。手动刷新不再轮询，自动刷新遵循所选间隔。到达上限时性能页提示刷新，总览给出入口。切页、隐藏、暂停、锁定和实例变化均取消等待。没有新的采集线程、历史点或保存授权。

## 历史

[072](../records/STATUS.md#pr-072) 兼容阶段每批最多 8 个样本。从首个待写样本起按单调时钟计时，每次循环检查 2 秒期限。暂停及正常退出时提交尾部。强制退出可能丢失未提交部分。测得值按序列分组，组内按时间排序后交给现有无损编码器。JSON 与逐次峰值沿用采集顺序。性能页与实时计数无须等待文件更新。 采集线程处理尾批、释放写入端之后才[确认暂停](../records/modules/core.md#err-106)，超过 2.6 秒返回失败。

[074](../records/STATUS.md#pr-074) · 打开“性能、自检与预算”。现有 Pulse 标签和提示框显示等待首批、最近一批已保存、保险库下仅实时显示、保存失败或恢复后的历史缺口。可刷新，或在设置中检查存储位置。写入失败后释放该批，下批自动尝试，不重复写入结果不明的提交。074 的桌面通过 `pulse.observe` 分别查询 `storage` 和 `summary`。083 将这条路径保留给兼容回退。旧采集器会提示无法确认保存状态。074 仅提供实时显示。077 增加按次开启的加密保存。旧明文文件保持原样。桌面正常暂停、停止或释放宿主时，先发送有等待上限的 Pulse 停止请求，再执行必要的强制清理。

从 093 起，历史记录由 Hybrid 提交。停止追加 `history.jsonl`、轮换 `history.prev.jsonl` 和替换 `latest.json`。不删除已有文件。峰值变化时才更新 `peaks.json`。不支持和基线不推动峰值。`samples` 是本次会话最后发布的采样编号，允许存在缺口。单独暂停插件时停止新采样并保持进程运行。[桌面暂停](PLUGINS.md#desktop-monitors)会释放会话。禁用和停止会等待 `ws-pulse` 线程结束，把 `joined` 写入 `released`，并以 0 退出。

测得的值还通过 [`PluginMetricWriter`](CORE-STORAGE.md#plugin-metric-writer) 提交到计划 012 的指标存储。Windows 上会先去掉规范化路径的 `\\?\` 前缀，再打开工作区锚点。序列 id 是 `pulse.` 加读数 id，例如 `pulse.memory.total.bytes` 和 `pulse.cpu.usage.ppm`。状态目录必须是 `<用户>/plugins/state/strata.pulse`。存在 `vault.wsv` 时，Pulse 采集器只在内存中工作，禁止直接写入指标或明文历史。未加密工作区中，没有测得值的样本标为 `private_only`，不增加指标点。这些观察不通过 `emit` 发布。`pulse.observe` 默认返回采样数、测得数和不支持数。桌面命令 `pulse-query` 向运行实例请求 `summary`，从内存中读取 CPU 利用率、内存用量和总量、GPU 利用率、专用显存用量和总量、CPU 温度及传感器最高温度。只有实测字段和明确标为上次测量的温度才带数值。

### [077](../records/STATUS.md#pr-077) · 加密工作区

先在设置解锁、选择采集范围，在插件市场启用 Pulse 并启动实时监控。从“性能、自检与预算”选择“本次开始保存”。检查实测点数与提交号，使用“查看性能历史”按指标和时间检索。选择“停止保存”回到仅实时模式。桌面暂停、停止、显式锁定、修改范围、撤权、退出或重开后，重新开启才能继续保存。

采样线程在帧间确认。只有此后新组装帧的实测标量可以入队。Linux 授权前已发起的温度和电池扫描仍显示在实时页。排除缓存、基线、失败、未支持项和进程明细。最多排队 16 帧，单行最多 1,024 字节。复用原生监督线程和 `pulse.observe`，内部保留 `archive-v1/begin`、`end`、`take/<上一接收序号>`，普通调用方不能指定。每 1.4 秒最多取 8 帧，冻结后最多取两批。传输序号只确认已收到，只有 [Core 提交](CORE-STORAGE.md#plugin-metric-writer) 成功才报告已保存。

计满或写入失败保留最早未确认时间。恢复后把缺口和新读数一起提交。连续三批失败时停止自动保存，在原范围内检查存储后可手动重开。不会重复提交结果不明的读数。突然退出或长期故障可丢失未确认的帧和仍在内存中的缺口，详见[未验收项](../records/OPEN_ITEMS.md#e2e-10)。

计划 024 提供计数器。[061 快速设置](FRONTEND.md)同时选择性能、[健康](HEALTH.md)与[预算](BUDGET.md)。性能页支持手动和定时刷新，隐藏时暂停查询。

## 验证

在这台 Linux x86_64 主机上，脉冲测试读取了 `/proc/stat`、`/proc/meminfo` 和 `/proc/loadavg`。这台主机没有 DRM GPU 计数器、cpufreq、温度区、hwmon、电池或 RAPL 目录，因此这些读数是不支持。观测测试要求测得的内存总量、不超过总量的可用内存、等于二者之差的已用内存、0 到 1,000,000 ppm 的 CPU 差分、至少为 1 的进程数、首行历史里没有数值的 CPU 基线、内存总量峰值、已提交的混合序列 `pulse.memory.total.bytes`，以及不支持的 GPU 读数没有对应的混合序列。暂停期间采样计数不变。禁用写入了 `joined`。工作区运行的计数见[工程记录](../records/STATUS.md)。

最初的 Linux 主机未运行 Windows 测试。后续 [061 Windows 11 实测](../records/CLIENT_061.md)观察到 GPU 利用率变化、专用显存和热区温度。该设备没有可用的 CPU 温度读数。E2E-08 仍未完成。

## 090 · 预览时间

[资源诊断预览](PLUGINS.md#resource-preview)沿用移至 Core 的 live-v1 解码。以帧序号和时间标识实测。对同一帧重复预览时身份相同，缓存温度单列。整机内存使用率只取本帧实测的已用与总字节数。缺失时显示未提供。原采样节奏和历史写入保持不变。

<a id="disk-preview"></a>

## 091 · 磁盘预览配对

[磁盘与存储预览](PLUGINS.md#disk-preview)直接复用同一 `live-v1` 解码，不修改 `strata.pulse`。响应同步携带 `pulseSequence`、`pulseSampledNs`、保存进度与八项读数分项（`measured`、`cached`、`unavailable`），与 Disk 快照和 Core 存储阶梯并列展示。缓存温度仍不计入 `measured`，尚无首帧时返回 `unavailable`，原采样节奏和历史写入保持不变。

<a id="pending-history"></a>

## 098 · 保存周期与待存读数

[设置与性能页](FRONTEND.md#pulse-saving)共用正在运行的 Pulse。未加密的受限桌面宿主按用户工作区读取 `pulse-interval.json`。文件不存在时使用 300 秒。可选 60、300 或 1,800 秒，配置不变时不重写文件。无周期参数的兼容入口仍用 072 的短批次。加密工作区继续按 077 在每次会话单独授权，不向此队列提供读数。

首帧启动单调时钟。时间到、任一序列达到 8,192 点或已分配的点缓冲达到 3 MiB 时提交，以先到者为准。高水位检查包含可重试批次，按帧检查，最后一帧可能越过阈值。此值不含查询快照、容器索引或压缩临时内存。仅记录带值的实测读数。沿用原时间、整数精度和 [Hybrid 提交](CORE-STORAGE.md#buffered-commit)。峰值改变才更新兼容文件。

暂停、正常停止和改周期前先保存待存帧。授权范围变化时先在旧范围提交。若失败，撤权仍生效，旧队列不得带入新范围。异常中断可能丢失未提交读数。写入受阻时停止自动重试并显示最早未写时间。填满后按实际帧数与点数记录未入队缺口。结果不确定的批次单独计数。074 的失败处理适用于旧兼容入口。
