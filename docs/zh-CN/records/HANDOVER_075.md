# WinStrata 增量升级交接

[English](../../records/HANDOVER_075.md) · [批准方案](../roadmap/UPGRADE.md) · [进度](STATUS.md) · [未验收项](OPEN_ITEMS.md) · [错误记录](ERRORS.md)

## 从这里接手

2026-12-14 UTC，交接时已核验的主线是 [#79](https://github.com/zemeng5208/winstrata/pull/79) 合并提交 `df8fbf55bbdff34037a9cbd8f7604922086c1e7c`。[主线检查](https://github.com/zemeng5208/winstrata/actions/runs/49200710343) 已通过。后续以远端主分支、对应 PR 最新提交及其检查结果为准。计划编号和 GitHub PR 编号不同。

1. 先读取 [项目规则](../AGENTS.md)、[平台隔离规范](../standards/PLATFORM_ISOLATION.md)、[升级方案](../roadmap/UPGRADE.md) 和本页顶部三份登记。沿现有代码升级。所有官方功能都要能从现有导航进入，直接复用官方组件、主题和布局，验证操作、错误提示、恢复与重开。
2. 先核对 [#80](https://github.com/zemeng5208/winstrata/pull/80) 的 `pr/074-pulse-protection`。交接时最新提交 `2a50999`，已修正 Windows 并发测试目录重名。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49201271639) 与合并后检查均以实际结果为准。保护开启时 Pulse 只提供实时读数。已有明文文件保留，不得自动删除。回退时保留保护检查，或在受保护工作区停用 Pulse。
3. 再核对 `pr/075-bounded-history`。它在 074 上继续，提交时先记录交接，再保存代码。写入只复制一份候选索引。跨来源查询用标准库堆保留所需位置，按时间、序号、来源顺序返回。单次查询仍最多 4,096 条。重开、相同时间、范围、空查询、提交中途失败均需通过验证。
4. 合并前核对完整候选树、父提交、阻塞项、Linux、Windows、汇总与合并策略检查。需要所有者决策的 PR 留在草稿。不得把测试分支合入产品，不直接推送主线。

## 已有成果和测量口径

| 阶段 | 可复核内容 |
|---|---|
| 066–068 | [界面规则](../AGENTS.md#ui-completion)、[增量路线](../roadmap/UPGRADE.md)、设置中的[自身监控](STATUS.md#pr-068) |
| 069–071 | 进程树检查点、启动清单和服务摘要按变化保存。[Windows 同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49161617692)中，空闲每分钟进程逻辑写 97.797 → 3.432 MB，平均 CPU 0.434 → 0.357 核，合计 RSS 364.279 → 353.257 MB |
| 072–073 | 200 毫秒采样，每批最多 8 帧，循环检查 2 秒期限。复用写入进度，不跨批持有目录句柄。暂停等候采集线程确认。[早期会话对照](https://github.com/zemeng5208/winstrata/actions/runs/49198389990)早于句柄与暂停修正 |
| 074 | [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) 复核中英文、三主题、五种宽度、停止释放和无新增明文历史。[新版同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) 单独验证后台与尾批 |

后台短测使用 Windows Server 2022 Release，无 GUI，每秒核对 25 个插件均运行。22 个独立插件进程，另 3 项计入宿主。按需动作没有全部触发。窗口为 60 秒。RSS 可能重复计算共享页。进程逻辑写和整台虚拟机写都不能直接推算 SSD 磨损。

## 剩余工作与边界

- 优先跟进 [ERR-104](modules/desktop.md#err-104) 至 [ERR-108](modules/core.md#err-108)，尤其是 Windows 控制文件共享、保护状态、暂停确认和正常退出。强制终止仍可能丢失最后一批。
- U03 后续要消除检索只查看前 4,096 条的限制，验证分页、历史大库、多写入者重放、加密归档及旧文件保留。不得将单次筛选优化当作分页已交付。
- U01/U02 的按需插件覆盖、客户端、长测、退出成本和设备计数仍按[验收矩阵](../roadmap/UPGRADE.md#delivery)跟进。U04–U11 沿已批方案继续，保留实时二维网络图与独立三维历史图的分工。
- 本地计数探针保存在 `bench/u03-writer-probe` 和 `bench/u03-history-probe`。Windows 采样在 `bench/u03-session`，WebView2 验证在 `bench/u03-vault-webview`。只用于复现。不要把探针、原始日志、密钥或构建缓存带入发行版。
