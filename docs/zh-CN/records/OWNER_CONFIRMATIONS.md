# 待所有者确认、缺失项与错误汇总登记

[English](../../records/OWNER_CONFIRMATIONS.md) · [未验收事项](OPEN_ITEMS.md) · [全局错误](ERRORS.md) · [工程进度](STATUS.md) · [路线图](../roadmap/PLAN.md) · [索引](../INDEX.md)

所有者将 [060 的 #49](https://github.com/zemeng5208/winstrata/pull/49) 合并为 `552b3dc` 后，要求同步并复验当时的草稿 #47。[复验记录](STATUS.md#pr-033-after-060)保留该阶段结果。2026-12-12，所有者已将 [033 的 #47](https://github.com/zemeng5208/winstrata/pull/47) 合并为 `ad4a14f`。

[061 的 #50](https://github.com/zemeng5208/winstrata/pull/50) 正在审阅。[Windows 11 客户端实测](CLIENT_061.md)区分原候选、本地修复和单独测量的 [034 草稿 #51](https://github.com/zemeng5208/winstrata/pull/51)。所有者保留当前提交的策略确认、错误关闭与合并权。

> **权威口径说明**：[OPEN_ITEMS.md](OPEN_ITEMS.md)、[ERRORS.md](ERRORS.md)、[modules/](modules/core.md) 与 [PLAN.md §19](../roadmap/PLAN.md#section-19) 仍各自保留逐条权威定义；本文档作为所有者审阅入口，将分散在各台账中的待确认事项、错误与缺失归类索引并保持同步。

---

<a id="section-1"></a>

## 1. 待所有者确认的架构决策与门禁事项

| 编号 / 领域 | 需要所有者拍板的事项 | 关联 / 阻塞节点 | 权威索引 |
|---|---|---|---|
| **OI-022** | 仓库名与 `winstrata.com` 在先外部商号的正式商标核查及命名确认 | 公开发布前 | [OI-022](OPEN_ITEMS.md#oi-022) |
| **OI-024** | 默认清理条目选择、保存日志字节统计单位及过期自动清理授权范围确认 | PR 030 / PR 042 | [OI-024](OPEN_ITEMS.md#oi-024)、[STORAGE.md](../architecture/STORAGE.md) |
| **OI-025** | 仅内存保留的“未标记连接元数据”（非原始报文）是否允许后续持久化，以及落盘最小边界 | 任何网络元数据持久化前（所有者决定） | [OI-025](OPEN_ITEMS.md#oi-025)、[NET.md](../architecture/NET.md) |
| **OI-026** | 代表性硬件与负载基准清单、平均/峰值采样窗口及硬件损耗预算签字 | PR 048 | [OI-026](OPEN_ITEMS.md#oi-026) |
| **OI-027** | 正式支持的 Windows 10/11 客户端版本矩阵、硬件外设覆盖与可支持性边界 | PR 049 | [OI-027](OPEN_ITEMS.md#oi-027) |
| **OI-038** | 可完整替换 GUI 及其 SDK 的技术方案与实测 | 实现前由所有者指定路线图行 | [OI-038](OPEN_ITEMS.md#oi-038) |
| **AG-65 门禁** | 在各自的实际候选提交上复核平台记录与路线图变更。本次本机实测不构成逐提交批准。 | 061、034 | [AG-65](../standards/PLATFORM_ISOLATION.md#section-3) |
| **PR 合并顺序** | 已合并至 033。按所有者批准的顺序，061 合并后须在实际候选上复验 034。 | 058 → 059 → 060 → 033 → 061 → 034 | [路线图](../roadmap/PLAN.md#pr-061)、[顺序与依据](STATUS.md#pr-061) |

*（已确认闭合项：[OI-023](OPEN_ITEMS.md#oi-023) 已于 `2026-12-01` 由所有者 P0 拍板关闭——初始默认主题为 `white-acrylic`、语言自动跟随系统并持久化切换、完整引入锁定版 `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI 原语与 `recharts` 并在 PR 056 落地。）*

---

所有者于 2026-11-27 UTC 关闭了被取代的 [PR #11](https://github.com/zemeng5208/winstrata/pull/11)。计划 058 核销 [OI-033](OPEN_ITEMS.md#oi-033)。

<a id="section-2"></a>

## 2. 已确认错误与复验

### 2.1 Windows 运行时复验

| 错误编号 | 所属模块 | 现象与根因摘要 | 影响与后续要求 | 权威记录 |
|---|---|---|---|---|
| **ERR-028**、**ERR-034**、**ERR-035**、**ERR-036** | Core / Node | 桌面初始化、SDK 路径、配置归属与进程回收 | 四项修复均已通过 Win11 和 Server 2022 验证，包含两种启动失败路径。 | [Core 登记](modules/core.md#err-028)、[PR #46](https://github.com/zemeng5208/winstrata/pull/46) |

### 2.2 PR 032 与 PR 056 已修复及核销解决的错误

| 错误编号 | 所属模块 | 现象与根因摘要 | 修复与重测结论 | 权威记录 |
|---|---|---|---|---|
| **ERR-021** | `strata.services` | 早期 Server 2022 CI 曾因 `wide` 缺少 NUL 与缓冲区对齐导致 `service.start-type` 计数为 0 | 已核实代码在 `plugins/strata-services/src/windows.rs` 落地，并在 `windows-2022`（`main` 作业 `141358973597` 与 PR #43 作业 `141382471227`）全数通过 | [ERR-021](modules/strata-services.md#err-021) |
| **ERR-031** | `winstrata-core`（`platform/windows.rs`） | `Anchor::open_child` 按值移动 `PrivateAccess` 并在第 430 行提前释放（`LocalFree` 释放 `SecurityDescriptor`），紧接着第 432 行 `NtCreateFile` 仍引用 `&attributes` 中的悬垂指针，间歇触发 `ERROR_UNKNOWN_REVISION`（`os error 1305`） | 改为借用 `if let Some(access) = &access` 延长生命周期至 `NtCreateFile` 返回后，并在 `Core::write_plugin_private` 规范化 `\\?\` 前缀；Windows 11 本机与 PR #43 `windows-2022` CI（`141382471227`）重测通过 | [ERR-031](modules/core.md#err-031) |
| **ERR-032** | `winstrata-desktop` / `packages/ui` | 严格 CSP `style-src 'self'` 拦截 `InkSwitch` Shadow DOM 内联 `<style>`、引导 `language` 步骤无选择器、`choose-location` 未同步写入 `gui.json` 且首次启动不跟随系统语言 | 抽离外部 `./moments.css` 与 `./shell.css`（保持严格 CSP）、新增 Windows/Unix `systemLocale` 自动跟随、顶部全局 `中文 / EN` 切换、引导第 1 步语言按钮及同步持久化（**PR 056**） | [ERR-032](modules/desktop.md#err-032) |
| **ERR-033** | `winstrata-desktop` / `packages/ui` | `packages/ui/build.mjs` 按括号分割丢失 Tailwind v4 `w-(--sidebar-width)`/`w-(--sidebar-width-icon)` 导致左侧遮挡与折叠竖排截断、`--radius` 与圆角长度单位冲突、不透明表面盖住 `.ws-backdrop` 且 Win32 默认显示白色标题栏 | 修复 `candidatesFrom` 括号保留、分离 `--ws-radius-px` 与长度 `--radius`、透明表面+折叠文字隐藏、实现 Win11 `WM_NCCALCSIZE`+DWM 亚克力透明窗体与方案 A 外观组件槽位工坊（**PR 057**） | [ERR-033](modules/desktop.md#err-033) |

[全局错误登记](ERRORS.md)保留 ERR-000 至 ERR-037 的全部历史结果。[059 复核](STATUS.md#pr-059)新增 ERR-047 至 ERR-057，已合并的 #47 涵盖 ERR-038 至 ERR-046 及集成回归 ERR-058 至 ERR-060。[内核 ERR-061 至 ERR-067](modules/kernel.md#err-061)、[服务 ERR-068 至 ERR-070](modules/services.md#err-068)、[061 早期复验](STATUS.md#pr-061)保留各自的环境和结果。ERR-080 至 ERR-084、ERR-087 至 ERR-090 属于单独的 #51 预演。

### 2.3 计划 061 的 Windows 11 客户端复验

2026-12-12，在 Windows 11 25H2 x64 `26200.9457` 上以普通用户运行。按 AG-65 阅读[平台规范](../standards/PLATFORM_ISOLATION.md)修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。#50 的基线 `4a449f2` 与预演 `50c90af` 文件树一致，原 CI 早于本地修复。[客户端记录](CLIENT_061.md)列明操作方式和测试边界。以下错误仍由所有者确认关闭。

| 记录 | 复测结果 |
|---|---|
| [ERR-091](ERRORS.md#err-091)、[ERR-092](ERRORS.md#err-092)、[ERR-094](ERRORS.md#err-094)、[ERR-097](ERRORS.md#err-097)、[ERR-100](ERRORS.md#err-100) | 托盘悬停不再恢复窗口，左键和键盘激活可恢复。浅色和深色删除框均清晰，未见终端弹窗。中英文各访问 12 页，三主题在 1280 和 480 像素下均贴合右侧。 |
| [ERR-093](ERRORS.md#err-093)、[ERR-095](ERRORS.md#err-095)、[ERR-098](ERRORS.md#err-098) | 快速设置和自定义加密设置均已操作，目录选择可取消。工作台运行 TypeScript、Python、JavaScript 分别得到 44、42、43。七项监控共存，Net 启停不影响其余六个进程。转入历史后七个进程全部退出。 |
| [ERR-096](ERRORS.md#err-096)、[ERR-099](ERRORS.md#err-099) | 锁定时隐藏历史。暂停、恢复、停止和历史标记经重启解锁后可读。两次安全退出码均为 0，各实例缓存均已清理，修复前的残留单独计量。 |

基线 17 组共通过 148 项定向测试。修复后整合回归通过 90 项，前后有重叠。Core 库通过 103/105，普通账户无权执行两项系统注册表写入，未提权。单独的 034 预演 `a04ff74` 调试版和优化版各通过 8 项，另通过 3 项客户端场景。未独立核对 Spooler 进程号。

---

<a id="section-3"></a>

## 3. 缺失、未实现与受环境限制事项（`OI-*` 与 `E2E-*`）

### 3.1 受本地开发机权限与硬件环境限制的暂缓验证项

| 编号 | 缺失 / 未验证范围 | 受限原因与诚实边界 | 责任计划 | 权威记录 |
|---|---|---|---|---|
| **OI-001** | Windows 10 x64 客户端全套验证 | 本机已实测 Windows 11 26200；本机无 Windows 10 环境 | PR 049 | [OI-001](OPEN_ITEMS.md#oi-001) |
| **OI-002** | ReFS 卷真实运行验证 | 本机为 NTFS；ReFS 上的 `FILE_PERSISTENT_ACLS` 与 128 位对象 ID 未实测 | PR 049 | [OI-002](OPEN_ITEMS.md#oi-002) |
| **OI-003 / OI-004** | 第二台物理机历史合并与第二个本地操作系统账户隔离 | 无第二台物理机；禁止在本机新建本地系统账户 | PR 049 | [OI-003](OPEN_ITEMS.md#oi-003)、[OI-004](OPEN_ITEMS.md#oi-004) |
| **OI-007 / OI-012 / OI-014** | 已签名内核驱动（`strata-*.sys` / HVCI）、仅 Linux `cross-probe`、真实 Windows SCM 服务注册 | 不得修改本机 HVCI/测试签名、不安装未批准系统服务或本机注册表之外驱动 | PR 008 / PR 050 | [OI-007](OPEN_ITEMS.md#oi-007)、[OI-012](OPEN_ITEMS.md#oi-012)、[OI-014](OPEN_ITEMS.md#oi-014) |
| **OI-034 / OI-063** | 提权非环回抓包和特定硬件 SMART 透传 | 061 客户端显示 134 条连接流，主动扫描为零，原始抓包返回 Windows 10013。卷页面按用户配额显示容量，缺失的 SMART 读数留空。早期透传测试曾返回拒绝访问（5）。提权、RAID 与 USB 转接桥仍待验证。 | PR 042 / PR 048 / PR 049 | [OI-034](OPEN_ITEMS.md#oi-034)、[OI-063](OPEN_ITEMS.md#oi-063) |

### 3.2 按功能域汇总的尚未实现 / 部分实现事项

| 功能分类 | 关联条目 | 当前真实完成度 | 后续责任计划 |
|---|---|---|---|
| **资源监控、健康诊断与限额** | [OI-046](OPEN_ITEMS.md#oi-046)、[OI-047](OPEN_ITEMS.md#oi-047)、[OI-048](OPEN_ITEMS.md#oi-048)、[OI-051](OPEN_ITEMS.md#oi-051) | 032 已实现磁盘健康、SMART 解析、三类写入分账与预算控制。[OI-050](OPEN_ITEMS.md#oi-050) 已在 Server 2022 和 Windows 11 关闭。061 已采到 GPU 和热区数据，本机无 CPU 专用温度计数器。统一健康、持续负载预算和界面刷新限额仍待验收。 | PR 030 / 042 / 048 |
| **插件沙箱与语言运行时** | [OI-015](OPEN_ITEMS.md#oi-015)、[OI-019](OPEN_ITEMS.md#oi-019)、[OI-020](OPEN_ITEMS.md#oi-020)、[OI-045](OPEN_ITEMS.md#oi-045)、[OI-062](OPEN_ITEMS.md#oi-062) | 058 已覆盖 Windows 11 普通和受限桌面。061 在普通目录和上级含 `package.json` 的目录各通过 6 项语言测试，越界读取仍被拒。宿主隔离待审。ETW、命令行、Session 0 和长期性能仍待验证。 | PR 015 / 027 / 061 / 048 |
| **后续插件与交互式前端页面** | [OI-005](OPEN_ITEMS.md#oi-005)、[OI-009](OPEN_ITEMS.md#oi-009)、[OI-035](OPEN_ITEMS.md#oi-035)、[OI-036](OPEN_ITEMS.md#oi-036)、[OI-044](OPEN_ITEMS.md#oi-044)、[OI-053](OPEN_ITEMS.md#oi-053)、[OI-056](OPEN_ITEMS.md#oi-056)、[OI-059](OPEN_ITEMS.md#oi-059)、[OI-060](OPEN_ITEMS.md#oi-060)、[OI-063](OPEN_ITEMS.md#oi-063) | 033 的 StrataTrust 已合并。061 在目录 25 个身份中观察到 16 项实现，7 项接入实时开关。Windows 11 已操作工作台、实时过滤计数、卷列表、清理及加密历史。[OI-054](OPEN_ITEMS.md#oi-054) 已凭标签页空闲检查关闭。完整页面、其余适配项、搜索、时间线、市场、MCP、救援及完整 GUI 替换仍待验收。 | PR 061 / 034–047 |
| **构建隔离与发布门禁自动化** | [OI-010](OPEN_ITEMS.md#oi-010)、[OI-011](OPEN_ITEMS.md#oi-011)、[OI-061](OPEN_ITEMS.md#oi-061) | 目标三元组 `cargo tree` 自动断言、交付白名单、PE/ELF 异构导入扫描及排除 `docs/` 自动化门禁归口 PR 050。 | PR 050 |
| **端到端验收场景** | [E2E-01](OPEN_ITEMS.md#e2e-01) 至 [E2E-19](OPEN_ITEMS.md#e2e-19) | 客户端已覆盖部分步骤，19 项场景仍逐项开放。尚需完整界面、持续负载（048）、多个 Windows 版本（049）及发布候选验证（050）。 | PR 061 / 034–050 |

[OI-008](OPEN_ITEMS.md#oi-008) 的轮换中断恢复已在 061 分支记为关闭。[OI-043](OPEN_ITEMS.md#oi-043) 的关闭范围为 Server 2022。[OI-065](OPEN_ITEMS.md#oi-065) 已有 Windows 11 的信任宿主验证，Windows 10 仍待补测。

---

<a id="section-4"></a>

## 4. 所有者后续确认与审批操作提示

1. 对涉及 `PLATFORM_ISOLATION.md` 的 PR，所有者在 GitHub 复核当前完整提交 SHA 后，可用以下评论确认该提交的门禁变更。
   `Approve gate policy at <full head SHA>`
2. 此评论只适用于该提交。对 OI-022 至 OI-027、OI-038 的决策及 OI-001 至 OI-004、OI-063 等环境项的关闭，分别记录所有者的明确决定和实测范围。提供测试环境本身不代表验收通过。按 [AG-60](../AGENTS.md#ag-60) 与 [AG-62](../AGENTS.md#ag-62) 的适用范围，同步中英文[未验收登记](OPEN_ITEMS.md)、[错误登记](ERRORS.md)、[进度](STATUS.md)及本汇总。

12 月 11 日，所有者确认 cf95c28 并将 [#46](https://github.com/zemeng5208/winstrata/pull/46) 合入 7652bdf，批准在 [OI-064 实测](OPEN_ITEMS.md#oi-064) 后推进 033 实现。

12 月 11 日，在已确认提交的指标重开后丢失的复现基础上，所有者明确批准在 #47 内修复共享混合存储提交、恢复并做回归。033 涵盖保障插件和 Core 提交一致性所需的 Core、保险库及备份交互。由所有者确认并合并。[ERR-039](modules/core.md#err-039)。

12 月 12 日，所有者批准 [061 的顺序及内部 Windows AppContainer 启动器和 SCM 入口](STATUS.md#pr-061)，要求简化初始化和已授权插件的操作。经同意，本轮客户端测试临时在原地改名保留原有配置。恢复后原始三份文件的 SHA-256 均一致。仅用测试数据，未安装服务或驱动。新增权限、范围限制、救援与删除确认仍由宿主执行。清理策略和网络元数据持久化仍分别等待 [OI-024](OPEN_ITEMS.md#oi-024) 和 [OI-025](OPEN_ITEMS.md#oi-025) 的决定。

2026-12-29，审阅 PR #107 候选 `fe160186` 结果（[52440161563](https://github.com/zemeng5208/winstrata/actions/runs/52440161563) 与 256 次退出诊断 [52442542138](https://github.com/zemeng5208/winstrata/actions/runs/52442542138)）后，所有者按 AG-24 批准方案 1：将 `apps/desktop/src/host.rs` 中已验证浏览器 `PROCESS_SYNCHRONIZE` 句柄的退出等待上限独立设为严格有界 `10 s`，同时保留 `PROFILE_RETRIES_MS`（`2.275 s`）目录删除重试、`file_identity` 归属核验与 fail-closed 保留目录（绝不强杀）；并为 `official_gui.rs` 窗口测试线程补 RAII `Drop` 守卫（绝不放宽 `10 s` 冷启动挂载断言或任何既有断言）。[该版 4 宿主复验](https://github.com/zemeng5208/winstrata/actions/runs/52447649720)通过。后续创建中退出问题和复验另记 [ERR-246](modules/desktop.md#err-246)，继续跟踪 [ERR-236](modules/desktop.md#err-236) 和 [ERR-237](modules/desktop.md#err-237)。

**[098](STATUS.md#pr-098) · 性能历史周期。** 所有者在 25 插件各运行一小时的 1、5、30 分钟对照后选择 5 分钟，兼顾写入量和突然断电时未提交数据的风险。未加密桌面 Pulse 可另选 1 或 30 分钟。保留既有无损编码和压缩设置。
