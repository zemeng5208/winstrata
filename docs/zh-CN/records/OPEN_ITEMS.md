# 未验收事项登记

[English](../../records/OPEN_ITEMS.md) · [错误](ERRORS.md) · [进度](STATUS.md) · [索引](../INDEX.md)

本登记由 [AG-62](../AGENTS.md#ag-62) 要求。计划 000 至 013 的工程记录、验收计划或架构说明里仍未补齐这些字段的开放事项都列在这里。[STATUS.md](STATUS.md) 不能代替本登记。已确认的缺陷是错误，不写进本文件。[ERR-005](modules/core.md#err-005) 已在计划 052 的合并上复测。

每一行的交接负责人都是仓库所有者 zemeng5208。负责计划的开发者在指定环境执行并记录结果。所有者接受关闭。只写“等待验证”不是关闭条件。

计划 052 已合并，它是进程退出修复。计划 051 写本登记，不关闭这些事项。计划 014 已合并为 `0accacbaa2dac43db3845cc8c08f23b4e831c413`。计划 053 在 014 之后记录 AG-64，不关闭这些事项。

[061 客户端核验](CLIENT_061.md) 于 2026-12-12 使用 Windows 11 x64 26200.9457 非管理员账户。基线 `50c90af` 通过 17 组共 148 项定向测试。061 较早版本与修复 [ERR-098](ERRORS.md#err-098) 后的本地最终版本分列。独立的 034 候选见 [E2E-03](#e2e-03)。最终验收仍由所有者确认。

## 摘要

| ID | 状态 | 负责计划 |
|---|---|---|
| [OI-001](#oi-001) | Windows 11 客户端已实测；Windows 10 本机暂缓 | 049 |
| [OI-002](#oi-002) | 本机暂缓（无 ReFS 卷） | 049 |
| [OI-003](#oi-003) | 本机暂缓（无第二台物理机） | 049 |
| [OI-004](#oi-004) | 本机暂缓（禁止创建第二个本地账户） | 049 |
| [OI-005](#oi-005) | Windows 11 界面复现，Core 已回归 | 042 |
| [OI-006](#oi-006) | 已在分支 `pr/054-windows11-remediation` 关闭（`TShark`/`Editcap` 4.6.10） | 054 |
| [OI-007](#oi-007) | 本机暂缓（不加载签名驱动 / 不修改系统 HVCI） | 008，Linux 交叉构建属于 050 |
| [OI-008](#oi-008) | 061 分支已关闭 | [061](STATUS.md#pr-061) |
| [OI-009](#oi-009) | 已在 Windows 11 Edge WebView2 158.0.4370.45 部分实测 | 016 |
| [OI-010](#oi-010) | Windows 11 doctor 与 build 通过，verify 待验 | 050 |
| [OI-011](#oi-011) | Windows 11 已记录 doctor、init、build，verify 待验 | 050 |
| [OI-012](#oi-012) | 本机暂缓（`cross-probe` 仅 Linux 运行；无 Linux 产物） | 050 |
| [OI-013](#oi-013) | 已在 Windows 11 普通用户下关闭（`pr/054-windows11-remediation`） | 054 |
| [OI-014](#oi-014) | 本机暂缓（禁止修改系统或注册 SCM 服务） | 008 的后续 |
| [OI-015](#oi-015) | 已知限制 | 018、022 |
| [OI-016](#oi-016) | 已关闭 | 021 |
| [OI-017](#oi-017) | 部分已验证（`strata.net` 用户态采集、拓扑、发现、PCAPNG）；驱动 `OI-007` 与界面开放 | 031 |
| [OI-018](#oi-018) | 已关闭 | 021 |
| [OI-019](#oi-019) | Windows 11 普通与受限桌面测试通过，独立服务会话验证仍开放。 | 058, 049 |
| [OI-020](#oi-020) | Windows 11 已做短时测试 | 015、048 |
| [OI-021](#oi-021) | 已在分支 `pr/054-windows11-remediation` 关闭 | 054 |
| [OI-022](#oi-022) | 待决定 | 所有者 |
| [OI-023](#oi-023) | 所有者已拍板关闭（2026-12-01，计划 056） | 056 |
| [OI-024](#oi-024) | 待决定 | 030 |
| [OI-025](#oi-025) | 待决定 | 所有者，在 031 持久化之前 |
| [OI-026](#oi-026) | 待决定 | 048 |
| [OI-027](#oi-027) | 待决定 | 049 |
| [OI-028](#oi-028) | 已记录的约束 | 保持到有依赖批准 |
| [OI-029](#oi-029) | 已知限制 | 014、015 |
| [OI-030](#oi-030) | 已记录的约束 | 保持到有依赖批准 |
| [OI-031](#oi-031) | 已记录的约束 | REQ-14.03 属于 038 和 042 |
| [OI-032](#oi-032) | 证据缺口 | 下一次记录更新 |
| [OI-033](#oi-033) | 所有者于 2026-11-27 UTC 关闭 | 051, 058 |
| [OI-034](#oi-034) | 部分已验证（已验证 `capture_inaccessible` 与头部 TLS 识别；提权非环回实抓仍开放） | 031 |
| [OI-035](#oi-035) | 已知限制 | 016 |
| [OI-036](#oi-036) | 登记与本提交一致；E2E-19 仍开放 | 016，不新增前驱 |
| [OI-037](#oi-037) | 未实现 | 无路线图行 |
| [OI-038](#oi-038) | 待决定 | 所有者 |
| [OI-039](#oi-039) | 已在 Windows Server 2022 关闭（`main` 作业 `141358973597` / PR #43 作业 `141382471227`） | Windows 10/11 归 [OI-001](#oi-001)，计划 049 |
| [OI-042](#oi-042) | 已在 Windows Server 2022 关闭 | 客户端仍是 [OI-001](#oi-001)，计划 049 |
| [OI-043](#oi-043) | 已在 Windows Server 2022 关闭（[ERR-021](modules/strata-services.md#err-021) 已解决，`main` 作业 `141358973597`） | Windows 10/11 归 [OI-001](#oi-001)，计划 049 |
| [OI-044](#oi-044) | WebView2 三种语言已实测，待复核 | 027, 042 |
| [OI-045](#oi-045) | Windows 11 已测宿主边界，待复核 | [061](STATUS.md#pr-061) |
| [OI-046](#oi-046) | Windows 11 已采集 GPU 与热区，待复核 | 024，负载场景属于 048 |
| [OI-047](#oi-047) | 部分落实（032 已交付 `strata.disk` 磁盘健康；服务/驱动/混合/GUI 整合仍开放） | 022、030、042 |
| [OI-048](#oi-048) | 已知限制 | 无路线图行 |
| [OI-049](#oi-049) | `01f26d1` 上的 Server 2022 探测已记录；Windows 10/11 仍属于 [OI-001](#oi-001) | 023 |
| [OI-050](#oi-050) | 已在 Windows Server 2022 及 Windows 11 本机关闭（`main` 作业 `141358973597` / PR #43 作业 `141382471227`） | Windows 10/11 归 [OI-001](#oi-001)，计划 049 |
| [OI-051](#oi-051) | 部分已实现（031 网络预算、032 磁盘预算与冷却已落实；存储与 GUI 刷新仍开放） | 030、016、042 |
| [OI-052](#oi-052) | 头 `bc009ea` 的 Windows Server 2022 已关闭 | 028 |
| [OI-053](#oi-053) | Windows 11 已测实时规则与计数 | 028 |
| [OI-054](#oi-054) | 已在 Windows 11（`10.0.26200` `/tags` 空闲核验）关闭 | 029 |
| [OI-055](#oi-055) | 头 `a4f2edd` 的 Windows Server 2022 已关闭 | 029 |
| [OI-056](#oi-056) | 未实现 | 045 |
| [OI-057](#oi-057) | 已在分支 `pr/054-windows11-remediation` 关闭 | 054 |
| [OI-058](#oi-058) | 头 `2b4a202` 的作业 140822369803 已关闭 | 030 |
| [OI-059](#oi-059) | Windows 11 已测加速阈值下的清理 | 030 |
| [OI-060](#oi-060) | 未实现 | 045 |
| [OI-061](#oi-061) | 已在计划 050 草稿实现（待所有者合入 `main` 关闭） | 050 |
| [OI-062](#oi-062) | Windows 11 普通与受限桌面测试通过，独立服务会话验证仍开放。 | 058, 049 |
| [OI-063](#oi-063) | 已测卷列表，SMART 矩阵待验 | 042、048、049 |
| [OI-064](#oi-064) | 已在合并后的 main 通过 PR #47 验证并关闭 | 058 合并后、033 合并前 |
| [OI-065](#oi-065) | Windows 11 宿主集成已验证，Windows 10 覆盖待验证 | 033、049 |
| [OI-066](#oi-066) | 依赖证据待 Windows 客户端验证 | 034、035、049 |
| [OI-067](#oi-067) | 共享采集试点已测，八类来源待验 | 080、U04、U07、U11 |
| [OI-068](#oi-068) | 093 客户端长时复验 | 093, U07, U11 |
| [E2E-01](#e2e-01) 至 [E2E-16](#e2e-16) | 未完成 | 见各行 |
| [E2E-17](#e2e-17) 至 [E2E-19](#e2e-19) | 未完成 | 无路线图行 |

<a id="pr-067"></a>

## U01–U11 · 增量升级方案待办项

每个[工作包](../roadmap/UPGRADE.md#delivery)单独追踪。U01 部分覆盖，U02–U11 保持开放。链接表格列明相关需求组、前置、验收条件、回退方式和端到端场景。来源为[计划 067](STATUS.md#pr-067)，负责实施的 PR 待排期后分配。交接负责人为仓库所有者。排期后由对应开发者在 Windows 10/11 x64 逐项记录实际流程、失败和回退结果，适用时对比 25 个插件同时运行的数据。各项均须具备证据、回归通过并经所有者验收后单独关闭。既有 OI 和 E2E 记录保持独立。

**U01 · [068](STATUS.md#pr-068) 起。** 首批覆盖桌面进程树和 Windows Server 上全插件运行的三组 60 秒负载。后续 U01 开发者须实测 Windows 10/11 WebView2，逐个触发适用负载，补齐独立服务及对照组、文件归因、日月覆盖率、异常与退出成本，按[测试矩阵](../roadmap/UPGRADE.md#delivery)完成后再关闭 U01。

[079](STATUS.md#pr-079) 的 [ERR-147 与 ERR-148](modules/desktop.md#err-147) 纳入 U01 客户端复验。由该项开发者在各支持的 Windows 客户端分别记录 WebView2 冷启动和再次挂载、首次认证取状态、缩放、托盘恢复与退出。保留两处原 10 秒限制，记录运行库版本和磁盘计时。超时须逐次排查，有实际客户端证据后方可验收。仅完成托管 Server 测试时继续开放。

**U02 · [069](STATUS.md#pr-069)。** 首批覆盖进程树快照与实时计数。后续各 U02 开发者分别验证启动项、服务、既有数据可读性、25 插件同时运行和 Windows 客户端正常或异常退出。进程频繁启停时仍可能频繁保存兼容树，按[验收矩阵](../roadmap/UPGRADE.md#delivery)完成后再关闭 U02。

[070](STATUS.md#pr-070) 覆盖启动项。采集不完整、重启和客户端证据仍纳入 U02 验收。

[071](STATUS.md#pr-071) 覆盖服务。Windows 10/11 矩阵、异常退出与长周期观察仍待验证。

[079](STATUS.md#pr-079) 跟踪 U02 暂停边界和桌面实时状态。[ERR-138 至 141](ERRORS.md#err-138) 归错误台账与 [#86](https://github.com/zemeng5208/winstrata/issues/86)。附证据关闭缺陷后完成[主线复验](STATUS.md#post-079)。需在 Windows 10/11 对照持续采集、独立暂停、重启后清单、异常退出和全量插件后台资源。

**U03 · [072](STATUS.md#pr-072)。** 首批覆盖短时多点批次和已提交数据的恢复。后续 U03 开发者仍须按[验收矩阵](../roadmap/UPGRADE.md#delivery)验证写入会话复用、分页、私有历史保护、故障时的上限、长窗口、迁移与旧日志可读。

[073](STATUS.md#pr-073) 已测单写入者复用、外部修订和错误处理。后续 U03 开发者仍须按同一矩阵验证多写入者的重放代价、私有历史保护、限量查询、长测、掉电和桌面客户端。

[074](STATUS.md#pr-074) 已阻止保险库内新增 Pulse 私有明文历史。后续 U03 开发者仍须验证加密归档、旧文件无损处理、重启后的故障恢复、Windows 客户端、分页与长测后才能关闭本项。

[075](STATUS.md#pr-075) 限制查询临时位置数并去掉一份重复候选索引。当时的检索受前 4,096 条限制。后续 U03 开发者须在大库中验证分页连续性、相同时间、过期快照、保险库与范围变化、内存和桌面完整入口，才能关闭分页项。[交接文档](HANDOVER_075.md)。 低频采样见 [ERR-112](modules/core.md#err-112)。[OI-046](#oi-046) 的 Windows 硬件验证仍按原矩阵执行。主机传感器缺失和长时间暂停、跨日显示由 U03 开发者在指定客户端与 Linux 开发环境中复核，核对退出释放、无过期实测值及历史无重复后报所有者验收。

[076](STATUS.md#pr-076) 在托管机验证共享索引、历史分页、10 万对象与 10,043 条事件的受控输入，以及两端手动检索界面。后续 U03 开发者负责在 Windows 10/11 上复核多写入者、长期内存和原地升级。按 [E2E-09](#e2e-09) 补齐真实应用的数据链。保险库中的 Pulse 加密归档、既有文件保留和掉电恢复按 [E2E-10](#e2e-10) 继续。验收前逐点核对已确认的历史、锁定边界、无新增明文及回退可读性。

[077](STATUS.md#pr-077) 在托管机验证按次开启加密保存、旧私有文件逐字节保留、停写、加密分页和重开。后续 U03 开发者继续负责 [E2E-08](#e2e-08) 与 [E2E-10](#e2e-10)。[短时轮流提交](modules/core.md#err-129)和[两平台 7 个时点的进程强退](https://github.com/zemeng5208/winstrata/actions/runs/49528848404)已验证。仍未覆盖 Windows 10/11 客户端、实体传感器、长期混合写者、持续掉线时退出、断电与未插桩客户端强退、密钥轮换和旧版本原地升级回退。用隔离的客户端副本核对确认点数与内容、无重复、缺口、锁定与撤权、旧文件字节和无明文旁路，按[升级实测要求](../roadmap/UPGRADE.md)补齐长测后再申请验收。

**U07 · [计划 099](STATUS.md#pr-099)（U07-A）与 U07-B（顺延）。** U07 拆分为两项最小可验证增量。**计划 099（U07-A）**（[托盘释放设计](../architecture/FRONTEND.md#tray-release)、[协议契约](../architecture/PROTOCOLS.md#tray-release)）实现托盘隐藏即停绘（`put_IsVisible(0)` + `html[data-window-hidden='true']`）、两阶段隐藏页就绪确认（`tray-hide` / `tray-ready`、`canReleaseHiddenPage()`、`data-tray-hold={!!choice || changed || busy}`、`edited` 保守保留至路由切换）、六档可配置非阻塞 WebView2 释放（`'immediate'`、`60`、`300` 默认、`900`、`1800`、`0` 保留内存，支持隐藏期热更新、`restore_from_tray` 代际递增拦截过期回调、`set-tray-release` 非 Windows `!cfg!(windows)` 门控、沿用 PR 088 `file_identity` 与非重解析点目录清理且后台采集零中断）以及重开先鉴权再恢复白名单静态路由（手动与自动空闲锁库均立即清空纯内存 `uiResume`）。隔离托管试验已在 `52479726900`、`52482887615` 与 `52483128891` 通过，但以下计划 099 验收项仍**待计划 098 合并变基后的合并候选 CI、客户端实测与合并后主干复验**（交接负责人：仓库所有者 `zemeng5208`；验证环境：GitHub 托管 `windows-2022`、`ubuntu-24.04` 及 Windows 10/11 x64 客户端）：（1）在合并候选上完成完整 `WinStrata CI`（`Linux workspace checks`、`Windows workspace checks`、`isolation_gate`、`merge-policy`）及双端 `packages/ui/dist/*` SHA-256 一致性核验；（2）在 Windows 10/11 x64 客户端实测托盘隐藏→延迟/立即释放→后台采集不中断→重开先鉴权恢复与自动空闲锁库清空 `uiResume`；（3）合并后主干 `main` 复验。**U07-B（顺延）** 涵盖按需插件休眠与唤醒首条事件零丢失、每插件有限次指数退避故障隔离与官方安全回退（`recovery/<id>`），以及受全局硬上限约束的每插件 CPU/内存/I/O/队列/恢复策略预算（关联 [OI-047](#oi-047)、[OI-051](#oi-051) 与 [OI-067](#oi-067)），留待计划 099 落地后独立冻结并按[验收矩阵](../roadmap/UPGRADE.md#delivery)实施验收；本阶段不做未经实测的进程合并，亦不触碰 `strata.rescue`、[OI-024](#oi-024) 或 [OI-025](#oi-025)。

**计划 101（U05-C）· [按应用归档档案](../architecture/APPS.md#app-archive)、[共享 DLL 双向关系](../architecture/DEPENDENCY.md#app-archive)与[固定保护预览](../architecture/STORAGE.md#pin-protection)。** 严守 [OI-024](#oi-024)（零 24 小时有损精简、零自动过期删除；`pin_release` 与到期仅更新状态、`deleted_history_records: 0`）与 [OI-025](#oi-025)（未标记连接元数据持久化策略不变、未标记原始包始终 0 字节落盘；Pin 不构成删除或抓包授权且不恢复已丢弃数据）。变基后的双端（Windows Server 2022 + Ubuntu 24.04）合并候选 CI（含 `core/tests/u05_app_archive_pins.rs` 真实多应用共用同一 DLL 与硬链接正反查及全局单次占用核算、`apps/desktop/tests/archive_gui.rs`、`cargo dev check-isolation` 及 `packages/ui/dist/*` SHA-256 逐字节一致）、真实 Windows 10/11 桌面 `/history/apps` 与 `/history` `<PinPreviewDialog />` 三主题×双语×窄宽×1 秒自动锁清空检查以及全 25 插件回归均**待完成**。须待合并候选 CI、真实客户端实测与所有者审核全部落账后方可关闭计划 101。

<a id="oi-001"></a>

## OI-001

- [061](STATUS.md#pr-061) · 所有者仅有 Windows 11。Windows 10 x64 留待独立客户端或虚拟机，Server CI 无法替代客户端验收。

- 关联需求: [REQ-29.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 004 以及 006 至 013。先前记录的 Windows 作业是 Windows Server 2022。计划 054 在 Windows 11 家庭中文版 x64（10.0.26200，内部版本 26200）执行了本机普通用户实测。
- 当前状态: Windows 11 客户端已实测，Windows 10 及提权回归仍开放。
- 未完成原因: 计划 054 已在 Windows 11 家庭中文版 x64（10.0.26200）实测 `pr004-windows.ps1`、`pr004-appcontainer.ps1`、`pr004-mcp.test.mjs`、Edge WebView2 `158.0.4370.45` 官方界面与 `winstrata-desktop` 真实 `run_window`、Python AppContainer（`fixture.pywin`）、外部 `TShark`/`Editcap` 4.6.10，以及 17 个通过的工作区测试目标；其余 6 个测试目标仅因普通用户令牌触发 Win32 Error 5 未通过，Node AppContainer 受 [ERR-028](modules/core.md#err-028) 阻断。2026-11-28 所有者确认本机无 Windows 10 环境，因此 Windows 10 x64 本机暂缓。 061 新增[Windows 11 客户端记录](CLIENT_061.md)，覆盖普通权限场景，Windows 10 缺口保留。早期 Node 故障另见[运行时证据](#oi-062)。
- 负责 PR: 049（如后续取得 Windows 10 外部设备/虚拟机及提权回归环境）
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 10 x64 和 Windows 11 x64 客户端安装，不是 Server 2022
- 验收标准: 当时已有的工作区测试和产品流程在两个客户端版本上运行，并记录版本
- 关闭条件: Windows 11 证据已记入 [STATUS.md](STATUS.md#pr-054-验证)；完全关闭待取得 Windows 10 环境或所有者依证据收窄 [REQ-02.01](../roadmap/REQUIREMENTS.md)。

<a id="oi-002"></a>

## OI-002

- 关联需求: [REQ-11.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 006、012 和 013。[Core 存储](../architecture/CORE-STORAGE.md) 写明尚未在 ReFS 上执行。
- 当前状态: 本机暂缓（主机卷均为 NTFS/FAT32；所有者禁止修改系统/磁盘分区）
- 未完成原因: Windows 11 10.0.26200 与 CI 的文件系统测试均使用 NTFS 与 Linux 宿主文件系统；本机无 ReFS 卷。
- 负责 PR: 049
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 格式化为 ReFS 的 Windows 卷
- 验收标准: 在 ReFS 上执行私有目录检查、迁移和混合存储创建，或者尝试失败并把限制记录下来
- 关闭条件: 该证据进入仓库，或在发布前由所有者排除 ReFS。NTFS 结果不能关闭它。

<a id="oi-003"></a>

## OI-003

- 关联需求: [REQ-14.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 013。计划 013 的验收文本包含跨设备完整性。没有运行第二台物理设备。
- 当前状态: 本机暂缓（仅有一台物理机）
- 未完成原因: Linux 跨位置迁移把源留在同一台宿主上；2026-11-28 所有者确认本机无第二台物理设备。
- 负责 PR: 049。计划 038 仍然是插件和时间范围导出。计划 051 不运行这台设备。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 两台物理机器，使用可迁移保险库
- 验收标准: 密文在第二台机器上恢复或迁移并解密，源目录仍按计划 013 的规则保留
- 关闭条件: 该运行被记录。同一宿主上的迁移不能关闭它。

<a id="oi-004"></a>

## OI-004

- 关联需求: [REQ-14.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 013
- 当前状态: 本机暂缓（所有者禁止在本机创建新用户）
- 未完成原因: 没有运行第二个操作系统账户；2026-11-28 所有者明确禁止在本机新建本地用户或修改系统配置。
- 负责 PR: 049
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 同一宿主上的两个操作系统账户
- 验收标准: 在两个账户之间执行迁移或恢复，并记录用户检查
- 关闭条件: 该运行被记录

<a id="oi-005"></a>

## OI-005

- 关联需求: [REQ-14.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 013。界面锁定显示仍属于计划 042。
- 当前状态: Core 和 Windows 11 客户端已复验，待所有者复核
- 未完成原因: 较早版本两次在实时监控锁定后暂停均返回 HTTP 400，历史缺少暂停标记。[ERR-096](modules/core.md#err-096) 的 Core 回归覆盖加密写入、拒绝读取及重启。[本地最终客户端](CLIENT_061.md) 显示锁定状态，拒绝错误口令，锁定时暂停、停止均成功。解锁后可读 `7 pause`、`8 resume`、`9 stop`。本次实测待所有者确认。
- 负责 PR: 042
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 能够锁定和解锁保险库的 Windows GUI
- 验收标准: 锁定状态可见，锁定后的读取被拒绝，实时提交仍遵循计划 013 的规则
- 关闭条件: 该 GUI 运行被记录。仅有 Core 测试不能关闭它。

<a id="oi-006"></a>

## OI-006

- 关联需求: [REQ-11.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 012。已由计划 054 在本机关闭。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 关闭
- 未完成原因: 本机已满足。计划 054 在项目忽略目录 `.winstrata/toolchain/wireshark/App/Wireshark` 安装便携版 `TShark (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` 与 `Editcap (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)`，并在 `core/src/hybrid/tests.rs` 新增 `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment`，使用 `tshark` 读取真实风险标记 PCAPNG 分段（`"reason":"risk.connection"`），并使用 `editcap -F pcapng` 重写及复读（`0x0A0D0D0A`）。
- 负责 PR: 054
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 11 家庭中文版 x64（10.0.26200）及 Wireshark 4.6.10 命令行工具（`WINSTRATA_REQUIRE_PCAP_TOOLS=1`）
- 验收标准: 该工具读取存储写出的带风险标记的捕获
- 关闭条件: 已由 `pr/054-windows11-remediation` 上的 `TShark` 4.6.10 和 `Editcap` 4.6.10 实测满足。

<a id="oi-007"></a>

## OI-007

- [061](STATUS.md#pr-061) · 061 复核 WDK 链接探针。探针不能提供正式驱动或实际加载和卸载结果。

- [060](STATUS.md#pr-060) · Linux 固定 SDK/WDK 链接探针通过。唯一的 `DriverEntry` 属于链接探针。四个目录项仍拒绝缺失的映像。未取得已签名产品驱动、Secure Boot 或 HVCI 实测。

- 关联需求: [AS-001](STATUS.md) 和计划 008 验收，后者要求 Windows 加载和卸载
- 来源 PR: 计划 003、008、009、010 和 011。没有构建或加载已签名的 INF/CAT 包。没有执行 Secure Boot 和 HVCI。`CatalogHost` 返回 `image_absent`。
- 当前状态: 本机暂缓（未验收；所有者禁止在本机加载驱动或修改系统配置）
- 未完成原因: Linux 链接了计划 003 的探针；Windows 11 普通用户测试台禁止安装测试签名驱动或改动 Secure Boot/HVCI。
- 负责 PR: 未完成的计划 008 验收。计划 050 仍要核验完整的 Linux 交叉构建，它本身不关闭 Windows 加载。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 启用 Secure Boot 和 HVCI 的 Windows，以及已签名的 INF/CAT 包
- 验收标准: 一个代表性驱动完成加载和卸载，证据写明包、Windows 版本和保护状态
- 关闭条件: 该证据被记录。测试宿主返回的 `ready` 不能关闭它。不标成通过。

<a id="oi-008"></a>

## OI-008

- 关联需求: [REQ-14.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 013，轮换中断。见[恢复设计](../architecture/CORE-STORAGE.md)
- 当前状态: 061 分支已关闭
- 复测证据: [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) · `c71a97c` · `rotation_resumes_on_reopen_after_process_exit` 通过。覆盖准备、替换、清理前的中断及损坏暂存。
- 负责 PR: [061](STATUS.md#pr-061)
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 在重写和重新包装之间注入故障，环境为 Linux 和 Windows Server 2022
- 验收标准: 这次崩溃不会让新密文留在旧包装下，并且复测被记录
- 关闭条件: 两个环境上的复测都通过。DPAPI 在 [OI-031](#oi-031) 下仍然不使用。[REQ-14.03](../roadmap/REQUIREMENTS.md) 仍属于计划 038 和 042。

<a id="oi-009"></a>

## OI-009

- 关联需求: [REQ-19.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 2026-11-27 的所有者指定，由计划 051 记录。计划 004 只测量了 Amicro、Glasswork 和 shadcn-admin。指定时读到的上游提交是 `c9eece0fe425ee7dfe97d162d39d1665c3bf9368`。
- 当前状态: 已在 Windows 11 Edge WebView2 158.0.4370.45 部分实测
- 未完成原因: 计划 016 挂载了修订 `c9eece0fe425ee7dfe97d162d39d1665c3bf9368` 的原创 Ink Switch 和 Signal Return。Fluent UI、Astryx 和 Geist 字体文件不是产品文件。计划 054 已在嵌入式 Edge WebView2 `158.0.4370.45`（微软签名 `WebView2Loader.dll` `1.0.2903.40`）离线实测 `packages/ui/vendor/ui-moments/gallery/originals/index.html`（`startupMs: 531`、`blockedExternalRequests: 0`、`beforeChecked: "false"`、`afterChecked: "true"`、`svgCount: 5`、`samples: 30`、`intervalMedianMs: 6.1`、`intervalP95Ms: 54.6`）。所选修订的许可证与版本正式审查关闭仍开放。
- 负责 PR: 016
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 与三个已测量来源同类的离线 WebView2 测量，加上所选修订的许可证和版本审查
- 验收标准: 所选 UI Moments 修订的证据被记录，或者所有者撤回指定
- 关闭条件: 所有者完成所选修订许可证与版本的审查并结合 WebView2 实测结果一并记录。

<a id="oi-010"></a>

## OI-010

- 关联需求: [REQ-28.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 007 至 013。计划 054 在 Windows 11 固定 Node.js 24.22.3、pnpm 11.25.0 与 Rust 1.100.0（已安装 `rustfmt`）下实测。
- 当前状态: Windows 11 doctor 与 build 通过，verify 待验
- 未完成原因: 054 已记录 doctor 与 build。061 在 `50c90af` 上通过 `cargo dev doctor`，Windows 11 工作树通过 `cargo dev build`。离线定向用例只覆盖部分工作区，仍缺完整的 `cargo dev verify` 结果。
- 负责 PR: 050
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 安装 Node.js 24.22.3 和固定 Rust 工具链的 Windows
- 验收标准: 该 Windows 宿主上记录 `cargo dev doctor` 和 `cargo dev verify`
- 关闭条件: 该记录存在。

<a id="oi-011"></a>

## OI-011

- 关联需求: [REQ-28.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 001。Linux 的 doctor、init、build 和 verify 通过。计划 054 已在 Windows 11 运行 `doctor` 与 `build`。
- 当前状态: Windows 11 已记录 doctor、init、build，verify 待验
- 未完成原因: 061 基线的 `cargo dev doctor` 通过。Windows 11 工作树在依赖已就绪时运行 `cargo dev init` 和 `cargo dev build` 成功，使用 Rust 1.100.0、Node 24.22.3 和 pnpm 11.25.0。仍缺完整运行 `cargo dev verify` 的证据。
- 负责 PR: 050
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 装有固定工具链的 Windows x64
- 验收标准: `cargo dev doctor`、`cargo dev init`、`cargo dev build` 和 `cargo dev verify` 在该宿主上通过，或者失败被登记为错误
- 关闭条件: 命令结果被记录

<a id="oi-012"></a>

## OI-012

- 关联需求: 计划 003 验收，链接并检查真实产物
- 来源 PR: 计划 003。Linux 探针完成链接。`cargo dev cross-probe` 仅在 Linux 运行；当前 Windows 本机 `target/` 无 Linux 交叉编译产物。
- 当前状态: 本机暂缓（`cross-probe` 仅在 Linux 运行；当前 Windows 宿主无 Linux 产物）
- 未完成原因: `cargo dev cross-probe` 仅支持在 Linux 运行，当前 Windows 本地仓库无 Linux 驱动产物。签名和加载仍是 [OI-007](#oi-007)。
- 负责 PR: 050 负责 Linux 交叉构建证据。OI-007 仍然是加载。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Linux 交叉编译环境及检查真实已链接 PE 映像的 Windows 宿主
- 验收标准: 映像在 Windows 上被检查，或者所有者记录为何 Linux 检查仍然是唯一证据
- 关闭条件: 该记录存在。它不表示驱动已加载。

<a id="oi-013"></a>

## OI-013

- 关联需求: [AS-002](STATUS.md) 和 [E2E-11](#e2e-11)
- 来源 PR: 计划 008 与计划 016。已由计划 054 在 Windows 11 普通用户下关闭。
- 当前状态: 已在 Windows 11 普通用户下关闭（`pr/054-windows11-remediation`）
- 未完成原因: 已在 Windows 11 家庭中文版 x64（10.0.26200）普通未提权用户（`administratorToken: false`、`/service` 为 `windows_ordinary`）满足。实时 Edge WebView2 `158.0.4370.45` 官方界面会话（`startupMs: 685`、主题切换、中文切换、D 盘引导、`480x700` 排版验证）及 `winstrata-desktop` `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits` 均在未提权下通过。
- 负责 PR: 054
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 普通用户的 Windows 11 10.0.26200 GUI 会话
- 验收标准: GUI 在未提升用户下运行，并记录权限
- 关闭条件: 已由 [STATUS.md](STATUS.md#pr-054-验证) 中的 Windows 11 普通用户证据满足（不豁免完整 E2E-11 仪表盘与动态组件）。

<a id="oi-014"></a>

## OI-014

- [061](STATUS.md#pr-061) · 已接入 SCM 回调。实际注册、运行账户和系统恢复仍待验证。无自动安装。

- [060](STATUS.md#pr-060) · 已复核会话退出与 SCM 缺失映像测试。持久安装服务和重启恢复仍待授权主机验证。

- 关联需求: 计划 008 对服务控制面的验收
- 来源 PR: 计划 008。`winstrata-service` 没有注册到服务控制管理器。
- 当前状态: 本机暂缓（未验收；所有者禁止修改系统或注册 SCM 服务）
- 未完成原因: 计划 008 已验证管道与令牌。注册真实服务需要授权测试机。ERR-021 的 Server 2022 SCM 证据见[服务插件登记](modules/strata-services.md#err-021)。 `50c90af` 通过临时管道访问、受限令牌拒绝、停止、重启及只读 SCM 观测，未注册服务或加载驱动。
- 负责 PR: 未完成的计划 008 验收。所有者安排服务变更。计划 047 不代替本项。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 提权 Windows 服务控制管理器（所有者单机测试台禁止修改）
- 验收标准: `winstrata-service` 通过服务控制管理器创建、启动和停止，或者所有者在计划 008 可以被称作已验收之前指定另一个负责注册的计划
- 关闭条件: 两种记录之一存在

<a id="oi-015"></a>

## OI-015

- 关联需求: [AS-007](STATUS.md) 和 [REQ-06.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 010。采样不会为两次采样之间启动并退出的进程发出事件。退出时间是采样时间。ETW、内核回调、命令行和服务停止记录不属于计划 010。
- 当前状态: 已知限制
- 未完成原因: 计划 018 通过 `strata.process` 呈现计划 010 的采样，包括真实进程、线程、模块、树和归属事件，并在禁用时结束采样线程。服务停止记录现在是计划 022 的 `service.stopped`，并由跟踪测试覆盖。这台 Linux 主机没有观察到服务控制管理器上一次进入停止的真实转换。ETW、内核回调、命令行，以及只存在于两次采样之间的进程仍开放，并且不属于计划 022。 061 的 Windows 11 基线还验证了进程树与退出，未覆盖内核回调或 ETW。
- 负责 PR: 计划 022 记录 `service.stopped`，跟踪测试覆盖这条记录。这台 Linux 主机没有观察到服务控制管理器上一次进入停止的真实转换（[OI-043](#oi-043)）。ETW、命令行、内核回调，以及只存在于两次采样之间的进程仍开放，并且不属于计划 022。它们保持开放，直到所有者确认它们留在计划 018 之外，或后续计划测试它们。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows，使用计划 018 或 022 实际实现的来源
- 验收标准: 被推迟的来源被测试，或者所有者确认它留在那些计划之外
- 关闭条件: 该确认或测试被记录。采样器测试不能关闭它。

<a id="oi-016"></a>

## OI-016

- 关联需求: [AS-006](STATUS.md)
- 来源 PR: 计划 009。`ReadDirectoryChangesW` 和 `RegNotifyChangeKeyValue` 省略 `precision_ns` 和执行进程。没有加载已签名的微过滤驱动或注册表回调。
- 当前状态: 已关闭
- 未完成原因: Windows 实机结果已经记录。证据是用户态的大小和权限元数据。`precision_ns` 和执行进程仍然省略。没有加载已签名的文件微过滤驱动。这不是内核归因。
- 负责 PR: 021。计划 019 的用户态注册表证据已记录，并且不是内核归因。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 文件监视，或以后批准的内核回调
- 验收标准: 计划 021 测试自己的前后归因，或者省略字段继续被记录
- 关闭条件: 已在 `dc9d9e378f9f585929f6acfc18944411f1bbcc75` 满足。Windows Server 2022 通过 `windows_trace_records_metadata_without_content`：观察到真实的创建、大小变化和删除，秘密文件字节没有出现，`precision_ns` 被省略，进程字段被省略。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981512)。计划 019 不关闭本项。不是内核归因。[ERR-019](ERRORS.md#err-019) 是这次结果之前的失败运行。

<a id="oi-017"></a>

## OI-017

- [060](STATUS.md#pr-060) · 已验证载荷长度与通配监听归因。仍缺少典型 Windows 流量与签名网络驱动证据。

- 关联需求: 计划 011 验收和 [E2E-04](#e2e-04)
- 来源 PR: 计划 011。没有运行已签名 `strata-net.sys` 加载、拓扑、发现和 PCAPNG 导出。未标记连接元数据没有落盘。`CatalogHost` 仍然返回 `image_absent`。
- 当前状态: 已在计划 031 部分验证（`strata.net` 用户态拓扑、发现、未标记零落盘与 Wireshark 4.6.10 PCAPNG 导出通过；已签名 `strata-net.sys` 仍属于 [OI-007](#oi-007)）
- 未完成原因: 计划 031 已实现 `strata.net` 进程外用户态观测、真实进程归因、线缆头部协议分类、拓扑（区分 `observed` 与 `inferred` 链路并标出可见性缺口）、默认关闭的有界本地发现、`stats.json` 仅存聚合计数及经 `tshark`/`editcap` 4.6.10 核验的多包 PCAPNG 导出。061 客户端读取了 `/network` 统计，未发起扫描。已签名 `strata-net.sys`（[OI-007](#oi-007)，`CatalogHost` 仍返回 `image_absent`）、其余界面交互（[PR 042](../roadmap/PLAN.md#pr-042)）与提权非环回现场 TLS 抓包（[OI-034](#oi-034)）仍开放。
- 负责 PR: 031（用户态 `strata.net`）；[OI-007](#oi-007)（已签名驱动）；042（GUI `/network`）
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows（具备授权网络捕获环境或处于 [OI-007](#oi-007) 下的已签名驱动）与 Linux 工作区检查
- 验收标准: 如实记录 `strata.net` 场景及真实可见性缺口，除非 [OI-007](#oi-007) 已关闭，否则不声称已签名驱动
- 关闭条件: 记录 [OI-007](#oi-007) 与 [E2E-04](#e2e-04) 完整证据

<a id="oi-018"></a>

## OI-018

- 关联需求: 计划 009 的文件监视行为
- 来源 PR: 计划 009。没有故意撑满 16 KiB 文件缓冲区。
- 当前状态: 已关闭
- 未完成原因: 真实溢出已经记录。生产缓冲区仍是 16 KiB。
- 负责 PR: 021
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows Server 2022，GitHub Actions `windows-2022`
- 验收标准: 测试迫使溢出并记录缺口行为
- 关闭条件: 已满足。在头 `0b46a2edba97a587d774d1b721f714dde840f6a6` 上，`windows_file_watch_overflow_records_a_lost_gap` 通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687)。同一作业随后在跟踪插件里失败，见 [ERR-019](ERRORS.md#err-019)。那次失败不重新打开这次溢出结果。

<a id="oi-019"></a>

## OI-019

- 关联需求: 计划 004 的隔离证据和 [REQ-21.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 004 与 015；已在计划 054 于 Windows 11 更新。
- 当前状态: Windows 11 普通与受限桌面测试通过，独立服务会话验证仍开放。
- 未完成原因: 计划 054 记录原始故障。058 已实测 Python、JavaScript、TypeScript 的真实 AppContainer。Windows 11 Session 0 仍需专用环境实测。见 [ERR-028](modules/core.md#err-028) 及[复验](STATUS.md#phase-2-review)。
- 负责 PR: 058 负责运行时修复，049 负责客户端与服务会话矩阵。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows AppContainer（交互桌面 `WinSta0\Default` 与受限/Session 0 桌面）
- 验收标准: 在 Python、JavaScript 与 TypeScript 中验证每个点名缺口，或附证据标定明确边界
- 关闭条件: [ERR-028](modules/core.md#err-028) / [OI-062](#oi-062) 解决或由所有者确认边界。

<a id="oi-020"></a>

## OI-020

- 关联需求: [E2E-08](#e2e-08) 和 [E2E-15](#e2e-15)
- 来源 PR: 计划 007。该计划没有运行 Windows 10/11 客户端行为、GUI 延迟、持续压力、动态预算、带认证的 IPC、ReFS 和加密迁移。加密迁移后来由计划 013 在 Linux 和 Windows Server 2022 审查头 `36b5cd6` 上执行。
- 当前状态: Windows 11 已做短时测试
- 未完成原因: 继 026 的 Linux 短测后，`50c90af` 在 Windows 11 验证了管道身份检查、受限令牌拒绝、重启、队列压力、暂停和恢复。061 工作树还做了短时进程和界面观察。持续负载、压力下界面延迟、ReFS 和 Windows 10 客户端仍待验证。
- 负责 PR: 015 负责带认证的 IPC，048 负责持续压力和 GUI 延迟。计划 026 不关闭本行。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 每个负责计划所指定的环境
- 验收标准: 点名的测量或 IPC 检查被记录
- 关闭条件: 这些记录存在。20,000 条事件的 Linux release 样本不能关闭它们。

<a id="oi-021"></a>

## OI-021

- 关联需求: [REQ-28.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 006。已在计划 054 的 `pr/054-windows11-remediation` 分支关闭。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 关闭
- 未完成原因: 本机已满足。计划 054 已为 `1.100.0-x86_64-pc-windows-msvc` 安装 `rustfmt` 组件，对 `toolchains/dev` 执行格式化，并验证 `cargo fmt --check -p winstrata-dev` 退出码为 0。
- 负责 PR: 054
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 固定 Rust 1.100.0 工具链（含 `rustfmt`）
- 验收标准: `cargo fmt --check -p winstrata-dev` 返回 0
- 关闭条件: 已由 `pr/054-windows11-remediation` 上的 `cargo fmt -p winstrata-dev` 与 `cargo fmt --check -p winstrata-dev` 满足。

<a id="oi-022"></a>

## OI-022

- 关联需求: [未决事项](../roadmap/PLAN.md#section-19) 中的仓库名称一行
- 来源 PR: 计划 000
- 当前状态: 待决定
- 未完成原因: 另一家软件业务使用 winstrata.com。正式商标核验仍待完成。
- 负责 PR: 所有者，不在功能计划内
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 所有者选择的商标检索
- 验收标准: 正式结果被记录
- 关闭条件: 该结果进入仓库

<a id="oi-023"></a>

## OI-023

- 关联需求: [AS-003](STATUS.md) 和 [REQ-19.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 未决事项列表，已由所有者于 2026-12-01 针对计划 056 作出明确 P0 决策并关闭。
- 当前状态: 所有者已决定关闭（默认初始主题 **白色圆角亚克力** + 已锁定 `shadcn-admin` 全套 UI 原语及 `recharts`）
- 未完成原因: 计划 016 曾暂未确认默认初始主题及全套原语复用范围。2026-12-01 所有者正式确认：未保存用户选择时默认呈现**白色圆角亚克力**（`white-acrylic`），默认自动跟随系统区域语言并在顶栏/引导提供中文切换与持久化，完整复用已锁定 `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI 原语及 `recharts`（零新增未批准源）。
- 负责 PR: 056
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: `apps/desktop` 与 Windows 11 WebView2（`winstrata-desktop` 与 DOM/CSP 检查）
- 验收标准: `theme === null` 时按白色圆角亚克力渲染，主动切换三套主题后立即写入 `gui.json` 持久化
- 关闭条件: 已由 2026-12-01 所有者确认并在计划 056（`pr/056-official-gui-refactor`）落实。

<a id="oi-024"></a>

## OI-024

- 关联需求: [AS-003](STATUS.md) 和 [未决事项](../roadmap/PLAN.md#section-19) 中的容量一行
- 来源 PR: 计划 000 和 012。保留天数可以存储。清理属于计划 030。计划 101（U05-C [固定保护](../architecture/STORAGE.md#pin-protection)）不执行任何 24 小时有损精简或自动过期删除（`pin_release` 与到期均保持 `deleted_history_records: 0`），且不改动 `core/src/storage_policy.rs`。
- 当前状态: 待决定
- 未完成原因: 单位、已保存日志的记账、默认清理选择和过期授权尚未确认
- 负责 PR: 030
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 计划 030 的清理流程
- 验收标准: 清理删除数据之前确认这些语义
- 关闭条件: 该决定和计划 030 的测试被记录

<a id="oi-025"></a>

## OI-025

- 关联需求: [AS-003](STATUS.md) 和 [REQ-10.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 011 与计划 031 均不持久化未标记连接元数据。未标记的原始报文仍只在内存中。计划 101（U05-C [固定保护](../architecture/STORAGE.md#pin-protection)）严守此边界：Pin 不授予抓包授权，也不恢复已丢弃或 `live_only` 数据。
- 当前状态: 待决定
- 未完成原因: 是否持久化轻量未标记连接元数据尚未决定。计划 031 在 `stats.json` 中仅保存聚合计数与策略配置，未标记的 IP、域名、进程、拓扑与发现记录零落盘。
- 负责 PR: 所有者在任何后续 PR 持久化此类数据之前决定
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 决定存在之前不是运行时持久化路径
- 验收标准: 决定写入路线图
- 关闭条件: 该决定被记录。计划 011 与计划 031 将未标记元数据留在内存，并不代替长期策略选择。

<a id="oi-026"></a>

## OI-026

- 关联需求: [AS-003](STATUS.md) 和 [REQ-27.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 验收计划给出建议步骤。所有者尚未确认。
- 当前状态: 待决定
- 未完成原因: 代表性工作负载、平均值和峰值、记账，以及具体硬件仍开放
- 负责 PR: 048
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 所有者确认方法时点名的硬件
- 验收标准: 在宣布结果之前确认测量定义
- 关闭条件: 该确认被记录

<a id="oi-027"></a>

## OI-027

- 关联需求: [未决事项](../roadmap/PLAN.md#section-19) 中的 Windows 一行
- 来源 PR: 计划 000。范围是 Windows 10/11 x64。最低构建号尚未确认。
- 当前状态: 待决定
- 未完成原因: Windows 11 26200.9457 提供一台普通客户端的样本。仍缺 Windows 10 结果，最低支持版本尚不能确定。见 [OI-001](#oi-001)。
- 负责 PR: 049
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: OI-001 中的客户端版本
- 验收标准: 根据那些运行或所有者决定记录最低支持构建
- 关闭条件: 该记录存在

<a id="oi-028"></a>

## OI-028

- 关联需求: [AS-004](STATUS.md)
- 来源 PR: 计划 007。工作线程池使用 Rust 标准库，因为没有批准异步运行时 crate。
- 当前状态: 已记录的约束
- 未完成原因: 这是持续约束，不是“异步运行时已经测试”的未核验声称
- 负责 PR: 只有在提议替换运行时时，才属于未来的依赖计划
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 实现仍是标准库时不适用
- 验收标准: 在单独的依赖批准之前，该约束继续有效
- 关闭条件: 已批准的依赖替换它，或者它继续作为当前设计被记录。它不是缺陷。

<a id="oi-029"></a>

## OI-029

- 关联需求: [AS-005](STATUS.md)
- 来源 PR: 计划 008。服务认证的是操作系统用户，不是进程角色。以服务所有者身份运行的进程可以发送角色 `core`。
- 当前状态: 已知限制
- 未完成原因: 插件能力分离尚未实现
- 负责 PR: 014 和 015
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 管道或 Linux 对端，使用同一操作系统用户的两个进程
- 验收标准: 同一用户的进程不能获得另一角色的订阅权，或者所有者为该版本接受这一限制
- 关闭条件: 测试或接受被记录

<a id="oi-030"></a>

## OI-030

- 关联需求: [AS-008](STATUS.md)
- 来源 PR: 计划 012。没有增加 SQLite crate。替换分段格式需要单独的依赖决定。
- 当前状态: 已记录的约束
- 未完成原因: 这是已批准的存储形态，不是缺少 SQLite 测试
- 负责 PR: 只有在提议 SQLite 时，才属于未来的依赖计划
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 存储仍是分段时不适用
- 验收标准: 在依赖批准之前该约束继续有效
- 关闭条件: 该批准出现，或者该约束继续作为当前设计。它不是缺陷。

<a id="oi-031"></a>

## OI-031

- 关联需求: [AS-009](STATUS.md) 和 [REQ-14.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 013。可迁移保险库不使用 DPAPI，因为那份密文绑在一个 Windows 配置文件上，无法在另一台机器上恢复。
- 当前状态: 已记录的约束
- 未完成原因: 没有使用 DPAPI，也不把它声称成已验收的保护方法
- 负责 PR: 038 和 042 仍然负责 REQ-14.03。DPAPI 设计会是新的依赖和产品决定。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 不是一次 DPAPI 运行
- 验收标准: 除非所有者批准另一条不可迁移的路径，可迁移保险库保持不使用 DPAPI
- 关闭条件: 约束继续存在，或者新的已批准设计替换它。REQ-14.03 没有被验收。

<a id="oi-032"></a>

## OI-032

- 关联需求: 计划 009 和计划 010 合并提交的证据
- 来源 PR: 合并 `8fe3014846605a726249f64d58eaca9362eaacd4` 和合并 `145617f466fbb446085ec237a0593da50422e5d7`。写那些记录时，提交状态接口没有返回上下文。工作流运行本身成功。[计划 009 主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46012223713)。[计划 010 主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46014395187)。
- 当前状态: 证据缺口
- 未完成原因: 2026-12-12 在基线检查前后分别复查两个合并 SHA，提交状态接口均返回 `[]`。两次工作流成功，均未找回已发布的状态说明。仍需后续取得状态说明或由所有者明确接受现有证据。
- 负责 PR: 下一次记录更新
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 这两个 SHA 的 GitHub 提交状态 API
- 验收标准: 后来的读取记录该说明，或者所有者接受工作流成功而没有保存的说明
- 关闭条件: 两种结果之一被写下来。这不是产品缺陷。

<a id="oi-033"></a>

## OI-033

- 关联需求: [AG-12](../standards/GIT_AND_PR.md#ag-12)。关闭另一个 PR 需要所有者批准。
- 来源 PR: [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11) (`4017bc7aa8219ea317aa27fb2b65c0d2cd8ef9a3`)
- 当前状态: 所有者于 2026-11-27 UTC 关闭
- 未完成原因: 所有者 `zemeng5208` 于 `2026-11-27T17:26:51Z` 关闭 [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11)。计划 058 通过 GitHub API 核对关闭人和时间。
- 负责 PR: 051 承接原文档，058 补记核销。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: GitHub
- 验收标准: 文档进入 main 后由所有者关闭 PR #11，或者所有者说明保留开放的理由
- 关闭条件: 已满足。051 合并后所有者关闭了已被取代的 PR。

<a id="oi-034"></a>

## OI-034

- 关联需求: 计划 011 和计划 031 的捕获证据
- 来源 PR: 计划 011（无特权 `AF_PACKET` 返回 `EPERM`）与计划 031（`strata.net` 用户态抓包与头部识别）。
- 当前状态: 已知限制（已在 Windows 11 普通用户下核验 `capture_inaccessible` / `driver_image_absent` 缺口与受控 TLS 报文头分类；授权提权环境下的非环回现场捕获仍开放）
- 未完成原因: Linux 无特权运行与 Windows 11 普通用户对真实非环回网卡均无原始套接字 / WFP 驱动捕获权限，因此实时原始套接字诚实报告 `capture_inaccessible`，协议分类与选择性 TLS 落盘通过受控报文帧和现场环回 TCP 交互核验。Windows 11 最终客户端显示[流量统计](#e2e-04)时报告 `capture_inaccessible`，系统错误码为 `10013`。
- 负责 PR: 031（如实记录普通用户可见性缺口）；提权/驱动现场捕获核验仍待 [OI-007](#oi-007) 或授权提权实验室运行记录
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 被授权的捕获环境，并标明是 CI 还是已批准的实验室
- 验收标准: 记录写明实际使用的权限，以及是否在现场或受控帧上分类了 TLS 头
- 关闭条件: 授权提权/驱动现场捕获证据被记录，且不把无特权或本机 root 运行引成 CI

<a id="oi-035"></a>

## OI-035

- 关联需求: [平台报告](../architecture/PLATFORM_FEASIBILITY.md) 中计划 004 的工具链说明
- 来源 PR: 计划 004。已知 Vite 公告 [GHSA-587h-7wmj-h5pm](https://github.com/advisories/GHSA-587h-7wmj-h5pm) 影响上游锁定的开发工具。
- 当前状态: 已知限制
- 未完成原因: 计划 016 不采用 Vite。官方外壳用计划 004 的完整性校验 esbuild 解包，从已批准来源自己的锁文件构建。生产工具链仍未选定，因此没有针对某一套生产工具链重新审查该公告。
- 负责 PR: 016，在选定生产工具链之前
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 该公告和所选工具链的锁文件
- 验收标准: 采用该工具链之前记录一次新的审查
- 关闭条件: 该审查被记录。试验依赖授权不能关闭它。

<a id="e2e-01"></a>

## E2E-01

- [059](STATUS.md#pr-059) · Linux 通过加密引导、独立范围、重启和基线检查。需在 Windows 客户端复测所有存储选择。

- 关联需求: [E2E-01](../roadmap/ACCEPTANCE.md#e2e-01)
- 来源 PR: 验收计划。没有记录端到端运行。
- 当前状态: 未完成
- 未完成原因: 061 较早版本从空配置完成快速设置，验证目录选择的取消和实际选择，启动实时监控并显示性能读数。本地最终版本另行验证了[锁定写入](#oi-005)。八步流程、加密、存储备选路径和重建基线仍需在同一完整流程中复验。
- 负责 PR: 017
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 选择数据位置后的真实 Windows 启动
- 验收标准: 验收计划中的场景文本
- 关闭条件: 真实运行记录预期证据。不标成通过。

<a id="e2e-02"></a>

## E2E-02

- [060](STATUS.md#pr-060) · 宿主清理与进程采样回归只覆盖本场景的一部分。

- 关联需求: [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02)
- 来源 PR: 计划 009 和 010 记录 E2E-02 未运行
- 当前状态: 未完成
- 未完成原因: 计划 020 监视用户和系统环境以及 PATH。计划 021 增加了文件插件和精确路径的历史投影。这个场景仍需要 GUI 查询、选定磁盘和其他用户。该运行没有做。不标成通过。 061 基线验证真实文件创建、变更、改名、删除、丢失及进程退出，未改动注册表或环境设置。
- 负责 PR: 021
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 带选定磁盘和测试键的 Windows
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-03"></a>

## E2E-03

- 关联需求: [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03)
- 来源 PR: 计划 010
- 当前状态: 未完成
- 未完成原因: 061 基线已测真实进程树、退出和文件变动。独立候选 [#51 / 034 的 OI-066](https://github.com/zemeng5208/winstrata/blob/a04ff7402b6d0e31aa0883e853b93b37f2a41dbc/docs/zh-CN/records/OPEN_ITEMS.md#oi-066) 在 `a04ff74` 上两种构建各通过 8 项，另通过 3 项 Windows 11 补测。两个系统工具的进程数依次为 0、2、1、0，共用的 4 个模块得到保留。只读 SCM 对上两项配置，未核实 Spooler 即时 PID。96 次计时查询分三轮，各轮句柄数均回到 85。以上为独立候选结果，061 不交付 034。安装、归属、删除安全及 Windows 10 仍待验收。
- 负责 PR: 035
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 可以安装和移除合法软件的 Windows
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-04"></a>

## E2E-04

- [060](STATUS.md#pr-060) · 回环和解析测试覆盖方向与载荷边界。完整 Windows GUI 流程仍待验收。

- 关联需求: [E2E-04](../roadmap/ACCEPTANCE.md#e2e-04)
- 来源 PR: 计划 011、计划 029 与计划 031
- 当前状态: 部分验证（`winstrata-strata-net` 已核验观测、拓扑、默认关闭发现、零未标记落盘、风险抓包提交与 Wireshark 4.6.10 PCAPNG 导出。另已验证 Windows 11 界面统计，其余界面交互与完整端到端运行仍开放）
- 未完成原因: 计划 031 已验证真实环回连接进程归因、范围过滤、拓扑图（区分 `observed` 与 `inferred` 链路并标出缺口）、授权发现保护边界、未标记数据零落盘、存储集成与外部 `tshark`/`editcap` 4.6.10 多包 `.pcapng` 导出。061 较早版本启用 StrataNet 时出现 [ERR-098](ERRORS.md#err-098)。[本地最终版本](CLIENT_061.md) 的 `/network` 显示 `flows=134`、`scans=0`。原始抓包返回 `capture_inaccessible` 和错误码 `10013`。[其他界面交互](../roadmap/PLAN.md#pr-042)、[提权抓包](#oi-034)、[驱动覆盖](#oi-007) 和完整流程仍待验证。
- 负责 PR: 031（Core 与 `strata.net` 引擎），042（界面呈现）
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 已授权的 Windows 网络并运行官方桌面 GUI
- 验收标准: 场景文本
- 关闭条件: 该完整端到端运行被记录

<a id="e2e-05"></a>

## E2E-05

- 关联需求: [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05)
- 来源 PR: 计划 012
- 当前状态: 未完成
- 未完成原因: 061 界面加速测试覆盖阈值调整、拒绝和显式确认删除一份测试日志。见 [OI-059](#oi-059)。默认规模阈值、重启和索引一致性仍需一次完整联测。
- 负责 PR: 030
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 有足够采集数据越过阈值的 Windows；必要时先用更低阈值
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-06"></a>

## E2E-06

- 关联需求: [E2E-06](../roadmap/ACCEPTANCE.md#e2e-06)
- 来源 PR: 验收计划。插件尚未实现。
- 当前状态: 未完成
- 未完成原因: 基线生命周期测试覆盖更新、回退、撤权与清理。[ERR-098](ERRORS.md#err-098) 确认 Windows 错误 32 源于原子替换时的短暂共享冲突。修复后 4 轮各 30 次 StrataNet 实例热切换均通过。最终界面关闭再开启 StrataNet，运行数从 7 变为 6 再回到 7，另 6 个 PID 不变。市场安装和完整的替换与回退流程仍属 043。 [ERR-131](modules/core.md#err-131) 记录 077 合并后的 Windows 回归。将真实指标写入与停用 Net 重叠，核对保存结果和其他五个实例，并在 Windows 客户端复验。 078 的实际候选和主线专项通过。079 需实测三项独立暂停与恢复、权限丢失、错误提示与全局释放，保留 Windows 10/11 客户端复验。
- 负责 PR: 043
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 带真实插件的 Windows
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-07"></a>

## E2E-07

- 关联需求: [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07)
- 来源 PR: 验收计划
- 当前状态: 未完成
- 未完成原因: Windows 11 已有三语言脚本与实时过滤规则的正式页面证据，见 [OI-044](#oi-044)、[OI-045](#oi-045) 与 [OI-053](#oi-053)。单独的回退用例未覆盖脚本、过滤与计划 038 手动快照比较的完整联动。
- 负责 PR: 工作台属于 027。快照仍属于 038。过滤回退仍属于 028。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 上的脚本工作台
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-08"></a>

## E2E-08

- [059](STATUS.md#pr-059) · 本轮仅覆盖桌面宿主的启动样本。仍需在代表性硬件上测量 Windows 全进程树和传感器。

- 关联需求: [E2E-08](../roadmap/ACCEPTANCE.md#e2e-08)
- 来源 PR: 计划 007
- 当前状态: 未完成
- 未完成原因: 061 客户端显示了 GPU、内存、健康与预算读数。独立压力和暂停用例均为短测。授权持续负载、SSD 计数、不可用设备及全流程资源限额仍待验证。见 [OI-046](#oi-046)、[OI-051](#oi-051) 与 [OI-063](#oi-063)。
- 负责 PR: 048
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 被授权负载下的 Windows
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-09"></a>

## E2E-09

- 关联需求: [E2E-09](../roadmap/ACCEPTANCE.md#e2e-09)
- 来源 PR: 计划 012
- 当前状态: 未完成
- 未完成原因: 076 已用受控数据验证桌面检索。仍需在真实客户端跨来源核对应用、时间线、关系、导出和无副作用回放；计划 101（U05-C [按应用归档档案](../architecture/APPS.md#app-archive)、[共享 DLL 双向关系](../architecture/DEPENDENCY.md#app-archive)与 [`/history/apps`](../architecture/FRONTEND.md#app-archive)）的变基后合并候选 CI、真实多应用共用 DLL 验证与真实 Windows 客户端验收仍待完成。
- 负责 PR: 041、076 及 U11 客户端验收
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 带跨来源真实应用的 Windows
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-10"></a>

## E2E-10

- [059](STATUS.md#pr-059) · Linux 的锁定、恢复和日志保全已验证。继续 Windows 监测、备份及轮换矩阵。

- 关联需求: [E2E-10](../roadmap/ACCEPTANCE.md#e2e-10)
- 来源 PR: 计划 012 和 013
- 当前状态: 未完成
- 未完成原因: Windows 11 基线验证备份、同机迁移和拒绝无效恢复目标。061 最终客户端在锁定时写入暂停和停止标记，解锁后可读取，见 [OI-005](#oi-005)。跨设备、跨账户、隔离与导入场景仍待验证，见 [OI-003](#oi-003) 和 [OI-004](#oi-004)。061 密钥轮换结果保留在 [OI-008](#oi-008)。
- 负责 PR: 042
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 监视期间锁定保险库的 Windows
- 验收标准: 场景文本，以及它所依赖的四项开放事项已关闭，或被所有者明确排除
- 关闭条件: 该运行被记录。Core 测试不能关闭它。

<a id="e2e-11"></a>

## E2E-11

- [059](STATUS.md#pr-059) · Chromium 156 的两种语言和 12 个路由已通过。需在原生 WebView2 复测弹窗、启动面板和托盘。

- 关联需求: [E2E-11](../roadmap/ACCEPTANCE.md#e2e-11)
- 来源 PR: 计划 004 测量了三个组件。UI Moments 是 [OI-009](#oi-009)。
- 当前状态: 未完成
- 未完成原因: Windows 11 较早版本实测中英文 12 个页面、三套主题、窄窗、窗口边缘、托盘恢复及实时控制。修复 [ERR-098](ERRORS.md#err-098) 后，本地最终版本切换至历史，写入 `11 history`，七个实例全部退出。[ERR-099](ERRORS.md#err-099) 的最终实测见[客户端记录](CLIENT_061.md)。完整的操作连续性、布局持久性与性能仍需验证。 [088](STATUS.md#pr-088) 复测独立临时目录、托盘恢复和退出，见 [ERR-174](modules/desktop.md#err-174)。[计划 099](STATUS.md#pr-099)（U07-A）真实 Windows WebView2 托盘隐藏停绘、六档延迟/立即释放 WebView2、自动空闲锁库清空 `uiResume`、重开先鉴权恢复及双端 `dist` 哈希一致性待合并候选 CI、客户端实测与合并后主干复验。普通账户客户端全流程仍开放。
- 负责 PR: 016, 042
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 真实的 Windows WebView2
- 验收标准: 场景文本，包括三个主题
- 关闭条件: 该运行被记录

<a id="e2e-12"></a>

## E2E-12

- 关联需求: [E2E-12](../roadmap/ACCEPTANCE.md#e2e-12)
- 来源 PR: 验收计划
- 当前状态: 未完成
- 未完成原因: 本机 MCP 产品流程属于后续计划
- 负责 PR: 045
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 同一台机器上的真实本机代理
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-13"></a>

## E2E-13

- 关联需求: [E2E-13](../roadmap/ACCEPTANCE.md#e2e-13)
- 来源 PR: 验收计划
- 当前状态: 未完成
- 未完成原因: 救援属于计划 047，尚未开始
- 负责 PR: 047
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 带无害目标的隔离 Windows 宿主
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-14"></a>

## E2E-14

- [060](STATUS.md#pr-060) · 目录拒绝和会话清理测试无法证明实际驱动或服务可部署。

- 关联需求: [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- 来源 PR: 计划 008、[037](STATUS.md#pr-037)、[087](STATUS.md#pr-087)
- 当前状态: 未完成。087 已在两端核对只读界面、范围、真实属性变化、不可读设置和退出恢复。
- 未完成原因: Windows 11 基线已测临时命名管道、重启以及只读 SCM 与驱动清单。真实服务安装、签名驱动、更新、安全与证书核验仍待完成。
- 负责 PR: 036、037、087，U11 归总 Windows 10/11 验收。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 被授权的 Windows 宿主
- 验收标准: 场景文本
- 关闭条件: 该运行被记录，包括授权客户端的实际证书变化、权限差异、来源缺口和不修改系统的前后核对。

<a id="e2e-15"></a>

## E2E-15

- [060](STATUS.md#pr-060) · 重复用户态采样已测描述符生命周期。长期运行、异常中止及真实驱动资源仍未核验。

- [059](STATUS.md#pr-059) · 已测 Linux 重复启动和不变轮询。完整 Windows 负载及耐久验收待做。

- 关联需求: [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15)
- 来源 PR: 计划 007 和 008
- 当前状态: 未完成
- 未完成原因: Windows 11 基线短时队列压力、恢复与进程中断用例通过，仍未覆盖持续、突发、磁盘满和异常退出联动的完整流程。
- 负责 PR: 048
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 可以被驱动到这些条件的已授权 Windows 宿主
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-16"></a>

## E2E-16

- [059](STATUS.md#pr-059) · 本轮宿主及跨目标验证仅覆盖开发阶段。仍需核对最终包、客户端运行和合并后 CI。

- 关联需求: [E2E-16](../roadmap/ACCEPTANCE.md#e2e-16)
- 来源 PR: 验收计划。计划 000 核对的是当时的 61 项规范和 51 个计划。那次历史核对不是本场景。
- 当前状态: 未完成
- 未完成原因: 最终发布核对尚未运行。main `a2471d5fc13f0a307ee39d2629c454aea4537809` 的 Windows 工作区检查失败。计划 052 后来在 `004974215e239f96160b47d3eef40a84c316e802` 上通过。见 [ERR-005](modules/core.md#err-005)。
- 负责 PR: 050
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 精确的合并候选和实际 main
- 验收标准: 场景文本，包括 AG-64 与 AG-65 生效后的 65 项规范
- 关闭条件: 该运行记录在必需检查为绿色的 main 提交上

<a id="oi-036"></a>

## OI-036

- 关联需求: [REQ-19.01](../roadmap/REQUIREMENTS.md) 和 [REQ-19.15](../roadmap/REQUIREMENTS.md)
- 来源 PR: 未合并的 GitHub PR #21，`pr/016-desktop-gui`，头 `64bd627c362ad025869905441bee7802dda19ac1`。main `0accacb` 没有 GUI 文件。
- 当前状态: 登记与本提交一致；E2E-19 仍开放
- 未完成原因: 本提交的来源登记与入库文件一致，包括 UI Moments 原创控件。已关闭的 PR #21 中的 `packages/ui/static/shell.js` 和 `packages/ui/static/themes.css` 不在本提交中。WebView2 测量仍是 [OI-009](#oi-009)。E2E-19 没有实现计划编号，也不是计划 016 的验收。
- 负责 PR: 计划 016 的现有行。计划 053 不写入该直接依赖格，也不修改那个分支。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 合并官方 GUI 文件的计划 016 变更，与上游修订对照
- 验收标准: 该提交中的文件满足 [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19)。手写布局和绘制要么改为已批准来源，要么记成所有者批准的缺口。
- 关闭条件: 来源登记行与同一提交中的文件相符。本次规范变更不关闭它。

<a id="oi-037"></a>

## OI-037

- 关联需求: [REQ-19.06](../roadmap/REQUIREMENTS.md) 至 [REQ-19.14](../roadmap/REQUIREMENTS.md)
- 来源 PR: 2026-11-28 的所有者决定，记为提案 [AG-64](../AGENTS.md#ag-64)
- 当前状态: 未实现
- 未完成原因: 016/056/057 已实现官方界面。前端 SDK、整套替换、独立监视和可信宿主授权仍需实现并完成 E2E-17/18。
- 负责 PR: 无路线图行。所有者指定后续。它不是计划 015 或计划 016。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 真实 Windows，官方 GUI 仍安装，并有一个第三方 GUI 插件
- 验收标准: [E2E-17](../roadmap/ACCEPTANCE.md#e2e-17) 和 [E2E-18](../roadmap/ACCEPTANCE.md#e2e-18)
- 关闭条件: 所有者批准技术路线并指定路线图行之后，这些运行被记录。静态页面不关闭它。

<a id="oi-038"></a>

## OI-038

- 关联需求: [REQ-19.16](../roadmap/REQUIREMENTS.md)
- 来源 PR: 2026-11-28 的所有者决定
- 当前状态: 待决定
- 未完成原因: 所有者要求技术路线以后再调研和验证。本次变更不选定 Tauri、React、Vite 或任何其他技术栈。
- 负责 PR: 没有实现计划编号。计划 053 是紧接 014 之后的规范行。若所有者以后增加实现计划，本次变更不另编号。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 方案自身的实测证据，在实现之前记录
- 验收标准: [方案一节](../roadmap/ACCEPTANCE.md#gui-proposal)
- 关闭条件: 所有者批准经过验证的方案，或记录撤回该能力。点名一个候选不关闭它。

<a id="oi-039"></a>

## OI-039

- 关联需求: [REQ-06.03](../roadmap/REQUIREMENTS.md) 和 [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02)
- 来源 PR: 计划 020
- 当前状态: 已在 Windows Server 2022 关闭（客户端 Windows 10/11 仍属 [OI-001](#oi-001)，[E2E-02](../roadmap/ACCEPTANCE.md#e2e-02) 仍开放）
- 未完成原因: Windows Server 2022 CI 已在管理员令牌下通过 `plugins::env::tests::environment_is_in_process_and_linux_does_not_publish`：包括合并后主分支 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（[运行 46266963465 / 作业 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)）以及 PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75`（[运行 46274462593 / 作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)）。本机普通未提权用户写 HKLM 触发 Win32 Error 5 归口 [OI-001](#oi-001)。
- 负责 PR: 049 负责 Windows 10/11 客户端验收。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: GitHub Actions `windows-2022` `cargo test --locked --workspace`（作业 `141358973597` 与 `141382471227`）。
- 验收标准: `environment_is_in_process_and_linux_does_not_publish` 在 Windows 上通过并恢复 PATH 字节。
- 关闭条件: Windows Server 2022 已满足。Windows 10/11 客户端仍属 [OI-001](#oi-001)，端到端场景仍属 [E2E-02](../roadmap/ACCEPTANCE.md#e2e-02)。

<a id="oi-044"></a>

## OI-044

- 关联需求: [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07) 和 [REQ-16.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 027
- 当前状态: WebView2 三种语言已实测，待复核
- 未完成原因: 在 054 空闲页核验之外，061 较早版本的正式客户端对三种语言逐一完成新建、编辑至版本 2、诊断、高亮、补全、启用、运行、第 2 行断点、单步到第 3 行、继续、手动触发一次和禁用。TypeScript、Python、JavaScript 分别输出 44、42、43。页面显示预设数为零，宿主用例另行核对了空目录。这次 [ERR-095](modules/strata-script.md#err-095) 的实测早于 [ERR-098](ERRORS.md#err-098) 修复，仍需在最终候选完整复测并由所有者复核。
- 负责 PR: 027
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows，已选择存储，`winstrata-strata-script` 位于运行时旁边，使用项目固定的 Python 和 Node.js，并打开官方脚本页
- 验收标准: 用 Python、JavaScript 和 TypeScript 分别创建、编辑、运行、调试、触发和禁用脚本。确认预设目录保持为空，并且页面自己不会启用插件。
- 关闭条件: 记录这次 Windows 页面运行。Linux 测试不能关闭它。插件测试也不能关闭它。空闲桥接响应也不能关闭它。

<a id="oi-045"></a>

## OI-045

- 关联需求: [REQ-16.03](../roadmap/REQUIREMENTS.md) 和[计划 015 的隔离](../architecture/RUNTIMES.md)
- 来源 PR: 计划 027
- 当前状态: Windows 11 已测宿主边界，待复核
- 未完成原因: [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) 与 [Windows Server](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) 在 `c71a97c` 通过。Windows 11 工作台通过 5 项单元与 2 项真实宿主测试，覆盖越界读取、私有写权限撤回和预设保护。[TypeScript 回归](modules/strata-script.md#err-095) 验证运行与调试期间读取实际存在的上级清单均被拒绝。仍需在送审候选确认隔离失败时拒绝启动。页面核验另见 [OI-044](#oi-044)。
- 负责 PR: [061](STATUS.md#pr-061)
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows Server 2022 工作台及 Windows 11 客户端。
- 验收标准: 用户脚本不能读取已授予的解释器前缀和插件状态之外的路径，也不能写入预设目录。隔离无法安装时不启动子进程。
- 关闭条件: 记录这次 Windows 隔离运行。Linux 的 Landlock 证据不能关闭它。把 Windows 路径标成已通过也不能关闭它。头 `a66da7b749ef5657d55f72cccd2d699783dd4a6f` 上的 Windows 插件测试也不能关闭它。

<a id="oi-043"></a>

## OI-043

- 关联需求: [REQ-06.04](../roadmap/REQUIREMENTS.md)、[E2E-03](../roadmap/ACCEPTANCE.md#e2e-03) 和 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- 来源 PR: 计划 022
- 当前状态: 已在 Windows Server 2022 关闭（[ERR-021](modules/strata-services.md#err-021) 已解决；Windows 10/11 客户端仍归 [OI-001](#oi-001)，E2E-03 和 E2E-14 保持开放）
- 未完成原因: 在 `plugins/strata-services/src/windows.rs` 修复 NUL 结尾与 `u64` 对齐配置缓冲区后，`missing_image_probe_records_creation_start_type_and_deletion` 与 `service_control_manager_observes_a_driver_and_denies_a_restricted_token` 已在合并后主分支 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（[运行 46266963465 / 作业 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)）以及 PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75`（[运行 46274462593 / 作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)）全部通过。
- 负责 PR: 049 负责提权 Windows 10/11 客户端验收；E2E-03 和 E2E-14 保持开放。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: GitHub Actions `windows-2022` 服务控制管理器，`cargo test --locked --workspace`（作业 `141358973597` 与 `141382471227`）。
- 验收标准: Windows 作业至少观察到一个驱动、一次拒绝访问的枚举、创建、一次启动类型变更、缺失映像探测的启动失败，以及删除 `WinStrata022Probe`，并且只在非停止状态实际变为停止时记录 `service.stopped`
- 关闭条件: Windows Server 2022 已满足。不能替代 Windows 10/11 客户端验收（[OI-001](#oi-001)）或完整 E2E-03/E2E-14。

<a id="oi-046"></a>

## OI-046

- 关联需求: [REQ-08.01](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 024
- 当前状态: Windows 11 已采集 GPU 与热区，待复核
- 未完成原因: 061 工作树已替换 024 的 Windows GPU 占位状态。PDH 提供利用率、专用显存用量和热区温度，D3DKMT 提供专用容量。发布版一次采样为 163015 ppm、用量 1516486656 字节、容量 8476688384 字节、热区 27850 毫摄氏度。该热区无法归属 CPU，CPU 温度仍为 `no_counter`。严格模式下调试版与发布版各通过 9 项，正式页面显示真实读数。完整 Windows 工作区测试与授权持续负载场景仍单独待验。本次结果不涵盖 RAPL 或 perf 计数器。
- 负责 PR: Windows GPU、显存和温度读取器属于 024。磁盘健康仍属于计划 032。授权负载场景仍属于计划 048。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 带 GPU 的 Windows 10 或 11 x64，运行 `cargo test --locked --workspace` 和脉冲观测测试
- 验收标准: 该运行记录测得的 CPU 和内存。GPU 利用率、显存和温度要么来自点名的 API，要么因为该 API 报告计数器不存在而标为 `unsupported`。API 能够读取的计数器不再保留 `reader_absent`。
- 关闭条件: Windows 运行被记录，并且读取器不再对 API 已读到的计数器返回 `reader_absent`。本行不关闭 E2E-08 或计划 032。

<a id="oi-049"></a>

## OI-049

- 关联需求: [REQ-06.04](../roadmap/REQUIREMENTS.md)、[E2E-03](../roadmap/ACCEPTANCE.md#e2e-03) 和 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)
- 来源 PR: 计划 023
- 当前状态: Windows Server 2022 探测已记在审查头 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b`
- 未完成原因: Linux 编写主机打不开 Windows 的 Run 键、启动文件夹、StartupApproved、快捷方式本地路径或任务计划程序。pid 1 是 tini。那台主机上的 Linux 测试没有观察 Windows 启动项。满足本行的结果只属于头 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` 的 Windows 工作区作业，镜像 `windows-2022`，系统是 Windows Server 2022。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957334)。2026-11-27T21:55:44Z（北京时间 05:55:44）的日志显示 `windows_run_folder_link_and_task_changes_are_attributed ... ok`。同一作业显示 `real_startup_and_task_observation_releases_on_disable ... ok`。本项是 OI-049。OI-043 和 [ERR-021](modules/strata-services.md#err-021) 仍属于计划 022。[OI-001](#oi-001)、[E2E-03](../roadmap/ACCEPTANCE.md#e2e-03) 和 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14) 保持开放。头 `67eeb5f48163574d60ea317a2172473623e8419e` 不是这次结果。
- 负责 PR: 023 负责把 Windows 工作区作业记入记录。E2E-03 和 E2E-14 保持开放。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 工作区作业，Windows Server 2022，运行 `cargo test --locked --workspace`，包括 `windows_run_folder_link_and_task_changes_are_attributed`。Windows 10 和 Windows 11 客户端仍属于 [OI-001](#oi-001)。
- 验收标准: 该测试在送审头上通过。它必须展示一条 HKCU Run 值的增加、变化、通过 StartupApproved 禁用和删除；一个本地路径为 `C:\Probe.exe` 的用户启动快捷方式；以及一条计划任务的创建、变化和删除。Linux 运行不能关闭它。
- 关闭条件: 对审查头 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` 上的 Windows Server 2022 探测已经满足。日志是上面的作业，本行写入了该结果。Linux 运行不能满足它。这不关闭 [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03)、[E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)、[OI-043](#oi-043)、[ERR-021](modules/strata-services.md#err-021) 或 [OI-001](#oi-001)。Windows 10 和 Windows 11 仍属于 OI-001。

<a id="oi-050"></a>

## OI-050

- 关联需求: [REQ-08.02](../roadmap/REQUIREMENTS.md) 和 PL-15
- 来源 PR: 计划 026，`plugins/strata-budget`
- 当前状态: 已在 Windows Server 2022 及 Windows 11 本机关闭（Windows 10/11 客户端仍属 [OI-001](#oi-001)，[E2E-08](#e2e-08) 仍开放）
- 未完成原因: Windows Server 2022 CI 上 `pressure_adjusts_limits_pauses_resumes_and_marks_loss` 与全部 `winstrata-strata-budget` 单元测试均已通过，包括合并后主分支 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（[运行 46266963465 / 作业 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)）和 PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75`（[运行 46274462593 / 作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)）；Windows 11 普通未提权用户本机实测亦已全部通过。
- 负责 PR: 048 负责持续负载压测，049 负责 Windows 10/11 全客户端覆盖。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: GitHub Actions `windows-2022` 与 Windows 11 本机 `cargo test --locked -p winstrata-strata-budget`。
- 验收标准: `winstrata-strata-budget` 在 Windows 通过 `pressure_adjusts_limits_pauses_resumes_and_marks_loss`。
- 关闭条件: Windows Server 2022 与 Windows 11 测试均已满足；Windows 10（[OI-001](#oi-001)）与 [E2E-08](#e2e-08) 保持开放。

<a id="oi-051"></a>

## OI-051

- [061](STATUS.md#pr-061) · 启动快照及按现有预算评估不覆盖持续负载、稍后启动的插件和物理内存峰值。

- 关联需求: [REQ-08.02](../roadmap/REQUIREMENTS.md) 和 PL-15
- 来源 PR: 计划 026，`plugins/strata-budget`（网络计账于计划 031 更新，磁盘冷却/限额/告警于计划 032 `plugins/strata-disk` 更新）
- 当前状态: 部分已实现（026 负责 CPU/内存/已附着队列，031 落实 `strata.net` 网络预算，032 落实 `strata.disk` 磁盘冷却缓存、预算暂停/`disk.gap` 与阈值告警；存储清理节流与 GUI 刷新限额仍开放）
- 未完成原因: 计划 026 调节本进程的 CPU ppm 和驻留集、已附着总线队列与调度器队列及运行中插件的订阅积压；计划 031 增加 `strata.net` 网络预算暂停与丢失计账；计划 032 增加 `strata.disk` SMART 冷却缓存（`min_smart_interval_ms`）、预算暂停与缺口（`disk.gap`）、阈值告警（`disk.warning`）以及只读轮询零落盘（`self_plugin_written_bytes == 0`）。存储清理节流和 GUI 刷新限额仍未实现，且不为它们编造零读数。 061 客户端核对了可见页面刷新、健康与预算读数和短时压力，未验收持续负载下的界面或存储节流。
- 负责 PR: 030 后续负责存储预算节流，016 和 042 负责 GUI 刷新，计划 048 负责持续压力。本记录不把后续编号加进计划 026。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 后续计划自己的运行，使用产生该限额的来源
- 验收标准: 其余计划各自记录来自其自身来源的限额，或所有者收窄 PL-15
- 关闭条件: 这些记录存在。计划 026 与计划 031 不单独关闭本项。这不是豁免。

<a id="oi-052"></a>

## OI-052

- 关联需求: [REQ-13.01](../roadmap/REQUIREMENTS.md) 和 [REQ-13.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 028，`plugins/strata-filter`
- 当前状态: 头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 上的 Windows Server 2022 作业已经关闭本项
- 未完成原因: Linux 编写主机没有执行 Windows 过滤测试。pid 1 是 tini。Linux 上 `gui_script_batch_io_and_self_recursion` 通过不是 Windows 通过。本项是 OI-052，因为 OI-039 至 OI-051 已经占用。满足本行的结果是该头上的 Windows 工作区作业，镜像 `windows-2022`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784426136)。2026-11-27T23:28:02Z 的日志显示 `gui_script_batch_io_and_self_recursion ... ok`，过滤库测试通过 4 项。同一作业显示 `filter_page_stays_idle_and_does_not_create_plugins_before_a_location ... ok`。这个空闲桥测试不关闭 [OI-053](#oi-053)。
- 负责 PR: 028，本计划审查头上的 Windows 工作区作业
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 本计划审查头上的 Windows 工作区作业，`cargo test --locked --workspace`
- 验收标准: 该作业通过 `winstrata-strata-filter` 测试，包括 `gui_script_batch_io_and_self_recursion`
- 关闭条件: 对头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 已经由上面的作业满足。Linux 通过不关闭它。本行不关闭 [OI-001](#oi-001)、[OI-053](#oi-053)、[E2E-04](#e2e-04)、[E2E-05](#e2e-05)、[E2E-07](#e2e-07) 或 [E2E-08](#e2e-08)。这不是豁免。Windows 10 和 Windows 11 仍属于 [OI-001](#oi-001)。

<a id="oi-053"></a>

## OI-053

- 关联需求: [REQ-13.02](../roadmap/REQUIREMENTS.md) 和 [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07)
- 来源 PR: 计划 028
- 当前状态: Windows 11 已测实时规则与计数
- 未完成原因: 054 仅核对空闲页。061 较早版本使用实际运行的插件在正式页面保存规则并查询 `show`，本次会话的 `kept`、`avoided` 和 `overhead` 均显示为 0。页面发送 `filter-apply`，未发送插件启用或权限授予命令。基线 4 项过滤用例另行覆盖回退。[ERR-098](ERRORS.md#err-098) 修复后仍需在最终候选复测规则流程。
- 负责 PR: 028
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows，已选择存储，`winstrata-strata-filter` 位于运行时旁边并且已经运行，以及官方过滤页
- 验收标准: 保存一条包含或排除规则，显示 kept、avoided 和 overhead，并确认页面不发送 `enable`、也不授予权限
- 关闭条件: 该 Windows 页面运行被记录。Linux 测试不是这次关闭。空闲桥响应不是这次关闭。不由 [OI-052](#oi-052) 关闭。

<a id="oi-054"></a>

## OI-054

- 关联需求: [REQ-10.01](../roadmap/REQUIREMENTS.md) 和 PL-24
- 来源 PR: 计划 029，`plugins/strata-tag`
- 当前状态: 已在 Windows 11（`10.0.26200` Edge WebView2 `158.0.4370.45`）关闭
- 未完成原因: 已在 Windows 11 家庭中文版 x64（`10.0.26200`）满足。计划 054 在嵌入式 Edge WebView2 `158.0.4370.45`（`windows_ordinary`）打开 `/tags`，核验空闲状态 `safety: "none"`、只发送 `tag-apply` 且不发送 `enable`/`grant`，且 `tag_page_stays_idle_and_does_not_create_plugins_before_a_location` 在 `winstrata-desktop` 通过。
- 负责 PR: 029，于 054 实测
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 10 或 11 x64，官方外壳，页面不启动 `strata.tag`
- 验收标准: 页面显示空闲状态，只发送 `tag-apply`，并且不发送 `enable` 或 `grant`。Linux 桥测试不关闭它。
- 关闭条件: 已在 Windows 11（`10.0.26200`）满足。本行不关闭 [OI-001](#oi-001)（Windows 10 本机暂缓）、[E2E-04](#e2e-04)、[OI-055](#oi-055) 或 [OI-056](#oi-056)。

<a id="oi-055"></a>

## OI-055

- 关联需求: [REQ-10.01](../roadmap/REQUIREMENTS.md) 和 PL-24
- 来源 PR: 计划 029，`plugins/strata-tag`
- 当前状态: 对头 `a4f2edd6efd32a504723664f037677f294279592` 上的 Windows Server 2022 作业已关闭
- 未完成原因: Linux 编写主机没有在 Windows 上执行 `winstrata-strata-tag` 的 `cargo test --locked --workspace`。pid 1 是 tini。Linux 通过不是 Windows 通过。这台主机没有安装 `x86_64-pc-windows-msvc` 目标，因此本行也不是类型检查结果。本项是 OI-055，因为计划 028 持有 OI-052 和 OI-053。那两行按计划 028 写下的内容保留。[OI-054](#oi-054) 是 Windows 标记页。满足本行的结果只是头 `a4f2edd6efd32a504723664f037677f294279592` 上的 Windows 工作区作业，镜像 `windows-2022`，作业 140790098053，运行 46084283846。该作业于 2026-11-27T23:47:48Z 成功完成。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053)。日志显示 `manual_script_and_plugin_tags_keep_untagged_packets_off_disk ... ok` 和 `tag_stays_absent_until_the_binary_is_beside_the_runtime ... ok`。这不是超出该关闭条件的编写主机通过。这不是豁免。同一作业不关闭 [OI-054](#oi-054) 或 [OI-056](#oi-056)。
- 负责 PR: 029，在本计划审查头的 Windows 工作区作业上
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 本计划审查头的 Windows 工作区作业，`cargo test --locked --workspace`
- 验收标准: 该作业通过 `winstrata-strata-tag` 测试，包括 `manual_script_and_plugin_tags_keep_untagged_packets_off_disk` 和 `tag_stays_absent_until_the_binary_is_beside_the_runtime`
- 关闭条件: 对头 `a4f2edd6efd32a504723664f037677f294279592` 已经由作业 140790098053 满足。Linux 通过不关闭它。更后的头不沿用这个作业。本行不关闭 [OI-001](#oi-001)、[E2E-04](#e2e-04)、[OI-054](#oi-054) 或 [OI-056](#oi-056)。这不是豁免。这不是超出该作业的编写主机通过。它不关闭计划 028 的 OI-052。

<a id="oi-056"></a>

## OI-056

- 关联需求: [REQ-10.01](../roadmap/REQUIREMENTS.md) 和 PL-24
- 来源 PR: 计划 029，`plugins/strata-tag`
- 当前状态: 未实现
- 未完成原因: 只有调用方是 `strata.mcp` 时，宿主才会把 actor 标成 `agent`。该插件没有安装。计划 029 不编造一次 Agent 标记。手工、脚本和第三方插件关联已经实现。本项是 OI-056，因为计划 028 持有 OI-052 和 OI-053。那两行按计划 028 写下的内容保留。
- 负责 PR: 045
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 计划 045 的运行，`strata.mcp` 已安装并调用 `tag.apply`
- 验收标准: 来自 `strata.mcp` 的调用记录 actor `agent`、`actor_id` `strata.mcp` 和 `safety` `none`，并且仍然不能持久化未标记报文
- 关闭条件: 该运行被记录。计划 029 的用户、脚本或插件标记不关闭它。这不是豁免。它不关闭计划 028 的 OI-053。

<a id="oi-057"></a>

## OI-057

- 关联需求: [REQ-12.02](../roadmap/REQUIREMENTS.md) 和 PL-25
- 来源 PR: 计划 030，`plugins/strata-storage`；已在计划 054（[ERR-027](modules/desktop.md#err-027)）关闭。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 关闭
- 未完成原因: 已在 `apps/desktop` 实现。计划 054 新增 `format_tray_tip`，在 `hide_to_tray` 请求 `/command` `storage-status`，并在 Windows 11（`10.0.26200`）通过 `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits` 与 `tray_tip_shows_pending_storage_categories_and_keeps_files` 验证隐藏后托盘显示 `"WinStrata — storage pending: logs"` 且磁盘数据不删除。
- 负责 PR: 054
- 交接所有者: 仓库所有者 zemeng5208
- 验证环境: Windows 11 家庭中文版 x64（`10.0.26200`），真实 Win32 宿主与 WebView2 `158.0.4370.45`
- 验收标准: 托盘显示等待中的类别，隐藏窗口不会删除数据
- 关闭条件: 已在 `pr/054-windows11-remediation` 满足。本行不关闭 [OI-024](#oi-024) 或 [OI-001](#oi-001) 的 Windows 10 部分。

<a id="oi-058"></a>

## OI-058

- 关联需求: [REQ-12.02](../roadmap/REQUIREMENTS.md)、[REQ-12.03](../roadmap/REQUIREMENTS.md) 和 PL-25
- 来源 PR: 计划 030，`plugins/strata-storage`
- 当前状态: 只对头 `2b4a20271a626607cdff60f1b97db62de930cda7` 和 Windows 作业 140822369803 关闭
- 未完成原因: Linux 编写主机没有在 Windows 上执行 `winstrata-strata-storage` 的 `cargo test --locked --workspace`。pid 1 是 tini。Linux 通过不是 Windows 通过。第 1 次尝试，作业 140801875313，在这项存储测试运行之前于 `plugins/strata-process` 超时。本计划不修改那个包。第 2 次尝试，作业 140803723177，于 2026-11-28T00:35:38Z 在 `windows-2022` 上完成，并在 `thresholds_survive_restart_and_confirmed_deletion_updates_indexes` 中崩溃。该缺陷是 [ERR-025](modules/strata-storage.md#err-025)。那次失败的作业不关闭本行。关闭的是运行 46094411828 中的 Windows Server 2022 作业 140822369803，于 2026-11-28T01:44:07Z 在头 `2b4a20271a626607cdff60f1b97db62de930cda7` 上成功完成。日志显示 `thresholds_survive_restart_and_confirmed_deletion_updates_indexes ... ok`。本项是 OI-058，因为 OI-039 至 OI-056 保持已有记录。[OI-055](#oi-055) 仍是计划 029 的 Windows 作业。
- 负责 PR: 030，本计划审查头上的 Windows 工作区作业
- 交接所有者: 仓库所有者 zemeng5208
- 验证环境: 本计划审查头上的 Windows 工作区作业，`cargo test --locked --workspace`
- 验收标准: 该作业通过 `thresholds_survive_restart_and_confirmed_deletion_updates_indexes`
- 关闭条件: 该作业被记录在确切的头上。Linux 通过不关闭它。更后的头不沿用这个作业。本行不关闭 [OI-001](#oi-001)、[E2E-05](#e2e-05)、[OI-024](#oi-024)、[OI-057](#oi-057)、[OI-059](#oi-059) 或 [OI-060](#oi-060)。这不是豁免。

<a id="oi-059"></a>

## OI-059

- 关联需求: [REQ-12.02](../roadmap/REQUIREMENTS.md) 和 PL-25
- 来源 PR: 计划 030，`plugins/strata-storage`
- 当前状态: Windows 11 已测加速阈值下的清理
- 未完成原因: 054 核对了空闲阈值与托盘提示。061 的 Windows 11 界面分次验证阈值调整、用量与待处理状态、拒绝、取消及修改选择后旧提案失效。确认前保留 3 份临时测试日志，确认后剩 2 份。正式客户端也对显式 `storage-confirm` 返回成功。上述分次实测与最终候选单次复验以及 [E2E-05](#e2e-05) 的默认规模、重启和索引核验分别记录。
- 负责 PR: 030
- 交接所有者: 仓库所有者 zemeng5208
- 验证环境: Windows，已选择存储，并打开官方页面 `/storage`
- 验收标准: 该会话显示用量和等待状态，保存一次阈值，拒绝一次，并且只通过宿主命令确认删除
- 关闭条件: 该会话被记录。Linux 空闲测试不关闭它。它不关闭 [OI-001](#oi-001)、[OI-024](#oi-024) 或 [OI-058](#oi-058)。这不是豁免。

<a id="oi-060"></a>

## OI-060

- 关联需求: [REQ-12.02](../roadmap/REQUIREMENTS.md) 和 PL-25
- 来源 PR: 计划 030，`plugins/strata-storage`
- 当前状态: 未实现
- 未完成原因: 脚本和 MCP 可以配置和提案。脚本路径已经实现。`strata.mcp` 属于计划 045，并且没有安装。计划 030 不编造一个 Agent。本项是 OI-060，因为 [OI-056](#oi-056) 仍是计划 029 的 Agent 标记。
- 负责 PR: 045
- 交接所有者: 仓库所有者 zemeng5208
- 验证环境: 计划 045 的运行，已安装 `strata.mcp` 并调用存储能力
- 验收标准: MCP 调用方可以配置和提案，删除仍然需要受信任宿主的确认
- 关闭条件: 该运行被记录。计划 030 的脚本路径不关闭它。这不是豁免。它不关闭 [OI-056](#oi-056)。

<a id="oi-062"></a>

## OI-062

- 关联需求: [REQ-21.02](../roadmap/REQUIREMENTS.md) 和 [REQ-21.03](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 054（Windows 11 扩展计划 015 AppContainer 测试时发现的 [ERR-028](modules/core.md#err-028)）
- 当前状态: Windows 11 普通与受限桌面测试通过，独立服务会话验证仍开放。
- 未完成原因: 计划 054 记录原始故障。058 已实测 Python、JavaScript、TypeScript 的真实 AppContainer。Windows 11 Session 0 仍需专用环境实测。见 [ERR-028](modules/core.md#err-028) 及[复验](STATUS.md#phase-2-review)。 061 Windows SDK 回归在常规临时目录和项目目录各通过 6 项，含受限桌面及上级清单不可读，见 [ERR-095](modules/strata-script.md#err-095)。测试均在交互会话内执行。
- 负责 PR: 058 负责运行时修复，049 负责客户端与服务会话矩阵。
- 交接所有者: 仓库所有者 zemeng5208
- 验证环境: Windows 11 x64 上的交互式 `WinSta0\Default` 与受限/Session 0 桌面及 Node.js 24.22.3
- 验收标准: 在不放松隔离、不篡改宿主桌面 ACL 的前提下运行 Windows AppContainer 中的 JavaScript/TypeScript 语言插件，或正式界定受支持边界
- 关闭条件: 记录经过验证的测试结果并关闭 [ERR-028](modules/core.md#err-028)。

<a id="e2e-17"></a>

## E2E-17

- 关联需求: [E2E-17](../roadmap/ACCEPTANCE.md#e2e-17)
- 来源 PR: 2026-11-28 的所有者决定
- 当前状态: 未完成
- 未完成原因: main 上没有第三方 GUI 插件
- 负责 PR: 无路线图行
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 真实 Windows，有一个第三方 GUI 插件，官方 GUI 仍安装
- 验收标准: 场景文本
- 关闭条件: 该运行被记录。计划 016 的 E2E-11 不关闭它。

<a id="e2e-18"></a>

## E2E-18

- 关联需求: [E2E-18](../roadmap/ACCEPTANCE.md#e2e-18)
- 来源 PR: 2026-11-28 的所有者决定
- 当前状态: 未完成
- 未完成原因: 没有实现第三方 GUI 的可信宿主提示
- 负责 PR: 无路线图行
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 真实 Windows，救援和删除尝试使用隔离宿主
- 验收标准: 场景文本
- 关闭条件: 该运行被记录

<a id="e2e-19"></a>

## E2E-19

- 关联需求: [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19)
- 来源 PR: 随 AG-64 建立的来源登记。`0accacb` 上的产品表是空的。
- 当前状态: 未完成
- 未完成原因: 官方 GUI 与[来源登记](GUI_SOURCES.md)已入库。全量组件与布局来源核对仍待所有者指定路线图行。
- 负责 PR: 加入这些文件的变更。不新增路线图行。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 包含官方 GUI 或官方插件界面的提交
- 验收标准: 场景文本
- 关闭条件: 登记与文件相符。空表不关闭它。

<a id="oi-047"></a>

## OI-047

- 关联需求: [REQ-08.02](../roadmap/REQUIREMENTS.md) 和 PL-13
- 来源 PR: 计划 025，`plugins/strata-health`（磁盘健康部分已由计划 032 `plugins/strata-disk` 落实）。这一行原来是 OI-040，随后是 OI-044。现在是 OI-047，因为 [PR #34](https://github.com/zemeng5208/winstrata/pull/34) 的头 `d90fb398e8d700e814e19f7737417f0336a988be` 使用 OI-044 和 OI-045，[PR #33](https://github.com/zemeng5208/winstrata/pull/33) 的头 `e4f2eb637f7d575167ee587629999d81fa6dd0eb` 使用 OI-046。main 占用 OI-043。
- 当前状态: 部分落实（032 已落实磁盘健康；服务/驱动/混合容量统一快照与健康界面页仍开放）
- 未完成原因: 061 正式页面从运行实例显示健康故障计数和预算 RSS，磁盘页读取卷容量。服务与驱动的统一健康数据、混合存储容量汇总仍待完成。刷新与存储限额见 [OI-051](#oi-051)。
- 负责 PR: 022 负责服务和驱动状态，030 负责存储容量汇总，042 负责仪表盘呈现。计划 026 不关闭本行。本计划不修改 `PLAN.md`。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 后续计划自己的运行，使用产生该读数的来源
- 验收标准: 该计划记录来自其自身来源的读数。E2E-08 和 E2E-15 不由计划 025 关闭。
- 关闭条件: 这些记录存在，或所有者收窄 PL-13。计划 025 的队列报告不关闭它。

<a id="oi-048"></a>

## OI-048

- 关联需求: [REQ-08.02](../roadmap/REQUIREMENTS.md) 和 [REQ-05.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 025。这一行原来是 OI-041，随后是 OI-045。现在是 OI-048，因为 [PR #34](https://github.com/zemeng5208/winstrata/pull/34) 的头 `d90fb398e8d700e814e19f7737417f0336a988be` 使用 OI-044 和 OI-045。
- 当前状态: 已知限制
- 未完成原因: 文件和注册表采集器仍使用计划 009 创建的独立总线。StrataHealth 和 StrataBudget 只读取附着在 `PluginHost` 上的总线和调度器。把那些采集器改到另一条总线会改变它们的投递。计划 026 不改那些总线。
- 负责 PR: 无路线图行。若一条总线必须覆盖采集器队列，由所有者指定后续计划。计划 026 不接收这项工作。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 同时运行文件或注册表采集和 StrataHealth 的主机
- 验收标准: 健康报告包含该采集器的队列和丢失，或所有者记录这些总线保持分开
- 关闭条件: 该证据被记录。计划 025 的已附着总线测试不关闭它。

<a id="oi-042"></a>

## OI-042

- 关联需求: [REQ-08.02](../roadmap/REQUIREMENTS.md)
- 来源 PR: 计划 025
- 当前状态: 已关闭
- 未完成原因: Windows Server 2022 已关闭。头 `4b152ccbaee5346a7f76f55b99ee1efa4c55d0c9` 的文件树是 `2fc04f89c529471eac56736c3f75c480393c68c6`。拉取请求作业检出合并提交 `cf6d7cee42c0f65f873e264713c8a4c137d4c26c`，父提交是 `ac37d400c338fe4364260db76a43eeea6226f792` 和该头，文件树相同。[Windows 工作区检查](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734668243) 运行 `cargo test --locked --workspace`，通过了 `health_stays_absent_until_the_binary_is_beside_the_runtime`、`live_faults_queues_latency_and_loss_match_the_runtime` 和 3 个健康单元测试。Windows 10 和 Windows 11 客户端仍是 [OI-001](#oi-001)。
- 负责 PR: 客户端运行属于计划 049。这次 Server 2022 结果不关闭 OI-001。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows Server 2022，作业 140734668243，`cargo test --locked --workspace`
- 验收标准: 该作业通过 `winstrata-strata-health` 测试，包括实时故障、队列、延迟和丢失测试
- 关闭条件: 该作业已满足。Linux 通过没有关闭它。这次 Server 2022 通过不关闭 OI-001。

<a id="oi-061"></a>

## OI-061

- 关联需求: [REQ-02.02](../roadmap/REQUIREMENTS.md)、[REQ-02.03](../roadmap/REQUIREMENTS.md) 与 [AG-65](../AGENTS.md#ag-65)
- 来源 PR: 计划 055，[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md#section-2)
- 当前状态: 已在计划 050 草稿实现（`toolchains/dev/src/isolation.rs`、`isolation_gate.rs`、`cargo dev check-isolation` 及 `cargo dev verify`），待所有者审核并合入 `main` 后正式关闭
- 未完成原因: 计划 055 仅建立标准、台账与强制阅读机制，不修改构建与打包脚本。`toolchains/dev` 与 CI 打包管线中针对目标三元组依赖树（`cargo tree`）、产物文件白名单、PE/ELF 异构二进制与导入扫描以及非运行工程文档排除的自动化校验尚未落实。
- 负责 PR: 050
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: PR 050 交付候选的 Windows x64 与 Linux x86_64 构建及打包运行
- 验收标准: 机器可验证的构建与打包检查通过，证明交付产物无异构平台二进制、依赖、资源或非运行文档，并附带满足 [ACCEPTANCE.md §10](../roadmap/ACCEPTANCE.md#section-10) 的性能与体积实测
- 关闭条件: 这些自动化检查及产物审计记录在发布验收前合并至 main。仅阅读 `PLATFORM_ISOLATION.md` 不能关闭本项。

<a id="oi-063"></a>

## OI-063

- 关联需求: [REQ-08.03](../roadmap/REQUIREMENTS.md) 与 PL-19
- 来源 PR: 计划 032，`plugins/strata-disk`
- 当前状态: 已测卷列表，SMART 矩阵待验
- 未完成原因: 061 Windows 11 工作树已为 `/disks` 页面提供分页卷容量。两种构建各通过 6 项定向用例，含本机卷查询与暂停行为。26 个盘符的分页使用合成输入。提权 NVMe 与 ATA 透传、硬件桥接矩阵和健康状态显示仍待验证。缺测的磨损值保持为空。
- 负责 PR: 042 负责 `/disks` 图形界面，048 负责持续磁盘开销基准，049 负责提权多控制器物理驱动器验证。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: 搭载真实 NVMe、SATA SSD/HDD 及 USB/虚拟磁盘且具备提权测试能力的 Windows 10/11 测试宿主及 `/disks` 页面
- 验收标准: 实测提权 SMART 透传、不可用/USB/RAID 边界标记及界面展示且不伪造任何 0 值磨损百分比
- 关闭条件: 上述实测记录及 `/disks` 页面验收随对应 PR 合入 `main`。普通未提权单机测试不关闭本项。

<a id="oi-064"></a>

## OI-064

- 关联需求: AG-16、AG-27、AG-48。见[合并门禁](../architecture/MERGE_GATES.md)。
- 来源 PR: 058，[ERR-037](ERRORS.md#err-037)。
- 当前状态: 已在合并后的 main 通过 PR #47 验证并关闭。受保护 main 7652bdf 自动验证测试合并提交 22b06887eefdaeebb7f109b380be790fd8146b5d，并向头提交 b25031cd509e2975d257112dcadab9fc79d09fbb 发布 failure / PR is in draft。[只读通知](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [自动策略](https://github.com/zemeng5208/winstrata/actions/runs/48737531052)。
- 复测记录：首次调整 #47 目标分支时，门禁无法验证测试合并提交，未发布状态。开发分支同步实际 main 后产生已核验的候选。[首次运行](https://github.com/zemeng5208/winstrata/actions/runs/48737336155)。
- 负责 PR: 058 合并后、033 合并前。
- 交接责任人: 仓库所有者 zemeng5208 和 058 开发者。
- 验证环境: 实际受保护 main 及面向它的下一个开放 PR。
- 验收标准: 真实 PR 事件完成只读通知，触发 main 策略，并把符合预期的状态发布到当前头提交。适用时须核验缺少前置计划或逐 SHA 审批仍能阻断。
- 关闭条件: 记录两次托管运行的链接、候选 SHA 及结果状态，再关闭 ERR-037。

<a id="oi-065"></a>

## OI-065

- [061](STATUS.md#pr-061) · #47 已合入主分支 ad4a14f，客户端、目录签名和平台矩阵继续待验。

- 关联需求: PL-22 和 [REQ-07.03](../roadmap/REQUIREMENTS.md)。
- 来源 PR: 058 后的计划 033 验收准备。
- 当前状态: 已在 Windows 11 通过真实宿主启用插件，八项用例涵盖长授权路径、并发历史与保险库锁定。候选和本机结果见 [033 实现记录](STATUS.md#pr-033-implementation)。
- 未完成原因: 所有者本机无 Windows 10 x64 环境。由 [OI-001](#oi-001) 客户端矩阵运行相同宿主测试。 061 的 Windows 11 基线另通过 9 项 Trust 宿主用例。客户端和目录签名验收仍按原矩阵进行。
- 负责 PR: 033 负责插件行为，E2E-03 和 E2E-09 各有下游负责计划。
- 交接责任人: 仓库所有者 zemeng5208 和 033 开发者。
- 验证环境: 具备本机信任材料的 Windows 10/11 x64、工作区 CI 及当前合并候选。客户端可用性见 [OI-001](#oi-001)。
- 验收标准: 通过已启用插件运行四类签名样本，核验本机完整性、归属、更新前后数据、不可用状态、授权范围和资源回收。[验收条件](../architecture/TRUST.md)。
- 关闭条件: 记录实现、验证提交和各支持环境从正常入口执行的结果，剩余环境缺口由所有者确认处理。

<a id="oi-066"></a>

## OI-066

- 关联需求: [REQ-07.03、PL-21](../roadmap/REQUIREMENTS.md)
- 来源 PR: [034](STATUS.md#pr-034)、[085](STATUS.md#pr-085)
- 当前状态: 原生宿主和内置界面的查询、筛选与比较已有双端托管机实测。客户端及软件生命周期验收开放。
- 未完成原因: Linux 已观察实际映射。托管 Windows Server 无法证实客户端行为、安装归属、未加载导入或删除安全性。
- 负责 PR: 034 负责宿主证据，035 负责安装会话，049 负责客户端验收，085 验证共享查询与界面。
- 交接负责人: 仓库所有者 zemeng5208
- 验证环境: Windows 11 x64 普通账户。Windows 10 另列 [OI-001](#oi-001)。
- 验收标准: 运行[双程序测试](modules/strata-dependency.md)，只读核对服务和驱动配置，比较正常软件会话前后，并重复锁定、撤权、暂停和停止，记录进程及资源指标。
- 关闭条件: 记录真实客户端版本、采样范围、覆盖情况、共享文件、歧义与缺项。保留共享文件。没有客户端证据或来源不支持的项目保持明确，直到实测或所有者调整范围。

<a id="oi-067"></a>

## OI-067

- 关联需求: [U04](../roadmap/UPGRADE.md#collection)、[PL-01、PL-04、PL-07、PL-08、PL-09、PL-10、PL-13、PL-15、PL-19、PL-21、PL-25、REQ-06.04、REQ-07.03、REQ-08.01、REQ-08.02、REQ-08.03、REQ-12.02、REQ-17.02、REQ-19.17、REQ-20.02](../roadmap/REQUIREMENTS.md)。
- 来源 PR: [080](STATUS.md#pr-080)、[081](STATUS.md#pr-081)、[083](STATUS.md#pr-083)、[084](STATUS.md#pr-084)、[085](STATUS.md#pr-085)、[086](STATUS.md#pr-086)、[087](STATUS.md#pr-087)、[088](STATUS.md#pr-088)、[089](STATUS.md#pr-089)、[090](STATUS.md#pr-090)、[091](../roadmap/PLAN.md#pr-091)、[092](../roadmap/PLAN.md#pr-092) · [095](STATUS.md#pr-095) · [096](STATUS.md#pr-096) · [097](STATUS.md#pr-097)
- 当前状态: Process 与 Apps 的固定字段查看已在两端验证同一宿主下的并发合并、按请求核验、撤权和释放。083 让总览和性能页复用 Pulse 实测帧。084 已在主线核实两页在恢复后等待首次实测，见 [ERR-160](modules/desktop.md#err-160)。085 复用 Process 实测检查依赖，[ERR-163](modules/core.md#err-163) 已通过候选与主线对照。086 双端定向测试覆盖同一批的读者、分页、取消和撤权。[086 候选与主线](STATUS.md#post-086)均已复核 [ERR-169](modules/core.md#err-169) 与 [ERR-170](modules/core.md#err-170)。087 的可选模块复用 Process，独立安全检查不依赖它。通用跨消费者订阅及八类来源验收开放。 [088 候选和主线](STATUS.md#post-088)核对了服务配置的有界读取与四份并发图。保留 [ERR-176](modules/core.md#err-176) 原因未知，客户端须复验冷启动及并发。 089 让已授权的程序列表和软件活动共享同一进程帧，按完整路径匹配。维持客户端普通账号和完整事件覆盖待验。 090 复用 Pulse 帧和宿主计数，预览不产生新报告、限额变化或历史点。普通桌面未连接总线时显示缺失。持续监控及完整的客户端负载验证仍开放。 091 新增覆盖 `/disks` 与 `/storage` 的只读磁盘、Pulse 与 Core 存储阈值共享预览（`disk-preview`），跳过无关进程扫描、零落盘且不启用 `strata.storage`。[候选和主线](STATUS.md#post-091)各 89/89 通过，覆盖双端真实界面和 25 插件基准。Windows 客户端、提权 SMART 和长时负载仍开放。 092 新增共享分块 Services 与 Startup 投递（`/activity/security` 上的 `shared-persistence` 24 行零重采分页与 9 项客观配置标记，以及 `/activity/dependencies` 上的可选 7 键 `shared-dependencies` 跳过重复 Windows SCM 扫描）。[候选和主线](STATUS.md#post-092)各通过 102/102，保留客户端与长时验证。 095 在 25 插件下验证 Windows 原生子进程和启动项读取，八类来源仍按 U04 分项验收。 096 覆盖网卡范围、进程归因和累计值。Tag 与 Rules 的共同投递、撤权和独立释放仍需逐项验证。 097 复用同一进程采样线程，空闲查看时按需获取明细，仍需八类来源及标准用户验证。
- 未完成原因: 081 限同一用户、工作区、两个实例、字段与下一次采样语义。083 只共享现有实时读数。自检和预算按宿主进程计量，整机数据不能替代。不同精度、不同字段和其余来源尚待推广。未归并硬链接别名，未替代既有事件源。托管 Windows Server 不能证明客户端事件覆盖或设备寿命。还缺少无法取得分配空间的真实卷验证。
- 负责 PR: 080 和 081 核实首组试点，083 核对资源界面，085 核对依赖查询，086 核对相同授权和选择下的并发请求合并、独立续页与取消，087 核对独立安全检查、范围内加载文件和撤销边界，后续 U04 按[八类来源](../roadmap/UPGRADE.md#collection)逐组验证，U07 核实休眠恢复，U11 归总。 089 核对同时登记、不同投影、按需显示和分别撤权。 090 核对三方预览、独立诊断和预算、锁定和单独退出。 091 核对磁盘/Pulse/存储只读共享预览、SMART 冷却复用、零落盘、`/disks` 与 `/storage` 隔离、撤权与单独退出。 092 核对 Services/Startup 跨 Security 与 Dependency 共享投递、跨消费者配对、不续期空闲锁的 24 行零重采分页、独立读者释放与末位 `forget`、`services_generation`/`startup_generation` 隔离、宿主 `invoke_payload` 拦截及跳过重复 Windows SCM 扫描。
- 交接负责人: 仓库所有者 zemeng5208。
- 验证环境: Windows 10/11 x64 普通账号与独立工作区，各平台隔离构建。资源对照全开 25 个插件。
- 验收标准: 对照同一对象的多个消费者和多个账号。记录每个来源的请求、订阅、采样、投递和缺口。复核字段投影、权限代次、精度、撤权、断连、休眠和零订阅释放。逐项走通界面及恢复。
- 关闭条件: 八类均有真实等价覆盖证据，权限边界无交叉，变化不漏记，无需求时释放专属资源。保留各来源最后序号、对照与回退记录。 在不提供分配量的卷上核对“未知”显示。

<a id="oi-068"></a>

## OI-068

- 关联需求: [PL-01 · PL-25](../roadmap/REQUIREMENTS.md) · [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15)
- 来源 PR: [093](STATUS.md#pr-093) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · [095](STATUS.md#pr-095) · [096](STATUS.md#pr-096) · [097](STATUS.md#pr-097)
- 当前状态: 已在 GitHub Windows Server 2022 验证，客户端与长时测量开放。 [093 候选与主线](STATUS.md#post-093)各通过 106/106，未用短时整机计数替代应用 24 小时文件写入。 [094 候选与主线](STATUS.md#post-094)各通过 108/108。[095](STATUS.md#pr-095) 区分直接文件写入与整机读写。一小时读量超限见 [ERR-218](ERRORS.md#err-218)。托盘短时与长时对照已做，默认 5 分钟且允许立即释放的客户端验收仍开放。 096 区分文件、分页与虚拟磁盘完成写，真实 Windows 客户端全天写入和 SSD 物理量仍未知。 [095 候选与主线](STATUS.md#post-095)各通过 111/111，含一小时主动轮询。保留客户端全天、托盘和设备层测量。 097 对照进程与仪表的 CPU 成本。保留完整 24 小时核验、客户机与实际介质口径。 [096 候选和主线](STATUS.md#post-096)各通过 114/114。097 的首次挂载和创建中退出见 [ERR-236](modules/desktop.md#err-236) 和 [ERR-246](modules/desktop.md#err-246)，客户端仍需覆盖首次启动中关闭及再次打开。
- 未完成原因: 服务器冷启动与短测无法代表客户端整日驻留。
- 负责 PR: U07 · U11
- 交接负责人: zemeng5208
- 验证环境: Windows 10/11 x64 普通用户，独立工作区和测试盘。
- 验收标准: 复测 24 项官方 GUI 启停与重载、独立空载救援宿主并行、三主题、缓存变化、Pulse 提交和恢复。分开报告进程读写、整机磁盘和目录净增。
- 关闭条件: 归档双端客户端实测和长时对照，确认无越权、无重复历史、无残留，缺陷修复复验。
