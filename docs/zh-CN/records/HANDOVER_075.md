# WinStrata 增量升级交接

[English](../../records/HANDOVER_075.md) · [批准方案](../roadmap/UPGRADE.md) · [进度](STATUS.md) · [未验收项](OPEN_ITEMS.md) · [错误记录](ERRORS.md)

## 从这里接手

截至 2026-12-14 UTC，已核验主线为 [#80](https://github.com/zemeng5208/winstrata/pull/80) 合并提交 `01703800f80fd4ded99fec20d083cc61434099a9`，[主线检查](https://github.com/zemeng5208/winstrata/actions/runs/49251562506)复跑通过。接手时先核对远端主分支、后续 PR 最新提交及其检查。计划编号和 GitHub PR 编号不同。

1. 先读取 [项目规则](../AGENTS.md)、[平台隔离规范](../standards/PLATFORM_ISOLATION.md)、[升级方案](../roadmap/UPGRADE.md) 和本页顶部三份登记。沿现有代码升级。所有官方功能都要能从现有导航进入，直接复用官方组件、主题和布局，验证操作、错误提示、恢复与重开。
2. 计划 074 的 `2a50999` 修正了 Windows 测试目录重名。[同提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49201271639)通过。继续跟踪 [ERR-109](modules/strata-net.md#err-109)。保护开启时 Pulse 只提供实时读数。保留已有明文文件。回退时保留保护检查，或在受保护工作区停用 Pulse。
3. 核对 [计划 075](../roadmap/PLAN.md#pr-075) 的最终状态。先提交交接文档 `a27106c`，再提交实现 `65929cc`。写入只复制一份候选索引。查询按时间、序号和来源顺序返回，仍最多 4,096 条。[本地试验](STATUS.md#pr-075)查 64 条时暂存位置从 10,043 降到 64，查询耗时从 71.876 增至 76.770 毫秒。需复核发行版延迟。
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

## 剩余工作与边界

- 主线首轮 Linux 检查遇到[短批次断言失败](modules/core.md#err-110)和[受保护启动超时](modules/core.md#err-111)，[原提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2)通过。075 依据已提交的指标数核对短批次恢复，并保留原有超时门槛。

- 优先跟进 [ERR-104](modules/desktop.md#err-104) 至 [ERR-108](modules/core.md#err-108)，尤其是 Windows 控制文件共享、保护状态、暂停确认和正常退出。强制终止仍可能丢失最后一批。
- U03 后续要消除检索只查看前 4,096 条的限制，验证分页、历史大库、多写入者重放、加密归档及旧文件保留。不得将单次筛选优化当作分页已交付。
- U01/U02 的按需插件覆盖、客户端、长测、退出成本和设备计数仍按[验收矩阵](../roadmap/UPGRADE.md#delivery)跟进。U04–U11 沿已批方案继续，保留实时二维网络图与独立三维历史图的分工。
- 本地计数探针保存在 `bench/u03-writer-probe` 和 `bench/u03-history-probe`。Windows 采样在 `bench/u03-session`，WebView2 验证在 `bench/u03-vault-webview`。只用于复现。不要把探针、原始日志、密钥或构建缓存带入发行版。
