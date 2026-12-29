# 公共观测协议 v1

[English](../../architecture/PROTOCOLS.md) · [Rust 库](../../../protocols/src/lib.rs) · [计划 005](../roadmap/PLAN.md#pr-005)

Core、采集器和插件可使用同一组事件、对象引用和诊断类型。JSON 是此次跨语言兼容验证使用的参考表示。服务消息分帧、身份认证、授权和审计由 PR 008 实现。记录中的来源标识和观测到的用户不授予任何权限。

## 读写与兼容

使用 `Event::from_json`、`Event::to_json`，或 `ProtocolError` 的同名方法。1.0 写入端输出 JSON 对象。读取端可读后续 1.x 次版本新增的可选字段，跳过无法识别的字段，并拒绝未知的记录类型或缺口原因。改变必需语义须升级主版本。JSON 入口先读取版本，再解释记录，保证收到不兼容主版本时返回 `unsupported_version`。

1.0 写入端拒绝按未来次版本重写数据。需要无损转发时须保留原始消息。显式生成 1.0 投影时，仅保留 1.0 能理解的字段。调用方按稳定错误码处理，并保留原生错误码所属的域。解码器使用 `invalid_json`（语法或截断）、`invalid_record`（结构、取值或约束）、`unsupported_version`。诊断中不回显输入值。应用可定义新错误码，例如 `source.access_denied`，旧调用方仍能读取。

```json
{"version":{"major":1,"minor":0},"code":"source.access_denied","detail":"Cannot open this event channel","native":{"domain":"win32","code":"5"}}
```

## 身份、时间和不完整观测

| 字段 | 生产者与消费者约定 |
|---|---|
| `source` 与 `sequence` | 事件键由设备、提供方、来源实例和序号组成。生产者提供稳定的设备和提供方标识，序号重置时启用新的唯一实例，并在各实例内分配递增正序号。消费者在同一来源实例内按序号排序。不同来源独立计数。 |
| `time` | `unix_ns` 为距 UTC Unix 纪元的有符号纳秒值。已知观测精度时，来源可提供正数 `precision_ns`；未知则省略。校时允许观测时间回退。计量单位本身无法证明时钟精度。 |
| `subject`、`user`、`process` | 对象引用由设备、对象类型和稳定标识组成。来源记录号需包含保证唯一性所需的通道或代次。用户标识在设备范围内解释。进程实例由设备、系统启动实例、PID 和进程启动时间确定。仅能观测 PID 时可记录这项证据，并省略无法确定的进程实例。 |
| 归因与完整性 | 直接观测 `observed` 和推断 `inferred` 均携带证据引用，无法归因使用 `unknown`。声明范围内完整时使用 `complete`，部分观测使用 `partial` 并给出原因。可选身份字段允许缺失。生产者须区分无法获得的值和已观测值。 |
| 标量 | 序号、区间边界及已知精度为正的无符号 64 位整数，时间为有符号 64 位整数。JSON 使用规范十进制字符串以保留 JavaScript 精度，计算可用 `BigInt`。有符号时间的零写为 `"0"`。数字字面量、前导零、正号、负零及溢出均无效。标识符占 1–256 个 UTF-8 字节，不允许首尾空白或控制字符，保留内部空格与原始 Unicode 拼写。 |

下面是说明性观测。PID 已知，启动时间未知，因此保留 PID 证据并说明不完整原因。

```json
{
  "version": {"major": 1, "minor": 0},
  "source": {"device": "example-device", "provider": "example.events", "epoch": "run-a"},
  "sequence": "11",
  "time": {"unix_ns": "1799999999000000000"},
  "record": {
    "kind": "observation", "event_type": "process.observed",
    "subject": {"kind": "pid_observation", "id": "sample-11"},
    "attribution": {"kind": "observed", "evidence": "sample-11:pid=321"},
    "completeness": {"kind": "partial", "reason": "process_start_unavailable"}
  }
}
```

## 来源缺口

下面的说明性标记表示序号 12 至 14 丢失，含两个端点。区间与报告它的标记属于同一来源实例，且两个端点均早于标记序号。

```json
{
  "version": {"major": 1, "minor": 0},
  "source": {"device": "example-device", "provider": "example.events", "epoch": "run-a"},
  "sequence": "16",
  "time": {"unix_ns": "1800000000000000000"},
  "record": {"kind": "gap", "reason": "lost", "range": {"first": "12", "last": "14"}}
}
```

根据实际原因选择 `filtered`（过滤）、`sampled`（采样）、`paused`（暂停）、`source_failure`（来源故障）或 `lost`（丢失）。区间未知则省略 `range`。一个标记只能说明本来源实例的覆盖情况，解码器不会因时钟回退而补造丢失记录。Core 运行时在接受事件时核对开放的序号空洞并执行有界背压。见 [Core 运行时](CORE-RUNTIME.md)。

## 085 · 内部进程模块消息

[程序依赖](DEPENDENCY.md#shared-modules)复用原生调用的 1,024 字节载荷。[选择与投影](../../../protocols/src/process_modules.rs)只在已授权的官方宿主与两个原生实例间传送。宿主验证有序的 1 至 8 个文件，Process 用 `activity-v1/modules` 返回含序号、完成时间和覆盖信息的实测，传输上限为 384 × 1,023 字节。宿主验证后用 `modules-v1/` 按 UTF-8 边界分块投递。拒绝越界索引、重复 PID、无引用的模块和无关服务。每页附原序号、时间和图标识。消息不授予能力，不写入事件或历史格式。

Windows 的共享查询由宿主先发送内部 `prepare` 和核验过的有序选择。收到 `accepted` 代表请求已登记，配置结果另行核对。`shared` 必须提供相同的选择及本次 Process 数据。每份配置只使用一次。普通 `dependency.inspect` 不接受 `prepare`、`shared` 或模块分块。

<a id="dependency-readers"></a>

## 086 · 桌面并发请求

[共享程序查询](DEPENDENCY.md#dependency-readers)保留 `shared-dependencies` 的命令名与单人查看路径。程序列表增加本批 `requests`。两人及以上的依赖图只在桌面应答增加 `requests` 与 `reader`，后者为 1 至本批人数的整数，发出后不复用。首页和每份续页必须一致。按本次应答将 `reader` 连同原 `sample` 传回 `page` 和 `clear`。首次登记禁止传入读者号。过期页返回 `missing`，重复清理无副作用，错误身份仍返回 403。原生插件消息、保存格式与对外 SDK 保持不变。

<a id="security-view"></a>

## 087 · 内部安全读数

内置桌面的 `security-view` 仅接受四个字段。除命令名外，`securityPid` 为当前正整数实例号，`sourcePid` 为显式 `null` 或独立的 Process 实例号，`paths` 为 0 至 4 条有序绝对路径，每条不超过 1,024 个 UTF-8 字节。有效返回带两个实例号、本批 `requests`、系统检查时刻 `observedNs`、来源、提权标记、完整性与至多 512 条 `items`。纳秒时刻和序号使用十进制字符串。未取模块时 `processSequence` 和 `sampledNs` 均为 `null`。模块最多 32 条，使用 `PID@启动纳秒` 与路径共同标识。

`protocols/src/security_view.rs` 定义内部的 `Modules`、`Inspection` 和 `Observation`。宿主只向 Process 发送授权范围，只向 Security 发送复核后的目标和可选投影。沿用 `activity-v1/` 的 64 KiB 请求上限和 1,024 字节帧，返回上限 384 × 1,023 字节。拒绝越界、身份不符和无效路径，不借用其他请求结果。私有投影不随桌面应答序列化。[原生接口](SECURITY_PLUGIN.md#live-security)与外部 SDK 保持独立。

<a id="program-details"></a>

## 089 · 程序列表及软件活动

认证桌面命令 `shared-dependencies` 新增 `op: "activity"`。只收 `command`、`op`、`sourcePid`、`dependencyPid`、`appsPid` 五项。三个正整数标识分别对应正在运行的 Process、Dependency 和 Apps，不能相同。拒绝客户端传入读者号或路径。成功时返回 `list` 与 `activity`，沿用[程序列表](#dependency-readers)和[软件活动](PLUGINS.md#shared-activity)的投影。两侧 `sourcePid`、十进制字符串 `sequence`、`sampledNs` 与整数 `requests`（2–16）必须一致。普通 `programs` 响应不含软件活动。未改插件协议、外部 SDK 和存储格式。

<a id="resource-preview"></a>

## 090 · 资源诊断预览

桌面 `resource-preview` 仅接受命令名和 `sourcePid`、`healthPid`、`budgetPid` 三个不同的正整数实例号。不接收路径、计数、限额或任意负载。成功响应含三项实例号、`requests`、`sequence`、`sampledNs`、`checkedNs` 和两个经过筛选的字段表 `health` 与 `budget`。序号、纳秒时间、用量和计数使用十进制串。`absent` 表示未提供，`baseline` 表示 CPU 比较基线。登记满载返回 `busy`，身份不符拒绝交付。

[宿主](PLUGINS.md#resource-preview)沿用 Pulse 的 `live-v1`。内部 Health 的 `preview-v1/实测项数/缓存项数/快照` 和 Budget 的 `preview-v1/已用字节,总字节/压力读数` 复用现有字段与限制。内存缺失时用 `absent` 代替字节对。限额更新只接受保留原值。无 SDK、跨平台接口或历史格式变化。

<a id="disk-preview"></a>

## 091 · 磁盘与存储预览

桌面 `disk-preview` 仅接受固定三字段：`command: "disk-preview"`、`sourcePid`（`strata.disk`）与 `pulsePid`（`strata.pulse`），两个实例号必须为互异的正整数。客户端不得传入路径、计数、限额或额外字段。字段非法、PID 为 0 或相等、跨宿主凭据、PID 不匹配、`locked` 或 `permission_denied` 返回 HTTP 403 `{"error":"forbidden"}`；登记满载返回 HTTP 400 `{"error":"busy"}`；提供方暂停或预算暂停返回 HTTP 400 `{"error":"paused"}`；尚无 Pulse 首帧或超过 3 秒预算返回 HTTP 400 `{"error":"unavailable"}`。

成功响应为 HTTP 200 `camelCase` JSON，包含 `sourcePid`、`pulsePid`、`requests`（`1..=16`）、规范十进制字符串 `diskSequence`（`u64 > 0`）、`diskSampledNs`（`i64 >= 0`）、`pulseSequence`（`u64 > 0`）、`pulseSampledNs`（`i64 >= 0`）与 `checkedNs`（`i64 >= 0`），以及三段只读摘要：

- `pulse`：`storage`（`pending` | `saved` | `live_only` | `failed` | `gap` | `unknown`）、`measured`（`0..=8`）、`cached`（`0..=2`）和 `unavailable`（`0..=8`），满足 `measured + cached + unavailable === 8`。
- `disk`：`drives`（`0..=64`）、`volumes`（`0..=64`）、十进制字符串 `volTotalBytes`、`volFreeBytes`（`<= volTotalBytes`）、`wsLogicalBytes` 与 `hybridBytes`、布尔值 `smartCached` 与 `vaultLocked`、`osWrite`（`ok` | `inaccessible` | `unsupported`，仅 `ok` 时为十进制字符串，其余严格 `null`）、`smartWrite`（`ok` | `cached` | `inaccessible` | `unsupported`，仅 `ok`/`cached` 时非空，其余严格 `null`）、可空 `maxTempC`（`-100..=300`）与 `maxWearPct`（`0..=100`），以及从 7 个既有磁盘告警常量中去重的 `warnCodes`。
- `storage`：十进制字符串 `captureUsageBytes`、`captureArmedBytes`（`u64 >= 1`）、`logsUsageBytes` 与 `logsArmedBytes`（`u64 >= 1`），以及布尔值 `capturePending`、`logsPending`、`pending`（`capturePending || logsPending`）和 `hasProposal`。严格省略 `proposal_id`、提案路径、日志文件名和 `os_err`。

[宿主](PLUGINS.md#disk-preview)通过 `invoke_raw` 向 `strata.disk` 发送内部原始载荷 `preview-v1`（紧凑内部 JSON 最坏约 565 B `<= 940 B` `MAX_FRAME_JSON_BYTES`），并沿用 `live-v1` 读取 `strata.pulse`。公开 `PluginHost::call` 拒绝 `preview-v1`。无外部 SDK、跨平台接口或历史格式变化。

<a id="shared-persistence"></a>

## 092 · 共享持久化视图与可选依赖源

已认证桌面命令 `shared-persistence` 按操作严控精确键数：

- `op: "open"`（**固定 6 键**）：`{ command, op: "open", securityPid, servicesPid, startupPid, kind }`。禁止在 `open` 传入 `reader` 或 `flaggedOnly`，每次 `open` 均将 `flaggedOnly` 重置为 `false`。`servicesPid` 与 `startupPid` 至少一项非空，且所有非空 PID 须为互异正整数；`kind` 为 `"service" | "driver"` 时要求 `servicesPid != null`，为 `"startup" | "task"` 时要求 `startupPid != null`（否则返回 HTTP 400 `invalid_input`）。
- `op: "page"`（单读者 **9 键** / 多读者附 `reader` 为 **10 键**）：`{ command, op: "page", securityPid, servicesPid, startupPid, sample, kind, flaggedOnly, offset, reader? }`。每页 24 行的零重采服务端翻页，调用 `trust_access(false)` 且绝不续期空闲锁。
- `op: "clear"`（单读者 **6 键** / 多读者附 `reader` 为 **7 键**）：`{ command, op: "clear", securityPid, servicesPid, startupPid, sample, reader? }`。重复释放无害返回 `{"ok":true}`。
- **错误码映射**：键数或字段非法、PID 为 0/重复/全空、`open` 带 `reader`、跨宿主凭据、PID 失配、`locked`、`permission_denied` 或 `not_running` 返回 **HTTP 403** `{"error":"forbidden"}`；16 槽队列满载返回 **HTTP 400** `{"error":"busy"}`；`paused`、`unavailable`、`missing`、`invalid_input`、`resource_limit` 与 `invalid_record` 返回 **HTTP 400** `{"error":"<code>"}`。

成功返回 `PersistencePage`（`PAGE_LIMIT = 24`，单读者 20 个顶层键；同组多读者附加 `reader`（`1..=16`）与 `requests`（`2..=16`）共 22 键），含 `sample`（`<= 80 B`）、`servicesPid`、`startupPid`、`securityPid`、可空规范十进制字符串 `servicesSequence`/`servicesSampledNs` 与 `startupSequence`/`startupSampledNs`（`u64 > 0`、`i64 > 0`）、`servicesCoverage`（`complete` | `active_only` | `partial`）、`startupCoverage`（`windows` | `host_files` | `partial`）、`checkedNs`、`partial`、`counts`（`services`、`drivers`、`startup`、`tasks`、`flagged`）、`kind`（`all` | `service` | `driver` | `startup` | `task`）、`flaggedOnly`、`total`、`matched`、`offset`、`nextOffset` 及至多 24 条 `rows`（`PersistenceRow`）。行内 `flags` 严格限定为 **9 项客观配置标记白名单**（严禁启发式或恶意软件定性）：`auto_start`、`non_system_path`、`unquoted_spaces`、`config_unavailable`、`exit_nonzero`、`binary_absent`、`disabled`、`partial_read`、`machine_scope`。

`shared-dependencies` 100% 兼容原有 5 键 `op: "trace"`，新增可选 **7 键** `op: "trace"` 附加 `servicesPid: u32 | null` 与 `startupPid: u32 | null`（至少一项非空且与 `sourcePid`/`dependencyPid` 互异）。`page` 与 `clear` 形态不变，宿主每页复核绑定的可选提供方。依赖图响应页可携带 `servicesSequence`、`startupSequence`、`startup` 覆盖率及 `kind: "startup" | "task"` 行。保留原有 640 B 单行与 680 B 分页打包上限。三种序号、时间、来源与覆盖状态均取最长表示时，包含 640 B 行的满页仍在 1,024 B 帧内。

内部协议定义于 `protocols/src/persistence_view.rs`（`ServiceSample`、`ServiceFact`、`StartupSample`、`StartupFact`、`PersistenceRow`、`PersistencePage` 全部启用 `#[serde(deny_unknown_fields)]`）。鉴于 Windows 实机 500–800 条服务/启动项约 80–130 KiB 超出 64 KiB `MAX_SCOPE` 通道，[宿主](PLUGINS.md#shared-persistence)通过 `plugins/activity_transfer.rs`（`wire::Transfer`，单帧 `<= 1,024 B`，总上限 `MAX_TRANSFER = 384 × 1,023 = 392,832 B`）分块投递：从 Services/Startup 经 `activity-v1/{take,next,clear}` 拉取，向 Security 经 `persistence-v1/{services/<chunk>,startup/<chunk>,build,page/<json>,next,forget,clear}` 投递（24 行单页 `<= 32` 帧），向 Dependency 经 `services-v1/<chunk>` 与 `startup-v1/<chunk>` 投递。宿主 `invoke_payload` 拦截公开 `PluginHost::call` 的全部上述内部前缀。无外部 SDK 或存储格式变更。

## 验证与依赖

在工作区根目录用固定的 Rust 和 Node.js 执行 `cargo test --locked -p winstrata-protocols`。Rust 观测器启动真实 Node 子进程，双方通过 JSON 往返核对其实际 PID。确定性回放覆盖 PID 复用、时钟回退与来源重启。Windows 专用测试读取一条真实 System 日志，再按记录编号独立查询，核对序列化后的提供方和时间戳。测试使用临时设备别名，日志不输出事件正文或用户身份。[互操作测试](../../../protocols/tests/interop.rs) · [Windows 来源测试](../../../protocols/tests/windows_event.rs)

一次 Linux x64 Release 微基准对新采集的一条 447 字节本进程观测重复执行公开的解码和编码方法。三批各 10,000 次，分别耗时 36.252、33.771、36.215 ms，中位数约为每次 3.62 微秒。测量使用 Rust 1.100.0、Xeon Platinum 8573C 和编译器优化屏障；单条内存样例未测量采集、传输或持久化。

工作区固定启用 derive 的 serde 1.0.229 与 serde_json 1.0.154，Cargo 锁定含构建期宏在内的 11 个外部包。2026-11-27 已核对各包在 crates.io 的版本、校验和与撤回状态，逐一按精确版本查询 OSV，未查到已列出的漏洞。两项直接依赖均提供 MIT 或 Apache-2.0。锁定依赖还包括 memchr（Unlicense 或 MIT）、unicode-ident（MIT 或 Apache-2.0，并须满足 Unicode-3.0）及 zmij（MIT）。打包时保留适用声明。[Cargo 锁文件](../../../Cargo.lock) · [serde](https://crates.io/crates/serde/1.0.229) · [serde_json](https://crates.io/crates/serde_json/1.0.154) · [OSV 查询](https://google.github.io/osv.dev/post-v1-querybatch/)

<a id="reload-plugin"></a>

## 093 · `reload-plugin`

已认证的桌面会话发送 `POST /command`，正文仅含 `{"command":"reload-plugin","plugin":"strata.pulse"}`。仅允许当前已选择、范围匹配、已启用且处于运行或暂停状态的非救援插件。全局暂停、锁定、缺少授权、额外字段与救援均拒绝。成功返回 HTTP 200 和 `{ok:true,plugin}`，刷新状态后核对实例。权限或状态拒绝为 403，运行时不可用为 503，其他无效请求为 400。失败后重新读取状态，不重复发起重载。

<a id="tray-release"></a>

## 099 · 托盘释放、隐藏页就绪确认与纯内存界面恢复

`apps/desktop` 在持久化偏好（`gui.json` v1，保留 `#[serde(deny_unknown_fields)]`）中新增两项互斥可选字段（均带 `#[serde(default)]`）：

- `tray_release_secs: Option<u32>`：严格限定为 `{0, 60, 300, 900, 1800}` 秒（与 `tray_release_immediate: false` 同为缺省时默认生效 `300`，兼容旧版 `gui.json`；其余整数含 `u32::MAX` 均按 `InvalidInput` 拒绝）。
- `tray_release_immediate: bool`（`skip_serializing_if = "Not::not"`）：与 `tray_release_secs: Some(...)` 同时存在属于冲突模式，`save` 返回 `InvalidInput`、`load` 返回 `InvalidData`（`ambiguous tray release mode`）。内部调度哨兵 `TRAY_IMMEDIATE = u32::MAX` 仅用于宿主原子状态，绝不写入 `gui.json` 或响应报文。

`GET /state` 新增两项顶层只读字段：

- `trayRelease`（**固定 6 键**）：`{ delaySecs, configured, supported, webviewState, releaseCount, lastReleasedUnixMs }`
  - `delaySecs`：`"immediate" | 0 | 60 | 300 | 900 | 1800`，表示当前生效的释放模式（`0` 表示隐藏停绘但保留在内存中）。
  - `configured`：布尔值（`tray_release_immediate || tray_release_secs.is_some()`）。
  - `supported`：布尔值（Windows 为 `true`，非 Windows/Linux 为 `false`）。
  - `webviewState`：Windows 端枚举 `"attached" | "hidden_paused" | "releasing" | "released" | "unavailable"`；非 Windows/Linux 固定 `"unsupported"`。
  - `releaseCount`：非负安全整数，记录当前桌面会话已完成的托盘 WebView2 释放次数。
  - `lastReleasedUnixMs`：规范无符号十进制毫秒时间戳字符串（`string | null`，无前导零或正号，按 `u64::MAX` 校验），与本协议标量精度规范一致。
- `uiResume`：为空、处于锁态（含手动锁库与自动空闲锁库）或存储非 `Ready` 时严格返回 `null`；否则固定返回 **3 键** `{ route, sidebarCollapsed, pluginFilter }`（`set-ui-resume` 缺省 `pluginFilter` 时默认 `"all"`；读不破坏，供重开首帧鉴权通过后一次性消费）。

已认证的 `POST /command`（须携带有效会话 Cookie，并完整保留既有 `enable`/`grant`/`rescue` HTTP 403 黑名单）新增四条命令：

- `tray-hide`（**精确 1 键**：`command`）：`{ "command": "tray-hide" }`。要求 `!close_pending && cfg!(windows)` 且存在未确认的隐藏代际；成功返回 **HTTP 200** `{"epoch":"<十进制 u64>"}`，否则返回 **HTTP 403** `{"error":"forbidden"}`。
- `tray-ready`（**精确 2 键**：`command`、`epoch`）：`{ "command": "tray-ready", "epoch": "<规范十进制 u64>" }`。要求 `!close_pending && cfg!(windows)` 且与当前未确认隐藏代际精确匹配；标记隐藏页可按策略释放并置位 `delay_dirty`（**HTTP 200** `{"ok":true}`），否则返回 **HTTP 403** `{"error":"forbidden"}`。
- `set-tray-release`（**精确 2 键**：`command`、`delaySecs`）：`{ "command": "set-tray-release", "delaySecs": "immediate" | 0 | 60 | 300 | 900 | 1800 }`。非法 `delaySecs` 返回 **HTTP 400** `{"error":"invalid_record"}`；非 Windows 宿主（`!cfg!(windows)`）、未认证、缺键或多余键返回 **HTTP 403** `{"error":"forbidden"}`。Windows 端同步落盘 `preferences.tray_release_secs` / `preferences.tray_release_immediate` 至 `gui.json`，更新共享 `TrayLifecycle.delay_secs` 并置位 `delay_dirty` 使隐藏中的窗口热重设延迟。
- `set-ui-resume`（不含 `pluginFilter` 时**精确 3 键**，含 `pluginFilter` 时**精确 4 键**）：`{ "command": "set-ui-resume", "route": "<OFFICIAL_ROUTES>", "sidebarCollapsed": bool, "pluginFilter"?: "all" | "implemented" | "planned" | "opted_in" }`。严格保存在进程内存（永不落盘）。`route` 须命中静态白名单 `OFFICIAL_ROUTES`（对应 `packages/ui/compose/entry.tsx` 的 19 条官方静态路由：`/`、`/analytics`、`/history`、`/history/pulse`、`/plugins`、`/activity`、`/activity/shared`、`/activity/dependencies`、`/activity/security`、`/telemetry`、`/network`、`/disks`、`/service`、`/self-usage`、`/settings`、`/scripts`、`/filters`、`/tags`、`/storage`），拒绝查询串、动态路径、搜索词、口令或快照令牌。
- **锁态清空与错误码映射**：当触发显式 `vault-lock`、`choose-location`、存储非 `Ready`，或在 `Shared::check_monitor()`、`GET /state`、`set-ui-resume` 中检测到空闲超时触发的**自动锁库**（`!core.protection().is_ok_and(|p| !p.locked)`）时，宿主立即清空 `ui_resume = None` 并在 `GET /state` 返回 `"uiResume": null`。锁定期间、存储未就绪、未认证或缺少/携带多余键调用 `set-ui-resume` 返回 **HTTP 403** `{"error":"forbidden"}`；非法路由、非布尔 `sidebarCollapsed` 或非法 `pluginFilter` 返回 **HTTP 400** `{"error":"invalid_record"}`。

原生插件消息帧、外部 SDK 与 Core 存储格式均无变更。详见[前端托盘释放与重开恢复规范](FRONTEND.md#tray-release)。

<a id="archive-v1"></a>

## Plan 101 (U05-C) · 认证桌面命令 `archive-v1`

认证端点 `POST /command` 接收 `{"command":"archive-v1","request":{...}}`（`apps/desktop/src/archive.rs`，`#[serde(deny_unknown_fields)]`），支撑[按应用归档档案](APPS.md#app-archive)、[共享 DLL 正反查](DEPENDENCY.md#app-archive)与[固定保护预览](STORAGE.md#pin-protection)。不暴露任何假数据注入动作，不改动外部 SDK、插件帧上限或 `Hybrid` 二进制格式。

### HTTP 边界与错误码

- 缺少会话 Cookie → HTTP `403`。
- 请求体超过 `16 KiB` → HTTP `413`。
- 畸形 JSON、未知字段或未知 `action` → HTTP `400 {"error":"invalid_record"}`。
- 其余合法请求 → HTTP `200`：成功 `{"ok":true,"result":{...}}`，拒绝 `{"ok":false,"code":"unavailable"|"locked"|"permission_denied"|"invalid_input"|"not_found"|"revision_conflict"|"stale_preview"|"unsupported_version"|"resource_limit"|"busy", ...}`（`revision_conflict` 必带 `"current_revision": u64`）。
- 空工作区（`StorageState != Ready`）一律返回 `unavailable`，零 `pins.json` 与零 `plugins/` 创建；保险库锁定时（`protection().locked == true`）全部 9 个动作返回 `locked`；遇到 `pins.json` 未知 `schema_version != 1` 时全部动作统一返回 `unsupported_version` 且零覆写。

### 冻结数值编码口径

- **规范有符号 `i64` 十进制字符串**（允许负值与 `"0"`，强校验 `ns.to_string() == raw`，拒绝前导零、空格与 `+`）：全部 `*_ns` 时间戳（`min_unix_ns`、`max_unix_ns`、`first_seen_ns`、`last_seen_ns`、`started_unix_ns`、`ended_unix_ns`、`deleted_at_ns`、`expires_at_ns`、`created_at_ns`、`released_at_ns`、`precision_ns`）。
- **规范无符号 `u64` 十进制字符串**（强校验 `v.to_string() == raw`）：`commit`、`sequence`。
- **十六进制字符串**：`volume_serial`（16-hex）、`file_id_128`（32-hex）、`preview_hash`（16-hex）。
- **非负安全整数 `number`（`0..=Number.MAX_SAFE_INTEGER`）**：全部字节数（`primary_bytes`、`read_bytes`、`write_bytes`、`exclusive_bytes`、`shared_referenced_bytes`、`logical_bytes`、`actual_bytes`、`global_shared_logical_bytes`、`global_shared_actual_bytes`、`saved_bytes`、`pending_bytes`、`estimated_bytes`）与计数/深度/修订/时长/代次字段（`revision`、`current_revision`、`monotonic_duration_ms`、`lifecycle_gen`、`app_count`、`depth` 等）。全局共享占用按 `(volume_serial, file_id_128, lifecycle_gen)` 去重只计 1 次；前端 `archive-query.ts` 严格校验 `Number.isSafeInteger(v) && v >= 0`。

### 9 个 `archive-v1` 动作契约

| 动作 `action` | 请求字段与上限 | 关键响应字段 |
|---|---|---|
| `apps_list` | `text?`（`<= 128 B`）、`confidence?`、`status?`（`saved` \| `pending` \| `gap`）、`min_unix_ns?`、`max_unix_ns?`、`cursor?`（`<= 256 B`）、`limit`（`1..=50`） | `commit`、`pending_included`、`pending_count`、`global_shared_file_count`、`global_shared_logical_bytes`、`global_shared_actual_bytes`、`unauthorized_excluded`、`next_cursor`、`apps[]`（身份、`identity_confidence`、会话/分段/动作/读写计数、`exclusive_bytes`、`shared_file_count`、`shared_referenced_bytes`、`first_seen_ns`/`last_seen_ns`、`status`、`pinned` 与结构化 `summary_facts`） |
| `app_detail` | `app_id`（`<= 256 B`）、`sessions_cursor?`、`sessions_limit`（`1..=50`）、`facts_limit`（`1..=50`） | `commit`、`pending_included`、`profile`（含 `versions[]`、`active_pin_ids`、身份与占用）、`sessions_next_cursor`、`sessions[]`（`boot_id`、`pid`、`started_unix_ns`、`ended_unix_ns`、`monotonic_duration_ms`、`sealed`、父子会话、`segments[]` 含 `is_amendment`/`amendment_of`/`overflow_ref_count`）、`key_facts[]`、`files[]`（逐文件 `verb`、`direction`、`file_state`、`relation_state`、`shared`、`shared_app_count`） |
| `shared_files` | `text?`（`<= 128 B`）、`shared_only: bool`、`include_deleted: bool`、`cursor?`、`limit`（`1..=50`） | `commit`、`pending_included`、`global_shared_file_count`、`global_shared_logical_bytes`、`global_shared_actual_bytes`、`unauthorized_excluded`、`next_cursor`、`files[]`（`file_obj_id`、`path`、`path_aliases`、`volume_serial`、`file_id_128`、`lifecycle_gen`、`logical_bytes`、`actual_bytes`、`file_state`、`deleted_at_ns`、`runtime_hint`、`app_count`、`shared`、`active_ref_count`、`stale_ref_count`、`status`、`pinned`） |
| `file_relations` | `file_obj_id`（`<= 256 B`）、`direction?`（`both` \| `in` \| `out`）、`verb?`、`include_stale: bool`、`cursor?`、`limit`（`1..=50`） | `commit`、`pending_included`、`file`（单一共享对象元信息与 `pinned`）、`next_cursor`、`relations[]`（`rel_fact_id`、`app_id`、`app_name`、`verb`、`direction`、`source`、`first_seen_ns`、`last_seen_ns`、`action_count`、`state: active\|stale_deleted`、`confidence`、`evidence`、`status`） |
| `pin_list` | `{action:"pin_list"}` | `schema_version: 1`、`revision`、`persisted`、`active_count`、`expired_count`、`released_count`、`pins[]`（`PinRecord`） |
| `pin_preview` | `root_id`（`<= 256 B`）、`depth`（`0..=3`）、`relation_kinds`（`<= 8`，每项 `<= 32 B`）、`min_unix_ns?`、`max_unix_ns?`、`expires_at_ns?` | 纯只读：`preview_hash`（16-hex）、`root_id`、`root_kind`、`root_label`、`depth`、`matched_*`、`total_records`、`saved_bytes`、`pending_bytes`、`estimated_bytes`、`already_pinned_overlap`、`truncated`、`unauthorized_excluded`、`cannot_recover_dropped: true`、`does_not_grant_delete_or_capture: true`、`sample_items[]` |
| `pin_create` | `expected_revision`、`preview_hash`（16-hex）、`root_id`、`depth`、`relation_kinds`、`min_unix_ns?`、`max_unix_ns?`、`expires_at_ns?`、`note?`（`<= 120 B`） | `created_pin_id`、`store`（`PinStoreView`）；强制校验 `preview_hash`（`stale_preview`）、`expected_revision`（`revision_conflict`）、`MAX_PINS = 32` 与 `<= 60 KiB` 写前预检（`resource_limit`） |
| `pin_release` | `expected_revision`、`pin_id`（`<= 64 B`） | `released_pin_id`、`deleted_history_records: 0`、`store`（`PinStoreView`） |
| `pin_inspect` | `record_id`（`<= 256 B`） | `record_id`、`pinned`、`active_pin_ids[]`、`nearest_expiry_ns` |

与 U05-B 集成后，`Core::archive_*` 直接向 `ArchiveTailView` 喂入 `pending_tail_for_hybrid(&hybrid, None)`（零修改 `write_buffer.rs`），实时呈现 `pending_included` 与逐条 `saved`/`pending`/`gap` 状态。
