# 待所有者确认、缺失项与错误汇总登记

[English](../../records/OWNER_CONFIRMATIONS.md) · [未验收事项](OPEN_ITEMS.md) · [全局错误](ERRORS.md) · [工程进度](STATUS.md) · [路线图](../roadmap/PLAN.md) · [索引](../INDEX.md)

本汇总文档按仓库所有者指示集中梳理截至 **PR 057（方案 A 内置组件槽位工坊、Win11 无边框亚克力窗体与 `ERR-033` 修复）** 的全部待确认决策、仍开放或近期修复的已确认错误、尚未实现/受环境限制的缺失项与端到端验收边界（[AG-24](../AGENTS.md#ag-24)、[AG-60](../AGENTS.md#ag-60)、[AG-62](../AGENTS.md#ag-62)、[AG-63](../AGENTS.md#ag-63)、[AG-64](../AGENTS.md#ag-64)、[AG-65](../AGENTS.md#ag-65)）。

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
| **OI-033** | 历史遗留/被取代的 GitHub PR #11 由所有者人工关闭 | 仓库流程清理 | [OI-033](OPEN_ITEMS.md#oi-033) |
| **OI-038** | 后续新增外部 SDK、运行库与第三方依赖的版本评估与逐项批准 | 依 [AG-08](../standards/DEPENDENCIES.md#ag-08) 逐项审批 | [OI-038](OPEN_ITEMS.md#oi-038) |
| **AG-65 门禁** | 凡修改 `PLAN.md` 或 `PLATFORM_ISOLATION.md` 的 PR，合并前须由所有者在 PR 发表精确评论 `Approve gate policy at <full head SHA>` | `PR 057`（`pr/057-style-studio-and-chrome`）及后续涉平台/规划 PR 生效 | [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md#section-3) |
| **PR 合并顺序** | `PR 056` / GitHub PR #44 已合并（`7be379a8245d77e448cc6e2b0f1304e602e9e254`）；**PR 057**（`pr/057-style-studio-and-chrome`）已在 `PLAN.md` 紧随其后（`PR 033–050` 规划中） | 所有者审阅队列 | [STATUS.md](STATUS.md)、[PLAN.md](../roadmap/PLAN.md) |

*（已确认闭合项：[OI-023](OPEN_ITEMS.md#oi-023) 已于 `2026-12-01` 由所有者 P0 拍板关闭——初始默认主题为 `white-acrylic`、语言自动跟随系统并持久化切换、完整引入锁定版 `satnaing/shadcn-admin@a156d9b90519348c4d71f0f0e6fcea179c49a43f` UI 原语与 `recharts` 并在 PR 056 落地。）*

---

<a id="section-2"></a>

## 2. 已确认错误（仍开放项 + PR 032 / PR 056 已修复项）

### 2.1 当前仍开放的已确认错误（仓库唯一剩余开放错误）

| 错误编号 | 所属模块 | 现象与根因摘要 | 影响与后续要求 | 权威记录 |
|---|---|---|---|---|
| **ERR-028** | `winstrata-core`（`AppContainer`） | `node.exe` 静态导入 `USER32.dll`/`SHELL32.dll`/`ole32.dll`，在继承桌面 DACL 仅授予 `AC` `CCDTCRRC` 的受限桌面或零能力 AppContainer 中以 `0xC0000142`（`STATUS_DLL_INIT_FAILED`）退出 | JS/TS 插件在此类 Windows 会话/桌面下无法启动；需所有者确认桌面/窗口站或 Node 运行时边界方案（不削弱隔离且不篡改宿主桌面 ACL，关联 `OI-062`） | [ERR-028](modules/core.md#err-028)、[OI-062](OPEN_ITEMS.md#oi-062) |

### 2.2 PR 032 与 PR 056 已修复及核销解决的错误

| 错误编号 | 所属模块 | 现象与根因摘要 | 修复与重测结论 | 权威记录 |
|---|---|---|---|---|
| **ERR-021** | `strata.services` | 早期 Server 2022 CI 曾因 `wide` 缺少 NUL 与缓冲区对齐导致 `service.start-type` 计数为 0 | 已核实代码在 `plugins/strata-services/src/windows.rs` 落地，并在 `windows-2022`（`main` 作业 `141358973597` 与 PR #43 作业 `141382471227`）全数通过 | [ERR-021](modules/strata-services.md#err-021) |
| **ERR-031** | `winstrata-core`（`platform/windows.rs`） | `Anchor::open_child` 按值移动 `PrivateAccess` 并在第 430 行提前释放（`LocalFree` 释放 `SecurityDescriptor`），紧接着第 432 行 `NtCreateFile` 仍引用 `&attributes` 中的悬垂指针，间歇触发 `ERROR_UNKNOWN_REVISION`（`os error 1305`） | 改为借用 `if let Some(access) = &access` 延长生命周期至 `NtCreateFile` 返回后，并在 `Core::write_plugin_private` 规范化 `\\?\` 前缀；Windows 11 本机与 PR #43 `windows-2022` CI（`141382471227`）重测通过 | [ERR-031](modules/core.md#err-031) |
| **ERR-032** | `winstrata-desktop` / `packages/ui` | 严格 CSP `style-src 'self'` 拦截 `InkSwitch` Shadow DOM 内联 `<style>`、引导 `language` 步骤无选择器、`choose-location` 未同步写入 `gui.json` 且首次启动不跟随系统语言 | 抽离外部 `./moments.css` 与 `./shell.css`（保持严格 CSP）、新增 Windows/Unix `systemLocale` 自动跟随、顶部全局 `中文 / EN` 切换、引导第 1 步语言按钮及同步持久化（**PR 056**） | [ERR-032](modules/desktop.md#err-032) |
| **ERR-033** | `winstrata-desktop` / `packages/ui` | `packages/ui/build.mjs` 按括号分割丢失 Tailwind v4 `w-(--sidebar-width)`/`w-(--sidebar-width-icon)` 导致左侧遮挡与折叠竖排截断、`--radius` 与圆角长度单位冲突、不透明表面盖住 `.ws-backdrop` 且 Win32 默认显示白色标题栏 | 修复 `candidatesFrom` 括号保留、分离 `--ws-radius-px` 与长度 `--radius`、透明表面+折叠文字隐藏、实现 Win11 `WM_NCCALCSIZE`+DWM 亚克力透明窗体与方案 A 外观组件槽位工坊（**PR 057**） | [ERR-033](modules/desktop.md#err-033) |

*（除 `ERR-028` 外，历史已解决错误 `ERR-000`–`ERR-033` 永久保留于 [ERRORS.md](ERRORS.md) 供审计。）*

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
| **OI-034 / OI-063** | 提权非环回抓包（`strata.net`）及提权/特定硬件 SMART 透传（NVMe 管理员通道、RAID 控制器、USB 转接桥及 `/disks` GUI 界面） | 普通未提权用户实测通过；遭遇 `ERROR_ACCESS_DENIED` (5) 的裸通道或缺失属性如实标为 `inaccessible`/`unsupported`（`null`），绝不编造 `0`，待后续提权/硬件测试环境及 PR 042 界面闭合 | PR 042 / PR 048 / PR 049 | [OI-034](OPEN_ITEMS.md#oi-034)、[OI-063](OPEN_ITEMS.md#oi-063) |

### 3.2 按功能域汇总的尚未实现 / 部分实现事项

| 功能分类 | 关联条目 | 当前真实完成度 | 后续责任计划 |
|---|---|---|---|
| **资源监控、健康诊断与限额** | [OI-046](OPEN_ITEMS.md#oi-046)、[OI-047](OPEN_ITEMS.md#oi-047)、[OI-048](OPEN_ITEMS.md#oi-048)、[OI-051](OPEN_ITEMS.md#oi-051) | **PR 032** 已落实 `strata.disk` 磁盘健康、SMART 解析、三类写入分账及磁盘冷却/预算暂停/告警（[OI-050](OPEN_ITEMS.md#oi-050) 已在 Server 2022/Win11 关闭）；Windows GPU 与热传感读取（`OI-046`）、服务/驱动/存储统一健康快照与界面（`OI-047`）、存储清理预算节流及 GUI 刷新限额（`OI-051`）仍在后续计划中开放。 | PR 030 / 042 / 048 |
| **插件沙箱与语言运行时** | [OI-015](OPEN_ITEMS.md#oi-015)、[OI-019](OPEN_ITEMS.md#oi-019)、[OI-020](OPEN_ITEMS.md#oi-020)、[OI-045](OPEN_ITEMS.md#oi-045)、[OI-062](OPEN_ITEMS.md#oi-062) | ETW 与命令行完整采集、Windows JS/TS `node.exe` AppContainer（`ERR-028`）、运行时性能基线与 `strata.script` 脚本子进程 Windows AppContainer 隔离尚未完成。 | PR 015 / 027 / 048 |
| **后续插件与交互式前端页面** | [OI-005](OPEN_ITEMS.md#oi-005)、[OI-009](OPEN_ITEMS.md#oi-009)、[OI-035](OPEN_ITEMS.md#oi-035)、[OI-036](OPEN_ITEMS.md#oi-036)、[OI-044](OPEN_ITEMS.md#oi-044)、[OI-053](OPEN_ITEMS.md#oi-053)、[OI-054](OPEN_ITEMS.md#oi-054)、[OI-056](OPEN_ITEMS.md#oi-056)、[OI-059](OPEN_ITEMS.md#oi-059)、[OI-060](OPEN_ITEMS.md#oi-060)、[OI-063](OPEN_ITEMS.md#oi-063) | 计划 `033–047` 插件（签名/信任、依赖、应用、更新、安全、快照、规则、搜索、时间线、市场、MCP、救援）以及 `/network`、`/disks`、`/filters`、`/tags`、`/storage`、`/scripts` 完整交互页面均待按序实现（`OI-043` 已在 Server 2022 关闭）。 | PR 033–047 |
| **构建隔离与发布门禁自动化** | [OI-008](OPEN_ITEMS.md#oi-008)、[OI-010](OPEN_ITEMS.md#oi-010)、[OI-011](OPEN_ITEMS.md#oi-011)、[OI-061](OPEN_ITEMS.md#oi-061) | 目标三元组 `cargo tree` 自动断言、交付白名单、PE/ELF 异构导入扫描及排除 `docs/` 自动化门禁归口 PR 050。 | PR 050 |
| **端到端验收场景** | [E2E-01](OPEN_ITEMS.md#e2e-01) 至 [E2E-19](OPEN_ITEMS.md#e2e-19) | 全部 19 项 E2E 场景仍未全部关闭，须待交互界面（042）、负载压测（048）、Windows 10/11 回归（049）与交付检查（050）完成后逐项闭环。 | PR 033–050 |

---

<a id="section-4"></a>

## 4. 所有者后续确认与审批操作提示

1. 若本轮仅先检视与合并代码而不立即拍板上述开放项，**可直接对本 PR（及后续涉 `PLATFORM_ISOLATION.md` 的 PR）发表评论**：
   `Approve gate policy at <full head SHA>`
2. 您后续逐条确认 `OI-022`–`OI-027`、`OI-038` 或提供提权/Windows 10 测试条件后，按 [AG-60](../AGENTS.md#ag-60) 与 [AG-62](../AGENTS.md#ag-62) 将明确裁决写入 [OPEN_ITEMS.md](OPEN_ITEMS.md)、[STATUS.md](STATUS.md) 与本文件即可。
