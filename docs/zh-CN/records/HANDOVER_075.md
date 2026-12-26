# WinStrata 增量升级交接

[English](../../records/HANDOVER_075.md) · [批准方案](../roadmap/UPGRADE.md) · [进度](STATUS.md) · [未验收项](OPEN_ITEMS.md) · [错误记录](ERRORS.md)

## 从这里接手

截至 2026-12-18 UTC，[#81](https://github.com/zemeng5208/winstrata/pull/81)、[#82](https://github.com/zemeng5208/winstrata/pull/82)、[#83](https://github.com/zemeng5208/winstrata/pull/83) 依序合并。主线 `4f144e30e582c4f6370ce47e740407e50796967c` 与候选 `9a837dba` 的树和两个父提交一致。[实测](STATUS.md#pr-077)含 25 插件全开、分页、交替写入和界面复验。主线首次 Windows 停用 Net 失败，同提交复跑通过。

[078 / #85](https://github.com/zemeng5208/winstrata/pull/85) 已在 `6cabe54c` 通过候选与门禁，正常合并至 `41cdf9980e04315899cd14a925e66b81a55714ad`。候选与主线的树、两个父提交相同。[ERR-131](modules/core.md#err-131) 和 [ERR-137](modules/core.md#err-137) 已复测。[十项补测](STATUS.md#pr-078)均通过，主线 Windows 常规检查先后发现进程和服务暂停未等写盘。Linux 372 项通过。

[079 / #87](https://github.com/zemeng5208/winstrata/pull/87) 合并于 `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1`，与候选 `a499916e` 的树、父提交一致。[主线复验](STATUS.md#post-079)含 Windows 410 项、Linux 381 项、汇总和另 19 项。#86 已附复测证据关闭，原标签保留。

[080 / #88](https://github.com/zemeng5208/winstrata/pull/88) 已合并至 `9ecc0d8e3fd94f9bf4a6f9b05d174dc70f852fea`。[实际候选与主线](STATUS.md#post-080) 各 31 项通过，树及父提交一致。

[081 / #89](https://github.com/zemeng5208/winstrata/pull/89) 合并至 `c5303f35396d41591f6df23fb831538c97755ec5`。[候选及主线](STATUS.md#post-081)各 31 项通过。随后[082 / #91](https://github.com/zemeng5208/winstrata/pull/91) 更新第一方许可，主线为 `f95ee21ce9c15ea2271d1b6334798ca3e9b90b43`。保留第三方条款和此前发布的授权。

[083 / #92](https://github.com/zemeng5208/winstrata/pull/92) 已合并至 `a10b3c06f26f09d29d2671c973bff853396495e1`。[候选 40/40，主线 39/40](STATUS.md#post-083)。Windows 性能页手动模式恢复后漏读首帧，见 [ERR-160](modules/desktop.md#err-160)。

[084 / #93](https://github.com/zemeng5208/winstrata/pull/93) 正常合并至 `b5f403ae28d902e50c3d3957c5dc0e4aace320c2`。已核对候选树与双亲。[候选和主线各 46 项通过](STATUS.md#post-084)，确认手动模式恢复后的首帧，保留 WebView2 启动跟踪。

[085 / #95](https://github.com/zemeng5208/winstrata/pull/95) 正常合并至 `2a6d7db4867ee12284a28c10ad65c674902ced7f`。[候选与主线](STATUS.md#post-085)各 54 项通过。追加测试在主线复现[重选后旧页可读](modules/core.md#err-169)。保留 [#94 分支命名记录](ERRORS.md#err-167)。

[086 / #96](https://github.com/zemeng5208/winstrata/pull/96) 正常合并至 `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3`。核对了双亲和文件树。[候选和主线](STATUS.md#post-086)各通过 55/55，含 [ERR-168](modules/desktop.md#err-168)、[ERR-169](modules/core.md#err-169) 和 [ERR-170](modules/core.md#err-170)。

[087 / #97](https://github.com/zemeng5208/winstrata/pull/97) 正常合并至 `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9`。[候选 62/62，主线 60/62](STATUS.md#post-087)。复跑 [ERR-175](modules/desktop.md#err-175) 通过。[ERR-174](modules/desktop.md#err-174) 曾阻断后续功能合并。

[088 / #98](https://github.com/zemeng5208/winstrata/pull/98) 正常合并至 `120146bfcb934821e74bdeaa20b4aeefc18ab03c`。[修订候选和实际主线](STATUS.md#post-088) 均 62/62。36 次真实窗口正常退出和清理通过。原并发图请求失败的原因仍未知，保留客户端复测。

[089 / #99](https://github.com/zemeng5208/winstrata/pull/99) 正常合并至 `046ade268ed0e20d9bcc750be54399de4e708449`。[候选和实际主线](STATUS.md#post-089) 双亲与文件树一致，各通过 71/71（Windows 436、Ubuntu 403，各 18 次窗口退出）。

[090 / #100](https://github.com/zemeng5208/winstrata/pull/100) 正常合并至 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`。[候选和实际主线](STATUS.md#post-090) 双亲与文件树（`c2677e2b`）一致，各通过 80/80（Windows 441、Ubuntu 408，各 18 次窗口退出；保留首启 [ERR-147](modules/desktop.md#err-147) job `160150617575` 及同提交复跑 `160154183687` 6/6 通过记录）。

接续 [091](STATUS.md#pr-091) `pr/091-shared-disk-view`（[#101](https://github.com/zemeng5208/winstrata/pull/101)），复读 AG-65 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`。仅在 GitHub 托管机编译、测试和压测。保留本地工作、运行目录和旧暂存。独立验证脚本不进入产品。

### 实施清单 · 2026-12-25

每完成一个可核对步骤就更新进度。下列比例只表示相应清单的完成数。验收以[验收矩阵](../roadmap/ACCEPTANCE.md)与[未验收项](OPEN_ITEMS.md)为准。

- 077 完成 10/10（100%）。范围为增量开发清单，主线 Net 冲突已由 078 修复。
- [078 与 079](STATUS.md#post-079) 各完成 10/10（100%），含纠正后的主线关闭回归。
- [080](STATUS.md#post-080) 完成 10/10（100%），含受保护合并和主线复验。
- [081](STATUS.md#post-081) 完成 10/10（100%），含受保护合并和主线复验。
- [083、084](STATUS.md#post-084) 各完成 10/10（100%）。084 主线确认修复 [ERR-160](modules/desktop.md#err-160)。
- [085](STATUS.md#post-085) 和 [086](STATUS.md#post-086) 各完成 10/10（100%）。086 主线复验确认撤销再选择不会恢复旧的依赖页。
- [087](STATUS.md#post-087) 完成 10/10（100%）。主线的退出问题在 088 修复，并在实际主线复验。
- [088](STATUS.md#post-088) 完成 10/10（100%）。保留原退出期限、目录安全校验、服务覆盖和所有失败记录。
- [#98](https://github.com/zemeng5208/winstrata/pull/98) 首轮 60/62。已复查 [ERR-176](modules/core.md#err-176) 至 [ERR-180](modules/desktop.md#err-180)，含 [ERR-179](modules/strata-services.md#err-179) 服务查询及 [ERR-177](modules/strata-apps.md#err-177) 测试文件。089 保留退出、服务和测试修复。
- [089](STATUS.md#post-089) 完成 10/10（100%），含候选 71/71、受保护合并至 `046ade26` 与主线复验 71/71。
- [090](STATUS.md#post-090) 完成 10/10（100%），含候选 80/80、受保护合并至 `827a5b54` 与主线复验 80/80（保留 ERR-147 首启超时 `160150617575` 与同提交复跑 `160154183687` 6/6 通过）。
- [091](STATUS.md#pr-091) 完成 8/10（80%）。已完成 Disk/Pulse/Storage 共享只读预览、宿主内部 `preview-v1`、只读 `storage_policy::preview`、ERR-183 与 ERR-184 修复、双端 `WinStrata CI` 全绿、23/23 界面单测与 8/8 托管产物哈希一致、25 插件 9 阶段性能对照（48→24→8 收敛，208 评估/576 交付/0 写盘）及双语工程记录。接续对 [#101](https://github.com/zemeng5208/winstrata/pull/101) 执行全量 89/89 候选复验、门禁确认、受保护合并与主线复测。
- U03 的 072–077 已合并。长时交替写入、断电、迁移与 Windows 客户端仍在[未验收项](OPEN_ITEMS.md)。U04 两个消费者试点后继续[八类来源](OPEN_ITEMS.md#oi-067)。
- [升级清单](../roadmap/UPGRADE.md)中有主线增量的工作包为 U01 自身监测、U02 减写、U03 历史、U04 共享采集，共 4/11（36.4%）。完整验收 0/11。继续按前置关系推进 U04 共享采集、U05 保存策略与应用档案、U06 留存与恢复、U07 按需运行、U08 网络视图、U09 提供方与插件、U10 历史回放、U11 完整回归与交付。

### 操作顺序

1. 先读取 [项目规则](../AGENTS.md)、[平台隔离规范](../standards/PLATFORM_ISOLATION.md)、[升级方案](../roadmap/UPGRADE.md) 和本页顶部三份登记。沿现有代码升级。所有官方功能都要能从现有导航进入，直接复用官方组件、主题和布局，验证操作、错误提示、恢复与重开。
2. 计划 074 的 `2a50999` 修正了 Windows 测试目录重名。[同提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49201271639)通过。继续跟踪 [ERR-109](modules/strata-net.md#err-109)。保护开启时默认仅实时。077 支持从桌面按次开启加密保存。保留已有明文文件。回退时保留保护检查，或在受保护工作区停用 Pulse。
3. 复查 [计划 075](../roadmap/PLAN.md#pr-075) 的最终状态。先提交交接文档 `a27106c`，再提交实现 `65929cc`。写入只复制一份候选索引。查询按时间、序号和来源顺序返回，仍最多 4,096 条。[本地试验](STATUS.md#pr-075)查 64 条时暂存位置从 10,043 降到 64，查询耗时从 71.876 增至 76.770 毫秒。见[发行版对照](#comparison-075)。
4. 合并前核对完整候选树、父提交、阻塞项、Linux、Windows、汇总与合并策略检查。需要所有者决策的 PR 留在草稿。不得把测试分支合入产品，不直接推送主线。
5. [#81](https://github.com/zemeng5208/winstrata/pull/81) 的 `129a5f16` 在 Linux 超时。根因、修正和复测见 [ERR-110 至 ERR-112](modules/core.md#err-110)。检查 [Linux 默认状态目录、总览裁切和探针](modules/desktop.md#err-113)。[低频扫描](../architecture/PULSE.md#sensor-cadence) 不跨暂停，不补写缓存。用 GitHub 托管机跑编译、并发、界面和 25 插件全开对照，保留本地运行目录。

## 已有成果和测量口径

| 阶段 | 可复核内容 |
|---|---|
| 066–068 | [界面规则](../AGENTS.md#ui-completion)、[增量路线](../roadmap/UPGRADE.md)、设置中的[自身监控](STATUS.md#pr-068) |
| 069–071 | 进程树检查点、启动清单和服务摘要按变化保存。[Windows 同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49161617692)中，空闲每分钟进程逻辑写 97.797 → 3.432 MB，平均 CPU 0.434 → 0.357 核，合计 RSS 364.279 → 353.257 MB |
| 072–073 | 200 毫秒采样，每批最多 8 帧，循环检查 2 秒期限。复用写入进度，不跨批持有目录句柄。暂停等候采集线程确认。[早期会话对照](https://github.com/zemeng5208/winstrata/actions/runs/49198389990)早于句柄与暂停修正 |
| 074 | [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) 复核中英文、三主题、五种宽度、停止释放和无新增明文历史。[新版同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) 单独验证后台与尾批 |

后台短测使用 Windows Server 2022 Release，无 GUI，每秒核对 25 个插件均运行。22 个独立插件进程，另 3 项计入宿主。按需动作没有全部触发。窗口为 60 秒。RSS 可能重复计算共享页。进程逻辑写和整台虚拟机写都不能直接推算 SSD 磨损。

[修订版同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49200224256)只替换 Pulse，基线为已批量写入的 072。以下是两次空闲窗口的均值。每组均以旧、新、新、旧的顺序采样。不要跨机器合并计算降幅。

| 每个 60 秒窗口 | 072 基线 | 修订版 |
|---|---:|---:|
| 宿主及进程树平均 CPU（逻辑核） | 0.465 | 0.440 |
| 合计平均 RSS（MB） | 356.25 | 352.54 |
| 进程逻辑写入（MB） | 2.820 | 2.313 |
| 整台虚拟机写入（MB，含其他活动） | 9.657 | 20.305 |
| Pulse 进程逻辑读取（MB） | 0.982 | 0 |
| Pulse 进程逻辑写入（MB） | 1.290 | 1.273 |

四轮均在尾批未写完时停用 Pulse。重开后核对 27,657 个测量点的时间和值，全部匹配，其中修订版 13,713 个。新版两轮停用 Pulse 分别耗时 39.354 和 38.550 毫秒。

<a id="comparison-075"></a>

## 计划 075 合并树复测

[同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49263059905/job/151561669713) · [发行版用例和采样程序](https://github.com/zemeng5208/winstrata/tree/9e25eb18f8412e50c4da45c9707c7562d3776976/.github/scripts)。Windows Server 2022 10.0.20348，EPYC 7763，4 个逻辑核，内存 17,174.36 MB，Microsoft Virtual Disk。按 074、075、075、074 顺序运行，每轮用新工作区，每阶段预热 5 秒后采集 60 秒。每秒核对 25/25 运行。含宿主、22 个插件进程和 22 个控制台宿主。Trace、Registry、Env 在宿主内运行。无 GUI，部分按需操作空闲。

| 每窗口均值 | CPU 逻辑核 | 合计 RSS MB | 私有提交 MB | 进程逻辑读 / 写 MB | 虚拟机磁盘读 / 写 MB | 数据净增 MB |
|---|---:|---:|---:|---:|---:|---:|
| 空闲 074 | 0.459 | 355.41 | 178.13 | 150.525 / 2.276 | 0.053 / 7.719 | 1.252 |
| 空闲 075 | 0.445 | 355.07 | 178.33 | 150.142 / 2.264 | 1.577 / 11.668 | 1.248 |
| 历史 074 | 0.539 | 359.91 | 181.77 | 188.412 / 2.170 | 0.002 / 8.639 | 1.157 |
| 历史 075 | 0.537 | 360.43 | 182.98 | 186.901 / 2.618 | 0.049 / 9.167 | 1.170 |

每轮历史负载使用时间倒序的 10,043 条事件，查前 64 条共 300 次，追加 20 次。平均查询从 7.274 降至 6.768 毫秒。追加从 81.033 升至 82.258 毫秒，p95 按运行顺序为 136.525、161.065、175.683、169.113 毫秒。重开均值分别为 112.133 和 94.798 毫秒。重开后核实前 4,096 条顺序和全部追加值。四次主动停用后逐点核对时间、值与峰值，共 27,217 个 Pulse 测量点，其中 075 为 13,548 个。075 两轮停用 Pulse 耗时 39.853 和 55.616 毫秒。

历史负载下进程逻辑写入增加 0.448 MB，其中 0.446 MB 来自进程监控插件。观察到进程树替换次数依次为 2、4、2、2。各轮 Pulse 逻辑写入约 1.22 MB。MB 按 10⁶ 字节。合计 RSS 可能重复计算共享页。进程计数包含管道。虚拟机计数包含系统活动和延后落盘。SSD 闪存物理写入量和磨损未知。短时全开数据与常规后台目标、Windows 客户端验收分列。另见 [Linux 对照前提](modules/core.md#err-117)与 [Windows 资源检查](modules/desktop.md#err-116)。

## 剩余工作与边界

- 主线首轮 Linux 检查遇到[短批次断言失败](modules/core.md#err-110)和[受保护启动超时](modules/core.md#err-111)，[原提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2)通过。075 依据已提交的指标数核对短批次恢复，并保留原有超时门槛。

- 优先跟进 [ERR-104](modules/desktop.md#err-104) 至 [ERR-108](modules/core.md#err-108)，尤其是 Windows 控制文件共享、保护状态、暂停确认和正常退出。强制终止仍可能丢失最后一批。
- 076 的[历史检索](../architecture/FRONTEND.md#saved-history)有双向对象页、事件页、缺口与关联。复查 [ERR-118](ERRORS.md#err-118) 至 [ERR-122](ERRORS.md#err-122) 和 [E2E-09](OPEN_ITEMS.md#e2e-09)。下一步在同一保护边界内处理 Pulse 加密归档、既有明文保留、强退、多写入者与客户端长测。
- U01/U02 的按需插件覆盖、客户端、长测、退出成本和设备计数仍按[验收矩阵](../roadmap/UPGRADE.md#delivery)跟进。U04–U11 沿已批方案继续，保留实时二维网络图与独立三维历史图的分工。
- 本地计数探针保存在 `bench/u03-writer-probe` 和 `bench/u03-history-probe`。Windows 采样在 `bench/u03-session`，WebView2 验证在 `bench/u03-vault-webview`。只用于复现。不要把探针、原始日志、密钥或构建缓存带入发行版。
