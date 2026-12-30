# 原生插件契约与生命周期

[English](../../architecture/PLUGINS.md) · [文档索引](../INDEX.md) · [Rust 宿主](../../../core/src/plugins/mod.rs) · [运行时](../../../runtimes/src/main.rs) · [语言运行时](RUNTIMES.md) · [计划 014](../roadmap/PLAN.md#pr-014)

计划 014 引入原生包契约、依赖检查和进程生命周期。官方目录保留 25 个身份。

<a id="desktop-monitors"></a>

## 061 桌面监控

[061 Windows 客户端实测](../records/CLIENT_061.md)在测试构建中识别出 16 个实现。061 的桌面控件只接入了七项。

[093](../roadmap/PLAN.md#pr-093) 的 `/state` 通过 `supportedMonitors` 列出 24 个非救援插件。选择仍受完成引导、工作区、根目录、网络接口、进程范围、平台和已有权限约束。只有处于实时状态且未锁定的宿主能按[协议](PROTOCOLS.md#reload-plugin)重载单项。重新检查清单与权限，释放旧实例和相关订阅，保留其他插件。进程内采集器替换会话，进程外插件保留原采集模式并获得新进程号。救援通道始终单独处理。

- 引导期间，`opt-in` 记录选择。完成引导时，宿主为符合条件的选择保存启用状态，并核对已安装程序、清单及已有授权。待批权限会阻止启用。监测必须指定目录，已选网络插件补齐网卡后可启用。
- 引导完成后，在已就绪且解锁的工作区选择一次即可切换启用状态。`changed` 标识本次变更或重试的单项。发生故障、失去范围或权限后，仍可取消选择以停用插件。开关不能授予新权限、授权救援或确认删除。
- 这些实例只在实时监控期间运行。实时切换只影响所选实例，其他进程继续运行。查询不会启动缺失的实例。桌面暂停、切换历史、停止、锁定和退出会释放监控会话，与通用宿主接口单独暂停一个插件的语义不同。重开工作区时保留偏好，监控处于停止状态。

<a id="sampler-controls"></a>

## 079 · 单项暂停和恢复

在 061 的七项基础上，市场沿用现有 `opt-in`、内置清单核验和权限，为 Process、Services、Startup 提供三项可选实时监测。快速设置不自动选择。要求已完成引导、已解锁且已选目录，Process 还要求已启用进程监测或指定名称。真实程序启动前复核工作区、保存的范围与选择。桌面以 `--activity-view` 启动同一采样器。保留成功次数和上一次读取结果（等待、完成、部分或不可用），不输出进程路径、服务清单、启动命令和事件详情，不读写兼容快照。失败不增加次数。普通后台路径继续保存既有事件、清单和计数。禁止把同一个运行实例切到另一种用途。

[市场](FRONTEND.md#sampler-controls)只允许对已启用、授权范围内、PID 相符的运行实例提交 `sampler-status`、`pause-sampler`、`resume-sampler`。请求仅含 `command`、`plugin`、`pid`，不得授予权限或隐式启动。状态从原有 `*.observe` 调用读取，次数为十进制字符串，附带 `phase` 和 `quality`。暂停或恢复必须先核验子进程 PID 和肯定应答，三种采样器还要核对目标阶段，然后更改阶段和订阅。拒绝过期进程号、错误阶段与额外字段。全局暂停仍释放会话，单项暂停仅在当前会话内有效。 正常释放宿主时，对这三项和 Pulse 使用原有限时停止和回收机制。

## 契约

版本化记录放在 `protocols`。清单是协议版本 1.0 的命名 JSON 对象。它包含插件 id、显示名、`plugin_version`（`major`、`minor`、`patch`）、`kind`、`runtime`、能力、权限、依赖、事件和 `rescue`。

插件 id 为 1 到 64 字节。它以小写字母开头，随后只使用小写字母、数字、`.` 或 `-`。它不能包含 `..`，也不能以 `.` 结尾。能力、事件和依赖 id 使用同一形式。`exact` 要求版本相等。`compatible` 在主版本 0 时保持同一次版本且修订不低于要求，在主版本 1 及以上时保持同一主版本且次版本和修订不低于要求。更新必须严格更新。

权限为 `event.publish`、`event.subscribe`、`history.read`、`plugin.call` 和 `storage.private`。只有 `strata.rescue` 可以把 `rescue` 设为真。其他清单这样设置时返回 `rescue_isolated`。本宿主安装的包，`kind` 必须是 `third_party`。`runtime` 是 `native`，或[语言运行时](RUNTIMES.md)中的一种。

宿主和插件进程在标准输入输出上一次交换一帧：小端 `u32` 长度加 JSON，长度为 1 到 65,536 字节。操作是 `ping`、`pause`、`resume`、`stop`、`disable`、`emit`、`invoke`、`read_state`、`fault` 和 `result`。文本字段最多 1,024 字节，不能包含控制字符。运行时报告自己的进程 id。宿主把它与 `Child::id()` 比较。

## 宿主

`Core::open()` 仍使用操作系统定位目录。`Core::open_at` 对显式指定定位目录的调用方公开。`Core::open_plugins` 要求已经选择用户目录，并打开 `<用户>/plugins`。控制文件是 `core.json` 旁边的普通私有文件，不在 `vault.wsv` 内。计划 006 的迁移复制用户目录中的普通文件。本计划没有增加插件迁移测试，也不加密这些文件。

| 路径 | 内容 |
|---|---|
| `host.json` | 已安装条目、授权、待授权权限、版本锁定、启用状态，以及 `strata.registry`、`strata.env` 和 `strata.trace` 的启用标志、可用性和范围 |
| `history/<id>.jsonl` | 生命周期动作，保留最近 1,024 行 |
| `packages/<id>/` | 当前运行的包 |
| `recovery/<id>/` | 最近一次安装或成功更新的包 |
| `state/<id>/` | 该插件的私有目录 |
| `staging/<id>/` | 更新期间的候选包 |

包是一层普通文件目录。文件名长 1 到 48 字节，以小写字母开头，只使用小写字母、数字、`.`、`_` 或 `-`。宿主最多接受 16 个文件，每个 64 KiB，并拒绝符号链接。最多安装 256 个插件，最多同时运行 64 个。

原生程序是 `winstrata-runtime`。宿主用绝对路径传入 `--manifest` 和 `--state`，并把工作目录设为私有状态目录。标准错误被丢弃。Unix 上子进程环境被清空。Windows 上子进程保留进程环境，因为计划 004 发现清空环境可能使进程无法创建。每个子进程有一个名为 `ws-plugin` 的线程转发帧。它不占用 Core 调度工作者。关闭宿主时终止仍在运行的子进程，并且不把它们标成故障，因此下次打开时已启用的插件显示为 `stopped`。

## 官方目录

`list` 始终返回这 25 个身份。`strata.registry` 是[注册表插件](REGISTRY.md)里的进程内监视。`strata.env` 是[环境插件](ENV.md)里的进程内监视。`strata.trace` 是[跟踪插件](TRACE.md)里的进程内文件监视。三者都没有包，也都不启动 `winstrata-runtime`。对它们调用 `load`、`update`、`pin`、`grant`、`call` 和 `ping` 返回 `builtin_closed`。对它们调用 `uninstall` 返回 `builtin_retained`。只有 `winstrata-strata-process` 位于运行时旁边时，宿主才登记 `strata.process`，并且在启用前保持禁用。计划 022 以计划 018 登记 `strata.process` 的同一方式登记 `strata.services`：只有 `winstrata-strata-services` 位于运行时旁边时才登记，并且在启用前保持禁用。计划 023 以同一方式登记 `strata.startup`：只有 `winstrata-strata-startup` 位于运行时旁边时才登记，并且在启用前保持禁用。只有 `winstrata-strata-pulse` 位于运行时旁边时，宿主才登记 `strata.pulse`，并且在启用前保持禁用。只有 `winstrata-strata-health` 位于运行时旁边时，宿主才登记 `strata.health`，并且在启用前保持禁用。只有 `winstrata-strata-budget` 位于运行时旁边时，宿主才登记 `strata.budget`，并且在启用前保持禁用。只有 `winstrata-strata-script` 位于运行时旁边时，宿主才登记 `strata.script`，并且在启用前保持禁用。见[脚本插件](SCRIPT.md)。只有 `winstrata-strata-filter` 位于运行时旁边时，宿主才登记 `strata.filter`，并且在启用前保持禁用。见[过滤插件](FILTER.md)。只有 `winstrata-strata-tag` 位于运行时旁边时，宿主才登记 `strata.tag`，并且在启用前保持禁用。见[标记插件](TAG.md)。只有 `winstrata-strata-storage` 位于运行时旁边时，宿主才登记 `strata.storage`，并且在启用前保持禁用。见[存储插件](STORAGE.md)。只有 `winstrata-strata-net` 位于运行时旁边时，宿主才登记 `strata.net`，并且在启用前保持禁用。见[网络插件](NET.md)。只有 `winstrata-strata-disk` 位于运行时旁边时，宿主才登记 `strata.disk`，并且在启用前保持禁用。见[磁盘插件](DISK.md)。仍没有实现的官方 id，`enable` 返回 `implementation_absent`。每个官方 id 的 `uninstall` 都返回 `builtin_retained`，包括 `strata.registry`、`strata.env`、`strata.trace`、`strata.process`、`strata.services`、`strata.startup`、`strata.pulse`、`strata.health`、`strata.budget`、`strata.script`、`strata.filter`、`strata.tag`、`strata.storage`、`strata.net` 和 `strata.disk`。第三方包不能占用这些 id，也不能把 `kind` 设为 `builtin`。只有 `strata.rescue` 关闭批量启用。
| Id | 名称 | 计划 |
|---|---|---|
| `strata.pulse` | StrataPulse | 24 |
| `strata.net` | StrataNet | 31 |
| `strata.trace` | StrataTrace | 21 |
| `strata.apps` | [StrataApps](APPS.md) | 35 |
| `strata.registry` | StrataRegistry | 19 |
| `strata.env` | StrataEnv | 20 |
| `strata.process` | StrataProcess | 18 |
| `strata.services` | StrataServices | 22 |
| `strata.startup` | StrataStartup | 23 |
| `strata.security` | [StrataSecurity](SECURITY_PLUGIN.md) | 37 |
| `strata.snapshot` | [StrataSnapshot](SNAPSHOT.md) | 38 |
| `strata.rules` | [StrataRules](RULES.md) | 39 |
| `strata.health` | StrataHealth | 25 |
| `strata.timeline` | [StrataTimeline](TIMELINE.md) | 41 |
| `strata.budget` | StrataBudget | 26 |
| `strata.mcp` | [StrataMCP](MCP.md) | 45 |
| `strata.rescue` | StrataRescue | 47 |
| `strata.filter` | StrataFilter | 28 |
| `strata.disk` | StrataDisk | 32 |
| `strata.script` | StrataScript | 27 |
| `strata.dependency` | [StrataDependency](DEPENDENCY.md) | 34 |
| `strata.trust` | StrataTrust | 33 |
| `strata.update` | [StrataUpdate](UPDATE.md) | 36 |
| `strata.tag` | StrataTag | 29 |
| `strata.storage` | StrataStorage | 30 |

## 生命周期

`install` 把包复制到 `packages` 和 `recovery`，创建私有状态目录，并让插件保持禁用。声明的权限被授予。`load` 检查每个依赖都已安装且版本兼容。禁用的依赖仍然可以完成加载。`enable` 先把插件记为启用，然后启动它。启动失败时，它可能保持启用，可用性为 `unavailable` 或 `faulted`。

`start` 拒绝禁用的插件、依赖循环，以及已经有另一个运行中插件提供同一能力的情况。它会启动已启用且已停止的依赖。禁用、故障或不可用的依赖返回 `dependency_unhealthy`。子进程必须用自己的进程 id 和清单版本回答 `ping`。退出码 3 是 `unavailable`，不会替换已经在运行的插件。可选的 `startup.json` 在 `ready` 为假时，或 `startup.json` 无效时，运行时在读取标准输入之前以 3 退出。

`pause` 和 `resume` 保留进程，并移除或恢复它的总线订阅。`stop` 要求以 0 退出，并保持插件启用。`disable` 要求以 0 退出，清除启用状态，并保留历史。`fault` 要求以 7 退出。`uninstall` 只适用于第三方插件。历史文件保留。

`update` 先暂存新包。插件正在运行时，第二个进程先对暂存副本做健康检查，然后旧进程才停止。拒绝启动或握手失败会删除暂存并让旧进程继续运行。旧进程干净退出后，宿主写入 `packages` 和 `recovery` 并接管新进程。新增权限留在 `pending`，不会自动授予。`pin` 必须等于已安装版本。锁定会挡住其他更新，直到 `unpin`。

`recover` 在清单可读且插件未故障时返回当前包。否则它恢复 `recovery/<id>`，并在插件已启用时启动它。恢复副本缺失或无效时返回 `dependency_unrecoverable`。`enable_batch` 只启动已经启用、尚未运行且允许批量启动的插件。它不会启用一个被禁用的插件。`strata.rescue` 保持缺席。

## 权限、调用和事件

`grant` 只接受当前处于待授权状态的权限。`revoke` 移除一项授权。如果已安装清单仍然声明该权限，它回到待授权，之后可以再次授予。撤销 `event.subscribe` 会立刻移除该插件的总线订阅。

调用方声明了该能力时，`call` 留在调用方进程。否则调用方需要 `plugin.call`，宿主把调用转给唯一正在运行的提供者。对 `strata.health` 的 `health.observe` 调用会用[自身诊断](HEALTH.md)中的宿主快照替换调用方载荷。对 `strata.budget` 的 `budget.regulate` 调用会用[资源限额](BUDGET.md)中的压力快照替换调用方载荷，宿主再应用返回的动作。对 `strata.net` 的 `net.observe`、`net.policy`、`net.tag` 和 `net.export` 调用走 Core 宿主辅助协调路径，原始报文保留在 `PacketLedger` 与 `Hybrid` 中，不经过插件标准输入输出帧（见[网络插件](NET.md)）。对 `strata.disk` 的 `disk.observe`、`disk.smart`、`disk.io` 和 `disk.budget` 调用会注入 `host_pid` 与 `budget_paused`，通过 `Core::plugin_workspace_footprint` 只读统计工作区占用（只读轮询零落盘）并向总线投射 `disk.health`、`disk.io`、`disk.warning` 与 `disk.gap` 事件（见[磁盘插件](DISK.md)）。其他能力仍使用调用方载荷。`read_private` 需要 `storage.private`，并要求插件读取其状态目录中的一个文件名。运行时拒绝 `..`、符号链接和该目录之外的名称。资源限额处于暂停时，`emit` 在授权检查之前返回 `budget_paused`。这次暂停不停止 `EventBus::publish`。`emit` 需要 `event.publish` 和已声明的事件类型。发布的事件使用设备 `local-plugin-host`、插件 id 作为提供者、每次打开宿主时的新 epoch，以及从 1 开始的每个插件序列。`poll` 返回已经排进该插件所声明类型的事件。一个插件暂停时，共享总线保持运行。

## 本计划未完成的部分

计划 014 对原生运行时实际使用的隔离是独立进程、私有目录，以及一个插件失败时另一个插件继续运行。这不是 AppContainer、Job Object 或 seccomp 沙箱。语言运行时及其操作系统隔离属于[计划 015](RUNTIMES.md)。官方默认界面属于计划 016。计划 017 原有的 `Core::opt_in` 将选择写入 `onboarding.json`，不调用 `enable` 或启动采集器。[061 桌面宿主](#desktop-monitors)单独处理启用。救援是单独的标志，并且不进入该批量选择。计划 018 提供 `strata.process` 采集实现，见[进程来源](PROCESS.md#plugin)。只有 `winstrata-strata-process` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。计划 019 在进程内运行 `strata.registry`。计划 020 在进程内运行 `strata.env`。计划 021 在进程内运行 `strata.trace`。计划 022 以计划 018 登记 `strata.process` 的同一方式登记 `strata.services`。采集说明见[服务插件](SERVICES.md)。计划 023 以同一方式登记 `strata.startup`。采集说明见[启动插件](STARTUP.md)。计划 024 提供 `strata.pulse` 采集实现，见[脉冲计数器](PULSE.md)。只有 `winstrata-strata-pulse` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。计划 025 只在 `winstrata-strata-health` 位于运行时旁边时运行 `strata.health`，并且在启用前保持禁用。计划 026 只在 `winstrata-strata-budget` 位于运行时旁边时运行 `strata.budget`，并且在启用前保持禁用。调节说明见[资源限额](BUDGET.md)。计划 027 在[脚本插件](SCRIPT.md)提供脚本工作台。只有 `winstrata-strata-script` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。该计划不改变 `strata.process`、`strata.registry`、`strata.env`、`strata.trace`、`strata.services`、`strata.startup`、`strata.pulse`、`strata.health` 或 `strata.budget` 的采集。计划 028 提供[过滤插件](FILTER.md)。只有 `winstrata-strata-filter` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。计划 029 在[标记插件](TAG.md)提供标记。只有 `winstrata-strata-tag` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。计划 030 在[存储插件](STORAGE.md)提供确认后的清理。只有 `winstrata-strata-storage` 位于运行时旁边时，宿主才登记它，并且在启用前保持禁用。计划 031 在[网络插件](NET.md)提供网络观测、拓扑、授权发现与 PCAPNG 导出；只有 `winstrata-strata-net` 位于运行时旁边时，宿主才登记 `strata.net`，并且在启用前保持禁用。计划 032 在[磁盘插件](DISK.md)提供磁盘健康、SMART 遥测、逐进程 I/O 归因与逻辑写入监测；只有 `winstrata-strata-disk` 位于运行时旁边时，宿主才登记 `strata.disk`，并且在启用前保持禁用。计划 033 在运行时旁存在原生程序时登记默认禁用的 [StrataTrust](TRUST.md)。其余采集实现属于计划 035 至 047。市场属于计划 043。签名更新和事务回退属于计划 044。救援行为属于计划 047。完整 GUI 替换是 [AG-64](../AGENTS.md#ag-64)，记为计划 053。这里没有实现它，它也不是计划 016 的验收。计划 053 不另加实现计划编号。E2E-06、E2E-11 和 E2E-15 未完成。证据见[工程记录](../records/STATUS.md)。

计划 034 登记默认禁用的原生 [StrataDependency](DEPENDENCY.md)。沿用宿主能力调用，每次采样和翻页都检查调用方、提供方、文件、进程、工作区和密钥状态。采样与依赖判定归插件。

计划 035 登记默认禁用的原生 [StrataApps](APPS.md)（`winstrata-strata-apps`），在每次 `apps.observe`、`apps.session` 与 `apps.profile` 调用前后检查调用方/提供方权限、保险库解锁状态与授权根目录，并将生命周期事件投影到共享 `EventBus`。

计划 036 登记默认禁用的原生 [StrataUpdate](UPDATE.md)（`winstrata-strata-update`），以严格只读方式观测 Windows KB、驱动、可选功能、更新错误、待重启标记及更新缓存占用，并在宿主核验范围/保险库/权限与投影总线事件。

计划 037 登记默认禁用的原生 [StrataSecurity](SECURITY_PLUGIN.md)（`winstrata-strata-security`），以严格只读方式客观观测安全配置、证书库、已授权权限属性与非系统加载模块，并在宿主强制范围/保险库/权限核验与事件投影。

计划 038 登记默认禁用的原生 [StrataSnapshot](SNAPSHOT.md)（`winstrata-strata-snapshot`），提供授权范围内的手动全量/增量快照、分页差异比对、完整性校验的导入导出（含加密工作区明文转换显式授权）以及默认关闭且零内置预设的自动化策略。

计划 039 登记默认禁用的原生 [StrataRules](RULES.md)（`winstrata-strata-rules`），以严格只读方式执行用户自定义可视化规则、多源关联窗口、数值/字符串阈值与本机通知队列，零内置预设。

计划 041 登记默认禁用的原生 [StrataTimeline](TIMELINE.md)（`winstrata-strata-timeline`），提供多轨历史时间线、缩放分桶、缺口与置信度标注、来源溯源跳转、仅供分析历史回放（`system_side_effects: 0`）及授权 JSON/CSV 区间导出。

计划 045 登记默认禁用的原生 [StrataMCP](MCP.md)（`winstrata-strata-mcp`），仅限本机认证代理（`stdio`/环回）、拒绝远程调用、动态管理工具注册与撤销、按代理执行调用预算并全量审计本机加密历史查询。

<a id="shared-activity"></a>

## 080 · 进程和软件共用一次真实采样

[升级方案 U04](../roadmap/UPGRADE.md#collection) 的第一组消费者沿用 `PluginHost` 和内置插件协议。桌面已认证的 `shared-activity` 命令只接受命令名及两个当前实例号 `sourcePid`、`appsPid`。路径、进程表和权限均来自宿主。普通插件调用不能使用内部传输指令。

每次交付均限于同一宿主。宿主在请求前、收到采样后和最终投递前核对用户工作区、保护状态、已保存与运行中范围、两个内置清单及全部原权限、用户选择和实例。暂停、受预算暂停、锁定或撤权均拒绝。读取状态只查子进程句柄，发现退出就回收该实例，记录故障并保留选择。用户主动查看才刷新解锁会话。

[Process](PROCESS.md#shared-activity) 的下一次快照同时提供进程行和 [Apps](APPS.md#shared-activity) 需要的文件。先逐行检查授权，再按采样路径分组，核对规范路径、基础保护和目录句柄。按规范路径去重，逐文件查询一次。响应保留两个 PID、十进制字符串表示的序号、纳秒时间与可用精度、部分结果标志和程序组。每组含名称、路径、文件长度、可为空的分配字节数和进程号、启动时间、进程名。结果不写入历史。3 秒预算耗尽时丢弃结果。其余来源和不同字段的订阅见 [OI-067](../records/OPEN_ITEMS.md#oi-067)。

<a id="activity-readers"></a>

## 081 · 多个请求共用下一次采样

桌面只在会话凭据匹配且命令形状正确时登记。宿主为当前用户与工作区保有独立的登记表。来源和字段固定为上面的 Process 与 Apps 结果，精度沿用真实采样，时间语义是下一次采样。两个实例号都要一致，客户端不能提交路径、筛选、权限或额外字段。登记仅保留宿主的弱引用和一次性编号，不授予读取权限。

每个宿主同时最多登记 16 个请求。登记锁与桌面会话锁分开，跨进程调用和路径核对时不持有登记锁。首位读者按既有流程核对权限和范围，在发出 `take` 前确定读者数 `requests`。同批等待者逐一通过原授权检查后领取同一份只读结果。之后的请求进入下一批，不能复用前一批的值、序号或时间。3 秒预算从该批首次登记算起。失败只返回错误代码，不把失败当成空结果。

锁定、权限变动、监视范围切换、暂停、实例退出或关闭工作区都会使未交付的登记失效。恢复原权限也不能重放旧登记。最后一个登记取消或完成即释放待交付数据。浏览器取消后丢弃晚到的响应，已发出的同步采样仍受原期限约束。普通状态读取不触发采样。

<a id="shared-dependencies"></a>

## 085 · 依赖检查的桌面入口

认证桌面命令 `shared-dependencies` 只接受 `sourcePid`、`dependencyPid`、`op` 和对应参数。`programs` 无参数，按次读取选择列表。`trace` 只收 `paths`，`page` 还需 `sample` 和 `offset`，单人查看的 `clear` 只收 `sample`。返回[依赖图](DEPENDENCY.md#shared-modules)或明确错误。切换实例或撤权后旧页失效。这些操作必须明示选择两个提供方，不依赖 Apps，亦不新增权限。普通插件保持原 `dependency.inspect` 路径，仅宿主可传送模块。[086](DEPENDENCY.md#dependency-readers) 复用 081 的登记，按操作和有序选择分别合并列表和依赖图，核对各自的读者号。见 [OI-067](../records/OPEN_ITEMS.md#oi-067)。

<a id="security-view"></a>

## 087 · 安全检查的独立和共享路径

[安全状况](SECURITY_PLUGIN.md#live-security)沿用 081 的宿主登记。在用户和工作区相同的受限宿主内，按 Security 实例、是否读取模块、Process 实例和原始有序路径分组。只合并采集开始前登记的请求，保留全队列 16 人及 3 秒预算。首人触发，逐人复核保险库、监测授权、启用状态、当前实例、`history.read`、`storage.private`、范围和真实路径。拒绝链接、重解析点、非本地路径与重复选择。最后一人离开即释放结果。重选不能恢复旧请求。Process 的暂停、退出、撤销仅使依赖它的请求失效。全局锁定与范围变更清空全部请求。

内部传送复用原进程分块器。外部调用仍按各自清单和参数核验，不能向 `security.observe` 传入内部指令。失败和末帧清除临时内容。未增加常驻任务、历史点或持久化格式。跨消费者的统一调度仍见 [OI-067](../records/OPEN_ITEMS.md#oi-067)。

## 089 · 同一进程采样的两种视图

[程序占用和进程号](DEPENDENCY.md#program-details)使用现有宿主队列。详情请求一起登记列表与软件活动。总计最多 16 份，空位不足时两份都拒绝，沿用较早登记起算的 3 秒预算。单独登记也可加入。只合并同一用户、工作区、受信宿主、Process 实例、范围和下一实测语义完全相同的两类请求。

在发出取样前固定两组。锁内只处理登记，不进行插件调用或路径核验。每组分别复核运行实例、授权与权限代次。原始帧只转交给另一组一次。各自投影并按读者授权交付。取消、撤权或超时使相关登记失效。最后一位离开时释放。后来的读者不得复用完成的结果。依赖图与安全查询保持各自的采样时序。

<a id="resource-preview"></a>

## 090 · 同组读者共用一次资源诊断预览

桌面按 Pulse、Health 和 Budget 三个进程号在原宿主登记。固定字段的预览占一份登记，与其他查看共用 16 份、3 秒的上限。开始读取前的相同请求共用不可变结果。后到者重新读取诊断计数，可能仍看到同一 Pulse 序号和实测时间。没有新增采集器或历史点。

读取前、插件调用后和逐份交付前核对用户、工作区、保险库、范围、已保存选择、权限、运行实例和请求有效期。预览无须开启进程监视或选择程序路径。授权变化、暂停或退出清除受影响登记和预览 CPU 基线。最后一位读者离开后释放结果，宿主单独保留一份供下次比较的 CPU 基线。宿主读取和插件调用在登记锁外进行。

每组读取一次最近已发布的 [Pulse 帧](PULSE.md)、已接入计数、宿主 CPU 和驻留内存。[Health](HEALTH.md) 统计实测和故障，[Budget](BUDGET.md) 在调节器副本上评估。仅宿主经[桌面命令](PROTOCOLS.md#resource-preview)交付选定字段。原有独立操作仍可用。

<a id="disk-preview"></a>

## 091 · 同组读者共用一次磁盘与存储预览

桌面按 Disk 与 Pulse 两个进程号在原宿主登记。固定字段的预览占共享 16 份、3 秒登记队列中的一个槽位（`View::Disk`）。开始采集前到达的相同请求共用一份不可变 `DiskPreview`，后到读者进入下一组。093 已将 `strata.storage` 纳入 `MONITORS` 与 `monitor_candidate`，手动启用和重载独立于预览。删除确认与阈值阶梯继续留在 Core。

读取前、插件调用后和逐份交付前，核对用户、工作区、保险库未锁及代次、`host_restricted`、`saved.complete`、运行与已保存的 `collection_scope` 一致、已保存选择、权限（`storage.private` 与 `history.read`）、`!budget_paused`、运行阶段和匹配的两个实例号。预览无须开启进程监视，也不额外强制根目录列表非空。`strata.disk` 变更仅失效 `View::Disk`，不误伤 Process、Apps、Dependency、Security 或资源预览；`strata.pulse` 变更失效 `View::Resources` 与 `View::Disk`；全局锁定或范围变更清空全部待交付组。最后一位读者离开即释放 `Arc<DiskPreview>`。全部宿主校验与插件 IPC 均在登记锁外执行。

宿主通过 `invoke_raw` 直接向 [Disk](DISK.md#disk-preview) 发送 `preview-v1`，绕过 `disk_call`（不发布总线事件、不递增 `live.sequence`、零磁盘写入），读取最近一帧 [Pulse `live-v1`](PULSE.md#disk-preview)，并调用 Core 纯只读[存储预览](STORAGE.md#disk-preview)。公开 `PluginHost::call` 拒绝 `preview-v1`。仅宿主经[桌面命令](PROTOCOLS.md#disk-preview)交付选定字段。原有独立的磁盘、性能与存储操作继续保留。

<a id="shared-persistence"></a>

## 092 · Services 与 Startup 跨安全与依赖共享

[升级方案 U04](../roadmap/UPGRADE.md#collection) 的服务、驱动、任务和启动项分组在既有 16 份、3 秒登记队列（`View::Persistence` 与 `View::Graph`）上，将正在运行的 `strata.services` 与 `strata.startup` 采集结果共享给 `strata.security`（`shared-persistence`）与 `strata.dependency`（可选 7 键 `shared-dependencies` `trace`）。全部宿主校验与插件 IPC 均在登记锁外执行。

并发到达的 `shared-persistence` `op: "open"` 仅按 `(servicesPid, startupPid, securityPid)` 分组（不含初始 `kind`），因此同组读者即便请求不同初始分类也共用同一次采样。每位读者分配独立 `reader` 编号（`1..=16`；`count >= 2` 时响应附带 `reader` 与 `requests`，单读者省略）。`op: "open"` 调用 `trust_unlocked()` 且始终将 `flaggedOnly` 重置为 `false`；`op: "page"` 调用 `trust_access(false)`，翻页绝不续期空闲锁。每次操作前后均双重核验用户、工作区、保险库未锁、`host_restricted`、`saved.complete`、运行与已保存范围一致且 `!scope.roots.is_empty()`（Services、Startup 与 Security 均不要求 `watchProcesses`）、`!budget_paused`、运行阶段、实例号、`history.read` 与 `storage.private`、代次及 `readers.accepts(reader)`。单人 `clear` 仅移除该读者；仅当 `live.is_empty() && !activity_readers.pending(group)`（或下次宿主核查、撤权、暂停、退出与关停）时才发送 `persistence-v1/forget`。

当同一 `servicesPid`（或 `startupPid`）同时存在未封组的 `View::Persistence` 组与绑定该源的 `View::Graph` 组时，首封组将二者配对（`State::PairedPersistence`），共用单份 `Arc<ServiceSample>` 或 `Arc<StartupSample>`，并由两侧消费者各自独立完成授权与投影。

[ERR-192](../records/modules/core.md#err-192) · 配对时只记仍需实采的来源 PID。中间组从前一组继承的帧不能再交给更晚登记的组。首次传输或首页复核失败，清除宿主游标并调用 `forget` 释放插件分块和缓存。

宿主安全边界与精准失效隔离：

- `core/src/plugins/mod.rs::invoke_payload` 对公开 `PluginHost::call` 显式拦截并返回 `permission_denied`：`strata.services` 与 `strata.startup` 的 `activity-v1/`（与 `strata.process` 对齐）、`strata.security` 的 `persistence-v1/` 以及 `strata.dependency` 的 `services-v1/` 与 `startup-v1/`，与公开入口严格 JSON 反序列化构成纵深防御。
- `ActivitySessions::selection_changed`、`PluginHost::invalidate_activity` 与 `reap_activity_providers()` 同步纳入 `strata.services` 与 `strata.startup`（并调用 `release_idle_persistence()`）。
- `Queue` 将 `services_generation` 与 `startup_generation` 独立于纯进程 `graph_generation`：`Queue::cancel(Some(id))` 针对 `strata.services` 仅失效引用 `services: Some(_)` 的 `View::Persistence`/`View::Graph` 组，针对 `strata.startup` 仅失效引用 `startup: Some(_)` 的组，绝不误伤 Process、Apps、Pulse、Resources、Disk、独立 Security 或纯 Process+Dependency 依赖图。全局锁定或范围变更仍清空全部待交付组。详见[桌面协议](PROTOCOLS.md#shared-persistence)、[服务](SERVICES.md#shared-persistence)、[启动项](STARTUP.md#shared-persistence)、[安全](SECURITY_PLUGIN.md#shared-persistence)与[依赖](DEPENDENCY.md#shared-persistence)。

<a id="u07b-lifecycle"></a>

## 102 · U07-B 按需休眠/唤醒与指数退避故障隔离

`core/src/plugins/lifecycle.rs`（`#![forbid(unsafe_code)]`，零后台线程）在 `PluginHost` 上新增两项确定性机制：

- **休眠/唤醒不漏首条事件**：停止空闲子进程之前，`PluginHost::sleep_plugin` 将 `live.subscriptions`（含 `EventBus` 有界队列与序号游标）整批移入 `dormant`；休眠期间 `EventBus` 持续接收缓冲事件（溢出自动记 `GapReason::Lost`，严禁静默丢弃）。`wake_plugin` / `wake_pending` / `poll` / `call` 先复核授权、保险库锁定态与 `event.subscribe`，经既有 `start_mode` 启动子进程并原样归还订阅集合，零退订/重订窗口。硬拒绝 `strata.rescue`（`rescue_excluded`）、排除进程内三项 `strata.registry`/`strata.env`/`strata.trace`（`in_process_unsupported`），有活跃任务或待写缓冲返回 `busy`。`disable`、`uninstall`、`revoke(event.subscribe)`、范围变更与锁库立即清空休眠缓存。自动休眠默认关闭（`sleep_idle_secs: null`）。
- **指数退避故障隔离**：`FaultState` 仅使用调用方注入的 `Instant`（默认 `max_attempts = 5`，`1s → 2s → 4s → 8s → 16s`，单步封顶 `60s`，稳定窗口 `60s`）。达上限时，内置插件进入 `RecoveryPending` 并仅调用一次既有 `recover(id)`（恢复后再崩直接进入 `Quarantined`）；第三方插件直接进入 `Quarantined`，禁止静默自愈或扩权。隔离时记录 `GapReason::Lost` 缺口与有界 `history/<id>.jsonl` 审计，绝不波及兄弟插件或重启 `EventBus`。`reset_fault(id)` 仅在显式调用时清零故障状态，绝不授予新增权限。
- **兼容性汇报**：对外 `PluginReport.phase` 保持既有取值（`"stopped"` / `"faulted"`），生命周期详情通过 `PluginHost::lifecycle_status` / `lifecycle_snapshot` 与桌面 `lifecycle-v1` 增量返回。同权限只读插件合并单进程不包含在 U07-B，留待后续独立实测 PR。
