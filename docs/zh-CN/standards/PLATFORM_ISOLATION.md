# 平台实现记录与构建隔离规范

[English](../../standards/PLATFORM_ISOLATION.md) · [文档索引](../INDEX.md) · [AG-65](../AGENTS.md#ag-65)

- **文档地位**：[AG-65](../AGENTS.md#ag-65) 对应的权威强制规范，经所有者批准并合并计划 055 后生效。
- **当前代码核对基线**：最初按 `4f257aee948d10af41e7fbddb96d8cfaa46697af`（PR 030 合并后的 `main`）记录；计划 054 在合并计划 055 后同步补充了 Windows 11 AppContainer 运行时隔离、WebView2/托盘修复与实测状态；PR 031 基于 `9fa7f5c1d92ff03c52bbd8343b86c26317779da9`（PR 054 合并后的 `main`）同步补充了 `strata.net` 双端实现与私有状态 DACL；PR 032 基于 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（PR 031 合并后的 `main`）同步补充了 `strata.disk`（`plugins/strata-disk/src/{windows,linux}.rs`）与 `core/src/platform/windows.rs` 的 `Anchor::open_child` `PrivateAccess` 生命周期修复（[ERR-031](../records/modules/core.md#err-031)）；计划 056 基于 `1cea6963225f72a93056bdb78758ac637d80a44c`（PR 032 合并后的 `main`）同步补充了 `apps/desktop` 区域检测（`Win32_Globalization` `GetUserDefaultLocaleName` / Unix `LC_ALL`–`LANG`）与 `packages/ui/build.mjs` Windows/Linux LF 及 POSIX 路径规范化（`ERR-032`）；计划 057 基于 `7be379a8245d77e448cc6e2b0f1304e602e9e254`（PR 056 / PR #44 合并后的 `main`）同步补充了 Win11 无边框 DWM 亚克力/Mica 与透明 WebView2（`Win32_Graphics_Dwm`、`Win32_UI_Controls`、`Win32_UI_Input_KeyboardAndMouse`、`WM_NCCALCSIZE`、`WM_NCHITTEST`、`ICoreWebView2Controller2::put_DefaultBackgroundColor`）以及 `packages/ui/build.mjs` Tailwind v4 带括号变量词法保留（`ERR-033`）。后续任何修改平台代码、`cfg` 条件编译、平台依赖、构建/打包脚本或平台测试范围的 PR，必须在本 PR 内同步更新本文档。
- 计划 058 主动阅读修订 `61674543ba510d3a7d8e354559d3b2c64ef6f083` 后，基于主分支 `8bdba92` 实现并验证 Node 插件独立桌面。
- 058 复核时主动读取的本规范修订为 544aed58f4c77c6f7fed61d944e6632515394fdb。Windows 启动器在分配作业前接管挂起进程，强制回收时等待内核进程句柄。[ERR-036](../records/modules/core.md#err-036)。
- 059 在构建和优化前主动阅读修订 `fc2ee948d8517b72675596541c1a6c54dcabdf52`。`core/src/resources.rs` 与预算模块共用进程 CPU 和内存计数器。Windows 使用现有 GetProcessTimes、GetProcessMemoryInfo 和 GetProcessIoCounters 绑定，Linux 使用进程 CPU 时钟与 `/proc/self/{status,io}`。两平台 x64 界面构建统一使用外部样式控制滚动锁。目标依赖未变。[验证和边界](../records/STATUS.md#pr-059)。
- 提前退出补记工作开始前重读本标准 `24ebd1094f2f2b637e50fdfd85124fb9ae9b03db`。两平台共用现有桥接退出流程和 Core 存储边界。
- [计划 060](../records/STATUS.md#pr-060) 在构建前主动阅读修订 `87496a49268b2a408e77190d4364f83be08a4f8c`。公共管理器与文件、注册表会话按模块隔离清理。Windows IP Helper 与 SCM 的缓冲区视图共用 `kernel/src/windows_buffer.rs`，Linux 仅为边界测试编译该文件。Linux 流式读取 procfs，采样套接字采用非阻塞模式。`kernel/tests/lifecycle.rs` 分别统计 Windows 进程句柄与 Linux 文件描述符。服务会话与管理器采用同一 `DriverHost` 约束。未新增依赖、ABI、服务安装或驱动包。
- [061](../records/STATUS.md#pr-061) · 开发前主动阅读修订 `7ffd7d9370da83e6773dfa56b54712047d3cf564`。Windows 使用 `services/src/scm.rs` 的 SCM 回调、Toolhelp 进程快照、命名管道服务端身份及 `apps/desktop/src/host.rs` 的 WebView2 回调引用管理。Linux 使用带锁的 Unix 套接字、对端凭据及 procfs。共用有上限的模块列表、可中断收发和密文分阶段轮换。未注册服务，未引入新运行库、签名驱动或跨平台产物。
- 061 补充工作复读 `849c46e03bb117de743b47016f517701a3fff86d`。Windows 桌面复用 windows-sys 0.61.2 文件系统绑定、Core 文件身份与独立的 BCrypt 随机值，为每个窗口单独创建 WebView2 临时目录。原生测试覆盖目录替换、真实页面认证启动与退出清理。无新增运行时依赖。见 [ERR-085](../records/modules/desktop.md#err-085)。
- [033 同步 060](../records/STATUS.md#pr-033-after-060) 后，Windows 专用 `Zone.Identifier` 路径核验完整的 UTF-16LE 代码单元。原生数据流测试仅在 Windows 运行。Linux 仍报告来源区域不受支持。依赖不变。
- [062](../records/STATUS.md#pr-062) · 实施官方新前端前主动阅读修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`（及 `4e901ea`）。`apps/desktop/src/host.rs` 将 Windows 11 无边框窗口默认初始尺寸调整为 `1320 × 840` 以适配一屏零滚动 Bento 玻璃驾驶舱，`apps/desktop/src/prefs.rs` 将 `UiStyle.loader` 默认值更新为 `level-bars`。`packages/ui/compose/` 仅基于四套已批准 MIT 开源组件并在严格 `style-src 'self'` 下构建，未新增任何平台依赖、系统服务、驱动或跨平台运行时资源。
- [063](../records/STATUS.md#pr-063) · 实施实时进程采样前主动阅读修订 `a151f99052bd2e3c0181fcf78254bdd18284d24c`。`apps/desktop/src/processes.rs` 基于已锁定的 `windows-sys = "=0.61.2"` 启用 Windows 专用只读进程特性（`Win32_System_Diagnostics_ToolHelp`、`Win32_System_ProcessStatus`、`Win32_System_SystemInformation`、`Win32_System_Threading`）实现按需 `process-query`，并保留 `#[cfg(target_os = "linux")]` `/proc` 只读技术储备；零新增依赖、零后台常驻线程、零落盘、零提权。
- [035](../records/STATUS.md#pr-035) · 实施 `plugins/strata-apps` 与 `core/src/plugins/apps.rs` 前主动阅读修订 `ef46aa2e33407cfba1b29e05d417cd8afecf38e4`。Windows 复用已锁定 `windows-sys = "=0.61.2"`（`Win32_Foundation`、`Win32_Storage_FileSystem`、`Win32_System_Registry`）只读读取卸载注册表/MSIX/Shell 关联提示，并用 `GetFileInformationByHandle` 与 `GetCompressedFileSizeW` 计量硬链接与稀疏文件实际占用；Linux 保留零新增依赖只读技术储备（`src/linux.rs`，XDG `.desktop`、`MetadataExt::blocks()*512`、`(dev, ino)`）。零新增第三方依赖、零后台轮询线程、零系统写操作。
- [036](../records/STATUS.md#pr-036) · 实施 `plugins/strata-update` 与 `core/src/plugins/update.rs` 前主动阅读修订 `50912be`。Windows 复用已锁定 `windows-sys = "=0.61.2"`（`Win32_Foundation`、`Win32_Storage_FileSystem`、`Win32_System_Registry`）只读观测 CBS 补丁/可选功能、设备类驱动版本、Windows Update 结果/错误、待重启标记及限时缓存统计（`SoftwareDistribution\Download`、`WinSxS\Temp`）；Linux 保留零新增依赖技术储备（`src/linux.rs`，诚实标注 Windows Update 来源 `unsupported`）。零新增 crate、零后台线程、零系统写操作。
- [037](../records/STATUS.md#pr-037) · 实施 `plugins/strata-security` 与 `core/src/plugins/security.rs` 前主动阅读修订 `f27a79c`。Windows 复用已锁定 `windows-sys = "=0.61.2"`（`Win32_Foundation`、`Win32_Security`、`Win32_Storage_FileSystem`、`Win32_System_Registry`、`Win32_System_Threading`）只读读取 Defender、防火墙、UAC、`TokenElevation`、Secure Boot、TPM、BitLocker、LSA、系统/用户证书库与已授权文件属性；Linux 保留零新增依赖储备（`src/linux.rs`，诚实标注 Windows 专用安全项 `unsupported`）。零新增 crate、零后台线程、零系统写操作。
- [038](../records/STATUS.md#pr-038) · 实施 `plugins/strata-snapshot` 与 `core/src/plugins/snapshot.rs` 前主动阅读修订 `e2dd774`。插件仅使用跨平台 Rust 标准库与内置零依赖 FIPS 180-4 SHA-256；Core 宿主边界在 Windows 复用既有 `windows-sys = "=0.61.2"` `FILE_ATTRIBUTE_REPARSE_POINT` 核验。零新增 crate、零平台专属依赖增量、零后台轮询线程、零内置预设。
- [039](../records/STATUS.md#pr-039) · 实施 `plugins/strata-rules` 与 `core/src/plugins/rules.rs` 前主动阅读修订 `a4d02be`。插件仅使用跨平台 Rust 标准库与 Core 既有 Windows 重解析点导入导出边界；零新增 crate、零平台专属依赖增量、严格只读（`system_writes: 0`）、零后台线程、零内置预设。
- [040](../records/STATUS.md#pr-040) · 实施 Core 共享索引（`core/src/index.rs`、`core/src/hybrid/mod.rs` 只读接口）与桌面桥接（`apps/desktop/src/bridge.rs` `index-search`/`object-profile`）前主动阅读修订 `1c4ca44`。纯跨平台 Rust 实现，复用 Core 既有 `Hybrid` 保险库/CRC 门禁与 `CollectionScope` 范围过滤；零新增 crate、零平台依赖增量、零后台线程。
- [041](../records/STATUS.md#pr-041) · 实施 `plugins/strata-timeline` 与 `core/src/plugins/timeline.rs` 前主动阅读修订 `5d78301`。插件基于跨平台 Rust 标准库与 Core `Hybrid::all_events_in_time` 窗口装配，并复用 Core 既有 Windows 重解析点导出边界；零新增 crate、零平台专属依赖增量、严格仅供分析回放（`system_side_effects: 0`）、零后台线程。
- [042](../records/STATUS.md#pr-042) · 实施 `core/src/export.rs`（带明文确认与范围/重解析点校验的 JSON/CSV/HTML 导出）与桌面桥接（`apps/desktop/src/bridge.rs` `dashboard-widgets`/`export-report`）前主动阅读修订 `a3755ae`。复用 Core 既有 `sha256_reader`（Windows CNG / Linux OpenSSL 3）与 `windows-sys` 重解析点检查；零新增 Rust 或前端依赖。
- [043](../records/STATUS.md#pr-043) · 实施 `core/src/market.rs`（本地优先统一市场、复合包、冲突检测、告警与显式发布同意）与桌面 `market-query` 桥接命令前主动阅读修订 `949d8cc`。纯跨平台 Rust 实现；零新增 crate、零云账号绑定、零插件目录凭据存储。
- [044](../records/STATUS.md#pr-044) · 实施 `core/src/updates.rs`（独立组件版本化、基于 OS CNG/OpenSSL3 HMAC-SHA256 与 SHA-256 的签名更新校验、版本锁定、保留配置与历史的事务回退及驱动重启显式提示）前主动阅读修订 `4498127`。零新增 crate、零后台线程。
- [045](../records/STATUS.md#pr-045) · 实施 `plugins/strata-mcp` 与 `core/src/plugins/mcp.rs` 前主动阅读修订 `fc755d5`。纯跨平台 Rust 实现仅本机环回/`stdio` 认证、远程拒绝（`remote_rejected`）、动态工具撤回、按代理配额及受审计的本机 `Hybrid` 历史摘要。零新增 crate、零外部模型凭据、零后台线程。
- [046](../records/STATUS.md#pr-046) · 实施 `core/src/mcp_dev.rs`（仅本机 MCP 扩展脚手架、编辑、校验构建、`PluginHost` 安装与热更新、打包、显式发布确认及凭据/监测数据隔离）前主动阅读修订 `e9164ca`。纯跨平台 Rust 实现；零新增 crate、零外部凭据入库。
- [047](../records/STATUS.md#pr-047) · 实施 `plugins/strata-rescue` 与 `core/src/plugins/rescue.rs`（第 25/25 个官方内置插件）前主动阅读修订 `412aa12`。Windows 复用已锁定 `windows-sys = "=0.61.2"`（`Win32_Foundation`、`Win32_System_Threading`）终止经核验的无害非系统进程；Linux 保留 `libc = "=0.2.191"` `SIGTERM` 储备（`src/platform.rs`）。零新增第三方 crate、零预设规则/恶意软件库/自动修复、`batch: false`、严格仅本机授权与审计。
- [048](../records/STATUS.md#pr-048) · 新增可重复的 Core 性能、I/O、存储、背压与资源预算基准套件（`core/src/bench.rs`、`core/tests/perf_budgets.rs`）前主动阅读修订 `166d1a9`。复用既有 `ProcessResources::current()`（Windows `GetProcessTimes`/`GetProcessMemoryInfo`/`GetProcessIoCounters`；Linux `CLOCK_PROCESS_CPUTIME_ID`/`/proc/self/{status,io}`）；零新增 crate、零后台线程。
- [049](../records/STATUS.md#pr-049) · 新增跨模块安全、兼容性与端到端回归测试矩阵（`core/tests/security_regressions.rs`）前主动阅读修订 `50ef7e4`。纯跨平台测试覆盖 Core CNG/OpenSSL3 保险库锁定、导出转义/防穿越/明文确认门禁、签名更新防篡改与事务回退、仅本机 MCP 凭据隔离、`strata.rescue` 越权隔离及 `PacketLedger` 仅内存边界；零新增 crate 或运行时依赖。
- [050](../records/STATUS.md#pr-050) · 实施机器可验证的平台构建/打包隔离与治理自动门禁（`toolchains/dev/src/isolation.rs`、`toolchains/dev/tests/isolation_gate.rs`、`cargo dev check-isolation` 并接入 `cargo dev verify`）前主动阅读修订 `4980556`，落实 [OI-061](../records/OPEN_ITEMS.md#oi-061)。自动校验目标三元组 `cargo tree -e normal` 隔离（`x86_64-pc-windows-msvc` 与 `x86_64-unknown-linux-gnu`）、交付目录异构魔数/扩展名扫描、非运行 `docs/`/`AGENTS.md`/`PLATFORM_ISOLATION.md` 排除、250 MiB 产物体积上限、全部 25/25 官方内置插件与全部 65/65 双语治理规范（`AG-01`..`AG-65`）。零新增第三方依赖。
- [064](../records/STATUS.md#pr-064) · 实施所有者批准的 Zstandard（`zstd = "=0.14.5"`，`zstd-safe 8.4.0` / `zstd-sys 2.2.0+zstd.1.6.0`，BSD-3-Clause 静态链接）前主动阅读修订 `2a9890c`，落地 `core/src/hybrid/compress.rs`（`WSD1` 日志字典帧 + `WSZ1` 标准帧，先压缩后 `WSE1` 加密）与 `core/src/storage_policy.rs`（`.log.zst` 多帧流）。已通过 `isolation_gate.rs` 核验：Windows 常规依赖树零 `libc`/`openssl`，Linux 零 `windows-sys`，双端零外部动态库依赖。
- [065](../records/STATUS.md#pr-065) · 实施开发者与网络安全审计增强前主动阅读修订 `f5c6c92`。在 `apps/desktop/Cargo.toml` 的 `[target.'cfg(windows)'.dependencies]` 既有锁定 `windows-sys = "=0.61.2"` 上仅启用 `Win32_Security`，实现严格只读的 `OpenProcessToken(TOKEN_QUERY)`（`TokenElevation`、`TokenIntegrityLevel`、`TokenSessionId`）、`IsWow64Process`、内核/用户态 CPU 耗时、峰值工作集、缺页中断与 I/O 操作计数；Linux 保留等价零新增依赖 `/proc/<pid>/{status,stat,io}` 技术储备。零新增 crate、零新增前端依赖、零后台线程，`isolation_gate.rs` `3/3` 全绿。
- [068](../records/STATUS.md#pr-068) · 构建前主动阅读修订 `05261b904f6d18eced5f25da8556c7766244fd27`。`core/src/startup_tree.rs` 复用既有 Windows 进程枚举和 Linux 开发环境计数，只读取桌面自身进程树。`apps/desktop/src/self_usage.rs` 未引入平台调用、依赖、后台服务、持久化文件或发行目标。
- [069](../records/STATUS.md#pr-069) · 主动阅读 `b9d3a0c09c8c3657729142a31cdf3af2756c2be3`。复用既有插件内的 Rust 逻辑安排进程树保存并精确比较。Toolhelp、Linux 开发采集器、目标隔离、依赖和产物均不变。
- [070](../records/STATUS.md#pr-070) · 主动阅读 `fdca0470462163665be30e8fc907e6cc29f185c3`。启动清单比较复用共享跟踪器和写入逻辑。未新增系统接口、权限、包或目标平台依赖。
- [071](../records/STATUS.md#pr-071) · 主动阅读 `fdca0470462163665be30e8fc907e6cc29f185c3`。只更新共享服务摘要保存时机及回归测试。SCM、Linux procfs 采集和平台依赖不变。
- [072](../records/STATUS.md#pr-072) · 主动阅读 `d4da1b5a8f249ea48a565bd517fbb6e565dc1d62`。Pulse 批量保存复用共享 Rust 计数和既有 Hybrid 编码。Windows 与 Linux 开发采集器、依赖和打包不变。
- [073](../records/STATUS.md#pr-073) · 已读 `40e042ea2e743472a56bcfd9c4b2ce6a5fc8ceda`。Core 和 Pulse 共用写入逻辑。复用 Windows 目录固定机制和 Linux 私有锚点。Linux 测试覆盖目录被改名替换。不增加依赖或系统接口。 修复 [ERR-104](../records/modules/desktop.md#err-104) 前复读 `097d2f64a30d8b428af3f3c67b62904170246af3`。复用现有 Windows 卷序列号与 128 位文件 ID，Linux 用设备号与 inode。两端均测试目录替换。
- [074](../records/STATUS.md#pr-074) · 已读 `097d2f64a30d8b428af3f3c67b62904170246af3` 和 `65afeb9a82dd9a586860d44f4e8f380a7a5b811e`。Pulse、Core、桌面桥接和共享性能页复用现有文件操作、进程控制与界面绑定，不新增目标平台依赖。
- [075](../records/STATUS.md#pr-075) · 已读 `8c08301ca230e5a842c88aac44078f6b1c10e62e`。Hybrid 共享逻辑仅使用 Rust 标准库。索引生命周期和堆筛选不改变平台接口、依赖或打包。复读 `9335d20ebf8465ff04ffa1dbaa406a309a4bab05`。Pulse 共享集成测试核对已提交点数，记录受保护启动的进度。复读 `129a5f163f035379dbd1350e3153a7357cb47e1c`。为修复 [ERR-112](../records/modules/core.md#err-112)，仅在 Linux 编译按需启动的传感器读取线程和温度缓存。桌面从既有紧凑摘要中识别缓存时间。Windows 的 PDH、D3DKMT、电池、依赖和打包保持不变。 Linux 桌面首次使用默认目录时复用 Core 的逐级创建，显式目录仍须存在。[ERR-113](../records/modules/desktop.md#err-113)。
- [076](../records/STATUS.md#pr-076) · 复读 `d9f851db15142914d4af39be5236ee97a8eb6ea2`。共享 Rust 检索与认证桌面命令复用各目标原有目录标识、写锁、保险库和随机数入口。Windows WebView2 与 Linux 开发宿主共用同一内置页面。无新平台 API、目标依赖、外部服务、存储格式或资源包规则。分别运行[两端界面验证](https://github.com/zemeng5208/winstrata/actions/runs/49310611594)。
- 077 · 已阅读 `b44e97a5a47dec607960abe317da074742950cfb`。各端原有的原生监督线程通过同一管道接收 Pulse 实测值。保险库会话仅由 Core 持有，沿用 Hybrid 写入端。桌面保存开关和历史查看沿用官方外壳。平台适配器、权限、依赖、后台服务和打包规则不变。 Linux 专用的在途扫描检查仅查看既有传感器工作线程的状态，授权前已发起的扫描仍供实时显示，排除在新会话的历史之外。Windows 无此线程和标志。 针对 [ERR-129](../records/modules/core.md#err-129) 复读 `4d727addc883a6285b43a51a64e947a89474f87a`。两个平台复用目录和日志身份、原有写锁和加密回放，在同一保险库会话内核验有限数量的指标追加。无新增平台接口、依赖或运行时文件。
- 078 · 已复读 `04717871d5fd2eaeecccb63d8488884d6d23cdeb`。[ERR-131](../records/modules/core.md#err-131) 在 `core/src/lib.rs` 的 Windows 分支中复用 `storage::data_dir`。在校验所有者、私有 DACL、普通目录和句柄身份后保持防删除固定，允许同目录发布控制文件。失败时不放宽权限。两个新增的 Windows 专用测试覆盖写入期间停用与继承权限拒绝。Windows 桌面沿用 Foundation 的共享与锁定错误常量，在 opt-in 错误响应附加 `control_busy` 代码，原始错误和状态码保留。共享界面按代码显示提示。Linux 沿用原打开路径，无该专用分支。无新增依赖、服务、存储格式或打包变更。
- 079 · 已复读 `914247bb8afdc1077c5e293bba1d3691fa63dcc3`。采样控制仅编入 Process、Services、Startup，复用各目标的既有来源。[桌面实时视图](../architecture/PLUGINS.md#sampler-controls)仅保留计数和质量，后台路径继续使用原生文件发布。宿主与市场共享现有协议、组件和主题。扩展两端真实程序测试，无新增目标依赖、后台服务、运行资源类型或跨平台打包。 `packages/ui/build.mjs` 保留上游 Tailwind 方括号选择器，两个构建目标均核对 `dist` 全量输出。 本轮排查 [ERR-147](../records/modules/desktop.md#err-147) 前复读 `2755036221e84f6160708f6dcd9fb559622aba35`。仅在 Windows 调试构建记录控制器请求返回及回调阶段，桌面测试报告计时和线程状态。保持 10 秒判定和发行版路径。

- 079 · 排查 [ERR-150](../records/modules/strata-startup.md#err-150) 前复读 `3e70881f51adc7a35a9e1e27444b192622d0e898`。只在 Windows 目标的 `strata-startup` 复用工作区锁定的 `windows-sys` 0.61.2 的 `Win32_Storage_FileSystem` 特性，检查打开的文件。复用 Rust 标准库限制首次并发读取。无新增依赖包、服务或常驻线程。Linux 路径保持原样，复验两端依赖树、产物与原生流程。

- 080 · 复读 `fbd6ba69efcfc36d400e57c97ca8aca1d837f57f`。Process、Apps 与桌面沿用本平台的既有二进制、采样器、文件元数据和宿主子进程句柄。只在 Linux 的原生子进程环境缺少主目录时，在用户号一致的前提下复用标准库的账号查询。保留环境清空和 Windows 既有用户目录处理。范围检查、只读投递与界面交互不增加依赖、线程、服务或交付资源类型。两端分别验证依赖树、构建产物、程序退出与恢复。见[共享视图](../architecture/PLUGINS.md#shared-activity)和 [ERR-151](../records/modules/strata-apps.md#err-151)。 运行文件的分配量在 Windows 通过原有 windows-sys 文件句柄取得，Linux 复用原有块计数。文件系统不能提供时保留未知。

- 081 · 复读 `7eaab02877a75aa336bbf3d231f5e9f592425415`。在原 `PluginHost` 和本机桌面连接上合并[同批请求](../architecture/PLUGINS.md#activity-readers)，只使用 Rust 标准库的互斥锁和强弱引用。采集仍由各目标已有的 Process 工作线程完成。无新增依赖、服务、常驻线程或平台资源。两个目标独立核验构建、产物、用户隔离、并发和界面。
- 083 · 复读 `57abd3e82305f0660b225df2da72c3f85cc1f4a4`。沿用 [Pulse 实时帧](../architecture/PULSE.md#live-frame) 的原生通道与现有桌面桥接。Windows 继续使用本机计数器，Linux 保留低频传感器线程。无新增依赖、线程、设备访问或平台资源。逐目标验证实测标识、缓存标记、暂停、恢复、产物和 GUI。
- 085 · 复读 `912e4091b3ed75a8d037e77b069198542519a30a`。[模块投影](../architecture/DEPENDENCY.md#shared-modules)使用原 Process 快照。Windows 保留 Toolhelp、已核验的本地短路径别名和独立 SCM 配置读取。Linux 储备使用 procfs 和同次活动服务记录。共享代码只按目标编入所需的路径规则，协议中的别名字段仅 Windows 编译。无新增平台调用、库、依赖、常驻任务或交付资源。按目标分别核对工作区、依赖树、可执行文件、界面和清单。 读取等待与暂停优先级只使用 Rust 标准库，复用单一工作线程。 只有 Windows 的依赖插件确认准备请求后在原线程读取一次 SCM，保留有序选择匹配的配置行和实际时间。Linux 不编译这条内部命令与临时配置。
- 086 · 复读 `15d74ebe4ee47640aa2958a78652fd80ecf677cd`。[并发读者](../architecture/DEPENDENCY.md#dependency-readers)沿用 081 的宿主登记、标准库同步、085 的进程采样与现有桌面连接。编入各目标现有的实现。Windows 保留 Toolhelp 与只读服务配置，Linux 技术储备仍用 procfs。无新增平台调用、常驻线程、依赖和打包资源。双端分开构建，检查依赖、导入和实物清单，验证真实并发及 25 个插件同时运行。
- 087 · 复读 `bbe683211aa86209b12e9a0afb976af84a35f2de`。[安全状况](../architecture/SECURITY_PLUGIN.md#live-security)复用 `plugins/strata-security/src/windows.rs` 的只读注册表、令牌、文件属性和原有 `windows-sys`。`linux.rs` 技术储备保留 procfs、证书目录、TPM 设备和文件属性。两端区分不可读与缺失。`plugins/activity_transfer.rs`、`protocols/src/security_view.rs`、`core/src/plugins/security/live.rs`、进程投影和桌面桥接复用各目标已有实现。无新增平台 API、依赖、后台服务或随包文档。分别验证构建、依赖树、导入、产物、真实界面和全 25 插件负载。
- 088 · 复读 `5245aa303c5aa96fcdf1b43f91502caf20ef7f4f`。仅 Windows 的 `apps/desktop/src/host.rs` 复用 WebView2 1.0.2903.40 和已有 windows-sys 0.61.2 Threading。通过 `ICoreWebView2::get_BrowserProcessId` 获取本窗口的浏览器标识，`OpenProcess` 只请求 `PROCESS_SYNCHRONIZE`，`MsgWaitForMultipleObjectsEx` 与原重试共用上限。沿用 Core 的目录身份校验。见 [ERR-174](../records/modules/desktop.md#err-174)。Linux 储备、依赖、构建、交付和运行资源均未调整。
- 088 追加复读 `d7027d8cae9cd5dcf6c123d21acd19949be0110a`。在 `plugins/strata-apps/tests/support/program_pair.rs` 复用同名程序构建，供 Apps 和 Security 的宿主测试调用。Linux 单独编译并校验两份文件的身份，Windows 沿用复制。见 [ERR-177](../records/modules/strata-apps.md#err-177)。上述测试准备不影响运行时。
- 088 复读 `d7027d8cae9cd5dcf6c123d21acd19949be0110a`。仅 Windows 的 `plugins/strata-services/src/windows.rs` 沿用现有 windows-sys 0.61.2 只读 SCM 调用和内核递增策略，严格限制枚举与单项配置缓冲区。服务、驱动和程序依赖沿用同一实现。见 [ERR-179](../records/modules/strata-services.md#err-179)。不改 Linux 储备、权限、交付清单或目标依赖。
- 089 复读 `2369b6fdd1f5c8cdb4644ceedc2c01658e383540`。[程序详情](../architecture/DEPENDENCY.md#program-details)沿用两个目标各自的 Process 采样和 Apps 文件属性读取。宿主与桌面只在同次授权内传递投影。无新系统调用、平台依赖、工作线程、交付文件或额外轮询。分别核验构建、依赖、导入、包清单、实际界面和 25 插件资源数据。
- 090 复读 `233d98b602073caa1634fc4d18456d9bac1750c5`。[资源诊断预览](../architecture/PLUGINS.md#resource-preview)复用原有 Pulse 实时帧、宿主 CPU 与驻留内存读取。复用原生目标实现，新增代码仅在宿主、现有插件和内置界面中组合数据。无新平台调用、依赖、常驻线程或打包资源。
- 091 已读基线 `2536bd912a75b7caefd9614f981271716766ffda`（待 PR #100 合并至 `main` 后在提交 PR 091 前更新为最新 `main` SHA）。[磁盘与存储预览](../architecture/PLUGINS.md#disk-preview)复用双端既有 Disk 卷与物理盘采集（Windows 仅调 `collect_volumes(false)` 固定盘/内存盘与 `pub(super) collect_physical_drives`，Linux 储备调 `collect_volumes()` 与 `pub(super) collect_block_drives`，两端均跳过 `collect_processes()`）、Pulse `live-v1` 实时帧与 Core 只读 `storage_policy::preview`。无新平台调用、目标依赖、常驻线程、磁盘写入或打包资源。按目标分别核验构建、依赖树、导入、产物清单、`/disks` 与 `/storage` 真实界面及全 25 插件负载。
- **非运行资源边界**：本文档及所有 `docs/` 规范均属于**源码仓库工程规范**，**严禁作为运行资源打入任何最终软件安装包、便携包或运行时交付目录**。
- **当前产品范围**：WinStrata V1.0 产品目标仍为 **Windows 10 与 Windows 11 x64**。仓库中现有的 Linux 实现属于**开发阶段的技术储备**（用于落实 [AG-35](DEPENDENCIES.md#ag-35) 与 [AG-49](GIT_AND_PR.md#ag-49) 要求的双环境构建与验证能力），**不代表正式支持 Linux 产品**；在当前阶段不需要删除，也不需要为此启动额外重构或扩大范围。

---

<a id="section-1"></a>

## 1. 当前开发阶段的平台实现记录

最初基线为 `4f257ae`。[061 补测](../records/STATUS.md#pr-061) 在 Windows 11 客户端工作前主动复读修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。本次更新记录候选实现，所链接的记录区分本机核验与发布验收。

### 1.1 公共基础设施、内核、受控服务与协议层

| 模块 / Crate | 核对路径 | Windows 实现 | Linux 技术储备 | 未来 Linux 复用价值 | 已验证事项与未完成事项 |
|---|---|---|---|---|---|
| Core 平台抽象与权限 (`winstrata-core`) | `core/src/platform/mod.rs`、`linux.rs`、`windows.rs`、`windows/security.rs`、`windows/tests.rs` | `NtCreateFile`（`OBJ_DONT_REPARSE`）、`CreateFileW`、私有 DACL/SDDL 属主校验（含 `Anchor::open_child` 修复 [ERR-031](../records/modules/core.md#err-031) `PrivateAccess` 悬垂指针）、`SHGetKnownFolderPath`（`LocalAppData`）、`CoCreateGuid`、`GetDiskFreeSpaceExW`、`GetVolumeInformationByHandleW`。 | `openat`（`O_CLOEXEC \| O_DIRECTORY \| O_NOFOLLOW \| O_PATH`）、`mkdirat`（`0o700`/`0o755`）、`fstatvfs`、`/dev/urandom`、`geteuid`、`XDG_STATE_HOME` / `$HOME/.local/state`。 | **高**：路径锚定与防符号链接/重定向语义与 Windows 对齐，可直接审计复用。 | Linux 与 Windows Server 2022 测试已通过；Windows 11 `strata-disk` 实测通过（`ERR-031` 已解决）；Windows 10 客户端（[OI-001](../records/OPEN_ITEMS.md#oi-001)）与 ReFS（[OI-002](../records/OPEN_ITEMS.md#oi-002)）未验证。 |
| Core 加密 (`winstrata-core`) | `core/src/crypto/mod.rs`、`openssl.rs`、`cng.rs` | Windows CNG（`BCrypt*`）实现 AES-256-GCM、PBKDF2-HMAC-SHA256 与系统随机数。 | 动态链接 `libcrypto.so.3`（OpenSSL 3 `EVP_*`、`PKCS5_PBKDF2_HMAC`、`HMAC`）。 | **高**：双端已通过同一组公开密码学测试向量。 | 双端向量测试通过；密钥轮换崩溃安全（[OI-008](../records/OPEN_ITEMS.md#oi-008)）及 Linux 发行版 OpenSSL ABI 打包约束未验证。 |
| Core 文件、存储、范围、迁移与混合存储 (`winstrata-core`) | `core/src/files.rs`、`storage.rs`、`scope.rs`、`migration.rs`、`hybrid/mod.rs`、`hybrid/tests.rs` | `GetFileInformationByHandle`、`FILE_FLAG_OPEN_REPARSE_POINT`、`CompareStringOrdinal`、`GetShortPathNameW`、NTFS 备用流校验。 | `O_NOFOLLOW \| O_NONBLOCK`、`0o600` 私有文件、`dev`/`ino` 校验、POSIX 路径比较。 | **高**：混合存储分段、索引、加密包格式与迁移校验可在 Linux 复用。 | Linux 存储与迁移测试通过；ReFS（[OI-002](../records/OPEN_ITEMS.md#oi-002)）、跨设备迁移及 [E2E-10](../roadmap/ACCEPTANCE.md#e2e-10) 未完成。 |
| Core 文件与注册表监视 (`winstrata-core`、`winstrata-kernel`) | `core/src/file_registry/mod.rs`、`windows.rs`、`kernel/src/file_registry.rs` | 用户态 `ReadDirectoryChangesW` 与 `RegNotifyChangeKeyValue` 按需监视（不加载 `strata-fs.sys`/`strata-reg.sys`）。 | `CollectHost::start` 返回 `CollectError::Unsupported`，`stop` 返回 `Ok(())`。 | **中**：`kernel/src/file_registry.rs` 引用计数与健康状态机可复用；Linux `inotify`/`fanotify` 监视尚未实现。 | Server 2022 监视测试通过；已签名驱动加载与 [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) 仍未完成（[OI-007](../records/OPEN_ITEMS.md#oi-007)）。 |
| Core 与内核进程/系统采样 (`winstrata-core`、`winstrata-kernel`) | `core/src/process.rs`、`schedule.rs`、`kernel/src/system.rs`、`system/linux.rs`、`system/windows.rs` | `Toolhelp` 快照与 SCM 服务 PID 关联。 | 读取 `/proc`、`/etc/machine-id`、`/proc/sys/kernel/random/boot_id`、`/proc/stat` `btime` 及 `/proc/<pid>/cgroup` 中的 `.service` 单元。 | **高**：进程树构建、PID 复用启动时间去重及 cgroup 服务映射已在 Linux 实际跑通。 | `ERR-005` 进程退出采样已在 Server 2022 修复重测；已签名 `strata-proc.sys`、ETW 与命令行采集仍开放（[OI-015](../records/OPEN_ITEMS.md#oi-015)）。 |
| 内核网络来源 (`winstrata-kernel`、`winstrata-core`) | `kernel/src/net/mod.rs`、`linux.rs`、`windows.rs`、`parse.rs`、`core/src/network.rs`、`core/src/plugins/net.rs`、`core/src/hybrid/pcap.rs` | IP Helper 连接表与 WinSock 原始套接字（未标记包仅留内存）以及 Core `PacketLedger` 与 `Hybrid` `.pcapng` 导出。 | `AF_PACKET` `SOCK_RAW` + `/proc/net` + sysfs 接口枚举（无 `CAP_NET_RAW` 时记录 `capture_inaccessible` 缺口）。 | **高**：公共报文解析、内存保留策略与多包 PCAPNG 导出共享；Linux 抓包链路已具备基础框架。 | `strata.net` 用户态采集、拓扑、发现与 Wireshark `tshark`/`editcap` PCAPNG 核验通过（[PR 031](../roadmap/PLAN.md#pr-031)、[NET.md](../architecture/NET.md)）；已签名 `strata-net.sys`（[OI-007](../records/OPEN_ITEMS.md#oi-007)）与完整 [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) 仍开放。 |
| 服务控制与受控 IPC (`winstrata-kernel`、`winstrata-service`) | `kernel/src/scm.rs`、`services/src/transport.rs`、`transport/linux.rs`、`transport/windows.rs`、`services/src/tests.rs` | Windows SCM 驱动枚举/探测与命名管道（`SECURITY_IMPERSONATION` 与受限令牌拒绝）。 | `$XDG_RUNTIME_DIR/winstrata/service.sock` Unix 域套接字（`0o700`），`Privilege::NotWindows`（无驱动控制权限）。 | **中**：帧协议、审计页与订阅引用计数可复用；Linux 提权守护进程（如 systemd/polkit/capabilities）尚未实现。 | Linux 套接字与 Server 2022 管道测试通过；真实 SCM 服务注册、驱动加载（[OI-007](../records/OPEN_ITEMS.md#oi-007)）与 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14) 未完成。 |
| 协议契约 (`winstrata-protocols`) | `protocols/Cargo.toml`、`protocols/src/*`、`protocols/tests/windows_event.rs`、`interop.rs` | 跨平台 JSON/帧协议契约 + 真实 Windows 事件日志读取测试（`windows_event.rs`）。 | Rust 与 Node 跨语言互操作测试在 Linux 通过。 | **高**：协议定义完全跨平台通用。 | Linux 与 Server 2022 均已验证。 |

### 1.2 官方插件与宿主集成 (`plugins/strata-*`、`core/src/plugins/`)

| 插件 / 模块 | 核对路径 | Windows 实现 | Linux 技术储备 | 未来 Linux 复用价值 | 已验证事项与未完成事项 |
|---|---|---|---|---|---|
| `strata.process` (`winstrata-strata-process`) | `plugins/strata-process/src/*`、`tests/observe.rs`、`core/src/plugins/process.rs` | 进程外采集器调用 `winstrata_kernel::system::capture()`。 | 同一二进制通过 `kernel/src/system/linux.rs` 读取 `procfs`；`#[cfg(unix)]` 清空环境与会话管道辅助。 | **高**：真实 Linux 子进程生命周期、线程/模块与进程树追踪已实现。 | Linux 与 Server 2022 测试通过；ETW、命令行及 Windows 10/11 客户端仍开放（[OI-015](../records/OPEN_ITEMS.md#oi-015)、[OI-001](../records/OPEN_ITEMS.md#oi-001)）。 |
| `strata.net` (`winstrata-strata-net`) | `plugins/strata-net/src/{lib.rs,main.rs,proto.rs,platform.rs,windows.rs,linux.rs}`、`core/src/plugins/net.rs` | `GetIpForwardTable` + `GetIpNetTable` 路由与 ARP 拓扑、`HKCU` 代理与 `HKLM` 防火墙注册表读取、`OpenProcess`/`GetProcessTimes`/`QueryFullProcessImageNameW` 进程归因、`TokenElevation` 以及显式属主受保护 DACL `stats.json`。 | `linux.rs` 读取 `/proc/net/{route,arp}`、`/proc/<pid>/{stat,comm}`、代理环境变量与 `mode(0o600)` `stats.json`（`#[cfg(unix)]`）。 | **高**：公共 `NetEngine`、线缆头部协议分类器（`proto.rs`）、范围/预算/自监视计数及 PCAPNG 集成在双端均可复用。 | Windows 11 x64 单元/集成测试与 `tshark`/`editcap` 4.6.10 PCAPNG 核验通过（[NET.md](../architecture/NET.md)）；[OI-025](../records/OPEN_ITEMS.md#oi-025)、[OI-007](../records/OPEN_ITEMS.md#oi-007)、[OI-034](../records/OPEN_ITEMS.md#oi-034) 与 [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) 仍开放。 |
| `strata.disk` (`winstrata-strata-disk`) | `plugins/strata-disk/src/{lib.rs,main.rs,model.rs,windows.rs,linux.rs}`、`core/src/plugins/disk.rs`、`core/src/{lib.rs,storage_policy.rs}` | `GetLogicalDrives`、`GetDriveTypeW`、`GetVolumeInformationW`、`GetDiskFreeSpaceExW`、`\\.\PhysicalDriveN` `IOCTL_STORAGE_QUERY_PROPERTY`（设备/寻道/温度/NVMe 健康日志页 `0x02`）、`IOCTL_DISK_GET_LENGTH_INFO`、`IOCTL_DISK_PERFORMANCE`、`IOCTL_STORAGE_PREDICT_FAILURE`（ATA SMART）、`CreateToolhelp32Snapshot`/`OpenProcess`/`GetProcessIoCounters`/`GetProcessTimes` 与 `Core::write_plugin_private` 私有 DACL。 | `linux.rs` 读取 `/proc/mounts` + `statvfs`、`/sys/class/block/*`、`hwmon/temp1_input`、`/proc/diskstats` 与 `/proc/<pid>/io`（非特权缺失的 SMART 磨损如实标为 `unsupported`/`inaccessible` 与 `null`）。 | **高**：公共 `DiskEngine`、`MetricVal` 显式状态契约、NVMe/ATA 二进制解码器、SMART 冷却缓存与三类写入区分双端均可复用。 | 计划 032 在 Windows 11 x64 通过 3 项单元、3 项集成和 5 项生命周期测试（[磁盘](../architecture/DISK.md)）。061 卷查询定向测试在调试版与发布版各通过 6 项。提权 SMART、USB/RAID 桥接及剩余客户端验证见 [OI-063](../records/OPEN_ITEMS.md#oi-063)、[OI-047](../records/OPEN_ITEMS.md#oi-047) 和 [OI-051](../records/OPEN_ITEMS.md#oi-051)。 |
| StrataTrust（033） | `plugins/strata-trust`、`core/src/plugins/trust.rs`、`core/src/crypto` | WinTrust、CryptCATAdmin、Crypt32、句柄文件身份、Zone.Identifier 与 CNG SHA-256。 | OpenSSL 3 流式 SHA-256、文件描述符身份和变更时间，Windows 签名与区域源标记不支持。 | 共用本机核验与 Core 历史存储，无新增常驻服务或外部包。 | [宿主测试](../architecture/TRUST.md) · [OI-065](../records/OPEN_ITEMS.md#oi-065)。 |
| StrataDependency（034） | `plugins/strata-dependency`、`core/src/plugins/dependency.rs` | 复用 Toolhelp 和仅 Windows 依赖的 StrataServices 读取 SCM，文件句柄仅查属性并处理重解析点。 | 复用 procfs 可执行映射、进程 cgroup 和不跟随链接的文件句柄，不二次遍历服务。 | 只读，范围明确，分页与采样生命周期有界。 | [034](../records/STATUS.md#pr-034) · [OI-066](../records/OPEN_ITEMS.md#oi-066) |
| StrataApps（035） | `plugins/strata-apps/src/{main.rs,model.rs,engine.rs,platform.rs,windows.rs,linux.rs}`、`core/src/plugins/apps.rs` | 只读读取 `HKCU`/`HKLM` 卸载键、`WOW6432Node`、MSIX `Packages` 与 `HKCU\Software\Classes` Shell 关联，`GetFileInformationByHandle` 硬链接去重与 `GetCompressedFileSizeW` 稀疏/压缩实际占用（`windows-sys = "=0.61.2"`）。 | 只读授权目录与 XDG `.desktop`，`MetadataExt::blocks()*512` 实际占用与 `(dev, ino)` 硬链接去重；复用 `winstrata_kernel::capture()`。 | **高**：生命周期引擎、防时间重合归因、只读残留识别与 9 类磁盘占用双端一致。 | Windows 11 x64 `4/4` 宿主集成测试通过（[035](../records/STATUS.md#pr-035)）；Windows 10、提权安装包矩阵及完整 E2E-03/E2E-09 仍开放。 |
| StrataUpdate（036） | `plugins/strata-update/src/{main.rs,model.rs,engine.rs,platform.rs,windows.rs,linux.rs}`、`core/src/plugins/update.rs` | 只读 CBS `Packages`（KB/功能）、`Control\Class` 驱动版本、`Auto Update\Results` 错误、待重启标记及 `SoftwareDistribution\Download`/`WinSxS\Temp` 缓存占用（`windows-sys = "=0.61.2"`）。 | 只读 `/var/run/reboot-required` 与授权缓存计量，诚实标注 Windows Update 来源 `unsupported`。 | **高**：增量追踪、有界分页与缓存计量双端一致。 | Windows 11 x64 `3/3` 宿主集成测试通过（[036](../records/STATUS.md#pr-036)）；Windows 10 与完整 E2E-14 仍开放。 |
| StrataSecurity（037） | `plugins/strata-security/src/{main.rs,model.rs,engine.rs,platform.rs,windows.rs,linux.rs}`、`core/src/plugins/security.rs` | 只读 Defender、防火墙配置档、UAC、`TokenElevation`、LSA、Secure Boot、TPM、BitLocker、`SystemCertificates` 证书库、已授权文件属性与 `winstrata_kernel::capture()` 非系统模块（`windows-sys = "=0.61.2"`）。 | 只读 `/proc/self/status`、`/dev/tpm*`、`/etc/ssl/certs`、POSIX 权限位与模块；Windows 专用项诚实标为 `unsupported`。 | **高**：增量追踪、有界分页与宿主边界核验双端一致。 | Windows 11 x64 `2/2` 宿主集成测试通过（[037](../records/STATUS.md#pr-037)）；Windows 10、提权项与完整 E2E-14 仍开放。 |
| StrataSnapshot（038） | `plugins/strata-snapshot/src/{main.rs,model.rs,engine.rs,sha256.rs}`、`core/src/plugins/snapshot.rs` | 跨平台手动全量/增量根目录扫描、内置 SHA-256 完整性校验与 Core 宿主 Windows 重解析点导入导出边界。 | 完全一致的跨平台快照、差异、校验导入导出及默认关闭策略引擎，零新增依赖。 | **极高**：100% 平台无关实现，双端行为一致。 | Windows 11 x64 `3/3` 宿主测试 + `1/1` SHA-256 单元测试通过（[038](../records/STATUS.md#pr-038)）；E2E-07、E2E-09 与 E2E-10 仍开放。 |
| StrataRules（039） | `plugins/strata-rules/src/{main.rs,model.rs,engine.rs}`、`core/src/plugins/rules.rs` | 跨平台只读规则引擎、多源滑动关联窗口、数值/字符串阈值、本机通知队列及 Core Windows 重解析点导入导出边界。 | 完全一致的跨平台只读规则引擎，零新增依赖。 | **极高**：100% 平台无关实现，双端行为一致。 | Windows 11 x64 `2/2` 宿主集成测试通过（[039](../records/STATUS.md#pr-039)）；E2E-07 仍开放。 |
| StrataTimeline（041） | `plugins/strata-timeline/src/{main.rs,model.rs,engine.rs}`、`core/src/plugins/timeline.rs` | 跨平台多轨时间线、缩放分桶、缺口与置信度标注、仅供分析回放（`system_side_effects: 0`）及 Core Windows 重解析点 JSON/CSV 区间导出边界。 | 完全一致的跨平台时间线与回放引擎，零新增依赖。 | **极高**：100% 平台无关实现，双端行为一致。 | Windows 11 x64 宿主集成测试 + `6/6` 生命周期测试通过（[041](../records/STATUS.md#pr-041)）；E2E-09 仍开放。 |
| StrataMCP（045） | `plugins/strata-mcp/src/{main.rs,model.rs,engine.rs}`、`core/src/plugins/mcp.rs` | 跨平台仅本机 MCP 认证（`stdio`/环回）、远程拦截、动态工具注册与撤回、配额审计及加密 `Hybrid` 本地历史摘要。 | 完全一致的跨平台仅本机 MCP 插件，零新增依赖。 | **极高**：100% 平台无关实现，双端行为一致。 | Windows 11 x64 宿主集成测试 + `6/6` 生命周期测试通过（[045](../records/STATUS.md#pr-045)）；E2E-12 仍开放。 |
| StrataRescue（047） | `plugins/strata-rescue/src/{main.rs,model.rs,engine.rs,platform.rs}`、`core/src/plugins/rescue.rs` | 默认禁用（`batch: false`、`rescue: true`）受限本机通道；Windows 复用 `windows-sys = "=0.61.2"` `OpenProcess`/`TerminateProcess`，支持可逆文件隔离/恢复、确认归属残留清理、受保护系统路径与 PID 拒绝、即时撤销与审计。 | 复用 `libc = "=0.2.191"` `kill(pid, SIGTERM)` 储备，其余会话、隔离、保护边界与审计逻辑完全共享。 | **高**：受限会话、可逆隔离、撤销与审计逻辑双端一致。 | Windows 11 x64 宿主集成测试 + `6/6` 生命周期测试通过（全部 25/25 官方内置插件已落地，[047](../records/STATUS.md#pr-047)）；E2E-13 仍开放。 |
| `strata.registry` (`winstrata-strata-registry`) | `plugins/strata-registry/src/lib.rs`、`windows.rs`、`core/src/plugins/registry.rs` | 进程内 `RegNotifyChangeKeyValue` 监视最多 4 个 HKCU/HKLM 键。 | 启动返回 `RegistryError::Unsupported` / `unsupported`，不生成事件。 | **低（OS 专属）**：仅跟踪/事件模型可复用；Linux 无 Windows 注册表（未来需另行设计 dconf/gsettings 等对应范围）。 | Server 2022 测试通过（本机普通权限写 HKLM 会报错误码 5）；[E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) 未完成。 |
| `strata.env` (`winstrata-strata-env`) | `plugins/strata-env/src/lib.rs`、`windows.rs`、`core/src/plugins/env.rs` | 进程内 HKCU/HKLM 环境存储与 PATH 变更监视（`windows.env_notify`）。 | 启动返回 `EnvError::Unsupported` / `unsupported`，不生成事件。 | **中**：变量与 PATH 分段差异模型可复用；Linux `/etc/environment`、shell 与 systemd 用户环境监视未实现。 | Server 2022 测试通过（本机普通权限写 HKLM 会报错误码 5）；[OI-039](../records/OPEN_ITEMS.md#oi-039)、[E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) 未完成。 |
| `strata.trace` (`winstrata-strata-trace`) | `plugins/strata-trace/src/lib.rs`、`windows.rs`、`core/src/plugins/trace.rs` | 进程内 `ReadDirectoryChangesW` 元数据/SDDL 监视与基线关联投影（`winstrata.trace`）。 | 启动返回 `TraceError::Unsupported` / `unsupported`，不生成事件。 | **中**：关联投影与历史查询逻辑可复用；Linux `fanotify`/`inotify` 采集器尚未实现。 | Server 2022（`ERR-019` 已解决）与 Linux 投影测试通过；`strata-fs.sys` 与 [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) 未完成。 |
| `strata.services` (`winstrata-strata-services`) | `plugins/strata-services/src/lib.rs`、`windows.rs`、`linux.rs`、`session.rs`、`tests/scm.rs` | `EnumServicesStatusExW` 与 `QueryServiceConfigW` 只读快照及受限令牌测试。 | `linux.rs` 读取 `/proc/*/cgroup` `.service` 与 `/proc/modules`（`Coverage::ActiveOnly`，`evidence = "procfs"`）。 | **中高**：状态差分追踪器可复用；未启动的单元文件及非 systemd 初始化系统尚未覆盖。 | `ERR-020` 与 `ERR-021` 均已解决；`OI-043` 已在 Windows Server 2022 关闭（`main` 作业 `141358973597` / PR #43 作业 `141382471227`）；Windows 10/11 客户端仍属 [OI-001](../records/OPEN_ITEMS.md#oi-001)。 |
| `strata.startup` (`winstrata-strata-startup`) | `plugins/strata-startup/src/lib.rs`、`windows.rs`、`linux.rs`、`parse.rs`、`tests/probes.rs` | Run/RunOnce/PolicyRun、启动文件夹、StartupApproved 与任务计划程序 XML。 | `linux.rs` 与 `parse.rs` 解析 XDG autostart `.desktop`、`/etc/crontab`、`/etc/cron.d`、`/etc/cron.*`、用户 crontab 及 systemd 系统/用户 `.timer` 文件。 | **高**：Linux 自启动/定时任务解析器已完成并有独立测试。 | Linux 测试通过；Server 2022 探测已记录（[OI-049](../records/OPEN_ITEMS.md#oi-049)），Windows 10/11 客户端仍待验证。 |
| `strata.pulse` (`winstrata-strata-pulse`) | `plugins/strata-pulse/src/platform.rs`、`linux.rs`、`windows.rs`、`windows/counters.rs`、`session.rs`、`sample.rs` | `GetSystemTimes`、`GlobalMemoryStatusEx`、`CallNtPowerInformation`、`GetSystemPowerStatus`、`ToolHelp`、`GetProcessMemoryInfo`、PDH 英文 GPU 与热区计数器。GDI32 D3DKMT 按适配器 LUID 查询专用显存容量。 | `linux.rs` 读取 `/proc/stat`、`/proc/meminfo`、`/proc/loadavg`、sysfs CPU/GPU/电池/传感器、RAPL 与 `perf_event_open`。温度和电池每轮收回后至少相隔十秒，同一实例最多一轮在途。 | **极高**：已具备完整的 Linux 原生硬件与资源计数器采集后端。 | Windows 11 x64 实测取得 GPU 利用率、专用显存用量与容量、热区温度。本机未识别出 CPU 专属热区。负载与硬件矩阵见 [OI-046](../records/OPEN_ITEMS.md#oi-046)。 |
| `strata.budget` (`winstrata-strata-budget`) | `plugins/strata-budget/src/regulate.rs`、`tests/regulate.rs`、`core/src/plugins/budget.rs` | Core 内使用 `GetProcessTimes` 与 `GetProcessMemoryInfo`；插件调控主循环跨平台。 | `CLOCK_PROCESS_CPUTIME_ID`、`/proc/self/status`（`VmRSS`、`VmHWM`）、`0o600` 私有文件（`#[cfg(unix)]`）。 | **高**：限额调控与自我测量逻辑双端共用。 | Linux、Windows 11 本机与 Server 2022 测试均通过（[OI-050](../records/OPEN_ITEMS.md#oi-050) 已关闭）；存储/GUI 刷新限额（[OI-051](../records/OPEN_ITEMS.md#oi-051)）仍开放。 |
| `strata.script` (`winstrata-strata-script`) | `plugins/strata-script/src/execute.rs`, `core/src/plugins/sandbox.rs`, `tests/workbench.rs` | 仅 Windows 依赖工作区 Core。Python、JS、TS 复用内部 AppContainer 启动器，独立 SID、作业对象及限定的标准流。 | 仅 Unix 使用 `contain.rs`、Landlock 和 `libwinstrata_shim.so`。 | 高。隔离失败即停止启动。 | [061 证据](../records/STATUS.md#pr-061) · [OI-044](../records/OPEN_ITEMS.md#oi-044) · [OI-045](../records/OPEN_ITEMS.md#oi-045) |
| `strata.storage` (`winstrata-strata-storage`) | `plugins/strata-storage/src/lib.rs`、`windows.rs`、`tests/cleanup.rs` | `windows.rs` 使用显式属主与受保护 DACL 创建私有文件。 | `#[cfg(unix)]` 以 `mode(0o600)` 写入私有文件。 | **高**：阈值阶梯与索引清理逻辑完全跨平台。 | `ERR-025` 与 `OI-058` 仅在指定 Server 2022 提交关闭；[OI-024](../records/OPEN_ITEMS.md#oi-024)、[OI-057](../records/OPEN_ITEMS.md#oi-057)、[OI-059](../records/OPEN_ITEMS.md#oi-059)、[OI-060](../records/OPEN_ITEMS.md#oi-060) 开放。 |
| `strata.filter`、`strata.tag`、`strata.health` | `plugins/strata-filter/`、`plugins/strata-tag/`、`plugins/strata-health/` | 核心协议与状态逻辑跨平台；Windows CI 验证编译与集成测试。 | `session.rs` / `report.rs` / `tests/` 含 `#[cfg(unix)]` 测试与管道/进程辅助。 | **高**：业务逻辑已平台无关。 | Server 2022 对应送审头测试通过；界面页与 MCP 联动仍开放（[OI-053](../records/OPEN_ITEMS.md#oi-053)、[OI-054](../records/OPEN_ITEMS.md#oi-054)、[OI-056](../records/OPEN_ITEMS.md#oi-056)、[OI-047](../records/OPEN_ITEMS.md#oi-047)）。 [ERR-090](../records/modules/strata-health.md#err-090) 改为独占创建健康测试目录。运行时和目标依赖不变。 |

### 1.3 语言运行时、桌面界面与工具链

| 领域 | 核对路径 | Windows 实现 | Linux 技术储备 | 未来 Linux 复用价值 | 已验证事项与未完成事项 |
|---|---|---|---|---|---|
| 语言运行时隔离与垫片 (`winstrata-core`、`winstrata-runtime`、`winstrata-shim`) | `core/src/plugins/language.rs`、`sandbox.rs`、`runtimes/Cargo.toml`、`runtimes/shim/src/lib.rs`、`runtimes/tests/languages*.rs`, `core/src/platform/windows/desktop.rs`, `runtimes/tests/windows/desktop.rs` | AppContainer 配置文件 + Job Object（`kill-on-close`、单活动进程）；`Toolchain::bind` 解析 `sys._base_executable`；`ACL_LOCK` 串行化前缀授权，非继承节点（`prefix`、`Lib` 及文件）使用单句柄 `SetKernelObjectSecurity`（保留 `SE_DACL_PROTECTED` 与 `SE_DACL_AUTO_INHERITED`），`S-1-15-2-1` 已覆盖只读权限时跳过冗余写，授予 `Lib\__pycache__` 字节码只读权限并排除 `site-packages` 与非运行时标准库目录（`test`/`idlelib`/`tkinter`/`turtledemo`/`ensurepip`/`venv`），`SE_DACL_PROTECTED` 节点单独补授及 `revoke_all` 撤回；`winstrata-shim` 仅在 Linux 有实现（`#[cfg(target_os = "linux")]`），Windows 不加载。 计划 058 为每个 Node 进程分配独立后台桌面，限定继承的三个标准流，并保留 SDK 模块路径。 每次创建 AppContainer 均使用新 GUID，重名时拒绝启动（[ERR-035](../records/modules/core.md#err-035)）。 | Landlock 规则集 + `LD_PRELOAD` `libwinstrata_shim.so` + seccomp-bpf（`AUDIT_ARCH_X86_64`，拒绝套接字/`execve`/`fork`/挂载/命名空间）+ `close_range`。 | **高**：x86_64 Linux 隔离已通过 `languages.rs` 真实限制验证。 | 015 和 054 已记录 Linux 隔离及 Python 修复。058 已在 Windows 11 26200 验证两种 Node SDK 并回归 Python。服务会话和持续负载仍见 [OI-062](../records/OPEN_ITEMS.md#oi-062) 与 [OI-020](../records/OPEN_ITEMS.md#oi-020)。见 [ERR-028](../records/modules/core.md#err-028)、[ERR-034](../records/modules/core.md#err-034)。 |
| 官方默认桌面宿主 (`winstrata-desktop`、`packages/ui`) | `apps/desktop/src/main.rs`、`lib.rs`、`host.rs`、`bridge.rs`、`prefs.rs`、`observe.rs`、`session.rs`、`tests/official_gui.rs`、`packages/ui/*` | Win32 窗口 + 系统托盘 + WebView2（`1.0.2903.40` ABI、AMD64 PE 头校验 + `vswhere.exe` `CREATE_NO_WINDOW` 查找、`ICoreWebView2Controller` COM 生命周期 + `ICoreWebView2Controller2::put_DefaultBackgroundColor` 透明背景 + `WM_NCCALCSIZE`/`WM_NCHITTEST` 无白边无边框调整区 + `Win32_Graphics_Dwm` `DwmExtendFrameIntoClientArea`/`DwmSetWindowAttribute` Win11 圆角/亚克力/Mica + `WM_SIZE` + `WM_PAINT` 回退地址绘制 + 待确认存储托盘提示）+ `Win32_Globalization` `GetUserDefaultLocaleName` 区域检测 + `BCryptGenRandom` + `LocalAppData` 偏好 + 跨平台 LF 及 Tailwind v4 带括号工具类 `packages/ui/build.mjs`。 | 仅本地 HTTP 桥接 + `XDG_STATE_HOME` + `LC_ALL`/`LC_MESSAGES`/`LANG` 区域检测 + `/dev/urandom`；`main.rs` 在标准输入阻塞，**无 Linux 原生窗口或 WebView 宿主**。 | **中**：HTTP 桥接、偏好配置与 `packages/ui/dist` 前端包可复用；Linux 桌面窗口与托盘宿主未实现。 | 双端桥接/CSP/语言/布局/外观工坊测试通过；计划 054 修复 [ERR-027](../records/modules/desktop.md#err-027)；计划 056 解决 [ERR-032](../records/modules/desktop.md#err-032) 并关闭 [OI-023](../records/OPEN_ITEMS.md#oi-023)（PR #44 已合并为 `7be379a`）；计划 057 解决 [ERR-033](../records/modules/desktop.md#err-033) 并落地全套方案 A 组件槽位工坊与 Win11 无边框亚克力窗体；Windows 10（[OI-001](../records/OPEN_ITEMS.md#oi-001)）、[OI-009](../records/OPEN_ITEMS.md#oi-009) 与 [E2E-11](../roadmap/ACCEPTANCE.md#e2e-11) 仍开放。 |
| 开发工具与交叉构建 (`winstrata-dev`、`.github/`) | `toolchains/dev/src/main.rs`、`cross_probe.rs`、`toolchains/windows/*`、`.github/scripts/*`、`.github/workflows/*` | Windows CI 运行 `cargo test --locked --workspace`；Windows 上执行 `cargo dev build` 会因正在运行的 `winstrata-dev.exe` 自锁报 `os error 5`。 | `cargo dev cross-probe` 在 Linux 用 `rust-lld` + `objdump` 验证 PE32+ 控制台与 `.sys` 驱动链接；Linux CI 运行 `check-workspace.sh`。 | **高**：已统一工具链版本锁定（`Rust 1.100.0`、`Node 24.22.3`、`pnpm 11.25.0`）。 | Linux `cross-probe` 与 CI 通过；Linux 完整构建 Windows 应用/驱动及 Windows 宿主执行 `cargo dev` 仍待完成（[OI-010](../records/OPEN_ITEMS.md#oi-010)、[OI-011](../records/OPEN_ITEMS.md#oi-011)、[OI-012](../records/OPEN_ITEMS.md#oi-012)）。 |

#### 061 客户端实现

- `apps/desktop/src/main.rs` 使用 Windows 图形子系统，将认证地址在进程内直接交给窗口。Core 的 `core/src/plugins/process.rs` 为原生子进程、`core/src/plugins/language.rs` 为解释器核验和环境创建使用 `CREATE_NO_WINDOW`，保留已配置的标准流管道。非 Windows 入口保留环回地址输出和标准输入生命周期。
- 窗口的 STA 线程管理 `apps/desktop/src/host/folder.rs` 中的原生 `IFileDialog`。同一时间只接受当前窗口的一项请求，复核令牌后返回现有文件系统目录或取消状态。`host.rs` 按客户区调整 WebView2 边界，最大化时使用所在显示器的工作区。只有激活本窗托盘图标才会恢复窗口。添加和更新图标均失败时最小化到任务栏。
- `strata.pulse` 在已锁定的 Windows 专用 `windows-sys` 上启用 `Win32_System_Performance`，直接调用 GDI32。`pulse.observe` 的 `summary` 仅读取内存中的最多八项标量。[Linux 低频温度](../architecture/PULSE.md#sensor-cadence)在两次实测之间标为 `cached`，附原采样时间。桌面的 `disk.observe` 使用 `volumes_only`，每页上限 940 字节。Windows 读取固定盘与内存盘，跳过可移动盘和网络盘。Linux 复用已有挂载点枚举。这两种页面查询均不触发 SMART 探测、进程枚举或指标写入。
- [脚本工作台与 TypeScript SDK](../architecture/SCRIPT.md) 保留 Windows AppContainer、Node 独立桌面和单进程作业。入口解析钩子和脚本本地包边界使 Node 无需依赖不可读的上级清单。`runtimes/tests/languages_windows.rs` 与 `plugins/strata-script/tests/workbench.rs` 使用实际存在的上级文件，检查访问被拒绝且内容不变。未新增运行服务或第三方包。
- [ERR-098](../records/modules/core.md#err-098) 涉及 `core/src/files.rs` 的 Windows 控制文件与 `core/src/onboarding.rs` 的模式更新。`core/src/platform/windows.rs` 复用现有 Win32 绑定，核对卷路径与固定目录的身份。仅对共享或锁冲突有界重试。重试 `MoveFileExW` 前核对源和目标文件身份，沿用同一份已同步临时文件。不新增依赖、不授予权限、不重放用户操作。Linux 保留原有重命名和目录同步路径。

### 1.4 平台门控依赖汇总 (`Cargo.toml`)

- **仅 Windows 依赖（`[target.'cfg(windows)'.dependencies]` / `dev-dependencies`）**：`windows-sys = "=0.61.2"`，分布于 `apps/desktop`、`core`、`kernel`、`services`、`plugins/strata-apps`、`plugins/strata-disk`、`plugins/strata-env`、`plugins/strata-net`、`plugins/strata-pulse`、`plugins/strata-registry`、`plugins/strata-rescue`、`plugins/strata-security`、`plugins/strata-services`、`plugins/strata-startup`、`plugins/strata-storage`、`plugins/strata-trace`、`plugins/strata-update`。
- **仅 Linux / Unix 依赖（`[target.'cfg(target_os = "linux")'.dependencies]` 或 `cfg(unix)`）**：`libc = "=0.2.191"`，分布于 `core`（`linux`）、`kernel`（`linux`）、`services`（`linux`）、`plugins/strata-disk`（`linux`）、`plugins/strata-net`（`linux`）、`plugins/strata-pulse`（`linux`）、`plugins/strata-rescue`（`linux`）、`apps/desktop`（`unix`）、`plugins/strata-script`（`unix`）、`plugins/strata-startup`（`unix`）；以及 `core/src/crypto/openssl.rs` 动态链接 `libcrypto.so.3`（`linux`）。
- 058 将运行时测试用的 `libc` 调整到 Unix 目标的开发依赖。其 Windows 测试采用现有锁定版本的 `windows-sys`，仅作为 Windows 开发依赖。Core 在 Windows 上启用现有 Win32 GDI 和 StationsAndDesktops 绑定。
- 计划 033 按目标使用已批准的 windows-sys WinTrust、Catalog、SIP 绑定与仅 Linux 使用的 libc。Core 复用 Windows CNG 与 Linux libcrypto.so.3。AG-65 主动阅读版本为 fc2ee948d8517b72675596541c1a6c54dcabdf52。
- 所有者批准共享存储修复后，开发者主动重读本标准修订 9de092678c1e6e8af85661147d35045e0c08e0ed。两个目标均复用现有系统文件锁。Windows 保持固定目录句柄，Linux 复制目录描述符，各自按平台文件标识检查日志。[ERR-039](../records/modules/core.md#err-039)。

---

<a id="section-2"></a>

## 2. 未来构建与打包隔离要求

后续所有编译、链接、依赖解析、打包及最终交付验证，必须严格执行以下目标平台隔离约束：

1. **按目标平台分别编译、链接、管理依赖及打包**：
   - Windows 与 Linux 必须依据各自显式目标三元组（例如 `x86_64-pc-windows-msvc` 与未来 Linux 目标）独立执行依赖解析、编译、链接与打包。
2. **最终交付产物零跨平台污染**：
   - 任何平台的最终交付产物均不得包含其他平台专属的无用代码、二进制文件、运行库、依赖及资源：
     - **Windows 交付产物**不得包含 `libwinstrata_shim.so`、ELF 目标/二进制、`libc` 或 `libcrypto.so.3` 运行依赖、Linux 专属脚本/单元文件，以及源码仓库工程规范文档（`docs/`、`AGENTS.md`、`PLATFORM_ISOLATION.md` 等不得打入运行时安装包）。
     - **未来 Linux 交付产物**不得包含 `.exe`、`.dll`、`.sys`、`.inf`、`.cat` 文件、`windows-sys` / WebView2 / WDK 产物，或无用 Windows 专属资源。
3. **公共逻辑共享与零额外开销边界**：
   - 公共能力（`winstrata-protocols`、有界调度、事件总线、混合存储格式、共享追踪状态机）允许复用，但不得因跨平台共享而引入冗余运行时开销、不必要抽象层或额外后台服务/进程。
4. **最终交付必须实测验证隔离效果**：
   - 最终交付时（[PR 050](../roadmap/PLAN.md#pr-050) 及未来 Linux 发布前）必须提供真实产物级的隔离验证证据：
     - **实际产物清单核对**：逐文件核验打包输出清单与平台白名单（确认非运行文档、测试与异构平台文件被排除）。
     - **依赖树分析**：运行 `cargo tree --target <目标三元组> -e normal`，确认生产依赖树不存在异构平台 crate（Windows 不含 `libc`/OpenSSL；Linux 不含 `windows-sys`）。
     - **二进制与导入表检查**：Windows 产物检查 PE32+ 头与导入表（`objdump`/`dumpbin`），Linux 产物检查 ELF 动态依赖（`ldd`/`readelf`）。
     - **运行性能与体积实测**：对照 [ACCEPTANCE.md §10](../roadmap/ACCEPTANCE.md#section-10) 指标实测（完整运行产物 <= 250 MB、后台内存 <= 150 MB、CPU <= 1%、GUI 内存 <= 350 MB、冷启动 <= 3 秒）。
5. **机器可验证的自动化检查**：
   - 构建及交付工具（`toolchains/dev`、`.github/scripts/` 及发布打包脚本）必须把可机器验证的平台隔离要求落实为自动检查（目标依赖树断言、产物白名单与异构二进制扫描、非运行文档排除校验），不得仅依赖 Agent 阅读文档后的自觉执行。该自动化门禁建设已在 [OPEN_ITEMS.md](../records/OPEN_ITEMS.md#oi-061) 中记为 `OI-061`，归口计划 050 验收。

---

<a id="section-3"></a>

## 3. 强制主动读取与追溯机制

依据 [AG-65](../AGENTS.md#ag-65)，根 [AGENTS.md](../../../AGENTS.md) 与[中文根规范](../AGENTS.md)已设立本规范的**强制主动阅读入口**（不是普通参考链接）。

### 3.1 必须主动读取的 6 类触发任务

所有主 Agent、开发 Agent 和子 Agent 在执行以下任一任务**开始前**，必须主动读取最新版本的本文档：

1. 涉及平台专属功能的开发或修改；
2. 修改平台接口、公共接口及平台依赖；
3. 编译、交叉编译及构建；
4. 打包、发布及最终交付；
5. 正式启动未来 Linux 版本的开发；
6. 平台兼容性检查及性能优化。

### 3.2 强制执行纪律

- **不得依赖提醒**：不得等待或依赖所有者主动提醒才读取本文档。
- **不得依赖旧记忆**：不得依赖历史对话、上下文摘要或 Agent 临时记忆代替重新读取最新已提交文档。
- **每次任务前重读并注明版本**：每次相关任务开始前读取仓库最新版本，并在工程记录（[STATUS.md](../records/STATUS.md)、模块记录、会话交接或 PR 说明）中明确注明所依据的文档版本或基线提交 SHA。
- **自动化门禁兜底**：可机器验证的隔离约束必须进入构建与交付工具链（见 [§2.5](#section-2)），不得只靠文档约束。

---

<a id="section-4"></a>

## 4. 长期维护与未来 Linux 接续机制

1. **随源码同步更新**：后续只要有 PR 新增、删除、重构或变更平台专属实现、`cfg` 条件编译、平台依赖、构建/打包脚本或平台测试状态，必须在同一 PR 内同步更新中英文版 `PLATFORM_ISOLATION.md`（[AG-06](DOCUMENTATION.md#ag-06)、[AG-65](../AGENTS.md#ag-65)）。
2. **未来启动 Linux 版本的接续流程**：未来正式启动 Linux 版本开发时，必须：
   - 首先读取本文档；
   - 对照届时最新的 `main` 分支逐项审计 [§1](#section-1) 所列 Linux 技术储备；
   - 优先复用经过核验的有效代码（如 `core/src/platform/linux.rs`、`core/src/crypto/openssl.rs`、`kernel/src/system/linux.rs`、`kernel/src/net/linux.rs`、`runtimes/shim`、`plugins/strata-pulse/src/linux.rs`、`plugins/strata-startup/src/linux.rs`），避免重复开发；
   - 禁止未经真实环境重新验证就直接沿用过时或不完整的储备实现。
3. **云端主分支持续生效**：本文档与根 `AGENTS.md` 中的强制阅读入口必须通过正式 PR 审核并合并至远程仓库 `main` 分支（[AG-12](GIT_AND_PR.md#ag-12)、[AG-60](../AGENTS.md#ag-60)），确保所有本地、云端及后续新会话无需所有者重复提醒即可直接读取并持续生效。

---

<a id="section-5"></a>

## 5. 本次任务边界

- 本次变更（计划 055）仅建立独立的双语平台规范文档及长期强制读取机制，并遵循现有规范审批流程；
- 不删除任何已有 Linux 代码，不启动大规模重构，不要求立即完成 Linux 产品版本，不改变当前 Windows 10/11 x64 产品开发目标，也不干扰并行推进中的其他开发分支；
- 最终交付阶段（计划 050）必须落实本文档规定的全部平台隔离验证及自动化门禁验收要求。
