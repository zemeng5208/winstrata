# 网络插件

[English](../../architecture/NET.md) · [索引](../INDEX.md) · [插件宿主](../../../core/src/plugins/mod.rs) · [计划 031](../roadmap/PLAN.md#pr-031)

计划 031 是 `plugins/strata-net` 中的官方插件 `strata.net`。显示名称为 StrataNet（`PL-02`），程序为 `winstrata-strata-net`。它沿用现有原生帧协议：传入绝对 `--manifest` 和 `--state` 路径，一次一个 JSON 帧；原始数据包字节保留在 Core 的 `PacketLedger` 内存中，不通过插件标准输入/输出帧传输。

## 登记与生命周期

只有当 `winstrata-strata-net` 是 `winstrata-runtime` 旁边的普通文件时，`PluginHost::open` 才登记 `strata.net`。登记条目为 `builtin`，版本 `1.0.0`，`rescue: false`，在启用前保持禁用。其能力包括 `net.observe`、`net.topology`、`net.discover`、`net.policy`、`net.tag` 与 `net.export`；权限包括 `event.publish`、`storage.private`、`history.read` 与 `plugin.call`；声明事件 `net.flow`、`net.interface`、`net.topology`、`net.discovery` 与 `net.gap`。第三方 `install` 仍返回 `builtin_closed`，`uninstall` 仍返回 `builtin_retained`，缺少可执行文件时 `enable` 返回 `implementation_absent`。

启用会启动 `winstrata-strata-net` 子进程；暂停和恢复保留进程并响应宿主预算节流；禁用和停止会干净退出，向私有文件 `released` 写入 `joined`，仅刷新聚合计数器 `stats.json` 后以 0 退出。收到 `fault` 帧会以退出码 7 终止，故障隔离不影响兄弟插件。

<a id="net-counters"></a>

## 096 · 网络累计计数

从插件页启用网络插件，在设置中选择网卡，启动实时监视后打开网络页。页面显示已观测次数、最近一次查询的保存状态和最早待存时间。“刷新状态”与“立即保存”不启动观测，不改变策略，也不发起扫描。出现错误时先检查工作区、权限和可用空间。

沿用 [U05 保存时钟](../roadmap/UPGRADE.md) 的普通通道。累计量使用固定字段。在首条待存记录后按单调时钟等待 300 秒，后续观测不重置期限。配置、已授权发现结果的计数、明确保存、暂停与退出会提前提交。强制退出可能损失待存部分。失败后保留内存累计值及最早时间，停止定时重试。存储故障期间及关闭后不承诺恢复未确认部分。

桥接只接收当前运行中实例的进程号。宿主核对授权、非空网卡、范围和锁定状态后，把 `net-stats-status` 和 `net-save-stats` 映射到固定的 `net.observe` 模式 `stats_status` 和 `save_stats`。次数与纳秒按字符串返回。切换工作区、锁定、撤权或更换进程后清除旧页面。

宿主限定网卡集合，仅允许非空子集。网卡、路由、邻居、DNS 与连接按范围处理，切换后作废原快照和拓扑。复用 `Snapshot::process_owners` 按当次端点 PID 返回名称与启动时间。空表跳过进程枚举。无跨轮缓存，不据此判断退出。Windows 的完整系统采样保持原行为。

沿用私有 `stats.json` v1，最多 4,096 字节。缺失才初始化。损坏、未知版本、权限或内容异常时拒绝改写。新内容先写同目录私有临时文件，完成同步后比对旧内容再重命名。字节相同时只确认原文件。没有落盘连接明细、拓扑或原始包，保留 [OI-025](../records/OPEN_ITEMS.md#oi-025)。

`stats.lock` 是空的私有锁文件。网络运行实例在打开计数前获取独占锁并持有到退出。新实例不能与旧实例同时发布同一工作区的计数。热重载先结束旧实例，再按原授权重开。不同工作区独立。中途被其他程序修改的统计文件仍按内容冲突处理。

## 观测、归因与协议识别

`net.observe` 通过 `winstrata_kernel::Observer::collect` 执行用户态接口枚举与 IPv4/IPv6 TCP/UDP 连接表采集，并补充以下信息：

- **真实进程归因**：核验后的 PID、进程启动时间与镜像名（Windows 通过 `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`、`GetProcessTimes` 与 `QueryFullProcessImageNameW`；Linux 通过 `/proc/<pid>/stat` 与 `/proc/<pid>/comm`）。对 Core、插件宿主与 `strata.net` 自身产生的环回或控制连接执行意向自抑（`suppressed_self`）。
- **宿主范围与可见性上下文**：通过 `PluginHost::set_collection_scope` 传入的接口范围（`scope_interfaces`）、系统代理配置（Windows 读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`，Linux 读取代理环境变量）、提权状态与防火墙配置（Windows 读取 `TokenElevation` 与 `SharedAccess\...\FirewallPolicy` 注册表，Linux 读取 `sysfs`/`/proc/net`）。
- **线缆头部识别（`proto.rs`）**：协议分类（`dns`、`http`、`tls`、`quic`、`icmp`、`icmpv6`、`tcp`、`udp`、`plain`、`encrypted`）严格依赖真实报文与载荷头部特征；端口号（包括 `443` 或 `80`）绝不用于推定加密或协议类型。无法打开原始套接字时记录明确的 `capture_inaccessible` / `driver_image_absent` 缺口。
- **过滤、预算与范围分账**：主动排除（`filtered_count`）、非选定范围（`unselected_count`）、资源预算暂停/丢失（`budget_paused`、`budget_lost_count` 与 `net.gap` 事件）与自监视抑制严格分开计数，不将用户过滤混淆为采集丢失。

## 本地拓扑与默认关闭的授权发现

`net.topology` 在内存中构建本地主机、网卡、网关/路由（Windows 使用 `GetIpForwardTable`，Linux 读取 `/proc/net/route`）、ARP/邻居（Windows 使用 `GetIpNetTable`，Linux 读取 `/proc/net/arp`）及活跃远端节点拓扑。每条边均明确区分 `observed`（直接观测）与 `inferred`（推断），并如实报告可见性限制（`driver_image_absent`、`physical_switch_ports_unobservable`、`lan_broadcast_unobserved`、`capture_inaccessible`、`loopback_raw_capture_unavailable`）。

`net.discover` 默认关闭（返回 `discovery_disabled`），不进行后台扫描。仅在显式授权启用并指定私有网段或环回 CIDR（前缀 `>= /24`）时，才结合本地 ARP/邻居表执行有界只读探测（每轮最多 `16` 个主机探测、最多 `4` 个 TCP 连接端口探测与短超时）；明确拒绝公网扫描，绝不注入伪造报文或执行入侵试探。

## 零未标记落盘、选择性留存与 PCAPNG 导出

实时原始报文严格留存在 Core 宿主的内存账本 `PacketLedger`（默认策略 `memory_only`，可选开启 `tagged_only`；可配置上限 `256` 至 `16,777,216` 字节，默认 `262,144` 字节）。`all` / `persist_all` 等全量落盘策略会被拒绝（`policy_rejected`）。关闭标记功能也不会退化为全量持久化。

依据待决项 [OI-025](../records/OPEN_ITEMS.md#oi-025)，未标记原始包以及未标记连接元数据（IP、域名、进程、端口、流历史、拓扑节点/边、发现主机）均只留在内存中，严禁以任何形式（含临时文件）写入磁盘。私有状态文件 `stats.json`（Windows 下采用与 Core 私有文件相同的显式所有者及受保护 DACL `O:<user>D:P(A;;FA;;;<user>)` 创建）仅保存聚合统计计数与策略配置（`policy`、`cap_bytes`、`discovery_enabled` 及累计计数）。

`net.tag` 将符合规范的风险标记（经过长度与控制字符校验的 `reason`、`source`、`confidence`）绑定至 `PacketLedger` 中的完整内存报文，并提交到 Core `Hybrid` 的 `captures` 分段，与 `strata.storage` 抓包容量计账和确认清理集成。超时被释放、已截断、处于 `memory_only` 或字段非法均如实失败，绝不溢出未标记字节。`net.export` 与 `Core::export_pcapng` 导出标准 `.pcapng`（`0x0A0D0D0A` SHB、按链路类型去重 IDB 及含 `opt_comment` 风险注释的 EPB），输出路径受限于 `<user>` 目录之外并附带私有 DACL。

## 边界与开放事项

- [OI-025](../records/OPEN_ITEMS.md#oi-025) 在所有者决定前保持开放：严格不持久化任何未标记连接元数据。
- 已签名 WFP/NDIS 内核驱动 `strata-net.sys` 仍属于 [OI-007](../records/OPEN_ITEMS.md#oi-007)；提权/CI 下的非环回实时 TLS 抓包证据仍跟踪于 [OI-034](../records/OPEN_ITEMS.md#oi-034)。
- [061](../records/CLIENT_061.md) 在指定目录和网卡后将 `/network` 接入运行中的网络插件。进入页面时读取一次被动快照，可手动刷新。查询发现状态不会启动扫描。Windows 11 的一次采样显示 134 条流、零次扫描。普通用户原始抓包返回 10013。
- 完整页面与自定义仪表盘仍属 [PR 042](../roadmap/PLAN.md#pr-042)，MCP 暴露属 [PR 045](../roadmap/PLAN.md#pr-045)，持续压力测试属 [PR 048](../roadmap/PLAN.md#pr-048)，完整端到端验收 [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) 仍保持开放。

## 验证

证据见[工程记录](../records/STATUS.md#pr-031-验证)。
