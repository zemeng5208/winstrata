# 项目进度与工程记录

[English](../../records/STATUS.md) · [未验收事项](OPEN_ITEMS.md) · [错误登记](ERRORS.md) · [文档索引](../INDEX.md)

STATUS.md 是进度和决策记录。它不是未验收事项登记，也不是错误登记。那两份记录由 [AG-62](../AGENTS.md#ag-62) 和 [AG-63](../AGENTS.md#ag-63) 要求。

<a id="pr-095"></a>

## 2026-12-27 · 095 · 原生插件、启动项、总览和状态读取

在 [094 主线](#post-094)上按 [U04](../roadmap/UPGRADE.md#collection) 增量改进。已复读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `603452260a99e6f36aa8759e0b59933069f9e0f9`。仅在 GitHub 托管机测试。沿用获批的日志、压缩、提交时机和恢复语义。

Windows 原生插件使用显式管道和原有作业隔离，避免额外控制台进程。快捷方式只读必要字段。每个启动项范围独立限制为 1024 项和 512 KiB 计费内容，复核当前读取权、文件身份、通知与元数据，无法验证时读原件。Linux 采集路径不变。 [启动项复验](https://github.com/zemeng5208/winstrata/actions/runs/52090277556) · Windows 25 · Ubuntu 18.

总览复用原卡片和主题，忙碌时显示加载器，静止与隐藏时停掉无意义的动画。停采时按真实已用量与提醒阈值显示回退条。 [从总览打开存储与性能](https://github.com/zemeng5208/winstrata/actions/runs/52089907075) · Windows / Ubuntu × 2 种语言 × 3 种主题 × 6 档宽度。

### 25 插件试验 · 状态读取修复前

同一正式窗口负载，桌面 24 项与独立空载救援宿主并行，救援不接收调用。与 094 候选的 300 秒结果相比，平均核数从 1.822 降至 1.002，工作集从 788.160 降至 440.544 MB，私有内存从 393.611 降至 207.884 MB。额外控制台从 22 个降至零。

[Windows Server 2022 实测](https://github.com/zemeng5208/winstrata/actions/runs/52090460602) · 4 逻辑核 · 17174.36 MB RAM · 300.016 s · 301 次采样

| 进程组 | CPU 秒 | 平均核数 | 平均驻留 MB | 平均专用 MB | 逻辑读 MB | 逻辑写 MB |
|---|---:|---:|---:|---:|---:|---:|
| 宿主 | 4.0156 | 0.0134 | 20.9458 | 8.2716 | 22.6737 | 0.9369 |
| WebView2 | 184.1406 | 0.6138 | 316.2554 | 170.256 | 125.1695 | 125.5736 |
| 插件与运行时 | 112.3906 | 0.3746 | 103.3431 | 29.3563 | 3.1619 | 3.1522 |
| 合计 | 300.547 | 1.002 | 440.544 | 207.884 | 151.005 | 129.663 |

| 阶段 | 直接写入 MB，工作区 / 浏览器 | 同目录分页写入 MB，工作区 / 浏览器 | 进程其他位置写入 MB |
|---|---:|---:|---:|
| 启动 | 0.374791 / 0.991275 | 0.336534 / 0.74791 | 0.099552 |
| 观察 | 0.284302 / 0.5187 | 1.118861 / 0.808895 | 0 |
| 退出 | 0.002539 / 0.029793 | 0.013661 / 0.029025 | 0.011306 |

观察期工作区与浏览器目录净增 0.233572 / 1.5007 MB。整机磁盘读写为 344.987 / 128.398 MB。逻辑计数含 IPC，分页可能与应用写入重叠，整机含其他活动，三者不能加总或换算成 SSD 磨损。

文件计量使用单个 Kernel-File 会话。控制文件 4,096 B，18 次完成写共 69,755 B。单列未映射目标和系统写，退出时核对进程与临时目录清理。

观察期内，性能序列、事务日志、网络统计、峰值、采样序号的直接写入依次为 0.185412 / 0.048144 / 0.045808 / 0.004362 / 0.000576 MB。

[早期一小时测试 · 未通过](https://github.com/zemeng5208/winstrata/actions/runs/52087868109) · 4 逻辑核，17174.36 MB 内存，3600.015 秒，4183.75 CPU 秒，平均 1.162 核，工作集 328.120 MB，私有内存 212.518 MB。逻辑读写 3629.684 / 1288.820 MB，整机磁盘读写 44.393 / 288.461 MB。工作区和浏览器直接写 3.313981 / 0.345473 MB，分页写 12.687063 / 0.698016 MB，目录净增 2.739087 / 1.381395 MB。按小时重复折算前两项直接写共 87.83 MB/日，另有 0.055 MB/日其他目标，启动和退出一次约 1.57 MB。短测反复冷启动的折算值更高。均为估计，不能推断 SSD 磨损。

[ERR-218](ERRORS.md#err-218) 第 3370–3385 秒读取 18.75 MiB。日志每次增长均可触发标记全量回放。改用[历史提交校验](../architecture/CORE-STORAGE.md#marker-refresh)。 [双端各 15 项引导和 8 项共享索引测试通过](https://github.com/zemeng5208/winstrata/actions/runs/52121779929)，含明文与加密工作区重开后的逐点核对和异常尾部恢复。 [原版本读取分类](https://github.com/zemeng5208/winstrata/actions/runs/52121092254) · [修复后一小时复测](https://github.com/zemeng5208/winstrata/actions/runs/52122008801)。候选、主线及 [OI-067](OPEN_ITEMS.md#oi-067)、[OI-068](OPEN_ITEMS.md#oi-068) 分别跟踪。

### U07-A 的独立托盘试验和选择

[5 分钟释放](https://github.com/zemeng5208/winstrata/actions/runs/52090436089) · [立即释放](https://github.com/zemeng5208/winstrata/actions/runs/52090411424)。各用 Windows Server 2022、4 逻辑核、17174.36 MB 内存、25 插件和正式 WebView2，运行 600 秒。分别隐藏 55 秒和 360 秒，静置期间界面请求增量均为零。

| 释放策略 | CPU 秒 / 平均核数 | 平均工作集 / 私有 MB | 逻辑读 / 写 MB | 工作区 / 浏览器直接写 MB | 整机读 / 写 MB | 短时 / 长时隐藏工作集 MB | 重开到新读数 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| 300 s | 305.844 / 0.510 | 352.232 / 159.647 | 110.758 / 87.249 | 0.504476 / 2.048120 | 15.408 / 85.679 | 440.119 / 121.763 | 289 / 473 |
| 0 s | 350.172 / 0.584 | 242.119 / 87.857 | 96.277 / 72.445 | 0.509100 / 3.541869 | 13.870 / 85.646 | 126.996 / 121.115 | 596 / 622 |

2026-12-27 产品负责人选择默认 5 分钟、可选立即释放。隐藏即停绘和轮询，保护未保存内容和授权流程。此处仅记录决定和试验，功能归 U07-A。[ERR-216](ERRORS.md#err-216) 保留至对应候选和主线复验。

<a id="post-094"></a>

## 2026-12-27 · 094 合并复验

[#104](https://github.com/zemeng5208/winstrata/pull/104) · `cdf76fb179c067d782262007ae0904c3d6faec0f` · [合并策略通过](https://github.com/zemeng5208/winstrata/actions/runs/52090492793) · 普通合并，候选和主线文件树一致。

### 实际合并候选 · 106/106 + 2/2

`8d9120adfe9b272ca38d3ba1fbd7f4ad3086b05b` · 文件树 `5b0c3e35c5ca211d9a82a2174ccaeb1be26a38b9`

[工作区](https://github.com/zemeng5208/winstrata/actions/runs/52087284770) · [产物与历史](https://github.com/zemeng5208/winstrata/actions/runs/52087463822) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/52087456382) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/52087438186) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52087492796) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/52087476522) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/52087446244) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/52087416238) · [资源](https://github.com/zemeng5208/winstrata/actions/runs/52087436267) · [磁盘](https://github.com/zemeng5208/winstrata/actions/runs/52087414346) · [服务与启动项](https://github.com/zemeng5208/winstrata/actions/runs/52087404015) · [网络](https://github.com/zemeng5208/winstrata/actions/runs/52087484708) · [原窗口检查](https://github.com/zemeng5208/winstrata/actions/runs/52087370466) · [25 插件窗口](https://github.com/zemeng5208/winstrata/actions/runs/52087371253) · [插件市场](https://github.com/zemeng5208/winstrata/actions/runs/52087378899)

Windows 476 · Ubuntu 441 · [双语复核](https://github.com/zemeng5208/winstrata/actions/runs/52087660190)覆盖 15 个变更文件、95 个计划编号、18 条错误和 142 个新增链接，合并规则测试 9 项通过。

三台托管机各完成六轮托盘恢复与一轮实时轮询。21 次浏览器退出均释放，耗时 215–790 毫秒，中位 412 毫秒。

两轮原窗口检查及以下文件测量均通过 13/13 项。使用正式 WebView2 配置和主动轮询，桌面 24 个监控与独立空载救援宿主同时运行。核实 22 个外部进程及三个进程内采集器，产品救援始终关闭。

[Windows Server 2022 实测](https://github.com/zemeng5208/winstrata/actions/runs/52087379179) · 4 逻辑核 · 17174.36 MB RAM · 300 s · 301 次采样

| 进程组 | CPU 秒 | 平均核数 | 平均驻留 MB | 平均专用 MB | 逻辑读 MB | 逻辑写 MB |
|---|---:|---:|---:|---:|---:|---:|
| 宿主 | 4.0781 | 0.0136 | 20.6315 | 8.3461 | 22.2534 | 0.9369 |
| WebView2 | 395.2031 | 1.3173 | 317.829 | 172.7437 | 440.721 | 441.125 |
| 插件与运行时 | 147.2031 | 0.4907 | 449.6999 | 212.5213 | 752.2675 | 3.1509 |
| 合计 | 546.484 | 1.822 | 788.16 | 393.611 | 1215.242 | 445.213 |

| 阶段 | 直接写入 MB，工作区 / 浏览器 | 同目录分页写入 MB，工作区 / 浏览器 | 进程其他位置写入 MB |
|---|---:|---:|---:|
| 启动 | 0.374815 / 0.991267 | 0.331056 / 0.468307 | 0.099552 |
| 观察 | 0.283425 / 0.518692 | 1.101724 / 0.849845 | 0 |
| 退出 | 0.002155 / 0.02979 | 0.018719 / 0.029022 | 0.011306 |

观察期工作区与浏览器目录净增 0.231606 / 1.500699 MB。整机磁盘读写为 33.482 / 350.469 MB。逻辑计数含 IPC，分页可能与应用写入重叠，整机含其他活动，三者不能加总或换算成 SSD 磨损。

文件计量使用单个 Kernel-File 会话。控制文件 4,096 B，18 次完成写共 69,755 B。单列未映射目标和系统写，退出时核对进程与临时目录清理。

观察期内，性能序列、事务日志、网络统计、峰值、采样序号的直接写入依次为 0.184262 / 0.047328 / 0.045814 / 0.005457 / 0.000564 MB。

### 合并后的主线 · 106/106 + 2/2

`907394fc7d8d6086a4ba56712a85cef44c96b769` · 文件树 `5b0c3e35c5ca211d9a82a2174ccaeb1be26a38b9`

[工作区](https://github.com/zemeng5208/winstrata/actions/runs/52090580459) · [产物与历史](https://github.com/zemeng5208/winstrata/actions/runs/52090773512) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/52090765353) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/52090747296) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52090793493) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/52090765165) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/52090735094) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/52090689853) · [资源](https://github.com/zemeng5208/winstrata/actions/runs/52090739900) · [磁盘](https://github.com/zemeng5208/winstrata/actions/runs/52090690549) · [服务与启动项](https://github.com/zemeng5208/winstrata/actions/runs/52090706693) · [网络](https://github.com/zemeng5208/winstrata/actions/runs/52090792032) · [原窗口检查](https://github.com/zemeng5208/winstrata/actions/runs/52090671509) · [25 插件窗口](https://github.com/zemeng5208/winstrata/actions/runs/52090675143) · [插件市场](https://github.com/zemeng5208/winstrata/actions/runs/52090665570)

Windows 476 · Ubuntu 441 · [双语复核](https://github.com/zemeng5208/winstrata/actions/runs/52090673250)覆盖 15 个变更文件、95 个计划编号、18 条错误和 142 个新增链接，合并规则测试 9 项通过。

三台托管机各完成六轮托盘恢复与一轮实时轮询。21 次浏览器退出均释放，耗时 216–776 毫秒，中位 378 毫秒。

两轮原窗口检查及以下文件测量均通过 13/13 项。使用正式 WebView2 配置和主动轮询，桌面 24 个监控与独立空载救援宿主同时运行。核实 22 个外部进程及三个进程内采集器，产品救援始终关闭。

[Windows Server 2022 实测](https://github.com/zemeng5208/winstrata/actions/runs/52090670146) · 4 逻辑核 · 17174.36 MB RAM · 300 s · 301 次采样

| 进程组 | CPU 秒 | 平均核数 | 平均驻留 MB | 平均专用 MB | 逻辑读 MB | 逻辑写 MB |
|---|---:|---:|---:|---:|---:|---:|
| 宿主 | 4.1875 | 0.014 | 20.7885 | 8.604 | 22.2833 | 0.9344 |
| WebView2 | 395.5156 | 1.3184 | 317.0152 | 172.1125 | 529.1223 | 529.4181 |
| 插件与运行时 | 135.1094 | 0.4504 | 350.9136 | 171.9922 | 759.5339 | 3.1475 |
| 合计 | 534.813 | 1.783 | 688.717 | 352.709 | 1310.939 | 533.5 |

| 阶段 | 直接写入 MB，工作区 / 浏览器 | 同目录分页写入 MB，工作区 / 浏览器 | 进程其他位置写入 MB |
|---|---:|---:|---:|
| 启动 | 0.374826 / 1.127049 | 0.342036 / 0.859879 | 0.099548 |
| 观察 | 0.279055 / 0.382901 | 1.095289 / 0.681322 | 0 |
| 退出 | 0.002282 / 0.029792 | 0.008577 / 0.049504 | 0.011306 |

观察期工作区与浏览器目录净增 0.229794 / 1.393172 MB。整机磁盘读写为 10.931 / 62.594 MB。逻辑计数含 IPC，分页可能与应用写入重叠，整机含其他活动，三者不能加总或换算成 SSD 磨损。

文件计量使用单个 Kernel-File 会话。控制文件 4,096 B，18 次完成写共 69,755 B。单列未映射目标和系统写，退出时核对进程与临时目录清理。

观察期内，性能序列、事务日志、网络统计、峰值、采样序号的直接写入依次为 0.182722 / 0.047056 / 0.045809 / 0.002908 / 0.00056 MB。

<a id="pr-094"></a>

## 2026-12-27 · 计划 094 · 真实窗口与文件读写验收

2026-12-27 UTC 按 [AG-60](../AGENTS.md#ag-60) 单独批准，在 [093](#post-093) 后以独立规范 PR 提交。基线 `eb20cb3f6012b4932006031027b058b12d5cf52f`。已复读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `603452260a99e6f36aa8759e0b59933069f9e0f9`。

[AG-18](../standards/TESTING.md#ag-18) 原已要求可比的资源实测，[AG-37](../standards/TESTING.md#ag-37) 原已要求真实 Windows 交互。两项分别验收时，无头基准遗漏了 [ERR-196](ERRORS.md#err-196) 和 [ERR-200](ERRORS.md#err-200) 中的 WebView2 缓存活动。重复覆盖可以不改变文件大小。

发布候选和涉及运行时、I/O 或 GUI 的改动，须在正式 WebView2 主动轮询时并行运行全 25 插件，救援独立空载，分项核算 CPU、内存和读写，核实退出清理。保留原有计量和错误规则。主要代价是增加 Windows 托管验证时间。配套仅扩展路线图顺序断言，不改产品、依赖、权限、存储策略或压缩算法。

本轮升级的构建、测试和性能实验使用 GitHub 托管机，不在开发电脑上运行测试负载。托管 Windows Server 未覆盖的 Windows 10/11 客户端矩阵及长期测量保留在 [OI-068](OPEN_ITEMS.md#oi-068)。

<a id="post-093"></a>

### 093 合并候选与主线复验 · 2026-12-27 UTC

[#103](https://github.com/zemeng5208/winstrata/pull/103) 的候选与主线具有相同的两个父提交和文件树。 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` + `634a987b0cf520714f91f8c7d173c33102dac64f` · `4599d357bab19bfa2e73f552d3aee87883ce0865`

#### 实际合并候选 · 106/106

`d42a2661251c7a1c8e5bc6c4efdffdd1e71ffe9e` · [网络锁定](https://github.com/zemeng5208/winstrata/actions/runs/51970536709) · [插件界面](https://github.com/zemeng5208/winstrata/actions/runs/51970306517) · [原窗口门槛](https://github.com/zemeng5208/winstrata/actions/runs/51970241334) · [窗口和全 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51970281772)

三个写盘用例的浏览器释放耗时分别为 246、240、231 ms。正式窗口和 25 插件用例各通过 13/13 项，稳态 HTTP 缓存 0 B。桌面托管 24 项，独立工作区并行运行空载救援，无救援请求。46 次核对 22 个进程外 PID 和 3 个进程内采集器。Windows Server 2022，4 逻辑核、17174.36 MB 内存，45 秒。CPU 81.672 秒，平均 1.815 核，平均 RSS 合计 879.94 MB，专用提交 391.742 MB，进程逻辑读写 164.44 / 50.651 MB，整机磁盘读写 0.225 / 5.575 MB。工作区结束快照 72162 B，临时配置在退出后清理。

**合并候选 · 原回归组 100/100** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51970159870) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51970443174) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51970252215) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51970294334) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51970514304) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51970325633) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51970350045) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51970380412) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51970490074) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51970466503) · [服务和启动项](https://github.com/zemeng5208/winstrata/actions/runs/51970415124)。Windows 通过 476 项，Ubuntu 通过 441 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 330～1024 毫秒，中位 466 毫秒。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/51970415124/job/160683797384) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.125 | 22.156 | 0.369 | 9.213 | 0.483 | 0.514 | 357.689 | 358.978 | 174.351 | 151.496 | 0.048 | 0.116 | 4.089 | 0.047 |
| one | 60.119 | 24.094 | 0.401 | 10.019 | 0.515 | 0.593 | 360.659 | 361.845 | 177.067 | 182.299 | 26.916 | 0.324 | 3.547 | 0.047 |
| two | 60.121 | 23.281 | 0.387 | 9.681 | 0.484 | 0.499 | 361.649 | 362.742 | 178.554 | 167.704 | 13.948 | 8.482 | 9.688 | 0.047 |
| six | 60.120 | 23.359 | 0.389 | 9.714 | 0.499 | 0.546 | 362.080 | 363.241 | 179.289 | 157.618 | 4.988 | 1.033 | 6.404 | 0.047 |
| six2 | 60.124 | 22.375 | 0.372 | 9.304 | 0.515 | 0.561 | 363.282 | 364.442 | 180.671 | 157.620 | 4.988 | 0.401 | 3.342 | 0.047 |
| two2 | 60.134 | 24.375 | 0.405 | 10.134 | 0.546 | 0.577 | 364.433 | 365.261 | 182.081 | 167.775 | 13.948 | 0.033 | 3.416 | 0.046 |
| one2 | 60.121 | 25.906 | 0.431 | 10.772 | 0.546 | 0.593 | 364.240 | 365.052 | 181.235 | 181.743 | 26.915 | 0.000 | 3.297 | 0.046 |
| burst | 60.127 | 27.688 | 0.460 | 11.512 | 0.577 | 0.640 | 364.836 | 365.707 | 181.908 | 187.101 | 29.687 | 3.163 | 7.414 | 0.046 |
| paired | 60.136 | 26.859 | 0.447 | 11.166 | 0.577 | 0.577 | 366.426 | 367.268 | 183.150 | 194.190 | 38.607 | 0.061 | 4.022 | 0.046 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=450613 p95_us=651567 max_us=702580`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=58337 all_us=1198560 verified 2802 actual memory points and reopened settings`

#### 合并后主线 · 106/106

`eb20cb3f6012b4932006031027b058b12d5cf52f` · [网络锁定](https://github.com/zemeng5208/winstrata/actions/runs/52049156475) · [插件界面](https://github.com/zemeng5208/winstrata/actions/runs/52049074249) · [原窗口门槛](https://github.com/zemeng5208/winstrata/actions/runs/52049074948) · [窗口和全 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/52049071784)

三个写盘用例的浏览器释放耗时分别为 222、212、216 ms。正式窗口和 25 插件用例各通过 13/13 项，稳态 HTTP 缓存 0 B。桌面托管 24 项，独立工作区并行运行空载救援，无救援请求。46 次核对 22 个进程外 PID 和 3 个进程内采集器。Windows Server 2022，4 逻辑核、17174.36 MB 内存，45.016 秒。CPU 83.563 秒，平均 1.856 核，平均 RSS 合计 778.901 MB，专用提交 351.36 MB，进程逻辑读写 173.373 / 58.921 MB，整机磁盘读写 3.576 / 15.589 MB。工作区结束快照 72142 B，临时配置在退出后清理。

**合并主线 · 原回归组 100/100** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/52048993719) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/52049145684) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/52049140702) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/52049126115) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/52049164103) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/52049154366) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/52049131221) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/52049101263) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/52049116081) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/52049099587) · [服务和启动项](https://github.com/zemeng5208/winstrata/actions/runs/52049089243)。Windows 通过 476 项，Ubuntu 通过 441 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 333～860 毫秒，中位 409 毫秒。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/52049089243/job/160935599920) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.095 | 18.188 | 0.303 | 7.566 | 0.359 | 0.406 | 356.960 | 358.167 | 174.675 | 153.173 | 0.048 | 10.547 | 30.301 | 0.046 |
| one | 60.093 | 19.516 | 0.325 | 8.119 | 0.406 | 0.468 | 360.050 | 361.038 | 177.330 | 184.011 | 26.949 | 0.377 | 5.112 | 0.046 |
| two | 60.094 | 18.422 | 0.307 | 7.664 | 0.374 | 0.437 | 361.048 | 362.164 | 178.377 | 169.399 | 13.965 | 0.172 | 3.260 | 0.047 |
| six | 60.096 | 18.391 | 0.306 | 7.651 | 0.390 | 0.468 | 361.370 | 362.750 | 178.857 | 160.419 | 4.993 | 334.432 | 94.209 | 0.044 |
| six2 | 60.094 | 17.594 | 0.293 | 7.319 | 0.359 | 0.390 | 362.849 | 364.163 | 180.773 | 159.301 | 4.992 | 8.569 | 10.348 | 0.046 |
| two2 | 60.087 | 18.875 | 0.314 | 7.853 | 0.406 | 0.421 | 363.437 | 364.827 | 181.538 | 169.399 | 13.966 | 1.126 | 4.035 | 0.047 |
| one2 | 60.086 | 19.266 | 0.321 | 8.016 | 0.421 | 0.452 | 362.898 | 363.667 | 180.351 | 184.014 | 26.950 | 0.274 | 3.949 | 0.046 |
| burst | 60.088 | 19.375 | 0.322 | 8.061 | 0.453 | 0.499 | 363.170 | 364.331 | 180.781 | 188.268 | 29.724 | 0.000 | 3.138 | 0.047 |
| paired | 60.092 | 19.453 | 0.324 | 8.093 | 0.468 | 0.499 | 365.029 | 365.937 | 182.999 | 195.353 | 38.656 | 0.356 | 3.244 | 0.047 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=318244 p95_us=467306 max_us=539000`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=42551 all_us=693999 verified 2823 actual memory points and reopened settings`

两次复验都从插件中心走通范围设置、启用、重载、停用，Windows 24 项、Linux 21 项。两种语言、三套主题、390～1340 像素六种宽度。救援重载返回 403，其他实例与权限不变。没有再生成两份明文 Pulse 文件。仅两种缓存温度允许保留旧实测时间，历史仅计新实测点。证据覆盖 [ERR-196 至 ERR-207](ERRORS.md#err-196)。进程逻辑写包含 IPC，整机磁盘计数含系统活动，结束快照不能推算覆盖写或物理磨损。长期归因及客户端验收见 [OI-068](OPEN_ITEMS.md#oi-068)。

<a id="pr-093"></a>

## 2026-12-26 · 计划 093 · GUI 磁盘写风暴修复、Pulse/Core 冗余读写清理、全 24 插件接入与热重载

基于已合并并完成核验的 PR #102 / 计划 092 主线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`（头提交 `4e9fb7748b21cc52bebda25fec01fc9b768f7472`）在 `pr/093-gui-write-storm-and-all-plugins` 开发。修改前已按修订 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` 主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md)。

Windows 11 本机实测分析（`session_092`：Windows 11 家庭版 Build 26200、i7-13650HX 20 逻辑核、15.6 GB 内存、WD PC SN560 1 TB，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472` run `51931341454`，`156.27 s` / 150 个 1 Hz 采样）暴露五项缺陷，已登记于 [ERR-196 至 ERR-200](ERRORS.md#err-196)：

- **[ERR-196](modules/desktop.md#err-196)**：WebView2 C 盘 HTTP 与 GPU 磁盘缓存风暴（`msedgewebview2.exe` 6 实例：逻辑写 `650.449 MB` / `151,263` 次 / 占总计 `654.887 MB` 的 `99.3%`，CPU `101.172 s` / `73.9%`，峰值 RSS `630.95 MB` / Private `750.47 MB`，同期 C 盘系统写 `481.22 MB` / 整机 `502.746 MB`）。修复：`apps/desktop/src/bridge.rs` 补充 `Cache-Control: no-store, no-cache, max-age=0` + `Pragma: no-cache`；`apps/desktop/src/host.rs` 实现仅 Windows COM `ICoreWebView2EnvironmentOptions`（`--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache --disable-background-networking --disable-component-update`）。
- **[ERR-197](modules/core.md#err-197)**：`strata.pulse` 冗余明文 `history.jsonl`（+`2.49 MB`，`13.22 -> 15.71 MB`，27/27 次刷新，约 `1.46 GB/day`）与 `latest.json`（27/27 次重写），而压缩 `Hybrid` `s00000003.wsg` 仅增长 `+101 KB`（小 25 倍）。修复：停止追加 `history.jsonl` 与重写 `latest.json`，`peaks.json` 仅变更时写，以压缩 `Hybrid` 为唯一真值。
- **[ERR-198](modules/core.md#err-198)**：`Core::markers()` 每次 2 s `/state` 轮询重放 `journal.wsj`（`1.07 MB`+），产生 `258.713 MB` 逻辑读取与 `14.578 s` CPU。修复：在 `Core` 新增按元数据键控的 `markers_cache`（始终先核对锁定态）。
- **[ERR-199](modules/desktop.md#err-199)**：`MONITORS`/`monitor_candidate` 仅接入 13/25 官方插件（11 个非救援插件被屏蔽，未配范围前仅 7 个运行），且缺少 GUI 热重载动作。修复：接入全部 24 个非救援官方插件（含 3 个进程内采集器），新增受控 `reload-plugin` + `PluginHost::reload` + GUI 重载按钮，严格排除 `strata.rescue` 并保留既有 403 原始权限拦截。
- **[ERR-200](modules/desktop.md#err-200)**：仅无头基准盲区（计划 067 `all_live.rs` 无 WebView2）与 `official_gui.rs` 缺少断言。修复：补齐 `official_gui.rs` 自动化断言并更新 [ACCEPTANCE.md](../roadmap/ACCEPTANCE.md)。

**治理与审批说明**：
- **AG-60 合规**：PR 093 不修改 `docs/standards/TESTING.md` 与 `docs/zh-CN/standards/TESTING.md`；后续将单开独立 AG-60 规范 PR，将强制全量 GUI 与磁盘写入核验写入 [`AG-18`](../standards/TESTING.md#ag-18) 与 [`AG-37`](../standards/TESTING.md#ag-37)。
- **需所有者审批门禁策略**：因 PR 093 修改了 `docs/roadmap/PLAN.md` 与 `.github/scripts/merge-policy.test.mjs`（计划数量 `93 -> 94`），合并前所有者必须在 PR 评论 `Approve gate policy at <head_sha>`。
### 093 开发复测

已复读 AG-65 修订 `91df18b0411ade04842ea3e2e488c44631613329`。原提交 `74d08f0d` 的[双端 CI](https://github.com/zemeng5208/winstrata/actions/runs/51960403533)通过 Windows 476、Ubuntu 441 项，但[真实窗口基准](https://github.com/zemeng5208/winstrata/actions/runs/51962987063)仅 12/13。第 15～45 秒，缓存块 data_0 和 data_1 大小未变，修改时间各更新 6 次，超过 2 次上限。093 采用 WebView2 InPrivate 控制器，保留专属临时目录和退出清理。恢复首次测试的 512 KiB 界限，保留文件增长和变更断言，目录读取错误直接报错。

[正式窗口复测](https://github.com/zemeng5208/winstrata/actions/runs/51965928457) 13/13。7 个稳态快照均未发现 HTTP 缓存文件，15 秒宿主读峰值 520,895 B。24 个非救援插件运行，退出无残留。Pulse 两份旧文件均未生成。[插件页](https://github.com/zemeng5208/winstrata/actions/runs/51966914528)从正常导航逐项启用与重载，Windows 24 项、Linux 21 个进程外插件。核对其他进程号与授权未变、救援独立关闭、拒绝重载、中英双语、三套主题与六种宽度。

[全 25 插件与正式窗口](https://github.com/zemeng5208/winstrata/actions/runs/51967089223)同时运行。桌面管理 24 项，独立测试工作区运行空载救援宿主，不发起救援操作。Windows Server 2022，4 逻辑核、17,174.36 MB 内存，45.016 秒，46 次核实 22 个进程外 PID，另有 3 个进程内采集器。各组平均 RSS 合计 773.373 MB，平均占 1.876 核，进程逻辑读写 161.199 / 49.079 MB，虚拟机整机磁盘读写 0.209 / 11.583 MB。前者含 IPC，后者含其他负载，两者均不能推算 SSD 物理磨损。[同宿主 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51965993804)九阶段另测，每段 60 个完整间隔。配对阶段平均 0.448 核、RSS 365.469 MB、逻辑读写 193.621 / 38.596 MB、整机读写 0 / 2.900 MB。

复读 AG-65 修订 `603452260a99e6f36aa8759e0b59933069f9e0f9`。首个合并候选 `175a0a97` 暴露 [缓存温度校验](ERRORS.md#err-206)和[插件范围导航](ERRORS.md#err-207)问题。按 075 实时协议补验原始时间，恢复双语进程监视链接。保留原有界面探针、写入上限和超时。

开发结果仅覆盖上述提交。最终候选与合并后主线另核。客户端和长时验收见 [OI-068](OPEN_ITEMS.md#oi-068)。

<a id="post-092"></a>

### 092 合并候选与主线复核 · 2026-12-26 UTC

[#102](https://github.com/zemeng5208/winstrata/pull/102) 的候选 `d8c01e0b25502b33b3d6b412e08496646cdd2bb5` 和主线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed` 具有相同的父提交 `a35be39a663b76b67c394d9ff653d130cc2b7cb6`、`4e9fb7748b21cc52bebda25fec01fc9b768f7472` 和文件树 `c18866a199e8cffa98c3f90ff14010dc4073ce05`。已复读 AG-65 修订 `44b164a40d2c2cbe2f526f36793a1202bb7397ac`。

**合并候选 · 102/102** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51929597139) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51929799330) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51929821018) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51929847238) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51929778652) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51929758951) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51929741099) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51929719160) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51929688658) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51929669992) · [服务和启动项](https://github.com/zemeng5208/winstrata/actions/runs/51929647121) · [网络访问与隐私](https://github.com/zemeng5208/winstrata/actions/runs/51929666657)。Windows 通过 470 项，Ubuntu 通过 437 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 253～361 毫秒，中位 289 毫秒。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/51929647121/job/160555512891) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.119 | 23.438 | 0.390 | 9.746 | 0.452 | 0.561 | 356.775 | 358.289 | 173.897 | 151.497 | 1.259 | 0.000 | 6.746 | 1.113 |
| one | 60.127 | 25.469 | 0.424 | 10.590 | 0.561 | 0.624 | 360.123 | 361.075 | 177.041 | 181.743 | 28.131 | 0.000 | 5.714 | 1.116 |
| two | 60.132 | 23.641 | 0.393 | 9.829 | 0.499 | 0.546 | 361.246 | 362.336 | 178.333 | 167.395 | 15.161 | 0.000 | 6.947 | 1.114 |
| six | 60.164 | 22.141 | 0.368 | 9.200 | 0.483 | 0.545 | 361.322 | 361.935 | 178.135 | 158.178 | 6.200 | 0.000 | 6.242 | 1.114 |
| six2 | 60.144 | 22.328 | 0.371 | 9.281 | 0.499 | 0.546 | 362.380 | 363.688 | 179.383 | 157.235 | 6.200 | 0.000 | 5.693 | 1.114 |
| two2 | 60.137 | 23.719 | 0.394 | 9.860 | 0.484 | 0.577 | 363.407 | 364.470 | 180.883 | 167.705 | 15.161 | 0.000 | 5.804 | 1.115 |
| one2 | 60.170 | 25.188 | 0.419 | 10.465 | 0.530 | 0.608 | 363.081 | 364.261 | 180.169 | 181.742 | 28.130 | 3.154 | 9.196 | 1.115 |
| burst | 60.209 | 27.938 | 0.464 | 11.600 | 0.701 | 0.732 | 363.828 | 365.085 | 180.927 | 186.553 | 30.866 | 0.000 | 5.771 | 1.084 |
| paired | 60.182 | 27.703 | 0.460 | 11.508 | 0.623 | 0.685 | 365.881 | 367.243 | 182.827 | 194.189 | 39.788 | 0.000 | 5.804 | 1.085 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=578436 p95_us=759691 max_us=774738`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=39738 all_us=733251 verified 2750 actual memory points and reopened settings`

**合并主线 · 102/102** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51932763079) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51932971089) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51932991029) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51933015525) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51932949146) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51932928272) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51932908402) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51932887013) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51932862988) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51932840531) · [服务和启动项](https://github.com/zemeng5208/winstrata/actions/runs/51932819240) · [网络访问与隐私](https://github.com/zemeng5208/winstrata/actions/runs/51932825660)。Windows 通过 470 项，Ubuntu 通过 437 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 273～376 毫秒，中位 301 毫秒。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/51932819240/job/160565485247) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.087 | 18.063 | 0.301 | 7.515 | 0.375 | 0.406 | 355.662 | 356.991 | 174.172 | 153.732 | 1.243 | 5.368 | 36.671 | 1.099 |
| one | 60.091 | 19.766 | 0.329 | 8.223 | 0.406 | 0.453 | 358.968 | 360.337 | 177.374 | 183.452 | 28.150 | 0.336 | 6.504 | 1.102 |
| two | 60.141 | 17.781 | 0.296 | 7.391 | 0.390 | 0.421 | 359.621 | 360.432 | 178.197 | 169.958 | 15.165 | 0.033 | 6.160 | 1.102 |
| six | 60.093 | 17.563 | 0.292 | 7.306 | 0.375 | 0.406 | 359.921 | 360.554 | 178.392 | 159.301 | 6.195 | 0.000 | 5.865 | 1.104 |
| six2 | 60.103 | 19.859 | 0.330 | 8.261 | 0.436 | 0.466 | 361.164 | 362.615 | 180.090 | 160.419 | 6.196 | 343.557 | 104.179 | 1.105 |
| two2 | 60.351 | 18.094 | 0.300 | 7.495 | 0.390 | 0.421 | 361.968 | 362.721 | 180.973 | 170.517 | 15.167 | 1.280 | 8.347 | 1.103 |
| one2 | 60.089 | 18.266 | 0.304 | 7.599 | 0.437 | 0.484 | 361.844 | 362.807 | 180.115 | 184.014 | 28.154 | 0.274 | 6.734 | 1.105 |
| burst | 60.095 | 19.516 | 0.325 | 8.119 | 0.406 | 0.484 | 362.714 | 363.688 | 180.895 | 188.827 | 30.928 | 0.000 | 6.320 | 1.105 |
| paired | 60.092 | 20.281 | 0.338 | 8.438 | 0.437 | 0.515 | 364.533 | 365.416 | 182.620 | 195.912 | 39.858 | 0.352 | 5.951 | 1.106 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=840 zero_writes=true median_us=386987 p95_us=479246 max_us=483763`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=39435 all_us=714658 verified 2827 actual memory points and reopened settings`

两次验证都覆盖 Windows 和 Linux 的安全状况、程序依赖、插件详情、两种语言、三套主题、14 种宽度和两种侧栏状态。包含暂停、撤权、自动锁定、解锁、单独退出和恢复。两次全开 25 个插件，各有 576 次投递，底层采样 208 批。48 对跨页面请求每对的两项来源都匹配，翻页追加采样为零。预览未写入 Services 或 Startup 的状态文件。未把连接数或读写计数换算为 SSD 寿命。

[错误记录](ERRORS.md#err-185)保留首次失败、修复与复测。ERR-190 的原始失败未能单独确定根因。客户端、提权 SMART 和长期负载验收仍见 [OI-067](OPEN_ITEMS.md#oi-067)。

<a id="pr-092"></a>

## 2026-12-26 · 计划 092 · 安全和依赖共享服务、驱动、启动项与计划任务

在已合并 [091](#post-091) 主线 `a35be39a663b76b67c394d9ff653d130cc2b7cb6` 上增量整合原生、界面与双语记录。已复读交接、进度、全部开放项、错误、架构、协议、测试验收及 AG-65 修订 `df9ca8a5b0381ebdb63a91a7a143351f186ef5df`。本轮构建和测试均在 GitHub 托管机运行。

从活动页或服务、启动项插件详情进入安全状况或程序依赖。[共享视图](../architecture/PLUGINS.md#shared-persistence)复用现有采样线程、宿主登记、权限检查及共享组件。安全页每页 24 项，分类、标记和翻页不重新测量。依赖页可选择来源。中间组不向后来者转交旧实测。暂停、撤权、锁定和退出失效。

[双端开发测试](https://github.com/zemeng5208/winstrata/actions/runs/51894071994) 初次修复后 Linux 290 项、Windows 317 项通过。[界面构建](https://github.com/zemeng5208/winstrata/actions/runs/51897999400) 27/27，8 个文件哈希匹配。实际页面和隐私恢复 [10/10](https://github.com/zemeng5208/winstrata/actions/runs/51895147044)。后续首轮候选验证通过安全套件 `f` [7/7](https://github.com/zemeng5208/winstrata/actions/runs/51914502773)，并暴露 [ERR-189](modules/core.md#err-189)（`51914620280`）、[ERR-195](modules/desktop.md#err-195)（`51915204930`）与 [ERR-186](modules/strata-apps.md#err-186) 复发（`51916702782` `views_windows` `160514186264`，同次 `views_linux` `160514186478` 通过）。在重读 AG-65 修订 `efc3b0aa64302b9017665a5334030ef0bb6bd67f` 后完成定向修复与复测：Startup 四线程预取 [4/4](https://github.com/zemeng5208/winstrata/actions/runs/51916681635)、Network 访问绑定隐私验证及 8 份 `dist` 双端 SHA-256 核验 [2/2](https://github.com/zemeng5208/winstrata/actions/runs/51916446640)、Process 首轮去重复制与读者唤醒修复 [5/5](https://github.com/zemeng5208/winstrata/actions/runs/51922376031)（`views_linux` 297 项、`views_windows` 324 项、3 台 Windows × 4 轮压测与 `plugin_activation` 324/324）。详见 [ERR-185 至 ERR-195](ERRORS.md#err-185)。下表为开发提交 `a6dfec0e` 的独立性能作业。最终候选、主线与 [OI-067](OPEN_ITEMS.md#oi-067) 客户端验收仍开放。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107416) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.102 | 21.141 | 0.352 | 8.794 | 0.406 | 0.421 | 356.275 | 357.511 | 174.180 | 152.614 | 1.284 | 0.643 | 23.491 | 1.135 |
| one | 60.150 | 22.141 | 0.368 | 9.202 | 0.452 | 0.512 | 359.808 | 361.165 | 177.570 | 184.011 | 28.158 | 334.936 | 97.293 | 1.110 |
| two | 60.099 | 21.063 | 0.350 | 8.762 | 0.406 | 0.483 | 360.696 | 361.697 | 178.657 | 168.839 | 15.208 | 0.147 | 6.980 | 1.141 |
| six | 60.100 | 19.359 | 0.322 | 8.053 | 0.390 | 0.406 | 361.080 | 362.615 | 178.975 | 159.301 | 6.163 | 0.213 | 6.263 | 1.076 |
| six2 | 61.202 | 21.109 | 0.345 | 8.623 | 0.406 | 0.468 | 362.054 | 363.114 | 180.273 | 162.096 | 6.199 | 9.395 | 13.464 | 1.108 |
| two2 | 60.102 | 20.266 | 0.337 | 8.430 | 0.421 | 0.452 | 363.124 | 364.298 | 181.641 | 168.871 | 15.208 | 0.583 | 7.277 | 1.140 |
| one2 | 63.015 | 21.922 | 0.348 | 8.697 | 0.484 | 0.624 | 362.631 | 363.811 | 180.517 | 191.281 | 28.194 | 0.033 | 6.218 | 1.141 |
| burst | 60.106 | 22.328 | 0.371 | 9.287 | 0.484 | 0.593 | 363.101 | 364.044 | 180.992 | 188.266 | 30.966 | 0.000 | 5.964 | 1.141 |
| paired | 60.116 | 23.328 | 0.388 | 9.701 | 0.499 | 0.515 | 364.731 | 365.707 | 182.570 | 195.912 | 39.897 | 3.154 | 10.318 | 1.142 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=382170 p95_us=516537 max_us=558282`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=44312 all_us=736364 verified 2797 actual memory points and reopened settings`

<a id="pr-091"></a>

## 2026-12-26 · 计划 091 · 磁盘、Pulse 与存储共享只读预览

从已合并 090 主线 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`（[#100](https://github.com/zemeng5208/winstrata/pull/100)）在 `pr/091-shared-disk-view`（[#101](https://github.com/zemeng5208/winstrata/pull/101)）开发。复读交接、进度、错误、全部未验收登记、架构、协议、验收和 AG-65 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`。编译、界面构建、测试和 25 插件压测全部在 GitHub 托管机执行。

在官方磁盘页（`/disks`）与存储页（`/storage`）挂载[磁盘与存储预览](../architecture/PLUGINS.md#disk-preview)（`packages/ui/compose/disk-reading.tsx` 与 `disk-query.ts`），复用 shadcn-admin Card/Badge/Button 组件、三套主题与 `providerStep` 引导。通过 `disk-preview`（[PROTOCOLS.md](../architecture/PROTOCOLS.md#disk-preview)）按 `strata.disk` 与 `strata.pulse` PID 接入现有 16 份、3 秒宿主队列。`strata.disk` 仅经宿主内部 `invoke_raw` 响应只读 `preview-v1`（Windows 调 `collect_volumes(false)` + `collect_physical_drives`，Linux 储备调 `collect_volumes()` + `collect_block_drives`，均跳过 `collect_processes()`、复用 SMART 冷却缓存、帧长 `<= 940 B`、零写盘）；Core `storage_policy::preview` 仅只读评估阶梯阈值，不写 `storage-alerts.json`、不消费 `decline.json`、不暴露提案编号或日志文件名。`/storage` 挂载零自动请求且零 `enable`/`grant` 字面量，公开 `PluginHost::call("strata.disk", "disk.observe", "preview-v1")` 返回 `invalid_input`。不新增依赖、常驻线程、平台 API 或随包文档。同步更新双语架构、协议、界面来源、平台隔离登记、路线图（`.github/scripts/merge-policy.test.mjs` 含 `000`–`091` 共 92 项）、需求、验收、错误、未验收项和交接文档。

首轮 `WinStrata CI` [51804225740](https://github.com/zemeng5208/winstrata/actions/runs/51804225740) 暴露 [ERR-183](modules/core.md#err-183)（`activity.rs` `disk` 模块命名冲突）；在 `b2ff5679` 修复后于 `b2ff5679`（[51805364770](https://github.com/zemeng5208/winstrata/actions/runs/51805364770)）、`be3acca5`（[51884087979](https://github.com/zemeng5208/winstrata/actions/runs/51884087979)）与 `d73a7ddb`（[51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)）通过双端 `WinStrata CI`。托管 Linux + Windows 界面构建（[51803474135](https://github.com/zemeng5208/winstrata/actions/runs/51803474135)、[51883570866](https://github.com/zemeng5208/winstrata/actions/runs/51883570866)、[51885893164](https://github.com/zemeng5208/winstrata/actions/runs/51885893164)）通过 23/23 界面单测并确认双端 8 份 `packages/ui/dist/*` SHA-256 逐字节一致。独立 Suite `i` 验证（[51806421743](https://github.com/zemeng5208/winstrata/actions/runs/51806421743)、[51884283476](https://github.com/zemeng5208/winstrata/actions/runs/51884283476)、[51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380)）暴露 [ERR-184](modules/desktop.md#err-184)（窄窗栅格溢出、长挂载名溢出、Recharts 初始高度告警与 `MotionEntrance` 离页预挂载），全部修复后针对重建 `dist` 的 PR #101 候选执行全量 89 项（`a..i`）验证。保留 [OI-067](OPEN_ITEMS.md#oi-067)。

### 091 · 开发分支性能对照

全 25 插件运行下每阶段 48 次 `disk-preview` 请求，`strata.disk` 底层评估从 48 次（1 人组）收敛至 24 次（2 人组）和 8 次（6 人组），576 次交付共 208 次评估、184 次 SMART 冷却缓存命中，全程零插件写入（`self_written=0`）且 `storage-alerts.json` 无变更。正反两轮平均占用：1 人组（`one`/`one2`）0.373 核、合计 RSS 360.366 MB；6 人组（`six`/`six2`）0.382 核、合计 RSS 361.070 MB。多读者合流减少了重复磁盘评估，未证明整机负载或 SSD 物理磨损下降。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51806421743/job/160161171233) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB（跟踪 45 进程，救援权限关闭，9 段各 60 秒）。

| 阶段 | 同批人数 | 评估次数 | 请求数 | SMART 查询 | 缓存命中 | 插件写 B | 中位 us | P95 us | 最大 us |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 4 | 44 | 0 | 6631 | 8764 | 9832 |
| two | 2 | 24 | 48 | 7 | 65 | 0 | 7981 | 12191 | 12524 |
| six | 6 | 8 | 48 | 10 | 70 | 0 | 12419 | 15652 | 15652 |
| six2 | 6 | 8 | 48 | 13 | 75 | 0 | 12914 | 21073 | 21073 |
| two2 | 2 | 24 | 48 | 16 | 96 | 0 | 7556 | 8910 | 11466 |
| one2 | 1 | 48 | 48 | 20 | 140 | 0 | 6178 | 9468 | 9792 |
| burst | 6 | 48 | 288 | 24 | 184 | 0 | 12399 | 20158 | 31847 |

内存与读写均用十进制 MB（10⁶ 字节）。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增按工作区计。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.500 | 0.392 | 9.792 | 0.453 | 0.469 | 358.337 | 359.506 | 175.277 | 150.937 | 1.250 | 0.688 | 7.762 | 1.135 |
| one | 60.000 | 23.484 | 0.391 | 9.785 | 0.469 | 0.523 | 359.531 | 360.071 | 174.820 | 151.831 | 1.327 | 0.205 | 6.427 | 1.106 |
| two | 60.000 | 23.016 | 0.384 | 9.590 | 0.469 | 0.500 | 360.331 | 360.731 | 176.000 | 151.170 | 1.288 | 0.033 | 6.210 | 1.105 |
| six | 60.000 | 22.844 | 0.381 | 9.518 | 0.500 | 0.516 | 360.624 | 361.247 | 176.185 | 151.660 | 1.266 | 3.568 | 11.899 | 1.108 |
| six2 | 60.000 | 22.938 | 0.382 | 9.557 | 0.453 | 0.469 | 361.516 | 362.500 | 177.565 | 151.660 | 1.300 | 3.286 | 8.020 | 1.138 |
| two2 | 60.000 | 22.688 | 0.378 | 9.453 | 0.469 | 0.563 | 362.329 | 362.742 | 178.759 | 151.730 | 1.290 | 0.078 | 6.185 | 1.138 |
| one2 | 60.000 | 21.328 | 0.355 | 8.887 | 0.469 | 0.469 | 361.201 | 361.595 | 176.746 | 151.833 | 1.328 | 0.033 | 6.095 | 1.107 |
| burst | 60.000 | 21.844 | 0.364 | 9.102 | 0.469 | 0.531 | 361.400 | 361.939 | 177.190 | 153.042 | 1.329 | 0.033 | 6.156 | 1.107 |
| frame | 60.000 | 21.875 | 0.365 | 9.115 | 0.438 | 0.484 | 361.695 | 362.185 | 177.325 | 151.557 | 1.297 | 3.154 | 10.036 | 1.107 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=804 p95_us=1114 max_us=1209`

`U04_PROVEN 208 identified disk-preview pulse frames match reopened memory readings, 208 underlying disk evaluations across 576 delivered requests, zero disk writes`

`U04_MATCHED 48 real frames match reopened memory points exactly once`

`U04_DRAIN pulse_us=43406 all_us=730278 verified 2812 actual memory points and reopened settings`

<a id="review-092"></a>

### 092 第二次候选复核

已复读 AG-65 修订 `44b164a40d2c2cbe2f526f36793a1202bb7397ac`。合并候选 `306d011b146818c4b365373a0e3a4a1bf28d0a8e` 的父提交和文件树与 [#102](https://github.com/zemeng5208/winstrata/pull/102) 相符。核对全部作业日志，安全与依赖页面的 48 组并发请求逐一匹配。784 次翻页追加采样为零。重开后核实 2,800 个内存实测点。四线程冷枚举顺序、进程序列化和清理回归均通过。复核后更正进程缓冲和启动目录预取说明。新候选及主线另验。

**合并候选 · 100/100** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51923324141) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51923773946) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51923758770) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51923742455) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51923725568) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51923710062) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51923694714) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51923679292) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51923663305) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51923646650) · [服务和启动项](https://github.com/zemeng5208/winstrata/actions/runs/51923627858)。Windows 通过 470 项，Ubuntu 通过 437 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 246～1891 毫秒，中位 304 毫秒。

[25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/51923627858/job/160536495739) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各实测 60 个完整间隔，每段至少 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写均为十进制 MB。进程逻辑读写包含 IPC，整机磁盘计数包含虚拟机其他负载。SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.118 | 21.969 | 0.365 | 9.136 | 0.437 | 0.468 | 357.522 | 358.826 | 174.185 | 152.055 | 1.284 | 0.328 | 32.104 | 1.135 |
| one | 60.125 | 25.234 | 0.420 | 10.492 | 0.546 | 0.608 | 360.769 | 362.308 | 177.259 | 182.227 | 28.157 | 0.000 | 6.341 | 1.140 |
| two | 60.131 | 23.281 | 0.387 | 9.679 | 0.483 | 0.546 | 361.538 | 362.963 | 178.087 | 167.704 | 15.189 | 0.000 | 6.001 | 1.139 |
| six | 60.131 | 23.094 | 0.384 | 9.601 | 0.452 | 0.499 | 361.715 | 362.504 | 178.147 | 157.618 | 6.229 | 9.764 | 12.309 | 1.140 |
| six2 | 60.127 | 22.641 | 0.377 | 9.414 | 0.468 | 0.515 | 362.731 | 363.782 | 179.604 | 157.619 | 6.229 | 0.234 | 8.518 | 1.140 |
| two2 | 60.129 | 24.188 | 0.402 | 10.056 | 0.546 | 0.562 | 363.652 | 365.257 | 180.930 | 167.706 | 15.155 | 0.078 | 5.845 | 1.109 |
| one2 | 60.126 | 24.516 | 0.408 | 10.193 | 0.561 | 0.608 | 363.373 | 364.663 | 180.294 | 181.743 | 28.125 | 0.000 | 5.874 | 1.110 |
| burst | 60.154 | 27.344 | 0.455 | 11.364 | 0.623 | 0.670 | 364.614 | 365.597 | 181.262 | 187.114 | 30.899 | 3.154 | 7.762 | 1.112 |
| paired | 60.144 | 27.547 | 0.458 | 11.450 | 0.593 | 0.654 | 366.378 | 367.743 | 183.252 | 193.631 | 39.819 | 0.008 | 7.221 | 1.112 |

`U04_PERSISTENCE phase=paired observations=48 requests=96 shared_services_matches=48 shared_startup_matches=48 pages_read=48 page_extra_samples=0 max_dep_page_bytes=841 zero_writes=true median_us=459317 p95_us=658877 max_us=668843`

`U04_PROVEN shared_persistence_deliveries=576 underlying_batches=208 paired_batches=48 total_pages_read=784 page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6`

`U04_DRAIN pulse_us=36248 all_us=905638 verified 2800 actual memory points and reopened settings`

<a id="post-091"></a>

### 091 合并候选与主线复核 · 2026-12-26 UTC

[#101](https://github.com/zemeng5208/winstrata/pull/101) 的候选 `36be83134961475de06f7a18b2923a4c7cd0677f` 和主线 `a35be39a663b76b67c394d9ff653d130cc2b7cb6` 具有相同的父提交 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799`、`94dd55577b5df8a426f0cff17eeedea4af3eefa0` 和文件树 `fc2778a47573af932eacf05f2fffbbb4d100393b`。

**合并候选 · 89/89** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51888662954) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51889062070) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51889075601) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51889092649) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51889007109) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51888966657) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51888931088) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51888907688) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51888882454) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51888860445)。Windows 通过 451 项，Ubuntu 通过 418 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 256～432 毫秒，中位 287 毫秒。

**合并主线 · 89/89** [工作区](https://github.com/zemeng5208/winstrata/actions/runs/51892598687) · [产物和历史](https://github.com/zemeng5208/winstrata/actions/runs/51893235097) · [原生和界面](https://github.com/zemeng5208/winstrata/actions/runs/51893291630) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51893284652) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51892887922) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51892870397) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51892840057) · [程序](https://github.com/zemeng5208/winstrata/actions/runs/51892813910) · [资源预览](https://github.com/zemeng5208/winstrata/actions/runs/51892795050) · [磁盘与存储](https://github.com/zemeng5208/winstrata/actions/runs/51892772777)。Windows 通过 451 项，Ubuntu 通过 418 项。三台机器共 18 次正式窗口退出均确认 WebView2 释放，等待 255～681 毫秒，中位 285 毫秒。

两次验证都在 Windows 和 Linux 核对了磁盘与存储页的两种语言、三套主题、窄窗长挂载名、暂停与取消选择、自动锁定和提供方退出。576 次预览请求合并为 208 次磁盘评估，预览自身写入 0 B，重开后单独对照的 48 个 Pulse 实测帧逐一匹配且各出现一次。客户端、提权 SMART 和长期负载验收仍开放。

ERR-147 · [候选首次启动](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160425999377) 在 10 秒内未见控制器回调，[同提交复跑](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160431619757) 6/6 通过。ERR-186 · [主线原作业](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160439475993) 在软件活动首次读取返回 unavailable，[原提交复跑](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160444565249) 通过。[独立计时](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884341) 再现超时，进入 092 修复和复验。保留首次失败和原有期限。

#### 091 主线磁盘与存储实测

[25 插件实测](https://github.com/zemeng5208/winstrata/actions/runs/51892772777/job/160437832152) · Windows Server 2022 · 4 个逻辑核，内存 17174.36 MB。九段各 60 秒，每段 66 次确认全部 25 个插件运行，统计 45 个进程。内存和读写以十进制 MB 计。进程逻辑读写包含管道，虚拟机磁盘计数包含其他负载，SSD 物理磨损未知。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.016 | 0.384 | 9.590 | 0.469 | 0.547 | 357.880 | 359.203 | 176.296 | 151.496 | 1.288 | 243.068 | 8.971 | 1.139 |
| one | 60.000 | 22.063 | 0.368 | 9.193 | 0.469 | 0.516 | 359.260 | 359.895 | 176.014 | 151.831 | 1.329 | 14.370 | 32.937 | 1.108 |
| two | 60.000 | 22.938 | 0.382 | 9.557 | 0.453 | 0.500 | 360.110 | 360.583 | 177.008 | 151.729 | 1.290 | 8.814 | 13.153 | 1.107 |
| six | 60.000 | 22.547 | 0.376 | 9.395 | 0.438 | 0.516 | 360.136 | 360.690 | 176.953 | 151.661 | 1.358 | 0.488 | 7.526 | 1.140 |
| six2 | 60.000 | 22.578 | 0.376 | 9.408 | 0.469 | 0.484 | 361.262 | 362.353 | 178.659 | 151.724 | 1.300 | 0.283 | 6.447 | 1.138 |
| two2 | 60.000 | 21.688 | 0.361 | 9.036 | 0.469 | 0.500 | 361.909 | 362.443 | 179.513 | 151.730 | 1.326 | 0.000 | 5.902 | 1.138 |
| one2 | 60.000 | 21.672 | 0.361 | 9.030 | 0.453 | 0.484 | 360.908 | 361.558 | 177.643 | 151.833 | 1.327 | 0.066 | 6.140 | 1.106 |
| burst | 60.000 | 23.313 | 0.389 | 9.714 | 0.500 | 0.547 | 361.148 | 361.624 | 178.314 | 151.924 | 1.329 | 0.041 | 7.553 | 1.107 |
| frame | 60.000 | 22.656 | 0.378 | 9.440 | 0.484 | 0.516 | 361.345 | 361.828 | 178.549 | 151.557 | 1.298 | 0.090 | 6.955 | 1.107 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=774 p95_us=1012 max_us=1124`

`U04_PROVEN 208 identified disk-preview pulse frames match reopened memory readings, 208 underlying disk evaluations across 576 delivered requests, zero disk writes`

`U04_MATCHED 48 real frames match reopened memory points exactly once`

`U04_DRAIN pulse_us=40095 all_us=872075 verified 2815 actual memory points and reopened settings`

<a id="pr-090"></a>

## 2026-12-25 · 计划 090 · Pulse、Health 与 Budget 共用资源读数

从已合并 089 主线 `046ade268ed0e20d9bcc750be54399de4e708449`（[#99](https://github.com/zemeng5208/winstrata/pull/99)）在 `pr/090-shared-resource-view` 开发。复读交接、进度、错误、全部未验收登记、架构、接口、验收和 AG-65 `233d98b602073caa1634fc4d18456d9bac1750c5`。编译、测试和压测仅使用 GitHub 托管机。

在官方遥测与健康预算页接入[资源诊断预览](../architecture/PLUGINS.md#resource-preview)（`packages/ui/compose/resource-reading.tsx`），直接复用 shadcn-admin 卡片、徽章、按钮、三套主题资源和 `providerStep` 引导。通过 `resource-preview`（[PROTOCOLS.md](../architecture/PROTOCOLS.md#resource-preview)）按 Pulse、Health、Budget 三个 PID 接入现有 16 份、3 秒宿主队列。同组待执行请求仅读取一次最新已发布 Pulse 帧、宿主附着计数、宿主 CPU 与驻留内存。`strata.health` 的 `preview-v1/` 统计实测、缓存与其余指标数，不追加私有报告；`strata.budget` 的 `preview-v1/` 在调节器副本上评估，不改变限额或丢失状态。采样时间与诊断时间分列，缓存温度不计入实测；授权变化、暂停或退出清除受影响登记与预览 CPU 基线，并保留原有独立诊断操作。不新增依赖、常驻采样器、权限、存储格式或历史点。同步更新双语架构、协议、界面来源、平台隔离登记、需求、路线图（`.github/scripts/merge-policy.test.mjs` 含 `000` 至 `090` 共 91 项）、验收、错误、未验收项和交接文档。

首轮原生检查 [51791176870](https://github.com/zemeng5208/winstrata/actions/runs/51791176870) 发现 [ERR-181](modules/desktop.md#err-181)（测试遗漏桌面启用流程），修正后 [51791774962](https://github.com/zemeng5208/winstrata/actions/runs/51791774962) 通过 Windows 264、Ubuntu 249 项。并发与撤权检查 [51793100774](https://github.com/zemeng5208/winstrata/actions/runs/51793100774) 发现 [ERR-182](modules/desktop.md#err-182)（写入基线后启用加密），修正后 [51793510167](https://github.com/zemeng5208/winstrata/actions/runs/51793510167) 通过 Windows 265、Ubuntu 250 项，覆盖 16 份上限、取消、共用交付、后到者、跨宿主拒绝、三方各自暂停恢复、范围变化、撤销选择、锁定与释放。[界面构建](https://github.com/zemeng5208/winstrata/actions/runs/51792615570)通过 21 项测试并核对 8 个产物哈希。[实际界面](https://github.com/zemeng5208/winstrata/actions/runs/51792809390)（2/2）与[隐私和恢复](https://github.com/zemeng5208/winstrata/actions/runs/51792836787)（6/6）共 8/8 通过，覆盖中英文、三套主题、14 档宽度、两种侧栏、关闭自动刷新后的自动锁定及三个插件分别退出后的恢复。保留 [OI-067](OPEN_ITEMS.md#oi-067)。

### 090 · 开发分支性能对照

每阶段 48 份资源预览请求下，宿主实际评估次数从 48 次（1 人组）降至 24 次（2 人组）和 8 次（6 人组）。正反两轮平均占用：1 人组（`one`/`one2`）0.369 核、合计 RSS 359.097 MB；6 人组（`six`/`six2`）0.365 核、合计 RSS 359.587 MB。多读者分组减少了重复评估，未证明整机负载或 SSD 物理磨损下降。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51793542926/job/160120219333) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

9 段各 60 秒，跟踪 45 个进程，逐轮核对全 25 插件运行，救援权限关闭。以 1、2、6 份并发请求正反各交付 48 份预览，随后执行 288 份 `burst`（48 × 6）和 `frame` 阶段。重开工作区后逐一核对已识别预览帧与历史实测内存点（每项指标同一时间戳仅一点，诊断报告未变）。

| 阶段 | 同批人数 | 评估次数 | 请求数 | 中位 us | P95 us | 最大 us |
|---|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 4457 | 6815 | 6937 |
| two | 2 | 24 | 48 | 6437 | 8913 | 9653 |
| six | 6 | 8 | 48 | 12685 | 19648 | 19648 |
| six2 | 6 | 8 | 48 | 12679 | 20748 | 20748 |
| two2 | 2 | 24 | 48 | 6073 | 9693 | 9857 |
| one2 | 1 | 48 | 48 | 4246 | 6765 | 7346 |
| burst | 6 | 48 | 288 | 12807 | 20955 | 21255 |

内存与读写均用十进制 MB（10⁶ 字节）。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增按工作区计。SSD 物理磨损未知。界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.734 | 0.379 | 9.473 | 0.453 | 0.484 | 357.709 | 359.231 | 175.010 | 150.938 | 1.260 | 0.000 | 6.586 | 1.113 |
| one | 60.000 | 22.016 | 0.367 | 9.173 | 0.453 | 0.484 | 358.077 | 358.732 | 174.575 | 151.875 | 1.364 | 0.033 | 5.767 | 1.114 |
| two | 60.000 | 22.625 | 0.377 | 9.427 | 0.484 | 0.500 | 358.858 | 359.477 | 175.550 | 151.196 | 1.312 | 0.000 | 5.902 | 1.114 |
| six | 60.015 | 21.828 | 0.364 | 9.093 | 0.469 | 0.531 | 359.137 | 359.899 | 175.845 | 151.116 | 1.242 | 0.000 | 5.644 | 1.082 |
| six2 | 60.000 | 22.000 | 0.367 | 9.167 | 0.500 | 0.554 | 360.037 | 361.165 | 177.143 | 151.675 | 1.241 | 0.000 | 7.111 | 1.082 |
| two2 | 60.000 | 21.766 | 0.363 | 9.069 | 0.469 | 0.547 | 361.134 | 361.640 | 178.590 | 151.755 | 1.310 | 0.000 | 9.200 | 1.112 |
| one2 | 60.000 | 22.234 | 0.371 | 9.264 | 0.484 | 0.570 | 360.117 | 360.800 | 176.805 | 151.316 | 1.364 | 0.033 | 6.189 | 1.114 |
| burst | 60.000 | 23.312 | 0.389 | 9.714 | 0.531 | 0.538 | 360.504 | 361.071 | 177.379 | 152.002 | 1.364 | 0.000 | 5.984 | 1.114 |
| frame | 60.000 | 22.516 | 0.375 | 9.382 | 0.484 | 0.578 | 360.731 | 361.464 | 177.682 | 150.439 | 1.305 | 3.723 | 10.397 | 1.115 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=770 p95_us=1093 max_us=1128`

`U04_PROVEN 208 identified preview frames match reopened memory readings, one point per metric per timestamp, unchanged reports`

`U04_DRAIN pulse_us=30114 all_us=946255 verified 2768 actual memory points and reopened settings`

<a id="post-090"></a>

### 090 候选与合并后主线 · 2026-12-25 UTC

审查 [#100](https://github.com/zemeng5208/winstrata/pull/100) 全部 54 文件，受保护策略通过后（`Approve gate policy at 2536bd912a75b7caefd9614f981271716766ffda`，策略 run [51800719115](https://github.com/zemeng5208/winstrata/actions/runs/51800719115)）按常规合并。精确候选 `c9b761451432eff6d59384b285f2491e56876dd1` 与合并后主线 `827a5b54d6ced8cf466211c4e6ab376ac5ab2799` 共享双父提交（`046ade268ed0e20d9bcc750be54399de4e708449`、`2536bd912a75b7caefd9614f981271716766ffda`）与树哈希 `c2677e2bf70dc384572c891f96caab6c709a30e0`。

- **候选 · 80/80**：[工作区](https://github.com/zemeng5208/winstrata/actions/runs/51797235509) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51797618507) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51797634567) · [读者](https://github.com/zemeng5208/winstrata/actions/runs/51797648777) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51797602810) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51797582412) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51797546203) · [程序视图](https://github.com/zemeng5208/winstrata/actions/runs/51797518884) · [资源预览与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51797491190)。Windows 通过 441 项、Ubuntu 通过 408 项。18/18 窗口退出释放（浏览器等待 248.3–347.5 毫秒，中位 283.5 毫秒）。Suite `h` 核验 48→24→8 收敛、208 预览帧匹配重开内存点、`U04_DRAIN` 核验 2843 实测点。
- **合并后主线 · 80/80**：[工作区](https://github.com/zemeng5208/winstrata/actions/runs/51801116282) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51803080730) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51803095724) · [读者](https://github.com/zemeng5208/winstrata/actions/runs/51803113789) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51803062702) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51803033927) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51802986371) · [程序视图](https://github.com/zemeng5208/winstrata/actions/runs/51802959401) · [资源预览与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51802932431)。Windows 通过 441 项、Ubuntu 通过 408 项。`official_gui_windows (3)` 首启（[job 160150617575](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160150617575)）复现 [ERR-147](modules/desktop.md#err-147)（10 秒冷挂载超时，同机 #2–#6 通过）；同提交 `--failed` 复跑（[job 160154183687](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160154183687)）在原期限内 6/6 通过（三机 18/18 退出，浏览器等待 253.5–355.3 毫秒，中位 283.9 毫秒）。[Suite `h` 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51802932431/job/160150105267) 9 阶段全过（48→24→8，burst 288，均核 0.350–0.380，RSS 357.1–360.3 MB，`U04_FRAMES` 中位 785 us，208 预览帧匹配，`U04_DRAIN` 2806 点）；[Suite `g` 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51802959401/job/160150191299) 通过（`U04_FRAMES` 中位 793 us，`U04_DRAIN` 3119 点）。

<a id="pr-089"></a>

## 2026-12-25 · 计划 089 · 程序列表和软件活动共用采样

在 `pr/089-shared-program-sample` 接续 `3b45ae73`、`c4f82576` 中保存的开发工作。保留 088 的窗口清理、服务读取、测试程序修复和旧暂存。复读交接、状态、错误、全部 84 项登记、架构、协议、验收和 AG-65 `2369b6fdd1f5c8cdb4644ceedc2c01658e383540`。编译和测试仅用 GitHub 托管机。

[088 主线](#post-088) `120146bf` 与候选树相同，已快进并复查原生、端到端和待办记录。按升级授权保留正常保护与合并顺序。

[程序依赖](../architecture/DEPENDENCY.md#program-details)支持从进程与活动或插件详情打开。原列表和手动选择只需 Process 和 Dependency。按提示启用 Apps 后点「查看占用和进程号」。按完整路径查看文件大小、分配空间和 PID。可勾选程序、检查依赖、筛选和清空。来源改变、后台隐藏和锁定清理私有数据。只关闭 Apps 时保留两方仍有权读取的普通列表和依赖图。

复用 081 和 086 登记、Process 采样、Apps 文件核验和现有控件。详情占两份登记，已占用 15 份时一起拒绝。固定两组后，原始帧仅转交一次。核验权限代次、序号、时间与请求数。仍限 16 份、3 秒。没有新依赖、权限、后台任务、存储或历史测量。平台读取、插件协议、外部 SDK 和发行内容策略不变。更新架构、接口、界面来源、隔离登记、需求、计划、验收和交接。计划顺序测试包含 000 至 089 共 90 项，门禁规则不变。

[保存前原生测试](https://github.com/zemeng5208/winstrata/actions/runs/51577452256)为 Windows 227、Ubuntu 209 项。[沿用 088 测试程序后](https://github.com/zemeng5208/winstrata/actions/runs/51787347447)为 Windows 228、Ubuntu 209 项。核验正反顺序、同名排除、撤销重选、满队列、后到者和跨实例拒绝。[界面构建](https://github.com/zemeng5208/winstrata/actions/runs/51577964378)含 20 个测试和 8 个产物散列。[实际界面](https://github.com/zemeng5208/winstrata/actions/runs/51787327140)先核实一次独立列表和图，再核实四份登记、同一时刻与序号。Windows 为 21，Ubuntu 为 19。两端各测中英文、三套主题、14 档宽度和两种侧栏。[隐私检查](https://github.com/zemeng5208/winstrata/actions/runs/51578956536)两端共六组，关闭自动刷新后锁定、解锁、逐项退出、恢复和清理。保留 [OI-067](OPEN_ITEMS.md#oi-067)。

### 089 · 开发分支性能对照

相同 48 份交付从 48 次进程实测减少到 8 次。正反两轮平均占用 0.302 核，常驻内存分别为 359.375、359.701 MB。多读者减少重复采样，未证明整机负载或 SSD 磨损下降。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51578469851/job/159414281239) · AMD EPYC 9V74 80-Core Processor · 4 个逻辑处理器，17174.36 MB。

10 段各 60 秒，每段含预热和收尾逐轮核对 66 次全 25 插件运行，跟踪 45 个进程，救援权限关闭。以 1、2、6 份请求组成一批，各交付 24 份列表和 24 份软件活动，再反向各跑一次。交替改变先交付哪一类。每批仅取一帧，核对序号、时间、完整路径、文件大小及投影隔离。软件活动每份核对四个进程并排除同名第五个进程。burst 为六份独立登记，pick 为三对同批登记，各 48 批。最后验证 Pulse。整批计时从开始并发登记到最后一份交付，不含断言。八组时 P95 等于最大值。

| 阶段 | 同批人数 | 实测次数 | 交付数 | 列表 | 软件活动 | 整组中位 ms | P95 ms | 最大 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 24 | 24 | 424.58 | 603.21 | 618.04 |
| two | 2 | 24 | 48 | 24 | 24 | 412.75 | 597.04 | 599.63 |
| six | 6 | 8 | 48 | 24 | 24 | 384.75 | 589.64 | 589.64 |
| six2 | 6 | 8 | 48 | 24 | 24 | 492.48 | 646.71 | 646.71 |
| two2 | 2 | 24 | 48 | 24 | 24 | 529.61 | 748.91 | 751.21 |
| one2 | 1 | 48 | 48 | 24 | 24 | 397.60 | 583.44 | 591.04 |
| burst | 6 | 48 | 288 | 144 | 144 | 481.20 | 706.36 | 747.37 |
| pick | 6 | 48 | 288 | 144 | 144 | 691.28 | 754.92 | 788.38 |

内存与读写均用十进制 MB。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增长按工作区计。SSD 物理磨损未知。此处测宿主与进程，界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 17.391 | 0.290 | 7.246 | 0.359 | 0.391 | 357.814 | 359.133 | 175.826 | 153.174 | 1.290 | 0.000 | 6.676 | 1.140 |
| one | 60.000 | 18.391 | 0.307 | 7.663 | 0.391 | 0.438 | 358.497 | 359.014 | 175.484 | 153.675 | 1.345 | 3.154 | 10.036 | 1.109 |
| two | 60.000 | 18.297 | 0.305 | 7.624 | 0.391 | 0.446 | 358.906 | 359.412 | 175.838 | 153.704 | 1.306 | 0.123 | 6.595 | 1.110 |
| six | 60.000 | 18.016 | 0.300 | 7.507 | 0.391 | 0.500 | 359.201 | 359.825 | 176.460 | 153.442 | 1.271 | 0.004 | 6.042 | 1.109 |
| six2 | 60.000 | 18.172 | 0.303 | 7.572 | 0.375 | 0.406 | 360.201 | 361.267 | 177.683 | 154.001 | 1.271 | 0.000 | 6.050 | 1.109 |
| two2 | 60.000 | 17.969 | 0.299 | 7.487 | 0.391 | 0.445 | 360.989 | 361.447 | 178.724 | 153.704 | 1.340 | 0.000 | 6.066 | 1.140 |
| one2 | 60.000 | 17.813 | 0.297 | 7.422 | 0.391 | 0.438 | 360.254 | 360.907 | 177.305 | 153.675 | 1.345 | 0.201 | 7.451 | 1.109 |
| burst | 60.000 | 18.547 | 0.309 | 7.728 | 0.406 | 0.453 | 360.727 | 361.173 | 177.814 | 155.339 | 1.356 | 0.000 | 7.066 | 1.110 |
| pick | 60.000 | 18.547 | 0.309 | 7.728 | 0.406 | 0.453 | 360.761 | 361.488 | 178.074 | 156.426 | 1.391 | 0.000 | 6.119 | 1.141 |
| frame | 60.000 | 17.797 | 0.297 | 7.415 | 0.391 | 0.422 | 361.728 | 362.226 | 179.626 | 153.793 | 1.299 | 0.000 | 6.603 | 1.109 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=667 p95_us=836 max_us=889`

`U04_DRAIN pulse_us=43489 all_us=1101778 verified 3129 actual memory points and reopened settings`

<a id="post-089"></a>

### 089 候选与合并后主线 · 2026-12-25 UTC

复核 [#99](https://github.com/zemeng5208/winstrata/pull/99) 全部 52 个文件，按 AG-24 授权在受保护策略检查通过后正常合并。候选 `d7c1ddfdeeec313a389369f3569380fe3dbd0b0f` 与合并主线 `046ade268ed0e20d9bcc750be54399de4e708449` 有相同的两个父提交（`120146bfcb934821e74bdeaa20b4aeefc18ab03c`、`233d98b602073caa1634fc4d18456d9bac1750c5`）和文件树 `57e4d2adcd4dc0825df026786b4e1fd756900178`。

- **候选 · 71/71**：[常规](https://github.com/zemeng5208/winstrata/actions/runs/51790567919) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51790759372) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51790788050) · [读者](https://github.com/zemeng5208/winstrata/actions/runs/51790815195) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51790734202) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51790696978) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51790668062) · [程序视图与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51790638821)。Windows 436 项、Ubuntu 403 项通过。18 次真实窗口退出全部通过（首次挂载 4.688、5.590、4.630 秒；浏览器等待 257–333 毫秒，中位 271 毫秒）。[25 插件作业](https://github.com/zemeng5208/winstrata/actions/runs/51790638821/job/160110948935)（AMD EPYC 9V74，4 核，17174.36 MB，45 进程）：`one`/`one2` 平均 0.279/0.300 核、RSS 359.407/361.099 MB；`six`/`six2` 平均 0.307/0.275 核、RSS 360.143/361.173 MB；`U04_DRAIN` 核实 3141 个实测内存点。
- **合并后主线 · 71/71**：[常规](https://github.com/zemeng5208/winstrata/actions/runs/51793504393) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51793670641) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51793698343) · [读者](https://github.com/zemeng5208/winstrata/actions/runs/51793721552) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51793644782) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51793618636) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51793593518) · [程序视图与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51793564263)。Windows 436 项、Ubuntu 403 项通过。18 次真实窗口退出全部通过（首次挂载 5.286、5.140、5.290 秒；浏览器等待 251–576 毫秒，中位 307 毫秒）。[25 插件作业](https://github.com/zemeng5208/winstrata/actions/runs/51793564263/job/160120287882)（AMD EPYC 7763，4 核，17174.36 MB，45 进程）：`regular` 0.386 核 / 358.087 MB RSS；`one`/`one2` 0.365/0.373 核、RSS 358.667/360.844 MB、进程逻辑读写 151.998/1.383 与 151.441/1.348 MB、整机磁盘读写 0.111/7.045 与 0.033/6.406 MB；`six`/`six2` 0.352/0.365 核、RSS 359.415/360.873 MB、进程逻辑读写 151.765/1.275 与 151.206/1.274 MB、整机磁盘读写 0.000/6.103 与 3.154/10.302 MB；`U04_DRAIN` 核实 3106 个实测内存点。

<a id="pr-088"></a>

## 2026-12-24 · 计划 088 · WebView2 退出清理

从 [#97](https://github.com/zemeng5208/winstrata/pull/97) 合并的 `8b15ab5c` 在 `pr/088-webview-profile-exit` 优先处理 [ERR-174](modules/desktop.md#err-174)。复读 AG-65 `5245aa303c5aa96fcdf1b43f91502caf20ef7f4f`、交接、进度、规范、架构、验收及全部 84 条登记。暂停后续合并。未提交 PR 的共用程序采样改动已独立保留，退出修复主线复验后接续。只在 GitHub 托管机编译和测试。

[微软头文件核验](https://github.com/zemeng5208/winstrata/actions/runs/51580176409/job/159420028953)从 NuGet 只读检查 1.0.2903.40。`WebView2.h` 的 SHA-256 为 `8d298691104964129bd6bd8fc3119608607d794135752dc02217f72f7bddedb1`。核对浏览器进程号方法的槽位 37 与 UINT32 输出，以及控制器关闭与取视图的槽位 24、25。只在隔离任务读取头文件。沿用 Windows 目标依赖与原界面，在托盘、恢复和完全退出时验证实际窗口。

[原清理顺序](https://github.com/zemeng5208/winstrata/actions/runs/51580176409) 18 次退出都记录文件占用。首次修复 35/36，见 [ERR-174](modules/desktop.md#err-174)。另记录 Ubuntu 字体下载导致锁定作业取消的 [ERR-175](modules/desktop.md#err-175)。

在原 STA 销毁前分派消息并等待本次浏览器。等待与重试合用原来的 2,275 毫秒。只申请同步权限，不按进程名查找，不终止进程，不清理既往目录。保留控制器挂载、首次认证各 10 秒和完全退出时的目录断言。第二版首次挂载出现 [ERR-147](modules/desktop.md#err-147)。[原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345)后 36/36 通过。[四台托管机](https://github.com/zemeng5208/winstrata/actions/runs/51582242569)另测 96/96，浏览器等待中位 282 毫秒、P95 385 毫秒、最长 437 毫秒。[最终验证](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) `2533bc12` 追加队列标记断言，三台各 12/12。实测正式页面、缩放、关闭到托盘、恢复、完全退出和再开。没有新界面、依赖或交付内容。各阶段继续跑全插件、双端构建和隔离检查。

[首个候选](https://github.com/zemeng5208/winstrata/pull/98) `987f0a71` 的 Windows、Ubuntu 与汇总通过。追加回归发现 [ERR-176](modules/core.md#err-176) 与 [ERR-177](modules/strata-apps.md#err-177)。保留草稿并按原要求排查。

首次候选共 60/62 通过。[首次候选退出](https://github.com/zemeng5208/winstrata/actions/runs/51584104234)三台各六次，三台首次挂载 6.402、5.741、5.894 秒。18 次浏览器等待 267–341 毫秒，中位 284 毫秒。第一次并发图返回不可用，原作业复跑在更早的列表阶段确认五人入组。见 [ERR-176](modules/core.md#err-176) 和 [ERR-180](modules/desktop.md#err-180)。[诊断按钮](modules/desktop.md#err-178)已核实。保留所有失败。复读 AG-65 `d7027d8cae9cd5dcf6c123d21acd19949be0110a`，核对平台读取、测试用程序、权限和两端构建。

[ERR-177](modules/strata-apps.md#err-177) 的定向复验 120 项及完整模块 44 项通过。针对 [ERR-179](modules/strata-services.md#err-179) 沿用内核严格增长策略，单次有界读取服务配置。无新依赖或权限。与退出修复一同跑[双端原生](https://github.com/zemeng5208/winstrata/actions/runs/51587707370)，三台 Windows 各 54 项，Ubuntu 47 项。使用原正式界面，从插件及进程与活动进入依赖页，核对同名排除、筛选、撤权和恢复。[修正脚本](https://github.com/zemeng5208/winstrata/actions/runs/51587410695)与[服务修复后](https://github.com/zemeng5208/winstrata/actions/runs/51587935871)各四台，均核对中英文、三套主题、14 档宽度和两种侧栏。额外 21 组见[追加重复查询](https://github.com/zemeng5208/winstrata/actions/runs/51588317448)。

首次候选[全开对照](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159432630561)在 Windows Server 2022、AMD EPYC 7763、4 个逻辑处理器、17,174.36 MB 上进行。每段 60 秒，跟踪 45 个进程，66 次核对全 25 插件。首个共享查询阶段平均 0.437 核、RSS 360.478 MB、进程逻辑读写 151.977 / 1.613 MB（含管道）、整机磁盘读写 1.077 / 32.776 MB。后者包含虚拟机其他负载，SSD 物理磨损未知。两轮交替查询中位独立 388 毫秒、共享 253 毫秒。保留原对照，变更后重新核验。

<a id="post-088"></a>

### 088 修订候选与合并后主线 · 2026-12-25 UTC

复核 [#98](https://github.com/zemeng5208/winstrata/pull/98) 全部 36 个文件和审阅对话。按 AG-24 授权完成[提交确认](https://github.com/zemeng5208/winstrata/pull/98#issuecomment-8066809708)，[保护策略](https://github.com/zemeng5208/winstrata/actions/runs/51788282739)与全部检查通过后正常合并。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/51788352422)通过。候选 `2e440d62b1d88175f454aaa446148132d8a2a97b` 与主线 `120146bfcb934821e74bdeaa20b4aeefc18ab03c` 有相同的两个父提交 `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9`、`2369b6fdd1f5c8cdb4644ceedc2c01658e383540` 和文件树 `d69aad78231497074b280874e1db9ffbeee6fc0a`。

下表内存和读写单位为十进制 MB。逻辑读写包含管道，虚拟机整机磁盘计数包含其他负载。SSD 物理磨损未知。保留 [ERR-174](modules/desktop.md#err-174)、[ERR-177](modules/strata-apps.md#err-177)、[ERR-179](modules/strata-services.md#err-179) 和 [ERR-180](modules/desktop.md#err-180) 首次失败。双端冷启动、四人查询、独立释放与拒绝重放均通过。[ERR-176](modules/core.md#err-176) 原始原因仍未知，保留 Windows 10/11 客户端验收。

#### 修订候选 · 62/62

[常规](https://github.com/zemeng5208/winstrata/actions/runs/51589101223) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51787050308) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/51787086528) · [读者与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51787107343) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51787028030) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51589241791) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51589181361)

Windows 434 项，Ubuntu 401 项。三台 Windows 首次挂载 7.656、8.466、5.692 秒。18 次实际退出通过，浏览器等待 284–920 毫秒，中位 309 毫秒。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51589241791/job/159450209287) · INTEL(R) XEON(R) PLATINUM 8573C · 4 个逻辑处理器，17174.36 MB。每段 60 秒跟踪 45 个进程，逐轮核对 25 个插件运行，共 66 次。每段依赖查询 48 次，共 144 页、288 条模块记录。正反次序各取一次，表中为两个阶段的均值。耗时列取每段完整查询的中位数再平均。

| 方式 | 毫秒 | 平均核数 | 平均 RSS | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 净增长 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 独立 | 232.145 | 0.516 | 361.373 | 153.424 | 1.437 | 2.349 | 8.178 | 1.123 |
| 共享 | 151.971 | 0.429 | 361.059 | 154.495 | 1.603 | 0.039 | 7.522 | 1.106 |

#### 合并后主线 · 62/62

[常规](https://github.com/zemeng5208/winstrata/actions/runs/51788352466) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51788463524) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/51788485697) · [读者与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51788504209) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51788440039) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51788418257) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51788397288)

Windows 434 项，Ubuntu 401 项。三台 Windows 首次挂载 4.985、6.198、5.693 秒。18 次实际退出通过，浏览器等待 278–353 毫秒，中位 290 毫秒。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51788418257/job/160103860469) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。每段 60 秒跟踪 45 个进程，逐轮核对 25 个插件运行，共 66 次。每段依赖查询 48 次，共 144 页、288 条模块记录。正反次序各取一次，表中为两个阶段的均值。耗时列取每段完整查询的中位数再平均。

| 方式 | 毫秒 | 平均核数 | 平均 RSS | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 净增长 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 独立 | 273.818 | 0.517 | 360.237 | 150.481 | 1.427 | 46.517 | 66.245 | 1.115 |
| 共享 | 186.749 | 0.418 | 360.051 | 153.096 | 1.639 | 0.687 | 7.202 | 1.114 |

<a id="pr-087"></a>

## 2026-12-24 · 计划 087 · 安全观测

从 086 的 `bbe68321` 在 `pr/087-security-observations` 独立开发。复读 AG-65 `bbe683211aa86209b12e9a0afb976af84a35f2de`、全部交接、进度、错误、未验收登记与验收矩阵。桌面原有仪表板目录，没有启用与操作入口。沿用 037 只读平台查询、Process 的实际快照、081 和 086 的登记机制与活动页。默认不取进程模块。共享检查只在内存保留，不读取目录内的清单内容，保留原有原生调用。

核对 [#96](https://github.com/zemeng5208/winstrata/pull/96) 的候选与主线树和父提交后快进到 `25ab95a4`。复读 84 项登记和平台记录。首轮原生测试 Windows 223 项、Ubuntu 206 项通过。[桌面桥接](https://github.com/zemeng5208/winstrata/actions/runs/51520682182) Windows 224 项、Ubuntu 207 项通过。含系统状态独立查看、两个同名进程、目录范围、无效 PID、暂停、撤权重选、读取后清理和保留原生游标。新页面接入前发现 [ERR-171](modules/strata-security.md#err-171)。

[ERR-171](modules/strata-security.md#err-171) 的[初次回归](https://github.com/zemeng5208/winstrata/actions/runs/51521804136)及[首轮界面](https://github.com/zemeng5208/winstrata/actions/runs/51523607787)、[锁定与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51524229212)通过。追加测试发现 [ERR-172](modules/core.md#err-172)，Process 选择变化会取消无关的独立检查。仅按实际使用的提供方取消。`5559a2bb` 在 [Windows 225 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188)和 [Ubuntu 207 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672)中通过。[界面重建](https://github.com/zemeng5208/winstrata/actions/runs/51525066874)通过 18 项，与托管端核对 8 份产物的 SHA-256。

[更新后的真实窗口](https://github.com/zemeng5208/winstrata/actions/runs/51526864224)和[隐私回归](https://github.com/zemeng5208/winstrata/actions/runs/51526913361)共通过 6 项。Windows Server 2022 使用实际桌面 WebView2，Ubuntu 24.04 技术储备用 Chrome 连接本机桌面服务。两处插件详情和活动入口均可进入，按提示授权、启用、检查、对比和清除。核对中英文、三套主题、480 至 1,590 的 14 档宽度和两种侧栏状态。真实测试文件的只读属性变更只标出该项。两个授权进程与同名范围外实例分开。Process 暂停和恢复时清掉关联结果，保留独立结果。关闭仪表板刷新时锁库，分别结束真实测试插件，确认清除并从设置、服务和插件中心恢复，另一实例保持运行。

只在 GitHub 托管机编译、运行界面与测试。核对 19 个原生文件和 8 个界面源码与对应作业，含托管端重建的 3 个变更产物在内的 30 个产品及测试文件与上述两组界面验证一致。首轮[全插件负载](https://github.com/zemeng5208/winstrata/actions/runs/51524336491/job/159235289711)在修正 ERR-172 之前完成，保留作对照。

[四个请求](https://github.com/zemeng5208/winstrata/actions/runs/51528471485)包含一个真实窗口操作和三个并发请求。双端核对同一采样、当前 PID、原始时间和文件选择，目标不同的前次检查独立取样。窄屏核对请求数，离页后重进恢复独立查看。见 [ERR-173](modules/desktop.md#err-173)。

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51526834220/job/159243500423) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

10 段各 60 秒，每段含预热和收尾逐轮核对 66 次全 25 插件运行，跟踪 45 个进程，救援权限关闭。常规负载后按 1、2、6 人及相反顺序各交付 48 份检查。同组共享一次真实观测，每次核对一个文件属性、四个范围内实例及排除同名第五个实例。burst 和 pick 各用 48 组六人分别检查带模块和不取进程的请求。末段实测 Pulse。时间含并发登记至整组交付与校验。八组时 P95 等于最大值。

| 阶段 | 同批人数 | 实测次数 | 交付数 | 文件属性 | 模块行 | 整组中位 ms | P95 ms | 最大 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 48 | 192 | 177.12 | 195.38 | 200.40 |
| two | 2 | 24 | 48 | 48 | 192 | 174.25 | 227.18 | 236.65 |
| six | 6 | 8 | 48 | 48 | 192 | 213.88 | 241.56 | 241.56 |
| six2 | 6 | 8 | 48 | 48 | 192 | 199.96 | 281.48 | 281.48 |
| two2 | 2 | 24 | 48 | 48 | 192 | 251.50 | 262.93 | 263.32 |
| one2 | 1 | 48 | 48 | 48 | 192 | 158.91 | 284.11 | 284.38 |
| burst | 6 | 48 | 288 | 288 | 1152 | 206.93 | 315.00 | 323.34 |
| pick | 6 | 48 | 288 | 288 | 0 | 17.25 | 27.59 | 29.39 |

内存与读写均用十进制 MB。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增长按工作区计。SSD 物理磨损未知。此处测宿主与进程，界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.000 | 0.367 | 9.167 | 0.453 | 0.500 | 357.879 | 359.231 | 175.933 | 150.937 | 1.286 | 0.356 | 7.324 | 1.137 |
| one | 60.000 | 24.656 | 0.411 | 10.273 | 0.484 | 0.609 | 358.602 | 359.342 | 175.490 | 151.781 | 1.708 | 0.000 | 6.021 | 1.140 |
| two | 60.000 | 23.844 | 0.397 | 9.935 | 0.484 | 0.547 | 359.229 | 359.707 | 176.183 | 152.060 | 1.499 | 9.375 | 13.251 | 1.140 |
| six | 60.000 | 22.516 | 0.375 | 9.382 | 0.469 | 0.547 | 359.467 | 360.088 | 176.718 | 151.874 | 1.381 | 0.234 | 31.144 | 1.109 |
| six2 | 60.000 | 22.781 | 0.380 | 9.492 | 0.484 | 0.578 | 360.348 | 361.374 | 178.000 | 151.682 | 1.323 | 0.045 | 6.324 | 1.108 |
| two2 | 60.000 | 23.375 | 0.390 | 9.740 | 0.484 | 0.547 | 361.577 | 362.054 | 179.249 | 152.061 | 1.463 | 0.000 | 6.054 | 1.109 |
| one2 | 60.000 | 23.609 | 0.393 | 9.837 | 0.516 | 0.547 | 360.831 | 361.222 | 177.817 | 151.785 | 1.673 | 3.187 | 9.241 | 1.109 |
| burst | 60.000 | 26.250 | 0.438 | 10.938 | 0.516 | 0.578 | 360.976 | 361.447 | 177.941 | 153.761 | 1.674 | 0.008 | 6.279 | 1.110 |
| pick | 60.000 | 23.766 | 0.396 | 9.902 | 0.516 | 0.531 | 361.084 | 361.587 | 178.447 | 151.998 | 1.440 | 0.057 | 7.156 | 1.110 |
| frame | 60.000 | 22.094 | 0.368 | 9.206 | 0.445 | 0.484 | 362.354 | 362.758 | 180.340 | 150.998 | 1.299 | 0.000 | 6.390 | 1.109 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=784 p95_us=1057 max_us=1158`

`U04_DRAIN pulse_us=69219 all_us=1220548 verified 3108 actual memory points and reopened settings`

相同交付量的正反两轮取均值。首轮单人和六人每分钟进程逻辑写入 1.655 和 1.323 MB，修复后为 1.690 和 1.352 MB。修复版平均使用 0.402 和 0.377 个逻辑核，平均 RSS 合计 359.717 和 359.907 MB。后台采样仍在运行。48 份结果需要的安全检查从 48 次减到 8 次。虚拟机整机写入分别为 7.631 和 18.734 MB。整机写入未随进程逻辑写入下降，无法判定 SSD 磨损。托管机和背景负载可能不同，共享页可能重复计算，尚未证明客户端达标。

自审核对本次 65 个文件、087 顺序、进程投影、实例与范围、撤权、传输限制、旧调用和三主题。只增加计划清单的准确预期，原保护、断言、超时和依赖不变。复查 84 条未验收登记。Windows 10/11 客户端、授权环境的证书变化、长时和整机测量仍见 [E2E-14](OPEN_ITEMS.md#e2e-14)、[OI-066](OPEN_ITEMS.md#oi-066) 和 [OI-067](OPEN_ITEMS.md#oi-067)。后续 U04 优先让兼容的 Apps 与 Dependency 程序列表共用下一次观测。

<a id="post-086"></a>

### 086 候选和合并后主线 · 2026-12-24 UTC

[#96](https://github.com/zemeng5208/winstrata/pull/96) 在 `2a6d7db4867ee12284a28c10ad65c674902ced7f` 上复核提交 `bbe683211aa86209b12e9a0afb976af84a35f2de` 的全部 49 个文件和审阅记录。依 AG-24 的升级授权记录[该提交确认](https://github.com/zemeng5208/winstrata/pull/96#issuecomment-8022554302)。[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/51521112286) 和所有保护检查通过后正常合并。候选 `20c439a8083d3ff30c1da5545650195504518651` 与主线 `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3` 的两个父提交和文件树 `d250cb5b1ea8698b8e3ef07ba9e1074005530968` 一致。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/51521249006)通过。

- 候选 55/55 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51518348650) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51518575232) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51518611804) · [共享查看](https://github.com/zemeng5208/winstrata/actions/runs/51518645648) · [Pulse 与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51518536122) · [依赖与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51518486958)
- 主线 55/55 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51521248951) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51521432723) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51521461883) · [共享查看](https://github.com/zemeng5208/winstrata/actions/runs/51521488515) · [Pulse 与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51521388039) · [依赖与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51521362934)

两轮均为 Windows 427 项、Ubuntu 398 项。复核 18 次 WebView2 启动、双语、三主题、14 档宽度、四个读者、清理顺序、锁定与恢复、停用和退出。两端验证拒绝相同 PID 时返回 403、撤销再选后旧图不可读、无效偏移不影响其他人，见 [ERR-168](modules/desktop.md#err-168)、[ERR-169](modules/core.md#err-169) 和 [ERR-170](modules/core.md#err-170)。加密交替写入、归档重开与实物隔离复验通过。两次重开均找到全部 48 帧且每帧恰有一个历史点。保留 [OI-066](OPEN_ITEMS.md#oi-066) 和 [OI-067](OPEN_ITEMS.md#oi-067)。

**候选 · 逐人对照和同批交付**

[单人负载](https://github.com/zemeng5208/winstrata/actions/runs/51518486958/job/159216407299) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 323.158 | 328.057 | 398.033 | 402.532 | 0.518 |
| modules | 144 | 288 | 318.777 | 325.849 | 374.992 | 381.240 | 0.431 |
| modules2 | 144 | 288 | 369.010 | 376.140 | 403.448 | 410.533 | 0.458 |
| direct2 | 144 | 288 | 504.767 | 508.341 | 560.097 | 573.030 | 0.590 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.297 | 0.372 | 9.290 | 0.477 | 0.609 | 357.656 | 359.186 | 175.808 | 150.938 | 1.254 | 0.000 | 6.824 | 1.109 |
| direct | 60.000 | 31.109 | 0.518 | 12.962 | 0.688 | 0.719 | 359.683 | 360.489 | 176.829 | 149.792 | 1.426 | 0.033 | 7.225 | 1.114 |
| modules | 60.000 | 25.875 | 0.431 | 10.781 | 0.578 | 0.641 | 360.522 | 361.046 | 177.338 | 151.981 | 1.611 | 0.000 | 5.689 | 1.113 |
| modules2 | 60.000 | 27.484 | 0.458 | 11.452 | 0.578 | 0.609 | 360.831 | 361.419 | 177.821 | 151.981 | 1.612 | 0.000 | 5.829 | 1.114 |
| direct2 | 60.000 | 35.391 | 0.590 | 14.746 | 0.813 | 0.875 | 361.953 | 363.131 | 179.613 | 149.152 | 1.429 | 0.000 | 5.988 | 1.117 |
| legacy | 60.000 | 22.484 | 0.375 | 9.368 | 0.469 | 0.500 | 362.947 | 363.487 | 181.147 | 151.582 | 1.349 | 3.154 | 9.278 | 1.143 |
| frame | 60.000 | 22.609 | 0.377 | 9.421 | 0.477 | 0.554 | 361.795 | 362.504 | 179.265 | 150.998 | 1.267 | 0.033 | 8.868 | 1.080 |
| mix | 60.000 | 31.234 | 0.521 | 13.014 | 0.738 | 0.844 | 362.228 | 363.012 | 179.708 | 149.768 | 1.485 | 0.000 | 5.870 | 1.084 |
| mix2 | 60.000 | 29.703 | 0.495 | 12.376 | 0.641 | 0.730 | 362.397 | 363.184 | 179.601 | 149.769 | 1.485 | 0.000 | 5.800 | 1.084 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 503 / 540 ms，共享 249 / 423 ms。进程采样完成至首页返回的中位数 / P95 分别为 105 / 148 和 4 / 68 ms。各段分位数单独统计。

`U04_DRAIN pulse_us=37966 all_us=702326 verified 2769 actual memory points and reopened settings`

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51518486958/job/159216407595) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

10 段各 60 秒，逐段 66 轮检查全 25 插件运行，跟踪 45 个进程，救援权限关闭。先测常规负载，再按 1、2、6 人和相反顺序各交付 48 份完整图。每位读者读完全部分页并单独清除。每份核对 4 个进程、排除第 5 个。burst 与 pick 各用 48 组 6 人压测依赖图和程序列表。时延从创建这组请求到最后一份交付完成，逐组计时。只有 8 组的阶段 P95 就是最大值。最后独立读取 Pulse。

| 阶段 | 同批人数 | 实测次数 | 交付数 | 页数 | 模块行 | 整组中位 ms | P95 ms | 最大 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 183.82 | 205.97 | 210.62 |
| two | 2 | 24 | 48 | 144 | 288 | 161.35 | 224.47 | 232.56 |
| six | 6 | 8 | 48 | 144 | 288 | 214.68 | 249.23 | 249.23 |
| six2 | 6 | 8 | 48 | 144 | 288 | 199.97 | 309.10 | 309.10 |
| two2 | 2 | 24 | 48 | 144 | 288 | 253.71 | 284.54 | 286.28 |
| one2 | 1 | 48 | 48 | 144 | 288 | 170.06 | 286.80 | 297.71 |
| burst | 6 | 48 | 288 | 864 | 1728 | 262.15 | 358.90 | 375.52 |
| pick | 6 | 48 | 288 | 0 | 0 | 509.24 | 742.31 | 767.93 |

内存与读写均用十进制 MB。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增长按工作区计。SSD 物理磨损未知。此处测宿主与进程，界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.266 | 0.388 | 9.694 | 0.477 | 0.523 | 357.436 | 358.707 | 175.850 | 150.786 | 1.286 | 0.475 | 7.094 | 1.137 |
| one | 60.000 | 25.906 | 0.432 | 10.794 | 0.539 | 0.641 | 359.161 | 359.924 | 176.060 | 151.434 | 1.621 | 0.188 | 6.021 | 1.110 |
| two | 60.015 | 26.000 | 0.433 | 10.831 | 0.563 | 0.746 | 359.993 | 360.526 | 177.085 | 152.132 | 1.521 | 333.925 | 100.427 | 1.113 |
| six | 60.000 | 24.781 | 0.413 | 10.326 | 0.547 | 0.563 | 360.254 | 360.817 | 177.452 | 152.183 | 1.483 | 6.533 | 8.578 | 1.140 |
| six2 | 60.016 | 23.641 | 0.394 | 9.848 | 0.508 | 0.578 | 361.354 | 362.283 | 179.034 | 152.272 | 1.505 | 0.181 | 7.338 | 1.110 |
| two2 | 60.000 | 24.891 | 0.415 | 10.371 | 0.578 | 0.625 | 362.151 | 362.594 | 180.426 | 151.826 | 1.518 | 0.000 | 5.923 | 1.110 |
| one2 | 60.000 | 26.094 | 0.435 | 10.872 | 0.563 | 0.625 | 361.241 | 361.824 | 178.763 | 152.554 | 1.622 | 0.033 | 5.980 | 1.111 |
| burst | 60.016 | 28.438 | 0.474 | 11.846 | 0.578 | 0.656 | 361.561 | 362.090 | 179.219 | 158.380 | 2.385 | 3.154 | 10.302 | 1.081 |
| pick | 60.000 | 24.047 | 0.401 | 10.020 | 0.484 | 0.563 | 361.820 | 362.439 | 179.569 | 152.076 | 1.300 | 0.066 | 6.713 | 1.079 |
| frame | 60.000 | 22.063 | 0.368 | 9.193 | 0.469 | 0.516 | 362.915 | 363.504 | 181.236 | 150.998 | 1.298 | 0.000 | 6.443 | 1.108 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=809 p95_us=1081 max_us=1148`

`U04_DRAIN pulse_us=48309 all_us=857332 verified 3094 actual memory points and reopened settings`

**主线 · 逐人对照和同批交付**

[单人负载](https://github.com/zemeng5208/winstrata/actions/runs/51521362934/job/159225719509) · AMD EPYC 9V45 96-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 195.658 | 197.969 | 215.042 | 222.974 | 0.421 |
| modules | 144 | 288 | 110.978 | 114.873 | 199.791 | 208.018 | 0.316 |
| modules2 | 144 | 288 | 146.829 | 150.890 | 159.845 | 229.807 | 0.324 |
| direct2 | 144 | 288 | 235.724 | 238.166 | 258.051 | 279.456 | 0.410 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.016 | 18.781 | 0.313 | 7.823 | 0.422 | 0.453 | 357.816 | 358.892 | 175.528 | 154.850 | 1.258 | 334.214 | 97.838 | 1.112 |
| direct | 60.000 | 25.266 | 0.421 | 10.527 | 0.516 | 0.578 | 360.125 | 360.804 | 176.610 | 154.317 | 1.459 | 0.243 | 6.956 | 1.143 |
| modules | 60.000 | 18.969 | 0.316 | 7.904 | 0.391 | 0.422 | 360.706 | 361.226 | 177.229 | 156.452 | 1.645 | 9.653 | 13.100 | 1.143 |
| modules2 | 60.000 | 19.469 | 0.324 | 8.112 | 0.406 | 0.453 | 361.066 | 361.718 | 177.619 | 155.894 | 1.702 | 0.239 | 8.845 | 1.144 |
| direct2 | 60.000 | 24.609 | 0.410 | 10.254 | 0.516 | 0.578 | 362.260 | 363.303 | 179.371 | 154.824 | 1.424 | 0.045 | 6.128 | 1.112 |
| legacy | 60.000 | 18.094 | 0.302 | 7.539 | 0.391 | 0.453 | 363.105 | 363.626 | 180.489 | 154.936 | 1.347 | 0.000 | 6.042 | 1.142 |
| frame | 60.000 | 17.906 | 0.298 | 7.461 | 0.375 | 0.406 | 362.355 | 362.824 | 179.156 | 154.914 | 1.336 | 3.154 | 7.865 | 1.141 |
| mix | 60.000 | 23.031 | 0.384 | 9.596 | 0.500 | 0.554 | 362.569 | 363.119 | 179.282 | 154.800 | 1.516 | 0.041 | 7.336 | 1.111 |
| mix2 | 60.000 | 23.484 | 0.391 | 9.785 | 0.500 | 0.547 | 362.848 | 363.561 | 179.649 | 155.359 | 1.553 | 0.057 | 11.096 | 1.144 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 286 / 310 ms，共享 224 / 240 ms。进程采样完成至首页返回的中位数 / P95 分别为 59 / 74 和 3 / 37 ms。各段分位数单独统计。

`U04_DRAIN pulse_us=34741 all_us=723358 verified 2840 actual memory points and reopened settings`

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51521362934/job/159225719445) · AMD EPYC 9V74 80-Core Processor · 4 个逻辑处理器，17174.36 MB。

10 段各 60 秒，逐段 66 轮检查全 25 插件运行，跟踪 45 个进程，救援权限关闭。先测常规负载，再按 1、2、6 人和相反顺序各交付 48 份完整图。每位读者读完全部分页并单独清除。每份核对 4 个进程、排除第 5 个。burst 与 pick 各用 48 组 6 人压测依赖图和程序列表。时延从创建这组请求到最后一份交付完成，逐组计时。只有 8 组的阶段 P95 就是最大值。最后独立读取 Pulse。

| 阶段 | 同批人数 | 实测次数 | 交付数 | 页数 | 模块行 | 整组中位 ms | P95 ms | 最大 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 128.67 | 195.87 | 236.93 |
| two | 2 | 24 | 48 | 144 | 288 | 150.61 | 167.65 | 211.08 |
| six | 6 | 8 | 48 | 144 | 288 | 128.00 | 224.90 | 224.90 |
| six2 | 6 | 8 | 48 | 144 | 288 | 164.32 | 191.41 | 191.41 |
| two2 | 2 | 24 | 48 | 144 | 288 | 152.43 | 218.04 | 233.68 |
| one2 | 1 | 48 | 48 | 144 | 288 | 158.85 | 174.11 | 178.50 |
| burst | 6 | 48 | 288 | 864 | 1728 | 210.63 | 226.01 | 232.53 |
| pick | 6 | 48 | 288 | 0 | 0 | 395.09 | 576.52 | 610.58 |

内存与读写均用十进制 MB。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增长按工作区计。SSD 物理磨损未知。此处测宿主与进程，界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 18.609 | 0.310 | 7.754 | 0.385 | 0.438 | 357.627 | 358.994 | 175.511 | 152.614 | 1.280 | 9.759 | 35.795 | 1.131 |
| one | 60.000 | 20.750 | 0.346 | 8.646 | 0.446 | 0.500 | 359.200 | 359.801 | 175.750 | 155.347 | 1.651 | 98.425 | 99.067 | 1.136 |
| two | 60.000 | 19.313 | 0.322 | 8.047 | 0.391 | 0.438 | 359.908 | 360.325 | 176.891 | 154.619 | 1.549 | 0.356 | 6.992 | 1.137 |
| six | 60.000 | 16.953 | 0.283 | 7.064 | 0.391 | 0.453 | 360.109 | 360.645 | 177.062 | 154.506 | 1.479 | 0.000 | 6.496 | 1.136 |
| six2 | 60.000 | 18.672 | 0.311 | 7.780 | 0.391 | 0.406 | 361.250 | 362.377 | 178.362 | 155.065 | 1.409 | 8.453 | 12.424 | 1.105 |
| two2 | 60.000 | 18.609 | 0.310 | 7.754 | 0.400 | 0.453 | 361.997 | 362.500 | 179.651 | 154.060 | 1.628 | 1.570 | 9.378 | 1.107 |
| one2 | 60.000 | 20.188 | 0.336 | 8.411 | 0.431 | 0.453 | 361.189 | 361.771 | 178.041 | 154.790 | 1.616 | 0.078 | 6.435 | 1.106 |
| burst | 60.000 | 21.813 | 0.364 | 9.089 | 0.453 | 0.531 | 361.407 | 361.738 | 178.245 | 161.174 | 2.448 | 0.000 | 6.218 | 1.137 |
| pick | 60.000 | 18.047 | 0.301 | 7.520 | 0.391 | 0.406 | 361.486 | 362.086 | 178.384 | 154.313 | 1.364 | 0.127 | 6.914 | 1.136 |
| frame | 60.000 | 17.969 | 0.299 | 7.487 | 0.406 | 0.500 | 362.540 | 362.959 | 180.213 | 152.675 | 1.294 | 3.154 | 8.565 | 1.104 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=627 p95_us=836 max_us=917`

`U04_DRAIN pulse_us=165561 all_us=1442079 verified 3131 actual memory points and reopened settings`

<a id="post-087"></a>

### 087 候选与合并后主线 · 2026-12-24 UTC

[#97](https://github.com/zemeng5208/winstrata/pull/97) 复核了全部 65 个文件和审阅记录。按 AG-24 的升级授权记录[提交确认](https://github.com/zemeng5208/winstrata/pull/97#issuecomment-8031807887)，[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/51578323762)及所有保护检查通过后正常合并。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/51578472056)通过。候选 `10a628f999629f6e202d117135be091c76dc4601` 和主线 `8b15ab5c764f1ad1a2b02ac27cd6774f7955b4b9` 有相同的两个父提交 `25ab95a45ce2a5bc3aaaa957c63c548fe696abe3`、`5245aa303c5aa96fcdf1b43f91502caf20ef7f4f` 和文件树 `1ba38f46ec15ac4929420661108e869c4c5534fb`。

- 候选 62/62 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51575541349) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51575761448) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/51575799875) · [读者与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51575838616) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51575717964) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51575674397) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51575635986)
- 主线 60/62 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51578472054) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51578722746) · [原生窗口](https://github.com/zemeng5208/winstrata/actions/runs/51578761582) · [读者与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51578797154) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51578683386) · [依赖](https://github.com/zemeng5208/winstrata/actions/runs/51578650800) · [安全](https://github.com/zemeng5208/winstrata/actions/runs/51578604937)

两轮均为 Windows 431 项、Ubuntu 401 项。安全观测 7 项均通过。分别核对不可读设置、独立检查不受 Process 变更影响、四个读者、界面清除和恢复，见 [ERR-171](modules/strata-security.md#err-171)、[ERR-172](modules/core.md#err-172)、[ERR-173](modules/desktop.md#err-173)。主线第一轮 59 项通过、2 项失败、1 项取消。按原时限[复跑 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159424757232) 后为 60/62，保留 [ERR-175](modules/desktop.md#err-175)。Windows 正式窗口 18 轮中 2 轮完全退出后仍有临时目录，见 [ERR-174](modules/desktop.md#err-174)。由 088 优先修复，复验前不合并后续功能。

[主线安全负载](https://github.com/zemeng5208/winstrata/actions/runs/51578604937/job/159414733739) · Windows Server 2022，INTEL(R) XEON(R) PLATINUM 8573C，4 个逻辑核，17174.36 MB。10 段各 60 秒，全 25 插件逐轮运行。每分钟 48 份检查，单份和六份一组的双向均值分别为 0.384 与 0.362 核，RSS 360.654 与 361.031 MB，进程逻辑读/写 153.739/1.653 与 153.831/1.303 MB，虚拟机整机磁盘读/写 0.047/6.423 与 1.577/7.635 MB。逻辑量包含管道，整机量含其他负载。SSD 物理磨损未知。

<a id="pr-086"></a>

## 2026-12-23 · 计划 086 · 合并同时发起的依赖查询

沿 [085](#pr-085) 在 `pr/086-dependency-readers` 独立开发。初始基线 `b33437ab`。复读交接、进度、全部未验收项与错误、接口、测试、验收和 AG-65 `15d74ebe4ee47640aa2958a78652fd80ecf677cd`。复用 081 的读者登记和 085 的插件图。仅同一宿主、权限代次、实例、查询类型和有序选择可共用一次实测。保留每页核验及按读者释放。使用 GitHub 托管机做全部构建和测试。见 [ERR-168](modules/desktop.md#err-168)。

[界面重建](https://github.com/zemeng5208/winstrata/actions/runs/51271139385)通过 16 项，八份产物哈希一致。[双端回归](https://github.com/zemeng5208/winstrata/actions/runs/51271703284)通过 Windows 118 项和 Ubuntu 116 项。核对三位读者领取同一批次、首位在其他人领取前离开、重复清理、换序、过期和恢复授权。

[新增缺陷](modules/core.md#err-169)在 085 主线双端复现。保留同一提供方实例的情况下，不能在取消再选择后恢复旧图。086 还须修正[无效偏移误清其他读者](modules/core.md#err-170)。下一次合并前必须验证两项修复。

以 `2a6d7db4` 为基线复核。`97952054` 的[双端回归](https://github.com/zemeng5208/winstrata/actions/runs/51275860642)通过 Windows 118 项、Ubuntu 116 项。图绑定到 Process 和 Dependency 的同一授权代次。撤销再选择不能恢复旧页，无关选择不影响图。错误偏移仅拒绝当次请求。四组验证逐文件核对 14 个产品文件。

[界面](https://github.com/zemeng5208/winstrata/actions/runs/51276485623)在 Windows 与 Ubuntu 各用四个请求共取一份程序列表和一张图，逐人翻页、清除并拒绝重放。中英文、三主题、14 种宽度及侧栏均通过，复看 480 像素截图。[四组隐私测试](https://github.com/zemeng5208/winstrata/actions/runs/51276541893)覆盖关闭刷新时自动锁定、从设置解锁、服务恢复和任一插件退出后清屏。Windows Server 不能替代 Windows 10/11 实机。

### 086 · 同等交付量与突发请求

[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51276432776/job/158393330129) · Intel(R) Xeon(R) 6973P-C · 4 个逻辑处理器，17174.36 MB。

10 段各 60 秒，逐段 66 轮检查全 25 插件运行，跟踪 45 个进程，救援权限关闭。先测常规负载，再按 1、2、6 人和相反顺序各交付 48 份完整图。每位读者读完全部分页并单独清除。每份核对 4 个进程、排除第 5 个。burst 与 pick 各用 48 组 6 人压测依赖图和程序列表。时延从创建这组请求到最后一份交付完成，逐组计时。只有 8 组的阶段 P95 就是最大值。最后独立读取 Pulse。

| 阶段 | 同批人数 | 实测次数 | 交付数 | 页数 | 模块行 | 整组中位 ms | P95 ms | 最大 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| one | 1 | 48 | 48 | 144 | 288 | 186.29 | 199.49 | 201.67 |
| two | 2 | 24 | 48 | 144 | 288 | 162.81 | 234.75 | 236.82 |
| six | 6 | 8 | 48 | 144 | 288 | 160.88 | 259.29 | 259.29 |
| six2 | 6 | 8 | 48 | 144 | 288 | 254.76 | 279.40 | 279.40 |
| two2 | 2 | 24 | 48 | 144 | 288 | 240.95 | 267.51 | 273.12 |
| one2 | 1 | 48 | 48 | 144 | 288 | 306.11 | 325.62 | 339.93 |
| burst | 6 | 48 | 288 | 864 | 1728 | 338.04 | 370.65 | 381.46 |
| pick | 6 | 48 | 288 | 0 | 0 | 646.21 | 919.70 | 969.60 |

内存与读写均用十进制 MB。逻辑读写含管道。虚拟机整机磁盘计数包括其他负载，无法单独归因。数据净增长按工作区计。SSD 物理磨损未知。此处测宿主与进程，界面另验。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 20.531 | 0.342 | 8.555 | 0.406 | 0.412 | 357.819 | 359.100 | 175.550 | 153.698 | 1.280 | 0.370 | 24.237 | 1.131 |
| one | 60.000 | 22.563 | 0.376 | 9.401 | 0.453 | 0.484 | 359.536 | 360.268 | 176.186 | 154.196 | 1.612 | 0.004 | 5.911 | 1.103 |
| two | 60.000 | 22.641 | 0.377 | 9.434 | 0.500 | 0.563 | 360.368 | 360.792 | 177.004 | 154.026 | 1.517 | 301.212 | 1029.555 | 1.110 |
| six | 60.000 | 20.484 | 0.341 | 8.535 | 0.422 | 0.531 | 360.670 | 361.218 | 177.263 | 155.031 | 1.478 | 0.000 | 7.374 | 1.136 |
| six2 | 60.000 | 20.000 | 0.333 | 8.333 | 0.438 | 0.531 | 361.618 | 362.525 | 178.562 | 154.860 | 1.443 | 0.668 | 6.435 | 1.105 |
| two2 | 60.000 | 21.156 | 0.353 | 8.815 | 0.453 | 0.484 | 362.173 | 362.676 | 179.435 | 155.144 | 1.512 | 0.094 | 5.943 | 1.105 |
| one2 | 60.000 | 21.500 | 0.358 | 8.958 | 0.469 | 0.516 | 361.548 | 362.025 | 178.145 | 155.314 | 1.653 | 3.286 | 9.020 | 1.138 |
| burst | 60.000 | 23.828 | 0.397 | 9.928 | 0.516 | 0.531 | 361.634 | 362.058 | 178.258 | 161.139 | 2.412 | 0.000 | 7.143 | 1.106 |
| pick | 60.000 | 20.109 | 0.335 | 8.379 | 0.438 | 0.500 | 361.967 | 362.598 | 178.544 | 154.836 | 1.329 | 0.000 | 6.210 | 1.104 |
| frame | 60.000 | 18.875 | 0.315 | 7.865 | 0.406 | 0.469 | 362.905 | 363.471 | 180.208 | 153.758 | 1.329 | 0.008 | 6.275 | 1.135 |

`U04_FRAMES phase=frame requests=48 calls=48 median_us=673 p95_us=810 max_us=865`

`U04_DRAIN pulse_us=33307 all_us=753663 verified 3128 actual memory points and reopened settings`

以相同交付量的正反顺序两段取算术平均。单个、两个和六个请求一组，分别实测 48、24 和 8 次。平均使用 0.367、0.365、0.337 个逻辑核，平均驻留内存 360.542、361.271、361.144 MB。每分钟进程逻辑读 154.755、154.585、154.945 MB，逻辑写 1.632、1.515、1.461 MB。`two` 的整机磁盘写入为 1,029.555 MB，同期进程逻辑写入 1.517 MB。无法确认峰值来源。正反顺序耗时有波动，不能据此保证单次查询更快。

2026-12-24 UTC 复读 AG-65 `15d74ebe4ee47640aa2958a78652fd80ecf677cd`，核对远端主线、工作区、全部未验收项和错误。自审核对授权代次、注册锁外执行查询、超时和释放、同一文件与采样身份、桌面撤权、既有组件与双平台隔离。保留 16 份登记和 3 秒上限。路线图测试仅增加 086 并严格要求 87 条。未改保护、超时或依赖。沿 AG-24 执行所有者本轮授权的开发、审查和正常受保护合并。验证分支不进入产品。候选与主线须分别复核。

<a id="post-085"></a>

### 085 候选及合并后主线 · 2026-12-23 UTC

[#95](https://github.com/zemeng5208/winstrata/pull/95) 在 `b5f403ae` 上复核提交 `b33437ab960a74c9b7ef43d5aceee8eed5881d4a` 的全部 65 个文件与审阅记录。依 AG-24 的升级授权记录[该提交确认](https://github.com/zemeng5208/winstrata/pull/95#issuecomment-7983413336)。[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/51273431601) 和所有保护检查通过后正常合并。候选 `70831f72daf25b7a8d08f2d3e406e5d364fa089a` 与主线 `2a6d7db4867ee12284a28c10ad65c674902ced7f` 具有相同的两个父提交和文件树 `aaaf05db692bef75d1cb0633039502ac5906cfd7`。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/51273673759)通过。关闭重复草稿 [#94](https://github.com/zemeng5208/winstrata/pull/94) 并保留原分支和证据。

- 候选 54/54 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51270020956) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51270244142) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51270299822) · [共享查看](https://github.com/zemeng5208/winstrata/actions/runs/51270339901) · [Pulse 与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51270210019) · [依赖与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51270162304)
- 主线 54/54 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51273673744) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51273876438) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51273915035) · [共享查看](https://github.com/zemeng5208/winstrata/actions/runs/51273963242) · [Pulse 与恢复](https://github.com/zemeng5208/winstrata/actions/runs/51273824847) · [依赖与 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/51273782054)

原定检查两轮均为 Windows 426 项和 Ubuntu 397 项。分别实测 18 次 WebView2 启动、两种语言、三套主题、14 档宽度、暂停、撤权、锁定、恢复和两端退出。复核加密交替写入、历史重开、实物隔离及 [ERR-162 至 ERR-167](ERRORS.md#err-162)。Pulse 每轮 48 帧在重新打开的历史中各出现一次。客户端冷启动仍见 [ERR-147](modules/desktop.md#err-147)。

**追加检查发现缺陷。** [ERR-169](modules/core.md#err-169) 在保留宿主和两个实例的主线产品上复现。取消再选择后仍能读取原图。修正和复测由 [086](#pr-086) 负责。原定 54 项通过仍不足以验收此路径。

下列为 Windows Server 2022 的发行版对照。每阶段 60 秒，含预热收尾共 66 次检查全部 25 个插件在运行，计 45 个进程，未提升救援权限。独立验证 GUI。每轮 288 次完整依赖查询。单位为十进制 MB，RSS 合计会重复计算共享页。进程逻辑读写含管道，虚拟机整机磁盘计数含其他任务，SSD 物理磨损未知。

[候选](https://github.com/zemeng5208/winstrata/actions/runs/51270162304/job/158372774907) · AMD EPYC 9V74 80-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 195.009 | 197.676 | 217.609 | 227.843 | 0.412 |
| modules | 144 | 288 | 141.224 | 146.554 | 174.834 | 206.199 | 0.364 |
| modules2 | 144 | 288 | 111.537 | 116.402 | 208.731 | 215.649 | 0.346 |
| direct2 | 144 | 288 | 209.960 | 212.770 | 253.068 | 266.966 | 0.416 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.125 | 0.319 | 7.969 | 0.391 | 0.406 | 357.636 | 359.055 | 176.258 | 152.614 | 1.248 | 0.496 | 7.418 | 1.103 |
| direct | 60.016 | 24.734 | 0.412 | 10.303 | 0.516 | 0.531 | 359.598 | 360.370 | 177.053 | 153.145 | 1.456 | 0.000 | 6.275 | 1.140 |
| modules | 60.000 | 21.828 | 0.364 | 9.095 | 0.493 | 0.635 | 360.515 | 361.308 | 178.068 | 154.777 | 1.608 | 343.094 | 103.127 | 1.111 |
| modules2 | 60.000 | 20.750 | 0.346 | 8.646 | 0.422 | 0.484 | 360.951 | 361.665 | 178.421 | 154.775 | 1.603 | 1.320 | 33.084 | 1.106 |
| direct2 | 60.000 | 24.984 | 0.416 | 10.410 | 0.531 | 0.594 | 362.184 | 363.360 | 179.986 | 153.705 | 1.573 | 19.852 | 304.136 | 1.144 |
| legacy | 60.000 | 18.203 | 0.303 | 7.585 | 0.391 | 0.484 | 362.764 | 363.180 | 180.733 | 153.259 | 1.343 | 0.000 | 6.943 | 1.137 |
| frame | 60.000 | 19.141 | 0.319 | 7.975 | 0.406 | 0.422 | 361.880 | 362.172 | 179.124 | 153.793 | 1.297 | 0.033 | 6.332 | 1.107 |
| mix | 60.000 | 22.016 | 0.367 | 9.173 | 0.508 | 0.578 | 362.542 | 363.086 | 179.991 | 154.241 | 1.513 | 3.154 | 10.060 | 1.108 |
| mix2 | 60.000 | 22.109 | 0.368 | 9.212 | 0.469 | 0.500 | 362.620 | 363.295 | 180.355 | 154.241 | 1.514 | 0.066 | 7.848 | 1.109 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 260 / 283 ms，共享 141 / 212 ms。进程采样完成至首页返回的中位数 / P95 分别为 68 / 90 和 3 / 40 ms。各段分位数单独统计。

`U04_DRAIN pulse_us=129974 all_us=1065777 verified 2811 actual memory points and reopened settings`

[主线](https://github.com/zemeng5208/winstrata/actions/runs/51273782054/job/158384632210) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 368.527 | 372.168 | 409.346 | 412.177 | 0.564 |
| modules | 144 | 288 | 174.178 | 181.399 | 286.339 | 307.758 | 0.426 |
| modules2 | 144 | 288 | 302.908 | 309.930 | 334.367 | 345.624 | 0.413 |
| direct2 | 144 | 288 | 435.644 | 440.780 | 479.240 | 498.289 | 0.581 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.438 | 0.374 | 9.349 | 0.453 | 0.516 | 357.725 | 359.043 | 175.719 | 150.938 | 1.288 | 3.154 | 11.138 | 1.139 |
| direct | 60.000 | 33.828 | 0.564 | 14.095 | 0.734 | 0.857 | 359.899 | 360.546 | 176.691 | 149.792 | 1.425 | 0.094 | 6.844 | 1.113 |
| modules | 60.000 | 25.531 | 0.426 | 10.638 | 0.547 | 0.563 | 360.587 | 361.210 | 177.307 | 153.099 | 1.607 | 0.000 | 6.246 | 1.110 |
| modules2 | 60.000 | 24.797 | 0.413 | 10.332 | 0.484 | 0.563 | 360.955 | 361.554 | 177.828 | 152.540 | 1.571 | 0.000 | 10.002 | 1.078 |
| direct2 | 60.000 | 34.859 | 0.581 | 14.525 | 0.750 | 0.810 | 362.237 | 363.401 | 179.417 | 149.233 | 1.390 | 3.154 | 8.791 | 1.081 |
| legacy | 60.000 | 22.641 | 0.377 | 9.434 | 0.453 | 0.500 | 362.763 | 363.299 | 180.159 | 150.464 | 1.309 | 0.016 | 7.184 | 1.107 |
| frame | 60.000 | 23.500 | 0.392 | 9.792 | 0.500 | 0.563 | 361.917 | 362.488 | 178.442 | 151.557 | 1.263 | 0.033 | 6.070 | 1.077 |
| mix | 60.000 | 29.797 | 0.497 | 12.415 | 0.672 | 0.734 | 362.780 | 363.352 | 179.954 | 150.887 | 1.481 | 0.000 | 5.816 | 1.080 |
| mix2 | 60.000 | 30.734 | 0.512 | 12.806 | 0.734 | 0.815 | 362.872 | 363.368 | 180.131 | 150.887 | 1.517 | 0.000 | 5.845 | 1.112 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 508 / 546 ms，共享 301 / 440 ms。进程采样完成至首页返回的中位数 / P95 分别为 98 / 140 和 4 / 8 ms。各段分位数单独统计。

`U04_DRAIN pulse_us=36084 all_us=824510 verified 2768 actual memory points and reopened settings`

<a id="pr-085"></a>

## 2026-12-22 · 计划 085 · 在程序依赖中复用 Process 采样

基线 [084](#post-084) `b5f403ae28d902e50c3d3957c5dc0e4aace320c2`。复读交接、全部未验收项和错误、架构、接口、验收与 AG-65 `912e4091b3ed75a8d037e77b069198542519a30a`。依 AG-24 的升级授权接续 U04。计划顺序测试保留既有项目，要求 86 项。维持 Windows 10/11 x64 目标、原有原生入口、权限、存储和目标隔离。独立验证在 GitHub 托管机完成，验证代码不进入产品。

- 复用 [034 依赖图](../architecture/DEPENDENCY.md#shared-modules)、[Process 工作线程](../architecture/PROCESS.md#module-projection)及授权核验。按需只投递所选程序及相关模块、服务。Windows 单独读取服务配置。核对路径、身份、实例、锁定、序号和页位置。每次显示来自一份有真实完成时间的进程采样，续页不延迟自动锁定。无新增历史写入、常驻线程或权限。
- 在插件市场启用 Process 和 Dependency，设置目录与进程范围并开始监测。从进程与活动页或任一插件详情打开程序依赖。列出范围内程序，或添加本机路径。比较两个同名程序，按库名搜索、筛选共享项，再次检查后核对时间和实例。若程序刚启停，进行中的扫描可能还没反映变化。使用[现有界面组件](GUI_SOURCES.md)和三套主题。[托管重建](https://github.com/zemeng5208/winstrata/actions/runs/51004750146)通过 15 项测试，八份产物哈希一致。
- [Windows Server 2022 与 Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51004967894)覆盖三个入口、两种语言、三种主题、14 档宽度和两种侧栏状态。核对两份同名文件、两个 PID、范围外第三个进程、分页、筛选、重查、已关闭程序、错误路径、暂停和收窄范围。检查窄窗与宽窗实机截图。[四条恢复链路](https://github.com/zemeng5208/winstrata/actions/runs/51005014339)在仪表盘关闭自动刷新时锁定，清除数据并停止两个实例。通过设置解锁后从服务恢复，分别终止来源和消费者，确认另一实例继续运行。
- [ERR-162](modules/desktop.md#err-162) 保留已授权的原路径，仍核对展开后的目标。[ERR-164](modules/strata-dependency.md#err-164) 防止切换选择后迟到的旧续页清掉新图。[ERR-165](modules/strata-dependency.md#err-165) 保留范围收窄后的权限错误。[ERR-166](modules/strata-dependency.md#err-166) 核对同一目录下的真实 NTFS 短名和正逆选择顺序。[定向回归](https://github.com/zemeng5208/winstrata/actions/runs/51007008371) Windows 117 项、Ubuntu 115 项，含 Process、服务、启动项、失效、暂停优先和重复请求。

### 085 · 依赖图性能

[ERR-163](modules/core.md#err-163) · 每轮使用同一台托管 Windows Server 2022 机器和锁定的发行构建。每个阶段 60 秒，含预热及收尾的 66 轮检查均验证 25 个官方插件启用并运行。救援不执行提权操作。计量宿主和插件共 45 个进程。GUI 另测，不计入此表。每段查询 48 份完整依赖图，对照四个选定 PID，排除一个范围外 PID，逐份比对加载的库名、序号、实测时间和分页。direct 独立读取，modules 共享读取。regular 是常规采样，legacy 和 frame 是 Pulse 前后对照。只比较同机数据。

内存、读写和数据净增均为十进制 MB。RSS 求和可能重复计算共享页。私有提交与常驻量分列。进程逻辑读写包含管道。整机磁盘计数来自虚拟机，包含其他任务。两种读写量都不能换算成 SSD 物理磨损。

[原始读取](https://github.com/zemeng5208/winstrata/actions/runs/50996325927/job/157438581982) · Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 409.546 | 414.357 | 461.284 | 466.485 | 0.580 |
| modules | 144 | 288 | 670.590 | 677.961 | 930.681 | 959.428 | 0.386 |
| modules2 | 144 | 288 | 677.881 | 684.061 | 956.524 | 997.759 | 0.406 |
| direct2 | 144 | 288 | 450.546 | 454.009 | 504.867 | 508.435 | 0.570 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.734 | 0.379 | 9.473 | 0.453 | 0.469 | 357.210 | 358.380 | 175.216 | 152.056 | 1.260 | 0.020 | 6.619 | 1.114 |
| direct | 60.000 | 34.797 | 0.580 | 14.499 | 0.766 | 0.844 | 359.269 | 359.981 | 176.204 | 152.028 | 1.429 | 3.154 | 9.569 | 1.116 |
| modules | 60.000 | 23.188 | 0.386 | 9.661 | 0.500 | 0.516 | 360.373 | 360.866 | 177.325 | 153.630 | 1.547 | 0.061 | 6.488 | 1.082 |
| modules2 | 60.000 | 24.375 | 0.406 | 10.156 | 0.500 | 0.531 | 360.516 | 361.333 | 177.467 | 154.189 | 1.549 | 0.000 | 5.964 | 1.083 |
| direct2 | 60.000 | 34.219 | 0.570 | 14.258 | 0.719 | 0.781 | 361.651 | 362.914 | 179.074 | 150.910 | 1.397 | 0.000 | 5.779 | 1.088 |
| legacy | 60.000 | 24.125 | 0.402 | 10.052 | 0.547 | 0.578 | 362.327 | 362.713 | 180.021 | 152.144 | 1.318 | 0.000 | 5.726 | 1.116 |
| frame | 60.015 | 22.656 | 0.378 | 9.438 | 0.438 | 0.469 | 361.579 | 362.279 | 178.658 | 152.350 | 1.306 | 3.187 | 9.016 | 1.115 |

[加入进行中采样](https://github.com/zemeng5208/winstrata/actions/runs/51001623214/job/157455860137) · AMD EPYC 9V45 96-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 176.159 | 178.407 | 205.754 | 219.435 | 0.413 |
| modules | 144 | 288 | 268.155 | 271.707 | 380.517 | 432.405 | 0.305 |
| modules2 | 144 | 288 | 252.299 | 256.041 | 360.451 | 390.103 | 0.328 |
| direct2 | 144 | 288 | 189.662 | 191.827 | 231.961 | 278.187 | 0.393 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.000 | 0.317 | 7.917 | 0.391 | 0.444 | 358.233 | 359.612 | 176.043 | 155.376 | 1.281 | 336.032 | 98.936 | 1.133 |
| direct | 60.000 | 24.781 | 0.413 | 10.326 | 0.516 | 0.531 | 360.294 | 360.935 | 176.472 | 155.906 | 1.455 | 0.148 | 7.394 | 1.139 |
| modules | 60.000 | 18.297 | 0.305 | 7.624 | 0.391 | 0.438 | 361.019 | 361.484 | 177.077 | 156.949 | 1.609 | 0.287 | 9.683 | 1.137 |
| modules2 | 60.000 | 19.703 | 0.328 | 8.210 | 0.431 | 0.469 | 361.224 | 361.775 | 177.210 | 155.272 | 1.514 | 297.740 | 1622.154 | 1.053 |
| direct2 | 60.000 | 23.578 | 0.393 | 9.824 | 0.484 | 0.516 | 362.329 | 363.569 | 178.763 | 155.348 | 1.453 | 1.122 | 9.025 | 1.137 |
| legacy | 60.000 | 16.219 | 0.270 | 6.758 | 0.344 | 0.375 | 363.406 | 363.868 | 180.606 | 156.578 | 1.340 | 0.336 | 6.566 | 1.135 |
| frame | 60.000 | 15.609 | 0.260 | 6.504 | 0.328 | 0.359 | 362.634 | 363.459 | 178.913 | 158.229 | 1.328 | 0.000 | 6.427 | 1.134 |

[提前下一轮](https://github.com/zemeng5208/winstrata/actions/runs/51004350889/job/157464800921) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 267.462 | 272.178 | 312.206 | 330.685 | 0.516 |
| modules | 144 | 288 | 249.186 | 256.354 | 273.195 | 279.684 | 0.416 |
| modules2 | 144 | 288 | 228.567 | 235.794 | 256.180 | 269.105 | 0.407 |
| direct2 | 144 | 288 | 283.341 | 287.702 | 334.597 | 338.295 | 0.517 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.594 | 0.393 | 9.831 | 0.500 | 0.672 | 357.575 | 358.769 | 175.600 | 150.937 | 1.216 | 334.584 | 121.333 | 1.075 |
| direct | 60.000 | 30.984 | 0.516 | 12.910 | 0.641 | 0.672 | 359.888 | 360.509 | 176.696 | 150.909 | 1.423 | 0.148 | 6.092 | 1.110 |
| modules | 60.000 | 24.938 | 0.416 | 10.391 | 0.516 | 0.563 | 360.634 | 361.136 | 177.199 | 152.510 | 1.578 | 0.319 | 5.779 | 1.109 |
| modules2 | 60.000 | 24.391 | 0.407 | 10.163 | 0.500 | 0.516 | 360.879 | 361.312 | 177.759 | 152.887 | 1.577 | 9.371 | 13.173 | 1.108 |
| direct2 | 60.000 | 31.047 | 0.517 | 12.936 | 0.672 | 0.738 | 362.319 | 363.680 | 179.401 | 150.910 | 1.482 | 0.230 | 8.862 | 1.113 |
| legacy | 60.000 | 22.844 | 0.381 | 9.518 | 0.516 | 0.547 | 362.770 | 363.266 | 180.251 | 151.023 | 1.308 | 0.356 | 6.304 | 1.107 |
| frame | 60.000 | 22.344 | 0.372 | 9.310 | 0.492 | 0.531 | 361.848 | 362.414 | 178.635 | 150.998 | 1.296 | 0.033 | 5.829 | 1.106 |

[第二台机器复测](https://github.com/zemeng5208/winstrata/actions/runs/51005376830/job/157468212997) · INTEL(R) XEON(R) PLATINUM 8573C · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 459.372 | 462.078 | 518.155 | 542.949 | 0.570 |
| modules | 144 | 288 | 329.135 | 335.223 | 581.935 | 589.427 | 0.403 |
| modules2 | 144 | 288 | 449.802 | 454.621 | 578.258 | 594.480 | 0.437 |
| direct2 | 144 | 288 | 389.658 | 392.340 | 471.044 | 502.235 | 0.519 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.688 | 0.378 | 9.453 | 0.500 | 0.516 | 357.673 | 359.035 | 176.018 | 152.615 | 1.256 | 0.000 | 7.041 | 1.110 |
| direct | 60.000 | 34.188 | 0.570 | 14.245 | 0.719 | 0.800 | 359.550 | 360.559 | 176.573 | 152.587 | 1.391 | 0.000 | 5.845 | 1.083 |
| modules | 60.000 | 24.188 | 0.403 | 10.078 | 0.531 | 0.563 | 360.493 | 361.103 | 177.489 | 154.189 | 1.545 | 0.000 | 5.812 | 1.080 |
| modules2 | 60.000 | 26.219 | 0.437 | 10.924 | 0.563 | 0.625 | 360.636 | 361.402 | 177.591 | 154.748 | 1.545 | 3.154 | 9.307 | 1.080 |
| direct2 | 60.000 | 31.156 | 0.519 | 12.982 | 0.641 | 0.719 | 361.846 | 363.282 | 179.239 | 153.146 | 1.425 | 0.000 | 5.730 | 1.113 |
| legacy | 60.000 | 21.203 | 0.353 | 8.835 | 0.469 | 0.531 | 362.771 | 363.192 | 180.933 | 153.259 | 1.311 | 0.000 | 5.673 | 1.110 |
| frame | 60.000 | 22.453 | 0.374 | 9.355 | 0.484 | 0.578 | 362.104 | 362.963 | 179.374 | 153.793 | 1.264 | 0.008 | 6.001 | 1.078 |

### 2026-12-23 · 085 · 并行读取服务配置后的复验

Windows 在原依赖插件线程核对所选程序的服务配置，Process 同时采集，保留两份实测时间。准备失败时也清空本次选择。Linux 不编入 Windows 命令。[定向检查](https://github.com/zemeng5208/winstrata/actions/runs/51011553574)通过 Windows 117 项、Ubuntu 115 项，含实际服务和驱动、选择不符及取消。最终 28 个产品文件与[双端桌面](https://github.com/zemeng5208/winstrata/actions/runs/51263773203)、[四条锁定与恢复流程](https://github.com/zemeng5208/winstrata/actions/runs/51263818894)和下方最后一次性能验证逐文件一致。再次核对 Windows 中文 480 像素和 Ubuntu 英文 1340 像素窗口。两端均从活动页和插件详情完成真实选择、分页、核对、重查及撤权。

每次先按独立、共享、共享、独立的顺序比较四段，再用方向相反的两段交错请求复核，合计 288 份完整依赖图。继续使用上表的采集范围和 MB 口径。

[并行配置首轮](https://github.com/zemeng5208/winstrata/actions/runs/51011206478/job/157487709293) · AMD EPYC 9V74 80-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 170.938 | 173.546 | 191.515 | 208.401 | 0.402 |
| modules | 144 | 288 | 132.853 | 137.776 | 164.185 | 231.610 | 0.353 |
| modules2 | 144 | 288 | 124.819 | 129.762 | 145.465 | 148.273 | 0.311 |
| direct2 | 144 | 288 | 194.530 | 197.120 | 224.001 | 226.759 | 0.394 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.063 | 0.318 | 7.943 | 0.375 | 0.406 | 357.951 | 359.342 | 176.374 | 152.891 | 1.284 | 10.396 | 31.603 | 1.135 |
| direct | 60.000 | 24.141 | 0.402 | 10.059 | 0.500 | 0.516 | 359.915 | 360.620 | 177.310 | 153.704 | 1.419 | 0.426 | 7.873 | 1.108 |
| modules | 60.000 | 21.188 | 0.353 | 8.828 | 0.484 | 0.516 | 360.732 | 361.320 | 178.015 | 155.333 | 1.607 | 211.422 | 97.224 | 1.110 |
| modules2 | 60.000 | 18.688 | 0.311 | 7.786 | 0.375 | 0.446 | 361.057 | 361.873 | 178.218 | 154.774 | 1.643 | 0.324 | 6.439 | 1.142 |
| direct2 | 60.000 | 23.625 | 0.394 | 9.844 | 0.531 | 0.578 | 362.334 | 363.258 | 179.954 | 153.704 | 1.459 | 0.057 | 10.031 | 1.143 |
| legacy | 60.000 | 19.125 | 0.319 | 7.969 | 0.391 | 0.406 | 362.832 | 363.217 | 180.761 | 153.258 | 1.346 | 4.142 | 10.310 | 1.140 |
| frame | 60.016 | 16.922 | 0.282 | 7.049 | 0.359 | 0.391 | 362.107 | 362.697 | 179.287 | 153.233 | 1.357 | 0.546 | 7.387 | 1.110 |
| mix | 60.000 | 23.063 | 0.384 | 9.609 | 0.484 | 0.531 | 362.649 | 363.180 | 180.127 | 154.241 | 1.514 | 0.000 | 6.328 | 1.109 |
| mix2 | 60.000 | 21.484 | 0.358 | 8.952 | 0.469 | 0.572 | 363.043 | 363.782 | 180.294 | 154.522 | 1.514 | 0.000 | 6.164 | 1.109 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 242 / 274 ms，共享 161 / 217 ms。进程采样完成至首页返回的中位数 / P95 分别为 64 / 92 和 3 / 52 ms。各段分位数单独统计。

[失败清理后复验](https://github.com/zemeng5208/winstrata/actions/runs/51263722696/job/158351669678) · AMD EPYC 7763 64-Core Processor · 4 个逻辑处理器，17174.36 MB。

| 阶段 | 页数 | 模块行 | 首页中位 ms | 完整中位 ms | P95 ms | 最大 ms | 平均核数 |
|---|---:|---:|---:|---:|---:|---:|---:|
| direct | 144 | 288 | 266.188 | 269.799 | 303.447 | 312.202 | 0.508 |
| modules | 144 | 288 | 182.138 | 189.173 | 215.752 | 235.461 | 0.476 |
| modules2 | 144 | 288 | 163.153 | 170.185 | 219.560 | 226.525 | 0.436 |
| direct2 | 144 | 288 | 293.698 | 297.539 | 320.228 | 338.010 | 0.498 |

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.891 | 0.365 | 9.121 | 0.469 | 0.493 | 357.446 | 358.814 | 175.640 | 150.937 | 1.284 | 0.356 | 7.369 | 1.135 |
| direct | 60.000 | 30.500 | 0.508 | 12.708 | 0.650 | 0.734 | 359.582 | 360.215 | 176.637 | 150.661 | 1.420 | 0.000 | 5.820 | 1.139 |
| modules | 60.000 | 28.563 | 0.476 | 11.901 | 0.625 | 0.672 | 360.322 | 360.919 | 177.136 | 151.979 | 1.574 | 342.558 | 103.544 | 1.081 |
| modules2 | 60.000 | 26.141 | 0.436 | 10.892 | 0.538 | 0.578 | 360.542 | 361.226 | 177.754 | 152.539 | 1.664 | 1.284 | 8.547 | 1.110 |
| direct2 | 60.000 | 29.906 | 0.498 | 12.461 | 0.641 | 0.672 | 361.761 | 362.848 | 179.385 | 151.469 | 1.422 | 0.242 | 6.832 | 1.110 |
| legacy | 60.000 | 21.875 | 0.365 | 9.115 | 0.453 | 0.516 | 362.687 | 363.057 | 180.592 | 151.582 | 1.342 | 0.000 | 6.218 | 1.137 |
| frame | 60.000 | 22.172 | 0.370 | 9.238 | 0.453 | 0.500 | 361.652 | 362.115 | 178.513 | 151.557 | 1.296 | 0.033 | 6.152 | 1.106 |
| mix | 60.000 | 29.172 | 0.486 | 12.155 | 0.609 | 0.754 | 362.408 | 362.996 | 179.358 | 151.446 | 1.479 | 3.163 | 10.363 | 1.078 |
| mix2 | 60.000 | 28.484 | 0.475 | 11.868 | 0.641 | 0.656 | 362.346 | 362.848 | 179.585 | 151.446 | 1.515 | 0.057 | 7.160 | 1.110 |

mix、mix2 各做 24 次独立、24 次共享查询，逐次交替，第二轮交换先后。每轮 144 页、288 行模块，完整返回 192 个目标进程实例，排除 48 次范围外进程。合计每组 48 次。完整查询中位数 / P95 分别为独立 364 / 410 ms，共享 204 / 286 ms。进程采样完成至首页返回的中位数 / P95 分别为 97 / 157 和 4 / 70 ms。各段分位数单独统计。

最后一轮的独立与共享两组各含两个 60 秒阶段。按阶段平均，CPU 从 0.503 降到 0.456 核，RSS 从 360.671 到 360.432 MB。逻辑读从 151.065 增至 152.259 MB，逻辑写从 1.421 增至 1.619 MB。共享两段整机磁盘写为 103.544 和 8.547 MB，包含其他进程，无法据此推算应用写入或 SSD 磨损。退出时 Pulse 用时 44.180 ms，全部进程用时 1056.171 ms。重开设置并核对 2,800 个真实内存点。未覆盖项见 [OI-066](OPEN_ITEMS.md#oi-066) 和 [OI-067](OPEN_ITEMS.md#oi-067)。

### 085 · 首次候选与分支修正

[#94](https://github.com/zemeng5208/winstrata/pull/94) · `15d74ebe4ee47640aa2958a78652fd80ecf677cd` · `e3a784f7af3e1b0f05f5a127bfd3bee63ef4eb8c` · 54/54 · [常规](https://github.com/zemeng5208/winstrata/actions/runs/51266670564) · [隔离与历史](https://github.com/zemeng5208/winstrata/actions/runs/51266868423) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/51266907088) · [共享查看](https://github.com/zemeng5208/winstrata/actions/runs/51266943769) · [Pulse](https://github.com/zemeng5208/winstrata/actions/runs/51266825359) · [程序依赖](https://github.com/zemeng5208/winstrata/actions/runs/51266779510).

Windows 426 项、Ubuntu 397 项。交替完整查询的中位数从 267 降到 176 ms，P95 从 293 降到 223 ms。因 [ERR-167](ERRORS.md#err-167) 已转回草稿。复读 AG-65 `15d74ebe4ee47640aa2958a78652fd80ecf677cd`，从同一提交改用 `pr/085-process-modules`。产品及测试未变，单独核对新候选的父提交、树和全部检查。

<a id="post-084"></a>

### 084 候选和合并后主线 · 2026-12-22 UTC

[#93](https://github.com/zemeng5208/winstrata/pull/93) 基于 `a10b3c06`，提交 `936c2d8c717ba6e70799ff0e1515ce4dab6e9bd2`。核对 29 个文件和审查讨论，按 AG-24 的升级授权[确认提交](https://github.com/zemeng5208/winstrata/pull/93#issuecomment-7939508178)。[策略](https://github.com/zemeng5208/winstrata/actions/runs/50988816680)及保护检查通过后正常合并。候选 `f9572e70dc04d31f25819e78ccc59b182f5f3461` 和主线 `b5f403ae28d902e50c3d3957c5dc0e4aace320c2` 两个父提交和树 `291b939eace06a2f07502d2a100848ec694e7d0a` 一致。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/50989023355)通过。

- 候选 46/46 · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/50752608359) · [隔离和历史](https://github.com/zemeng5208/winstrata/actions/runs/50752757589) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/50752790374) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/50752822461) · [实时帧与恢复](https://github.com/zemeng5208/winstrata/actions/runs/50752721968)。
- 主线 46/46 · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/50989023343) · [隔离和历史](https://github.com/zemeng5208/winstrata/actions/runs/50989172341) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/50989208310) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/50989247935) · [实时帧与恢复](https://github.com/zemeng5208/winstrata/actions/runs/50989135083)。
- 两次均通过 Windows 416 项、Ubuntu 388 项，分别启动 18 次真实 WebView2，执行双页手动刷新恢复、隐私、历史和隔离检查。[ERR-160](modules/desktop.md#err-160) 已修复，083 主线回归复验完成。[ERR-161](modules/desktop.md#err-161) 未再出现。保留 [ERR-147](modules/desktop.md#err-147) 的实机冷启动跟踪。
- 两台均为 Windows Server 2022、AMD EPYC 7763、4 个逻辑核、17,174.36 MB。每阶段核实 66 次全部 25 个插件运行，跟踪 45 个进程。内存、读写和净增按十进制 MB。进程逻辑读写含管道，虚拟机磁盘读写含其他负载。SSD 物理磨损未知。独立的原生对照不能量化界面补读开销。

[候选](https://github.com/zemeng5208/winstrata/actions/runs/50752721968/job/156613095872) 48 次请求从 96 次调用降至 48 次，中位数从 1.440 降至 0.799 ms，P95 从 2.083 降至 1.137 ms。48 帧在重开的 1558 个内存点中各命中一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.313 | 0.389 | 9.714 | 0.500 | 0.594 | 358.137 | 359.481 | 175.845 | 150.783 | 1.293 | 0.050 | 8.155 | 1.143 |
| shared | 60.000 | 22.094 | 0.368 | 9.206 | 0.484 | 0.523 | 358.803 | 359.481 | 175.918 | 151.463 | 1.356 | 0.000 | 5.984 | 1.110 |
| readers | 60.000 | 23.172 | 0.386 | 9.655 | 0.516 | 0.516 | 359.368 | 359.784 | 176.569 | 152.477 | 1.357 | 0.000 | 6.062 | 1.111 |
| legacy | 60.000 | 21.734 | 0.362 | 9.056 | 0.438 | 0.469 | 359.615 | 360.194 | 176.790 | 151.023 | 1.312 | 3.163 | 9.794 | 1.110 |
| frame | 60.000 | 22.531 | 0.376 | 9.388 | 0.516 | 0.531 | 360.733 | 361.869 | 178.412 | 150.998 | 1.301 | 0.057 | 7.590 | 1.111 |

[主线](https://github.com/zemeng5208/winstrata/actions/runs/50989135083/job/157415239194) 48 次请求从 96 次调用降至 48 次，中位数从 1.520 降至 0.796 ms，P95 从 1.908 降至 1.063 ms。48 帧在重开的 1560 个内存点中各命中一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.141 | 0.386 | 9.642 | 0.493 | 0.547 | 357.734 | 358.777 | 175.458 | 150.938 | 1.258 | 0.045 | 6.623 | 1.112 |
| shared | 60.000 | 22.453 | 0.374 | 9.355 | 0.469 | 0.500 | 358.260 | 358.838 | 175.097 | 151.463 | 1.358 | 0.033 | 5.734 | 1.112 |
| readers | 60.000 | 22.750 | 0.379 | 9.479 | 0.484 | 0.547 | 358.894 | 359.326 | 175.899 | 152.172 | 1.359 | 0.000 | 5.767 | 1.113 |
| legacy | 60.000 | 23.203 | 0.387 | 9.668 | 0.516 | 0.547 | 359.205 | 359.854 | 176.130 | 151.023 | 1.315 | 3.163 | 9.872 | 1.113 |
| frame | 60.000 | 22.125 | 0.369 | 9.219 | 0.453 | 0.469 | 360.236 | 361.107 | 177.852 | 151.041 | 1.304 | 0.057 | 6.873 | 1.113 |

<a id="pr-084"></a>

## 2026-12-21 · 计划 084 · 手动刷新也能看到恢复后的首帧

基线 [083](#post-083) `a10b3c06f26f09d29d2671c973bff853396495e1`。重读交接、全部开放项、错误、架构、接口、验收和 AG-65 `912e4091b3ed75a8d037e77b069198542519a30a`。按 AG-24 的升级授权在 083 后单独修复 [ERR-160](modules/desktop.md#err-160)。顺序测试保留全部前项，严格检查 85 项。无平台实现、接口、依赖或构建边界变更。

- [原主线四台诊断](https://github.com/zemeng5208/winstrata/actions/runs/50749270677)中三台进程就绪后首次读取成功但尚未产生实测。手动模式随后只刷新状态。沿用[共享查询和定时器](../architecture/PULSE.md#live-frame)，限同一实例和成功空帧，最多补读四次。收到首帧即止。用户仍可从总览进入性能页并刷新。自审核对手动、定时、基线、旧响应、错误、锁定、切页及实例替换。不触发采集、保存、授权或历史追加。
- [托管机重建](https://github.com/zemeng5208/winstrata/actions/runs/50750106046)通过 13 项前端测试，复核 8 份资源散列。沿用[现有组件](GUI_SOURCES.md)。[Windows Server 2022 与 Ubuntu 24.04 的 10 项预检](https://github.com/zemeng5208/winstrata/actions/runs/50750240647)覆盖两种语言、三套主题、14 个宽度、两种侧栏状态、两页自动锁定和恢复。Windows 四条路径中三条第二次读到首帧，一条首次即读到，之后 1.4 秒均无多余轮询。启动时一次未发现调试页，原时限复测通过，见 [ERR-161](modules/desktop.md#err-161)。
- [独立复核](https://github.com/zemeng5208/winstrata/actions/runs/50751795966)在 Windows 常规返回与 Ubuntu 快速返回下验证两页。发现页面耗时 4863 至 7517 ms。四次恢复均核实新实例、真实读数、停读及保存关闭。此为测试控制器发现时间，不能用作客户端启动验收。
- [全部 25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/50751215105/job/156608363599)在 Windows Server 2022、INTEL(R) XEON(R) PLATINUM 8573C、4 个逻辑核、17174.36 MB 上独立执行。每阶段核实 66 次全部插件运行，跟踪 45 个进程。48 次请求从 96 次调用降至 48 次，中位数从 1.085 降至 0.647 ms，P95 从 1.582 降至 0.823 ms。退出用时 879.958 ms，重开 1578 个内存点，48 帧各命中一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.000 | 0.350 | 8.750 | 0.422 | 0.446 | 358.563 | 359.735 | 176.492 | 153.173 | 1.344 | 20.978 | 55.304 | 1.138 |
| shared | 60.000 | 20.938 | 0.349 | 8.724 | 0.438 | 0.484 | 359.145 | 359.862 | 175.988 | 153.699 | 1.351 | 0.062 | 87.114 | 1.105 |
| readers | 60.000 | 20.797 | 0.347 | 8.665 | 0.422 | 0.469 | 359.799 | 360.301 | 176.990 | 153.846 | 1.350 | 0.033 | 5.808 | 1.105 |
| legacy | 60.000 | 21.109 | 0.352 | 8.796 | 0.438 | 0.531 | 359.958 | 360.554 | 176.973 | 153.259 | 1.305 | 0.000 | 5.968 | 1.104 |
| frame | 60.000 | 21.375 | 0.356 | 8.906 | 0.462 | 0.500 | 360.966 | 361.931 | 178.428 | 152.675 | 1.295 | 3.163 | 10.183 | 1.105 |

内存、读写和净增按十进制 MB。进程逻辑读写含管道，虚拟机系统磁盘读写含其他任务。无法据此估算 SSD 物理磨损。原生对照不能量化界面补读开销。Windows 10/11 实机及八类来源仍见 [OI-067](OPEN_ITEMS.md#oi-067)。

<a id="post-083"></a>

### 083 候选及合并后主线 · 2026-12-21 UTC

[#92](https://github.com/zemeng5208/winstrata/pull/92) 基于 `f95ee21c`，提交 `912e4091b3ed75a8d037e77b069198542519a30a`。核对 39 个文件，按 AG-24 的本轮授权[确认提交](https://github.com/zemeng5208/winstrata/pull/92#issuecomment-7904152595)，[策略](https://github.com/zemeng5208/winstrata/actions/runs/50746000616)通过后正常合并。候选 `23fe87af60db306987130cc4223d3f4b048fe7b6` 与主线 `a10b3c06f26f09d29d2671c973bff853396495e1` 的父提交和树 `d44467700cef24ef645bfb3f77dca705e01064c8` 一致。[主线策略](https://github.com/zemeng5208/winstrata/actions/runs/50746117572)通过。

- 候选 40/40 · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/50744108934) · [隔离和历史](https://github.com/zemeng5208/winstrata/actions/runs/50744249322) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/50744279171) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/50744305976) · [实时帧](https://github.com/zemeng5208/winstrata/actions/runs/50744211460)。Windows 416 项、Ubuntu 388 项。双向逐点比对 10,043 个历史值用时 1.406 秒，加密和混写场景分别重开 21 个序列的 6,864 和 6,776 个点。
- 主线 39/40 · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/50746117603) · [隔离和历史](https://github.com/zemeng5208/winstrata/actions/runs/50748017832) · [原生与界面](https://github.com/zemeng5208/winstrata/actions/runs/50747989441) · [共享读取](https://github.com/zemeng5208/winstrata/actions/runs/50748045164) · [实时帧](https://github.com/zemeng5208/winstrata/actions/runs/50747946279)。工作区同为 416 和 388 项。两次首次挂载超时后原时限通过，保留[四台独立工作区对照](modules/desktop.md#err-147)。候选及主线各完成 18 次真实 WebView2 启动。主线 Windows 性能页手动模式解锁恢复两次失败，见 [ERR-160](modules/desktop.md#err-160)。084 修复并复测前不合并下一项。
- 两台 Windows Server 2022 均为 Xeon Platinum 8573C、4 个逻辑核、17,174.36 MB。每阶段核实 66 次全部 25 个插件运行，跟踪 45 个进程。内存、读写和净增均按十进制 MB。逻辑读写含管道，虚拟机系统磁盘计数含其他负载，无法推算 SSD 物理磨损。以下对照独立于界面检查。

[候选](https://github.com/zemeng5208/winstrata/actions/runs/50744211460/job/156586160096)中 48 次请求从 96 次调用降至 48 次，中位数和 P95 从 1.235 和 1.656 ms 降至 0.719 和 0.936 ms。48 帧在重开的 1,578 个内存点中各匹配一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.359 | 0.373 | 9.316 | 0.453 | 0.469 | 356.779 | 358.031 | 175.376 | 152.055 | 1.285 | 0.336 | 29.913 | 1.136 |
| shared | 60.000 | 21.578 | 0.360 | 8.991 | 0.453 | 0.469 | 357.399 | 358.064 | 174.983 | 152.579 | 1.352 | 0.389 | 6.193 | 1.106 |
| readers | 60.000 | 23.313 | 0.389 | 9.714 | 0.508 | 0.547 | 358.035 | 358.355 | 175.825 | 154.404 | 1.358 | 334.391 | 97.035 | 1.112 |
| legacy | 60.000 | 22.078 | 0.368 | 9.199 | 0.453 | 0.500 | 358.371 | 359.203 | 176.144 | 153.258 | 1.347 | 8.696 | 13.268 | 1.141 |
| frame | 60.000 | 21.875 | 0.365 | 9.115 | 0.446 | 0.493 | 359.596 | 360.718 | 177.917 | 153.232 | 1.397 | 1.025 | 7.404 | 1.146 |

[主线](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156597971656)中相同调用数对照从 1.238 和 1.675 ms 降至 0.742 和 0.953 ms。48 帧在重开的 1,558 个内存点中各匹配一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 22.281 | 0.371 | 9.284 | 0.438 | 0.547 | 357.607 | 358.896 | 174.836 | 152.615 | 1.349 | 0.181 | 7.879 | 1.143 |
| shared | 60.000 | 21.750 | 0.363 | 9.063 | 0.453 | 0.500 | 358.196 | 358.826 | 174.685 | 153.140 | 1.355 | 0.008 | 6.418 | 1.109 |
| readers | 60.000 | 22.234 | 0.371 | 9.264 | 0.453 | 0.469 | 358.912 | 359.297 | 175.467 | 153.846 | 1.355 | 0.000 | 5.988 | 1.110 |
| legacy | 60.000 | 21.109 | 0.352 | 8.796 | 0.438 | 0.484 | 359.482 | 360.088 | 176.225 | 153.259 | 1.310 | 3.154 | 9.450 | 1.109 |
| frame | 60.000 | 22.266 | 0.371 | 9.277 | 0.484 | 0.531 | 360.441 | 361.255 | 177.459 | 152.675 | 1.264 | 0.057 | 7.594 | 1.078 |

<a id="pr-083"></a>

## 2026-12-21 · 计划 083 · 总览和性能页识别同一帧

基线 [082](../roadmap/PLAN.md#pr-082) `f95ee21ce9c15ea2271d1b6334798ca3e9b90b43`。重读交接、进度、全部开放项与错误、架构、接口、测试、验收及 AG-65 `57abd3e82305f0660b225df2da72c3f85cc1f4a4`。早期诊断基于 081。082 已用于第一方许可，按 AG-24 的升级授权顺延到 083，顺序断言共 84 项。保留平台隔离、既有 Windows 功能、保护和全部时限。

- [实时帧](../architecture/PULSE.md#live-frame)复用原采样线程、计数器、授权与 1,024 字节限额。一次宿主调用取得序号、采样时间、八项以内的读数和当前保存进度。旧版与超长响应走兼容路径。历史、温度缓存、采集周期及依赖均未改变。自审检查重复刷新、同值新帧、整数精度、白名单、暂停、实例切换及锁定后清除。自检与预算仍按宿主进程计量。
- [基线验证](https://github.com/zemeng5208/winstrata/actions/runs/50742126736)中 Windows Server 2022 通过 49 项针对性测试，Ubuntu 24.04 通过 55 项，含 [ERR-155](modules/core.md#err-155) 的暂停拒绝断言。两端分别从总览、性能页在手动刷新下自动锁定，解除锁定后须单独恢复加密保存。原始九项中八项通过，Linux 窄窗口越界。[重建](https://github.com/zemeng5208/winstrata/actions/runs/50742656168)通过 12 个前端测试，8 个资源散列一致。复用[原组件和布局](GUI_SOURCES.md)，修复表格和按钮越界。
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878968)和[Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878586)从总览进入性能页，走通两种语言、三套主题、14 个宽度、两种侧栏状态、自检、预算、暂停、恢复与停用。各快速请求 24 次，同序号行与时间一致。详见 [ERR-157](modules/desktop.md#err-157)、[ERR-158](modules/desktop.md#err-158)、[ERR-159](modules/desktop.md#err-159)。
- [五阶段对照](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551081)运行 Windows Server 2022、Xeon Platinum 8573C、4 个逻辑核、17,174.36 MB。每段跟踪 45 个进程，66 次检查全部 25 个插件。先测无查看、单人和并发查看，再比较 48 次旧查询和 48 次实时帧查询。调用从 96 次降至 48 次，中位耗时从 1.119 降至 0.681 ms，P95 从 1.561 降至 0.916 ms。退出 953.455 ms，重开核对 1,582 个内存点，48 个读取的帧各命中一次。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 21.375 | 0.356 | 8.906 | 0.422 | 0.422 | 357.546 | 358.846 | 175.457 | 152.614 | 1.286 | 5.323 | 23.634 | 1.137 |
| shared | 60.000 | 19.078 | 0.318 | 7.949 | 0.391 | 0.422 | 358.175 | 358.883 | 175.054 | 153.697 | 1.348 | 0.336 | 6.722 | 1.103 |
| readers | 60.000 | 21.172 | 0.353 | 8.822 | 0.460 | 0.508 | 358.797 | 359.444 | 175.650 | 154.963 | 1.352 | 334.177 | 97.310 | 1.106 |
| legacy | 60.000 | 20.328 | 0.339 | 8.470 | 0.438 | 0.531 | 359.254 | 359.944 | 176.351 | 153.258 | 1.304 | 0.116 | 7.206 | 1.103 |
| frame | 60.000 | 20.516 | 0.342 | 8.548 | 0.406 | 0.469 | 360.187 | 361.267 | 177.718 | 153.232 | 1.329 | 8.785 | 13.349 | 1.135 |

内存与读写为十进制 MB。RSS 合计可能重复计算共享页。进程逻辑读写含管道，整机磁盘计数含其他程序。主机负载波动，无法据此断言整机写入减少。SSD 物理磨损未知。Windows 10/11 真机及其余消费者仍见 [OI-067](OPEN_ITEMS.md#oi-067)。

<a id="post-081"></a>

### 081 候选及合并后主线 · 2026-12-21 UTC

[#89](https://github.com/zemeng5208/winstrata/pull/89) 基于 `9ecc0d8e`，提交 `57abd3e82305f0660b225df2da72c3f85cc1f4a4`。候选 `a0d78c09f0ec613dbafc2ea1396aefc93d8da179` 与主线 `c5303f35396d41591f6df23fb831538c97755ec5` 的父提交和树 `c80a612904a248ed69a77614e8e72ca95c1314bc` 完全一致。核对 40 个文件和讨论。按 AG-24 的本轮授权[确认提交](https://github.com/zemeng5208/winstrata/pull/89#issuecomment-7898241459)，[策略](https://github.com/zemeng5208/winstrata/actions/runs/50704971114)通过后按所有者对本次重试的授权正常合并，保留所有保护。

- [候选](https://github.com/zemeng5208/winstrata/actions/runs/50703724424) · [10 项](https://github.com/zemeng5208/winstrata/actions/runs/50703785672) · [9 项](https://github.com/zemeng5208/winstrata/actions/runs/50703813814) · [9 项](https://github.com/zemeng5208/winstrata/actions/runs/50703834138)
- [主线](https://github.com/zemeng5208/winstrata/actions/runs/50705229320) · [10 项](https://github.com/zemeng5208/winstrata/actions/runs/50705288397) · [9 项](https://github.com/zemeng5208/winstrata/actions/runs/50705310859) · [9 项](https://github.com/zemeng5208/winstrata/actions/runs/50705336408)
- 两轮各 31 项通过。Windows Server 2022 通过 414 项，Ubuntu 24.04 通过 386 项。主线 18 次 WebView2 启动，双端各 36 请求合并至 6 次实测。历史 10,043 点双向一致，21 个序列的加密历史写入 7,007 和 6,765 点后锁定并重开。
- [Windows 主线实测](https://github.com/zemeng5208/winstrata/actions/runs/50705336408/job/156463445280)使用 EPYC 9V74，4 逻辑核、17,174.36 MB。三个阶段每段 60 秒，跟踪 45 个进程，均核实 66 次全开 25 个插件。288 个请求共用 48 次采样，交付 1,152 行，排除 288 行，无部分结果或残留。合并请求中位数 260.325 ms，P95 为 403.093 ms。退出 751 ms，重开核对 961 个内存点。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 19.422 | 0.324 | 8.092 | 0.375 | 0.453 | 358.846 | 360.239 | 175.586 | 152.614 | 1.278 | 4.789 | 33.645 | 1.130 |
| shared | 60.000 | 18.250 | 0.304 | 7.604 | 0.359 | 0.391 | 359.232 | 359.916 | 175.302 | 153.207 | 1.383 | 0.061 | 6.353 | 1.134 |
| readers | 60.000 | 19.188 | 0.320 | 7.995 | 0.375 | 0.391 | 359.986 | 360.436 | 176.183 | 154.404 | 1.382 | 0.057 | 5.800 | 1.133 |

内存和读写用十进制 MB。进程读写含管道，整机磁盘计数含其他进程。SSD 物理磨损未知。独立策略复查并行 #90 失败，见 [ERR-156](ERRORS.md#err-156)。其后 [082 / #91](https://github.com/zemeng5208/winstrata/pull/91) 更新第一方许可，[主线](https://github.com/zemeng5208/winstrata/actions/runs/50714650724) `f95ee21c` 和[策略](https://github.com/zemeng5208/winstrata/actions/runs/50714650733)通过。#90 结束后，[原策略复跑](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156578560644)核对当前主线通过。

<a id="pr-081"></a>

## 2026-12-21 · 计划 081 · 合并同一次实测前的查看请求

基于 [080 主线](#post-080) `9ecc0d8e`。按 AG-24 本轮授权自主开发、审查与正常受保护合并。重读交接、进度、错误、全部未验收项、架构、接口、测试、验收及 AG-65 `7eaab02877a75aa336bbf3d231f5e9f592425415`。顺序表追加 081，严格断言共 82 项。保留全部门禁、测试条件和原有时限。

- 复查[登记与投递](../architecture/PLUGINS.md#activity-readers)。原桌面会话锁将请求串行化。现在先核对本机会话和命令形状，按宿主、两个运行实例和固定投影登记，最多 16 个请求。登记不授予读权限。原会话锁内逐个复查，Process 发出 `take` 前确定共享人数，后到者等待下一份实测。3 秒从首次登记算起。取消、失权与最后领取均释放相应数据。无新增服务、依赖、历史点或平台分支。
- [构建与资源](https://github.com/zemeng5208/winstrata/actions/runs/50701067556)核验 11 项界面检查和 8 个资源散列。[首轮七项](https://github.com/zemeng5208/winstrata/actions/runs/50701410266)和[最终九项](https://github.com/zemeng5208/winstrata/actions/runs/50701833780)通过。Windows Server 2022 与 Ubuntu 24.04 分别完成 29、31 个针对性原生测试，覆盖不同工作区、错误 PID、上限、取消、失效后再授权、暂停期间新请求、关闭与释放。
- 从插件详情或活动页打开“监测范围内的运行软件”，沿用[共享组件](GUI_SOURCES.md)。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264031)与[Linux](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264312)实走双语、三主题、14 个宽度、侧栏和 4→1→0→1 个实例。各六轮并发，每轮六个请求，分别取 6 和 9 次实测。晚于取样边界的请求另取新序号。另有四项隐私测试，验证仪表盘停止刷新时自动锁定、解锁后恢复、两个提供方分别退出时清空旧结果并保留另一进程。
- [全插件实测](https://github.com/zemeng5208/winstrata/actions/runs/50701833780/job/156452264511)使用 Windows Server 2022、EPYC 7763、4 个逻辑核、17,174.36 MB 和 Microsoft 虚拟磁盘。每阶段跟踪 45 个进程，66 次核对 25 个插件均在运行。依次测量无查看、48 次单独查看、48 批每批六个预登记请求。单独与合并的每批耗时中位数为 567.583、624.492 ms，P95 为 825.777、885.751 ms。合并时 288 个请求只触发 48 次采样，授权进程行投递 1,152 次，排除 288 次，无残留、无部分结果。完整退出 893.428 ms，重开核对 930 个内存点。

| 阶段 | 秒 | CPU 秒 | 平均核数 | 整机占比 % | P95 核数 | 峰值核数 | 平均 RSS | 峰值 RSS | 平均私有提交 | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.422 | 0.390 | 9.759 | 0.492 | 0.531 | 357.512 | 358.769 | 175.829 | 150.379 | 1.255 | 0.000 | 7.950 | 1.110 |
| shared | 60.000 | 22.719 | 0.379 | 9.466 | 0.453 | 0.516 | 357.932 | 358.593 | 175.336 | 150.903 | 1.355 | 0.000 | 6.013 | 1.109 |
| readers | 60.000 | 23.516 | 0.392 | 9.798 | 0.484 | 0.539 | 358.871 | 359.420 | 176.263 | 152.169 | 1.320 | 0.000 | 5.591 | 1.078 |

内存和读写使用十进制 MB。RSS 求和可重复计入共享页，进程逻辑读写含管道，整机磁盘计数含其他进程，虚拟机不提供 SSD 物理磨损。本轮只核实同一投影的并发请求。[OI-067](OPEN_ITEMS.md#oi-067) 继续追踪其他字段、精度、消费者、八类来源与客户端环境。

<a id="post-080"></a>

### 080 候选与合并后复验 · 2026-12-21 UTC

[#88](https://github.com/zemeng5208/winstrata/pull/88) 在 `7110095b` 上提交 `0f7558463518fab3a4ffe29c1d76c4a5af0134be`。候选 `2b043ca0f334401615919840bb9f2efe5ded5077` 与主线 `9ecc0d8e3fd94f9bf4a6f9b05d174dc70f852fea` 的父提交和树一致，树为 `c08a5d39d1be7ff1746c9fd4d3e9745841710775`。复核 63 个文件、依赖顺序与讨论，按 AG-24 授权 [确认该提交](https://github.com/zemeng5208/winstrata/pull/88#issuecomment-7897513145)， [策略](https://github.com/zemeng5208/winstrata/actions/runs/50700313554) 通过后正常合并。

- [候选](https://github.com/zemeng5208/winstrata/actions/runs/50214158090) · [十项](https://github.com/zemeng5208/winstrata/actions/runs/50214262366) · [九项](https://github.com/zemeng5208/winstrata/actions/runs/50214289006) · [共享九项](https://github.com/zemeng5208/winstrata/actions/runs/50214272157)。
- [主线](https://github.com/zemeng5208/winstrata/actions/runs/50700415430) · [十项](https://github.com/zemeng5208/winstrata/actions/runs/50700506994) · [九项](https://github.com/zemeng5208/winstrata/actions/runs/50700530446) · [共享九项](https://github.com/zemeng5208/winstrata/actions/runs/50700559689)。

两轮各 31 项通过，包括 Windows 413 个测试、Linux 385 个测试和汇总。主线 WebView2 三次首次挂载分别为 5.996、5.442 和 5.594 秒。保留 [ERR-147](modules/desktop.md#err-147) 的初次失败与客户端待验范围。Ubuntu 字体下载耗时 523 秒，在原任务时限内通过，另有 [分段复验](https://github.com/zemeng5208/winstrata/actions/runs/50701710967) 通过。主线双向各核对 10,043 条历史，重开解锁后核对 21 条序列的两组混合读写。

[主线实测](https://github.com/zemeng5208/winstrata/actions/runs/50700559689/job/156448188101) 使用 Windows Server 2022，EPYC 9V74，4 个逻辑核，17,174.36 MB。每阶段 60 秒，对 25 个插件均核验运行 66 次，跟踪 45 个进程。48 次请求返回 192 行，排除 48 次同名越界实例，无部分结果。中位 252.028 ms，P95 371.496 ms。全部退出耗时 771.693 ms，重开核对 604 个内存实测点。

| 阶段 | 平均占用核数 | 平均 RSS | 进程逻辑读 | 进程逻辑写 | 整机磁盘读 | 整机磁盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|
| regular | 0.316 | 357.222 | 152.614 | 1.138 | 0.172 | 6.930 | 1.006 |
| shared | 0.307 | 357.783 | 154.256 | 1.317 | 339.126 | 122.410 | 1.076 |

容量均为十进制 MB。进程逻辑量含管道，整台虚拟机的磁盘计数含其他负载。共享阶段第 26 秒整机写入 84.558 MB，同期进程逻辑写入 0.00209 MB。无法将整机突增归因于 WinStrata，也无法推算 SSD 物理磨损。

<a id="pr-080"></a>

## 2026-12-18 · 计划 080 · 进程与软件共用一次采样

基于 [079 主线](#post-079) `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1`。依 AG-24 的本轮授权自主开发、审查和正常受保护合并。已复读交接、进度、错误、未验收项、适用规范、架构、接口、测试、验收和 AG-65 `fbd6ba69efcfc36d400e57c97ca8aca1d837f57f`。路线图按序追加 080，顺序断言同步增加到 81 项。无门禁、既有期限或断言放宽。保留 079 的失败计数与标记输出。

- [U04](../roadmap/UPGRADE.md#collection) 从 [Process 与 Apps](../architecture/PLUGINS.md#shared-activity) 开始。在插件中心选择两个插件，设置程序目录和进程观察条件并启动实时监控。从插件详情或活动页查看范围内的运行软件。仅取下一次真实采样，逐行校验范围，再按程序路径分组。沿用原采样器、市场、主题与[共享界面源码](GUI_SOURCES.md)。原后台事件与历史机制保留。独立诊断脚本不进入产品。
- [原生与 GUI 联合验证](https://github.com/zemeng5208/winstrata/actions/runs/50210830905)共十项通过。Windows Server 2022 和 Ubuntu 24.04 分别在 `-Dwarnings` 下编译后，运行两个共享用例、14 项桌面激活及完整 Process 和 Apps 测试。核对跨帧 UTF-8、真实多进程、同名异路径、筛选、拒绝伪造路径和旧 PID、暂停、故障恢复、撤权与无明文清单。修复 [ERR-151–153](modules/strata-apps.md#err-151)。
- [最终界面验证](https://github.com/zemeng5208/winstrata/actions/runs/50211408258)七项通过。包括构建、11 项界面测试及八个发布文件哈希。两端从真实入口验证中英文、三主题、14 种宽度、侧栏、清除、重取、空结果和进程 4→1→0→1。关闭仪表盘轮询后仍自动锁定、清屏、解锁并按指引恢复。分别结束测试 Apps 与 Process 提供方，只重启故障实例。详见 [ERR-154](modules/desktop.md#err-154)。
- [全插件对照](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636625)为 Windows Server 2022、EPYC 7763、4 逻辑核、17,174.36 MB、Microsoft Virtual Disk。25 插件全开，两段各核对 66 轮，跟踪 45 个进程。排除测量器、四个程序实例和一个范围外同名实例。分别测无共享请求与 48 次查看。命中 192 行，排除 48 次，48 个程序组，零部分结果。请求中位 334.537、P95 495.232、最大 504.163 毫秒。测试程序全部退出后再取为空。Pulse 和全部插件分别用 41.007、830.488 毫秒退出，重开核对 641 个实际内存指标点。

| 阶段 | 秒 | CPU 秒 | 平均核 | 整机 % | P95 核 | 峰值核 | 平均 RSS | 峰值 RSS | 平均私有提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 数据净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| regular | 60.000 | 23.031 | 0.384 | 9.596 | 0.453 | 0.516 | 358.312 | 359.309 | 176.018 | 150.937 | 1.282 | 0.366 | 7.394 | 1.133 |
| shared | 60.000 | 23.031 | 0.384 | 9.596 | 0.453 | 0.516 | 358.907 | 359.662 | 175.717 | 152.020 | 1.385 | 0.262 | 6.795 | 1.136 |

容量按十进制 MB。RSS 合计可能重复统计共享页，私有提交单列。进程逻辑读写含管道，整机磁盘包含所有进程，SSD 介质写入与磨损未知。按需插件可空闲，救援授权关闭，GUI 单独验证。仅为短测，不能作为客户端或长期验收。八类来源、并发共享和其余验证见 [OI-067](OPEN_ITEMS.md#oi-067)。待实际合并候选、门禁及主线。

初次候选 `582da4a6`，父提交 `7110095b`、`7eaab028`，树 `f87e1628`。复读 AG-65 `7eaab02877a75aa336bbf3d231f5e9f592425415`。[工作区](https://github.com/zemeng5208/winstrata/actions/runs/50212545885) Windows 413、Linux 385 项及汇总通过。[构建隔离、加密和查询](https://github.com/zemeng5208/winstrata/actions/runs/50212621479)十项通过。10,043 个大值各正反向核对一次，重开两组记录分别验证 7,007 和 6,996 个实测点。[原生窗口与采样](https://github.com/zemeng5208/winstrata/actions/runs/50212646038)中一次 Windows 首启超时，见 [ERR-147](modules/desktop.md#err-147)。复测后九项通过。[共享与隐私](https://github.com/zemeng5208/winstrata/actions/runs/50212680402)九项通过。

[首次候选实测](https://github.com/zemeng5208/winstrata/actions/runs/50212680402/job/154860790879)在 4 逻辑核 EPYC 9V45、17,174.36 MB 上全开 25 插件，45 进程，每段 60 秒各核对 66 轮。常规与共享查看分别为 0.290、0.302 核，RSS 357.985、358.457 MB，逻辑读写 154.852/1.283、155.375/1.385 MB，整机磁盘读写 0.000/6.648、3.154/8.979 MB。口径同上。48 次查看的中位数 441.849 毫秒，P95 为 644.348 毫秒，命中 192 行，排除 48 次，无部分结果。

<a id="pr-079"></a>

## 2026-12-16 · 计划 079 · 采样器暂停、恢复与桌面状态

以 078 主线 `41cdf998` 为基线。按 AG-24 执行本次升级的自主开发、审查与正常受保护合并授权。复读交接、进度、未验收、错误、规范、架构、接口、验收和 AG-65 版本 `914247bb8afdc1077c5e293bba1d3691fa63dcc3`。按顺序追加修复，不混入单独保留的 U04 进程与软件试点。顺序测试追加 079 与精确总数，未改变门禁或超时。

自审覆盖 Core、三个采集器、桌面桥、市场、生成资源和原测试。发现常规宿主释放时可跳过最后一次检查点，复用 Pulse 的限时停止路径，保留超时回收。见 [ERR-144 至 146](modules/core.md#err-144)。修正借用类型和并发测试目录重名后，在 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450131697) 和 [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450132271) 执行 `cargo build --locked --workspace`、`cargo test --locked -p winstrata-desktop --test plugin_activation` 和三项 `--test observe`。各 13 项桌面集成通过，同时启动三项，关闭后重开并核对计数、标记和进程释放。另各四轮单项关闭和拒绝写入对照均通过。独立测试分支保留探针，产品提交不包含探针。

[#87](https://github.com/zemeng5208/winstrata/pull/87) 首个候选 `584e4f25` 的 Linux 检查通过 381 项。Windows 首轮 [ERR-147](modules/desktop.md#err-147) 在 WebView2 控制器挂载时超时，原提交复测 409 项通过。[三机对照](https://github.com/zemeng5208/winstrata/actions/runs/49808139901) 18 次窗口、托盘及退出检查均通过。[十项构建、历史及全插件检查](https://github.com/zemeng5208/winstrata/actions/runs/49807196553)与[六项采集器检查](https://github.com/zemeng5208/winstrata/actions/runs/49807247896)通过。复读 AG-65 `2755036221e84f6160708f6dcd9fb559622aba35`。补充 Windows 调试日志和测试观测，保留原 10 秒判定。更新后的候选和实际主线均要独立重验。

2026-12-17 · 复读交接、进度、未验收项、错误、规范与 AG-65 版本 `3e70881f51adc7a35a9e1e27444b192622d0e898`。[第二候选](https://github.com/zemeng5208/winstrata/actions/runs/49809170403) `479896a4` 复现 [ERR-147](modules/desktop.md#err-147)。[界面与采集器补测](https://github.com/zemeng5208/winstrata/actions/runs/49809322023)另见 [ERR-148](modules/desktop.md#err-148)，复测九项全过。[其余十项](https://github.com/zemeng5208/winstrata/actions/runs/49809276520)通过。Windows 重跑通过窗口检查后发现 [ERR-149](modules/core.md#err-149)。Budget 与 Script 测试沿用原子目录序号，保留所有时限、窗口交互和并发设置。[双端](https://github.com/zemeng5208/winstrata/actions/runs/49938459912)四轮和独立固定时钟对照均通过。新候选、保护门禁和主线仍需复验。

2026-12-18 · 复读交接、进度、未验收项、错误与 AG-65 版本 `3e70881f51adc7a35a9e1e27444b192622d0e898`。[第三候选](https://github.com/zemeng5208/winstrata/actions/runs/49939252886) `3391ef75` 的 Linux 381 项、[十项补测](https://github.com/zemeng5208/winstrata/actions/runs/49939420362)和[九项补测](https://github.com/zemeng5208/winstrata/actions/runs/49939469603)通过。Windows 常规检查出现 [ERR-150](modules/strata-startup.md#err-150)。冷启动按批读取计划任务，保留顺序、缺口和 8 秒期限。[三台 Windows 托管机](https://github.com/zemeng5208/winstrata/actions/runs/50199408753)修复后共 195 项通过。新候选、门禁及主线待复验。

[主线回归](https://github.com/zemeng5208/winstrata/actions/runs/49684125554)和 [#86](https://github.com/zemeng5208/winstrata/issues/86) 见 [ERR-138 至 141](ERRORS.md#err-138)。沿用 Pulse 的采样线程确认方式。Process、Services、Startup 使用同一有界控制通道，暂停先完成本轮写入。检查点失败或采样线程退出时拒绝请求。宿主先核对进程和肯定应答再变更阶段及订阅。保持 200 毫秒间隔、事件、兼容文件、30 秒检查点、恢复、禁用及所有原断言。暂停期间不再每 20 毫秒轮询。停止关闭发送端，队列已满也不再等待入队。

[原始故障对照](https://github.com/zemeng5208/winstrata/actions/runs/49716093041)与[修复复测](https://github.com/zemeng5208/winstrata/actions/runs/49735731898)均使用独立 GitHub 托管机。双端各四轮原生集成测试，新增应答即刻检查、首笔发布失败、放弃请求和满队列关闭用例。测试分支延迟第二次实测后的写入 580 毫秒，Linux 三项暂停耗时分别为 583.124、579.117、579.838 毫秒，Windows 为 624.840、581.107、579.937 毫秒。回复时及 450、900 毫秒后均读到 2。[桌面集成](https://github.com/zemeng5208/winstrata/actions/runs/49736115278)各 12 项，另各 5 项采集器集成通过。核对附加字段、旧进程号、范围撤销、停用和不发布明文库存。

[插件市场](../architecture/FRONTEND.md#sampler-controls)通过原有选择与授权启用单项。桌面只保留实际次数和来源状态，未开启后台兼容文件写入。原七项开关、救援授权和后台服务保持独立。Windows Server 2022 WebView2 131 与 Ubuntu Chrome 158 [首次使用](https://github.com/zemeng5208/winstrata/actions/runs/49738380215)从空目录快速开始，验证默认三项。市场选择 Process → 设置 → 开启目录进程监测 → 保存 → 市场选择三个插件 → 分别暂停、重载、恢复、禁用 → 全局停止，默认三项 PID 不变。[已有工作区](https://github.com/zemeng5208/winstrata/actions/runs/49738217997)再测服务与模式、独立及全局暂停、逐次关闭与状态。每端两种语言、三种主题，每组合三项均实际暂停和恢复，轮换其中一项在 480 至 1590 像素 14 档与侧栏开合时核对。复用[已登记组件](GUI_SOURCES.md)，对照原市场 Net 详情和无图标错误提示。复看窄宽截图并修正 [ERR-142、143](modules/desktop.md#err-142)。两端核对 24 个方块、救援标题间距和焦点。[界面构建](https://github.com/zemeng5208/winstrata/actions/runs/49737990432)通过 10 项，8 个资源 SHA-256 一致。

[独立全插件对照](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) · Windows Server 2022，EPYC 7763，4 个逻辑核、17,174.36 MB。Release，5 秒预热，每段约 60 秒，每秒核对 25 项运行，均为 66 轮。跟踪 45 个相关进程。进程、启动、服务、Pulse 计数分别增加 180/292/218/309 和 173/291/217/307。选择保存并回读 240 次，中位 15.980 毫秒、P95 27.221 毫秒、最大 37.963 毫秒。计时结束后依次暂停三项，确认耗时 153.043、1.446、73.933 毫秒，计数 359、590、448 都稳定 900 毫秒。原进程恢复，其余 24 项持续运行。退出后重开核对 644 个内存点和设置。

单位为逻辑核与十进制 MB。常规及保存段占虚拟机总 CPU 的 10.98% 和 11.54%。RSS 可能重复计入共享页。进程逻辑读写含管道，整机盘来自虚拟机磁盘层，含其他服务、缓存与延迟回写。不能换算 SSD 物理写入或寿命。GUI 另测，按需插件有空闲期。短测未达到参考资源目标，Windows 10/11 客户端、长时运行及完整验收仍见 [U02 和 E2E-06](OPEN_ITEMS.md#e2e-06)。

| 阶段 | 秒 | CPU 秒 | 平均核 | P95 核 | 峰值核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [常规](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) | 60.000 | 26.344 | 0.439 | 0.547 | 0.569 | 360.146 | 361.308 | 179.919 | 148.142 | 2.347 | 0.106 | 9.175 | 1.292 |
| [反复保存](https://github.com/zemeng5208/winstrata/actions/runs/49736806502/job/153215762260) | 60.000 | 27.703 | 0.462 | 0.563 | 0.609 | 360.302 | 361.071 | 179.943 | 148.676 | 2.493 | 0.033 | 18.555 | 1.240 |

<a id="post-079"></a>

### 079 候选与合并后复验 · 2026-12-18 UTC

[#87](https://github.com/zemeng5208/winstrata/pull/87) 的 `fbd6ba69efcfc36d400e57c97ca8aca1d837f57f` 基于 `41cdf998`。候选 `a499916e` 与合并主线 `7110095bc4bb2f3986ce3aec480cf6fcfc3316e1` 的两父提交、树 `ef1879d6a8559744acb3d03dff32adf03e724756` 一致。核对 65 个文件、零未解决讨论、顺序和回流。[候选](https://github.com/zemeng5208/winstrata/actions/runs/50201178342)、[十项](https://github.com/zemeng5208/winstrata/actions/runs/50201304234)与[九项补测](https://github.com/zemeng5208/winstrata/actions/runs/50201343035)通过后，附证据关闭 [#86](https://github.com/zemeng5208/winstrata/issues/86)，保留标签。按 AG-24 授权[确认该提交](https://github.com/zemeng5208/winstrata/pull/87#issuecomment-7827900514)，[策略](https://github.com/zemeng5208/winstrata/actions/runs/50208154611)通过后普通合并。

[主线](https://github.com/zemeng5208/winstrata/actions/runs/50208288082)、[十项](https://github.com/zemeng5208/winstrata/actions/runs/50208491287)和[九项补测](https://github.com/zemeng5208/winstrata/actions/runs/50208522133)通过。候选和主线的 Windows 均报告 410 项、Linux 均报告 381 项通过。Linux 含子进程定向执行一次，该子进程筛掉其他 12 项。两端无失败或忽略。隔离检查通过，Windows 49 包、Linux 48 包、25 个内置插件、65 项规则。主线三台 Windows 共 18 次窗口和托盘测试通过。原超时保留。ERR-138–150 复验结果见[模块登记](ERRORS.md#err-138)。冷启动波动和 Windows 10/11 实机仍按 U01 复验。

[主线对照](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447)为 Windows Server 2022、EPYC 9V74、4 逻辑核、17,174.36 MB。全开 25 插件，跟踪 45 个进程。每段 60 秒，含预热共核对 66 轮。常规运行和 240 次保存分别平均占 0.320、0.313 核，平均 RSS 362.611、362.674 MB。进程逻辑读写 153.173/2.329、153.707/2.460 MB，整机虚拟磁盘读写 0/9.019、0/18.854 MB。进程数字含管道，整机含其他进程，SSD 介质写入与磨损未知。所有插件退出用时 1.010 秒，重开核对 655 个内存指标点。[交替写入](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834411)和[加密历史](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834543)重开核对 7,018、6,985 个点。078 和 079 增量清单各 10/10。

<a id="pr-078"></a>

## 2026-12-15 · 计划 078 · Windows 监测选择与并发写入

2026-12-16 UTC · [#85](https://github.com/zemeng5208/winstrata/pull/85) 以 `6cabe54c` 通过[常规候选检查](https://github.com/zemeng5208/winstrata/actions/runs/49682388352)（Windows 400 项、Linux 372 项）、[10 项补测](https://github.com/zemeng5208/winstrata/actions/runs/49682459343)和[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/49683944509)。已按授权正常合并。候选 `935af742` 与主线 `41cdf9980e04315899cd14a925e66b81a55714ad` 的树 `ae070315` 及两个父提交完全相同。关闭 [#84](https://github.com/zemeng5208/winstrata/issues/84) 时保留其标签。

[主线 10 项补测](https://github.com/zemeng5208/winstrata/actions/runs/49684192960)通过。两端复核原生发布隔离、首次使用、市场冲突恢复和加密历史界面。Windows 再跑四轮各 30 次 Net 开关。240 次保存并回读，中位 13.636 毫秒、P95 17.394 毫秒、最大 51.726 毫秒，重开核对设置及 634 个实测内存点。每个方向核对 10,043 个精确值。21 个序列锁定、解密和重开分别验证 6,820 点、10 万对象与 20 次其他提交时 6,908 点。另有[常规主线回归](https://github.com/zemeng5208/winstrata/actions/runs/49684125554)在 Windows 两次运行分别触发 [ERR-138](modules/core.md#err-138) 和 [ERR-139](modules/strata-services.md#err-139)，Linux 372 项通过。下一次合并由 [#86](https://github.com/zemeng5208/winstrata/issues/86) 阻断。

三台 Windows Server 2022 托管虚拟机各 4 个逻辑核、17,174.36 MB。每阶段预热 5 秒并每秒核对一次，共 66 次全 25 插件运行，跟踪 45 个相关进程。下表为逻辑核及十进制 MB。RSS 相加可能重复计算共享页。进程逻辑读写含管道，整机盘是虚拟机磁盘层观测，包含其他服务与延迟回写。SSD 介质物理写入及磨损未知。GUI 和按需功能另测。

| 阶段 | 秒 | CPU 秒 | 平均核 | P95 核 | 峰值核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [分页 · 实时](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 25.469 | 0.424 | 0.516 | 0.578 | 360.538 | 361.775 | 179.579 | 150.938 | 1.029 | 0.000 | 4.096 | 0.142 |
| [分页 · 加密](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 26.109 | 0.435 | 0.531 | 0.594 | 360.545 | 361.169 | 178.891 | 151.193 | 1.216 | 0.033 | 4.706 | 0.142 |
| [分页 · 历史查询](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 27.141 | 0.452 | 0.578 | 1.344 | 361.277 | 361.660 | 179.764 | 153.099 | 1.209 | 0.000 | 4.592 | 0.138 |
| [分页 · 回到实时](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041119891) | 60.000 | 25.656 | 0.428 | 0.500 | 0.578 | 361.797 | 362.365 | 180.225 | 151.076 | 0.948 | 0.000 | 4.235 | 0.074 |
| [交替 · 加密](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120232) | 60.000 | 26.375 | 0.440 | 0.531 | 0.594 | 392.084 | 393.486 | 215.521 | 151.755 | 1.301 | 0.000 | 5.738 | 0.218 |
| [交替 · 交替写入](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120232) | 60.000 | 27.703 | 0.462 | 0.547 | 1.563 | 390.622 | 405.045 | 212.767 | 165.927 | 1.233 | 3.154 | 9.282 | 0.156 |
| [选择 · 常规](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120278) | 60.000 | 22.141 | 0.369 | 0.453 | 0.500 | 361.176 | 362.922 | 180.893 | 155.886 | 7.836 | 331.911 | 128.095 | 1.879 |
| [选择 · 反复保存](https://github.com/zemeng5208/winstrata/actions/runs/49684192960/job/153041120278) | 60.000 | 22.016 | 0.367 | 0.438 | 0.484 | 361.781 | 362.607 | 181.450 | 158.738 | 3.000 | 0.210 | 20.424 | 1.208 |

2026-12-16 UTC · [#85](https://github.com/zemeng5208/winstrata/pull/85) 的首个候选 `3e6f2133` 通过 [10 项补充验证](https://github.com/zemeng5208/winstrata/actions/runs/49680905517)，包括两端隔离、界面、25 插件全开保存与分页、交替加密写入和重开。[常规检查](https://github.com/zemeng5208/winstrata/actions/runs/49680608209)中 Windows 399 项通过，Linux 在首次读取时触发 [ERR-137](modules/core.md#err-137)。复读 AG-65 版本 `914247bb8afdc1077c5e293bba1d3691fa63dcc3`，仅修正共享 Core 测试并加强过期后写入检查。两端 Core 复测通过。保留 [#84](https://github.com/zemeng5208/winstrata/issues/84) 阻断，待新候选完整复验。

按 AG-24 执行此次升级的开发、审查及正常受保护合并授权。在 `4f144e30` 上单独处理 [077 复测缺陷](modules/core.md#err-131)，保留 U04 前置关系。复读交接、全部未验收项、错误、工程规范、架构、接口、验收与 AG-65 版本 `04717871d5fd2eaeecccb63d8488884d6d23cdeb`。追加 078 和精确顺序测试。无门禁逻辑和强制规则变更。

[诊断脚本](ERRORS.md#err-132) 和 [故障对照](modules/core.md#err-131) 均使用独立 GitHub 托管机。修复复用 [Core 的目录访问](../architecture/CORE-STORAGE.md#plugin-metric-writer)，保留原有原子发布和有界重试。未调整 Linux 采集、磁盘格式、插件协议、依赖或权限。桌面沿用插件市场、服务与模式及其[既有来源](GUI_SOURCES.md)。

[界面和资源复测](https://github.com/zemeng5208/winstrata/actions/runs/49570465928) · Windows Server 2022 WebView2 131 与 Linux Chrome，从插件市场逐个启用 Pulse、Health、Budget、Filter、Script → 服务与模式 → 实时 → 市场开启 Net → 取消选择 → 重开 → 停止。Windows 每组真实占用 `onboarding.json`，核对失败时的选择、六个进程号、滚入视野的中英文提示，释放后重试，原五个进程号始终不变。两端各测两种语言、三种主题、480 到 1590 像素 14 档，检查重载、选择、边界与长名称。与原市场和外壳的工作区不可用提示对照窄窗及宽窗截图。首用 8 项通过，核对全部 8 个界面文件的 SHA-256。详见 [ERR-116](modules/desktop.md#err-116)、[ERR-133 至 136](modules/desktop.md#err-133) 和[界面约定](../architecture/FRONTEND.md)。Windows 客户端和完整安装回退流程仍见 [E2E-06](OPEN_ITEMS.md#e2e-06)。

[Windows 全插件实测](https://github.com/zemeng5208/winstrata/actions/runs/49567557599/job/152623850745) · 修复版 `b570991c`，Windows Server 2022，EPYC 9V45，4 个逻辑核、17,174.36 MB 内存，两块虚拟磁盘。Release 预热 5 秒，每组约 60 秒。逐秒各确认 66 次全部 25 个插件在运行，跟踪 45 个相关进程。进程、启动、服务、性能的采样计数均持续增加。重存同一份选择 240 次，每次回读并比对，间隔 200 毫秒。救援独立于批量选择。保存的中位耗时 11.257 毫秒，P95 为 14.971 毫秒，最大 92.975 毫秒。重启 Core 后核对选择和 641 个实测内存点。按需任务和 GUI 单独验证。

单位为逻辑核和十进制 MB。RSS 累加可能重复计入共享页。进程逻辑读写包含管道。虚拟机整机盘读写受其他服务和延迟回写影响。常规组第 51 秒整机盘写 12.667 MB，进程逻辑写只有 0.010 MB。两组间的整机差值无法代表优化收益或 SSD 物理磨损。

| 阶段 | 秒 | CPU 秒 | 平均核 | P95 核 | 峰值核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 常规 | 60.016 | 20.719 | 0.345 | 0.413 | 0.453 | 362.331 | 363.573 | 180.601 | 158.170 | 4.594 | 12.972 | 54.998 | 1.511 |
| 反复保存 | 60.000 | 22.125 | 0.369 | 0.453 | 0.484 | 362.782 | 363.626 | 181.169 | 158.704 | 3.570 | 1.036 | 24.740 | 1.305 |

<a id="pr-077"></a>

## 2026-12-14 · 计划 077 · Pulse 加密历史

[#83](https://github.com/zemeng5208/winstrata/pull/83) 合并为 `4f144e30e582c4f6370ce47e740407e50796967c`。与[候选](https://github.com/zemeng5208/winstrata/actions/runs/49529568902) `9a837dbad57616f8ef8e6e6789c9f00c537c74ed` 的树 `9ccce3ebfaa12f052d5622eb2c581e7130cd9bbb` 和父提交 `4b9fd675`、`04717871` 一致。复读 AG-65 版本 `04717871d5fd2eaeecccb63d8488884d6d23cdeb`。审查 63 个路径，[确认该提交](https://github.com/zemeng5208/winstrata/pull/83#issuecomment-7734224026)后[策略](https://github.com/zemeng5208/winstrata/actions/runs/49535488162)通过。Linux 371 项、Windows 397 项及汇总通过。[候选补测](https://github.com/zemeng5208/winstrata/actions/runs/49529665131)通过双平台 GUI、发行隔离、全插件分页和交替写入，重开核对实测点分别为 7,007 和 6,985 个。主线[首次 Windows 检查](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152511084541)停用 Net 失败，[原提交复跑](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152610882127)通过。继续按 [ERR-131](modules/core.md#err-131) 阻断合并。

[主线 6 项补测](https://github.com/zemeng5208/winstrata/actions/runs/49535725539)通过。两端复查 GUI、依赖、导入和清单。Windows Server 2022 Release，两台机器各 4 个逻辑核、17,174.36 MB 内存。前四组为 Xeon Platinum 8573C，后两组为 EPYC 9V74。每组 60 秒，跟踪 45 个进程，含预热逐秒共核对 66 次，25 个插件全部运行。按需操作另验。分页双向各核对 10,043 个精确值，合计 975.535 毫秒，重开确认 6,897 个实测点。十万对象库交替提交 20 次，重开确认 7,029 个实测点。两次停写都没有未确认时间。以下使用逻辑核和十进制 MB。RSS 可能重复计算共享页。进程逻辑读写包括管道。整机盘读写包含系统、延迟回写和其他进程，无法推断 SSD 物理磨损。

| 阶段 | 平均核 | P95 核 | 峰值核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 实时 | 0.419 | 0.516 | 0.578 | 360.738 | 361.972 | 179.734 | 154.654 | 1.616 | 0.116 | 5.649 | 0.193 |
| 加密 | 0.418 | 0.508 | 0.578 | 361.111 | 361.697 | 179.781 | 155.665 | 1.749 | 0.254 | 5.841 | 0.163 |
| 翻页 | 0.430 | 0.500 | 1.609 | 362.076 | 362.598 | 181.131 | 157.012 | 1.804 | 8.347 | 12.485 | 0.255 |
| 停写后 | 0.416 | 0.516 | 0.547 | 362.150 | 362.590 | 180.741 | 154.291 | 2.594 | 20.732 | 308.548 | 0.248 |
| 大库单写 | 0.356 | 0.438 | 0.453 | 388.862 | 390.103 | 211.622 | 156.508 | 1.393 | 0.106 | 6.750 | 0.263 |
| 大库交替 | 0.376 | 0.438 | 1.172 | 389.800 | 391.930 | 213.593 | 170.681 | 2.215 | 0.356 | 6.570 | 0.189 |

复核主线 `4b9fd6750e3af96c331408d0af80c1b5a754e715`、交接、错误、未验收项、相关架构与接口、测试标准和 AG-65 修订 `b44e97a5a47dec607960abe317da074742950cfb`。按 AG-24 继续执行所有者对本次增量升级的开发、审查及正常受保护合并授权。计划顺序与精确列表测试同步追加 077，保留所有检查。由 GitHub 托管机编译和测试。

2026-12-15 复读上述规范、项目记录和未验收项，按[实施清单](HANDOVER_075.md)汇报。075 和 076 的合并与主线复测见下。首次自审时 AG-65 为 `b44e97a5a47dec607960abe317da074742950cfb`。Linux 保留实现仅增加在途扫描判断，Windows 保留原有采样源。无新增依赖、服务、权限、存储格式或安装内容。

- [授权与恢复](https://github.com/zemeng5208/winstrata/actions/runs/49321611240) · 显式开启，旧私有文件字节不变，故障、停写、解锁、撤权和重新选择。新增不明批次不重放，不写私有明文。密钥只由 Core 持有。
- [加密分页](https://github.com/zemeng5208/winstrata/actions/runs/49322423136) · 4,227 个受控点，乱序、重复时间、64 位边界，追加不改变已打开的视图。沿用片段索引和有界选择，显示原值和本页峰值。[桌面命令](https://github.com/zemeng5208/winstrata/actions/runs/49323012703)覆盖当前实例与锁定边界。
- [界面首轮](https://github.com/zemeng5208/winstrata/actions/runs/49324488844) 与[两端复测](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · 设置解锁 → 插件市场启用 Pulse → 启动实时监控 → 性能、自检与预算 → 本次开始保存 → 查看性能历史 → 检索和刷新 → 停写、停监控与锁定。另从历史检索进入。核对三套主题、两种语言、键盘、14 种宽度、精确时间和中断恢复。复用[现有来源](GUI_SOURCES.md)。[前端构建](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272798988)通过 8 项测试，按 SHA-256 核对生成文件。
- [自审复测](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · 核对 59 个提交路径、工作区运行数据隔离、两端原生测试、界面、加密、权限、锁定、撤选、失败与恢复。Linux 停机回归在采样线程帧间确认后修复，两端原断言和额外各 12 次并发停机均通过。记录 [ERR-123 至 128](ERRORS.md#err-123)，保留 [E2E-15](OPEN_ITEMS.md#e2e-15)。实际候选及合并后主线分别验证，结果随 PR 记录。
- [Windows Release 短测](https://github.com/zemeng5208/winstrata/actions/runs/49464103175) · 预审版本 `b0dda0a3`，Server 2022 Datacenter 10.0.20348、AMD EPYC 7763、4 个逻辑核、17,174.36 MB 内存、两块 Microsoft Virtual Disk。每组预热 5 秒，测 60 秒。每组 66 次逐秒核对全部 25 个插件运行，跟踪宿主、22 个插件进程和 22 个控制台宿主。每组 Process、Startup、Services、Pulse 采样数均增加。按需操作另验。未启动 GUI。

| 阶段 | 平均核 | P95 核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 仅实时 | 0.471 | 0.547 | 360.246 | 361.243 | 179.240 | 150.121 | 1.610 | 9.540 | 10.147 | 0.205 |
| 加密保存 | 0.449 | 0.547 | 360.849 | 361.488 | 179.429 | 150.706 | 2.403 | 0.488 | 8.178 | 0.315 |
| 保存并翻页 | 0.477 | 0.578 | 361.094 | 361.501 | 179.620 | 151.980 | 1.251 | 0.000 | 4.829 | 0.166 |
| 停写后仅实时 | 0.428 | 0.516 | 361.395 | 362.058 | 180.130 | 151.497 | 0.957 | 0.000 | 3.101 | 0.070 |

除核数外均为十进制 MB。进程 RSS 合计可能重复计算共享页。进程逻辑 I/O 包含管道。整机虚拟盘计数包括系统活动，受缓存和延迟回写影响，无法归因给单一插件或推算 SSD 物理磨损。只是短测，不据此声称达到客户端预算。

对 10,043 个加密测试点逐点正反遍历，含重复时间和超出 JavaScript 安全整数范围的值。打开 16.705 毫秒，两向合计 1.415 秒。每向 100 次翻页，反向中位数 / P95 为 6.108 / 11.805 毫秒，正向为 6.021 / 10.706 毫秒。停写用时 14.678 毫秒，确认 621 帧、6,831 个实测点。重开时先验证锁定，再解锁并对照 21 个序列的完整查询与分页结果。未确认时间为空，无私有明文新文件。保留[客户端、长测与异常退出项](OPEN_ITEMS.md#e2e-10)。

### 2026-12-15 · 加密库并发写入与恢复

[首次候选](https://github.com/zemeng5208/winstrata/actions/runs/49466861526) 与[两端界面、隔离和翻页检查](https://github.com/zemeng5208/winstrata/actions/runs/49466983400)通过后，[额外的并发用例](https://github.com/zemeng5208/winstrata/actions/runs/49467236824/job/152278569611)暴露 [ERR-129](modules/core.md#err-129)。保留草稿 #83。复读 AG-65 修订 `4d727addc883a6285b43a51a64e947a89474f87a`。按[存储契约](../architecture/CORE-STORAGE.md#plugin-metric-writer)仅对同一保险库会话中可逐字节核对的连续指标追加做增量回放。外部会话、窗口外和异常提交从头恢复。

[原脚本复测](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484896871)与失败用例均为 Windows Server 2022 Release，4 逻辑核、17,174.36 MB 内存、两块 Microsoft Virtual Disk。原机为 EPYC 7763，复测为 Xeon Platinum 8370C。机器和系统活动不同，各次读写量独立报告。每组 60 秒，45 个进程，每组 66 次确认 25 个插件同时运行。预置 10 万个加密对象、10,043 个点，第二阶段每 2.6 秒交替提交，共 20 次。沿用上表口径，按需工作负载另验。

| 阶段 | 平均核 | P95 核 | 平均 RSS | 峰值 RSS | 平均专用提交 | 逻辑读 | 逻辑写 | 整机盘读 | 整机盘写 | 目录净增 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 原单写 | 0.433 | 0.547 | 387.495 | 388.526 | 210.417 | 150.634 | 1.278 | 2.106 | 8.315 | 0.211 |
| 原并发（丢点） | 1.312 | 1.625 | 395.961 | 419.693 | 218.872 | 712.113 | 1.173 | 0.033 | 5.108 | 0.131 |
| 修复后单写 | 0.460 | 0.578 | 389.054 | 390.185 | 210.248 | 151.547 | 6.583 | 332.112 | 123.766 | 0.751 |
| 修复后并发 | 0.482 | 0.547 | 390.682 | 394.170 | 212.601 | 167.042 | 2.276 | 3.430 | 10.270 | 0.199 |

按 20 笔原始耗时排序取中间两项均值，中位数由 1,207.983 降至 43.180 毫秒。P95 为 2,342.133 和 51.003 毫秒，最慢为 5,389.749 和 991.797 毫秒。复测首笔落在 16 帧窗口外。并发阶段 CPU 为 78.719 和 28.906 核秒。复测停写 12.316 毫秒，620 帧、6,820 个实测点无未确认时间，解锁重开核对全部实测点、20 笔提交、预置点和末对象。进程逻辑写、整机虚拟盘写均不能推出 SSD 介质写入或物理磨损。

[测试目录冲突](modules/core.md#err-130)修复后[定向回归](https://github.com/zemeng5208/winstrata/actions/runs/49528424051)通过 Linux 40 项、Windows 38 项。[独立临时构建](https://github.com/zemeng5208/winstrata/actions/runs/49528848404)在分段半写、写完、同步，日志半写、写完、同步和确认返回共 7 个时点强制结束测试子进程。两端都在前 4 处恢复前两笔，在后 3 处恢复三笔。再次追加和重开后均无重复。未同步的完整日志可见只代表本次进程退出结果。断电、长期并发、客户端和升级回退仍见[未验收项](OPEN_ITEMS.md#e2e-10)。

<a id="pr-076"></a>

## 2026-12-14 · 计划 076 · 浏览已保存历史

[PR #82](https://github.com/zemeng5208/winstrata/pull/82) 合并为 `4b9fd6750e3af96c331408d0af80c1b5a754e715`。已对照[候选 d7a989b0](https://github.com/zemeng5208/winstrata/actions/runs/49316504922) 核对树 `19a55a8fae661cd24ac8af32a54b7ffaaa0490ae` 和两个父提交（`26ec7314`、`b44e97a5`）。按授权[确认该提交](https://github.com/zemeng5208/winstrata/pull/82#issuecomment-7703848371)后，[策略](https://github.com/zemeng5208/winstrata/actions/runs/49319675005)通过。[实际候选界面与隔离检查](https://github.com/zemeng5208/winstrata/actions/runs/49316738449)在两端重复下列流程，核对依赖、导入和发行文件清单。Windows 32 个文件共 24,327,490 字节，Linux 33 个文件共 35,563,090 字节。 [合并后主线](https://github.com/zemeng5208/winstrata/actions/runs/49319860260)与候选均通过 Linux 357 项、Windows 384 项 Rust 测试，无忽略。两台 Windows Server 2022 托管机分别有 4 个逻辑核、17,174.36 MB 内存和两块虚拟盘。Release 每个阶段约 60 秒，跟踪 45 个进程，逐秒核对 25 个插件均在运行。第一台分别核对 66 和 65 次，第二台均核对 66 次。按需功能覆盖另验。

| 托管机 | 阶段 | 平均占用核数 | 平均常驻 MB | 进程逻辑读 / 写 MB | 整台虚拟机磁盘读 / 写 MB | 数据净增 MB |
|---|---|---:|---:|---:|---:|---:|
| [EPYC 9V45](https://github.com/zemeng5208/winstrata/actions/runs/49316738449/job/151748710806) | 采集 | 0.341 | 361.08 | 157.645 / 3.412 | 17.405 / 65.788 | 1.423 |
| [EPYC 9V45](https://github.com/zemeng5208/winstrata/actions/runs/49316738449/job/151748710806) | 查询 | 0.461 | 365.15 | 201.586 / 3.260 | 33.324 / 949.837 | 1.227 |
| [Xeon 8370C](https://github.com/zemeng5208/winstrata/actions/runs/49318073786/job/151753429756) | 采集 | 0.443 | 361.03 | 152.899 / 3.290 | 0.000 / 24.015 | 1.332 |
| [Xeon 8370C](https://github.com/zemeng5208/winstrata/actions/runs/49318073786/job/151753429756) | 查询 | 0.556 | 365.30 | 196.840 / 2.699 | 0.369 / 8.757 | 1.220 |

两次均核完 10 万个对象和 10,043 条观测，含刷新分别耗时 6.402 和 7.701 秒。首屏 487.670 和 646.836 毫秒。后续对象页 P95 为 5.372 和 7.645 毫秒，事件页 P95 为 4.861 和 8.030 毫秒。重开后分别核实 6,884 和 6,961 个实测点。第一台整机写入较高，第二台未复现。第二台查询期间整机最高单秒写入 0.987 MB。整机计数包含系统活动与延后写入，峰值归属未知。十进制 MB 统计不能推算 SSD 物理磨损。

复核主线 `26ec73148a9184e23bfd86923882db8dbc6a504a`、未验收项、错误、适用规范和 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `d9f851db15142914d4af39be5236ee97a8eb6ea2`。依 AG-24 按所有者本次升级授权开发、审查并正常合并受保护 PR。原有检查和顺序不变。使用 GitHub 托管机编译、验证界面和测量资源。

[历史检索](../architecture/FRONTEND.md#saved-history) 使用一份经过范围复核的快照。对象与事件上限按单次请求计算。读取会话仅保留相关索引，每类数据同时只打开一个分段。状态轮询可复用仍有效的对象位置，不延长解锁与检索空闲期限。未修改文件格式、依赖、后台服务、采集权限和平台适配器。顺序追加一项计划，同步将精确顺序测试的预期项数从 76 增至 77。合并策略实现和保护工作流未变。

[原生复测](https://github.com/zemeng5208/winstrata/actions/runs/49311319579)在 Windows Server 2022 和 Ubuntu 24.04 执行 `cargo test --locked -p winstrata-core --test shared_index --test security_regressions`、首次配置测试及桌面认证测试。覆盖 4,113 个对象、4,106 条同刻和乱序观测、带符号纳秒极值、并发追加、分段清理、日志残帧、目录替换、锁定、损坏的范围及多设备歧义。见 [ERR-118](ERRORS.md#err-118)、[ERR-119](ERRORS.md#err-119)、[ERR-122](ERRORS.md#err-122)。

[范围复查](https://github.com/zemeng5208/winstrata/actions/runs/49312663712)在每端通过七项共享索引、十二项首次配置、一项安全及一项认证命令测试。显式选择的进程、软件、注册表和网络接口由原有规则核验。桌面事件响应不携带不需要的用户及进程标识。计划测试九项、首用测试七项和资源重建一致性通过。工件清单、正式门禁和全开性能在实际合并候选上单独核对。

[界面验证](https://github.com/zemeng5208/winstrata/actions/runs/49311620621)在 Windows WebView2 和 Ubuntu Chrome 从内置侧栏、设置解锁及窄窗口菜单进入。对照遥测页的页头、卡片与表格，覆盖 480 至 1,590 像素的 14 种宽度、中英文、白色亚克力、黑色亚克力及液态玻璃。使用 56 个可见应用对象、其中一项的 67 条事件、两次真实暂停与停止缺口、已排除路径及多设备冲突。检查筛选、无效日期、空结果、正反翻页、超过 2^53 的原始序号、原始属性、两层关系、重开与锁定。[ERR-120](ERRORS.md#err-120)、[ERR-121](ERRORS.md#err-121) 已复测。Node 七项测试和界面构建通过。受控应用数据不能关闭 [E2E-09](OPEN_ITEMS.md#e2e-09)。

[大库实验](https://github.com/zemeng5208/winstrata/actions/runs/49306486859)在最终范围及界面修改前的 `f3a54897` 执行。Windows Server 2022 发行版，AMD EPYC 9V74，4 个逻辑核，内存 17,174.36 MB，两块虚拟 NVMe。每阶段轮询 66 次，每次均确认 25 个插件启用且运行。宿主、插件和子进程共 45 个，未覆盖所有按需操作。每阶段预热后测 60 秒。MB 为 1,000,000 字节。RSS 求和可能重复计算共享页。

| 阶段 | CPU 秒 / 平均核 / P95 核 | RSS 平均 / 峰值 MB | 进程逻辑读 / 写 MB | 整台虚拟机磁盘读 / 写 MB | 数据净增 MB |
|---|---|---|---|---|---|
| 空闲 | 22.484 / 0.375 / 0.453 | 362.47 / 363.73 | 156.248 / 2.933 | 6.020 / 17.697 | 1.367 |
| 历史查询 | 28.141 / 0.469 / 1.422 | 365.98 / 384.29 | 199.631 / 2.333 | 0.299 / 23.900 | 1.256 |

顺序核对 100,000 个对象标识及 10,043 条事件。首次打开 543.008 毫秒，后续 999 页对象中位数和 P95 分别为 4.039 和 6.688 毫秒，101 页事件为 4.352 和 7.053 毫秒。合计 6.446 秒，含详情及重新按关键词检索。停止后重开验证 7,016 个实测点。虚拟机整盘计数含其他程序和缓存的影响。宿主设备计数及 SSD NAND 物理磨损未知。短测保留 [OI-026](OPEN_ITEMS.md#oi-026) 与 Windows 10/11 客户端长测。

回退时成组恢复 Core 检索、桌面桥接、界面源代码与生成物。已提交文件保持可读。回退性能改动时保留范围和保险库修复。旧读取端不再支持深度翻页。按 [U03](../roadmap/UPGRADE.md#delivery) 继续推进 Pulse 加密归档、既有文件保留和客户端验收。

<a id="pr-075"></a>

## 2026-12-14 · 计划 075 · 限制历史查询临时内存

**[#81](https://github.com/zemeng5208/winstrata/pull/81) 复查。** 已核对 `01703800`、`129a5f16`、独立探针 `11cfb7e4`、所有未验收项和错误。按升级授权执行开发、审查和受保护合并。复读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `129a5f163f035379dbd1350e3153a7357cb47e1c`。保留原断言和超时。见 [ERR-110](modules/core.md#err-110)、[ERR-111](modules/core.md#err-111)、[ERR-112](modules/core.md#err-112)。

[Linux 低频采集](../architecture/PULSE.md#sensor-cadence) 复用原有温度和电池读取，实时摘要单独保留上次温度与帧时间。只有新读数参与历史、指标及峰值。无协议操作、权限、依赖、服务或存储格式变更。Windows 的采集器未改。总览和性能页复用[已登记组件](GUI_SOURCES.md)。[首次启动和布局问题](modules/desktop.md#err-113) 均有实机复测。回退时成组恢复采集、桌面和官方界面，不覆盖历史或移除保险库保护。旧版 Linux 同步读取可能重新阻塞。

[托管并发复测](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) 原三项共 36 次通过。新增真实扫描回归覆盖四个温度和电池字段，检查缓存来源时间、缺失和重开后的点数与值。通过[桌面摘要测试](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370456)、[中英文三主题及首次启动](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489) 和 [Windows WebView2 前次布局](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817581)。独立探针保留在 `codex/u03-hosted-checks`。

[075](https://github.com/zemeng5208/winstrata/actions/runs/49262904443) 和[主线](https://github.com/zemeng5208/winstrata/actions/runs/49266688732) 在相同的树 `2b9da2edf86a134ea6797cf4cec706f46e4a3e68` 上通过 Linux、Windows 及汇总检查。已核对 `26ec73148a9184e23bfd86923882db8dbc6a504a` 的两个父提交 01703800 和 d9f851db、[所有者确认](https://github.com/zemeng5208/winstrata/pull/81#issuecomment-7695685874)、[策略](https://github.com/zemeng5208/winstrata/actions/runs/49266488728)、实际规则、全部未验收项及错误。复读 AG-65 修订 `d9f851db15142914d4af39be5236ee97a8eb6ea2`。[发行版并发回归](https://github.com/zemeng5208/winstrata/actions/runs/49265767696) 在三台 Linux NVMe 主机上通过 48 次。[最终界面复测](https://github.com/zemeng5208/winstrata/actions/runs/49263201266)通过 WebView2 与 Chrome 中英文和三套主题，覆盖总览六种宽度、遥测五种宽度、刷新、重开与保护退出。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/49264774177) 和 [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49264288069/job/151565884984) 暂存目录分别 32 和 33 个文件，核对原生导入库、25 个可执行文件、七个相同的界面资源及 Linux 专用 shim。见 [25 插件对照](HANDOVER_075.md#comparison-075)、[ERR-116](modules/desktop.md#err-116) 和 [ERR-117](modules/core.md#err-117)。

[#80](https://github.com/zemeng5208/winstrata/pull/80) 已合并到 `01703800f80fd4ded99fec20d083cc61434099a9`。已核对两个父提交、候选树、未验收项、错误登记及[主线检查](https://github.com/zemeng5208/winstrata/actions/runs/49251562506)。网络测试首次失败后[同提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49201271639)通过，原因未明，见 [ERR-109](modules/strata-net.md#err-109)。复读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `9335d20ebf8465ff04ffa1dbaa406a309a4bab05`。

[25 插件 Windows 复测](https://github.com/zemeng5208/winstrata/actions/runs/49200224256)采用 072 与修订版 Pulse 同机交替对照，非 075 历史查询基准。新版空闲时每分钟 Pulse 逻辑读取为 0 MB，逻辑写入为 1.273 MB。四轮主动停用后重开核验 27,657 个点，均匹配。[交接记录](HANDOVER_075.md)列出整组开销及虚拟机写入上升情况。

先以 `a27106c` 提交[交接文档](HANDOVER_075.md)，再以 `65929cc` 提交产品代码。[U03](OPEN_ITEMS.md#pr-067) · REQ-08/11/14/18 · E2E-08/10/15。已读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `8c08301ca230e5a842c88aac44078f6b1c10e62e`。保留 [Hybrid](../architecture/CORE-STORAGE.md#plugin-metric-writer) 日志、校验、加密、时间范围与排序约定。回退时同时恢复查询、候选索引及对应测试。无需迁移，没有新增界面操作。仍需扫描索引，单次上限不变。

Linux x86_64 通过 Core 库 104 项、真实共享索引范围和保险库集成测试、合并规则 9 项。重开前后均用独立全排序比对跨来源同时间同序号的顺序。首个对象有效、后续载荷无效时，原索引不被部分替换。[独立历史探针](https://github.com/zemeng5208/winstrata/tree/bench/u03-history-probe) 使用倒序时间的 10,043 个事件、20 次追加和 15 次每次 64 条的查询，逐个核对返回时间。索引复制 40 → 20 次，临时保留位置峰值 10,043 → 64。初版堆与分区筛选在倒序输入时代价较高，最终从较早的一侧开始，仍检查全部记录。调试版各测一轮，追加耗时 100.241 → 55.224 毫秒，查询耗时 71.876 → 76.770 毫秒。临时内存减少，这轮查询稍慢，不能推算发行版延迟。[写入探针](https://github.com/zemeng5208/winstrata/tree/bench/u03-writer-probe) 同样保留在独立分支。

主线首轮 Linux 检查遇到[短批次断言失败](modules/core.md#err-110)和[受保护启动超时](modules/core.md#err-111)，[原提交复测](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/attempts/2)通过。075 依据已提交的指标数核对短批次恢复，并保留原有超时门槛。

本地 Pulse 九项单元测试通过，三项集成测试连续四轮并发运行通过。额外在主线隔离副本中给每次采样增加 180 毫秒等待，复现原断言失败。仅替换测试后同条件三项通过。全库 `cargo fmt --all --check` 仍在 84 个文件报告差异，归一化路径和行号后与 074 主线完全相同。

<a id="pr-074"></a>

## 2026-12-14 · 计划 074 · 保护 Pulse 历史与桌面退出收尾

[#79](https://github.com/zemeng5208/winstrata/pull/79) 合并为 `df8fbf55bbdff34037a9cbd8f7604922086c1e7c`。复核父提交、文件树、前序错误、待办与[主线检查](https://github.com/zemeng5208/winstrata/actions/runs/49200710343)。

[U03](OPEN_ITEMS.md#pr-067) · REQ-08/11/14/19.17 · E2E-08/10/15/19。已读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `097d2f64a30d8b428af3f3c67b62904170246af3` 与 `65afeb9a82dd9a586860d44f4e8f380a7a5b811e`。[Pulse](../architecture/PULSE.md) 遇到保险库拒绝后不再打开或更新兼容历史，也不在错误时静默转存。[ERR-105](modules/core.md#err-105) 记录风险。旧文件原样保留。需要回退时保留保护检查，或在受保护工作区停止 Pulse。本次不迁移数据，暂不提供加密归档。[ERR-107](modules/desktop.md#err-107) 修正桌面释放宿主时未请求 Pulse 正常退出的问题。超时或强制退出仍可能丢失尾批。

Linux x86_64 通过 `cargo dev build`、Core 库 102 项、Pulse 单元 9 项和真实集成 3 项、官方界面 22 项和桌面启停 8 项。覆盖加密和普通工作区、两次启动无明文、历史追加受阻后继续采集并报告缺口、恢复不重复提交，以及通过真实桥接立即暂停、恢复和停止。合并策略 9 项通过。根据锁定的上游来源重新构建界面，不引入新样式体系、依赖或运行时。

AG-64 · 性能、自检与预算 → Pulse → 刷新。直接复用[当前页面](GUI_SOURCES.md)的标签、提示和设置链接显示保存状态。Linux 实际桌面与 Chromium 复核普通和受保护两种工作区。[Windows Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) 验证受保护页面、8 项读数、切换设置、重新打开、停止、释放标记和无新增私有历史。对照原性能页标题与提示布局，中英文和三套主题在 1340、1024、920、780、640 像素宽下均无横向溢出。[Windows 全 25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/49200224256) 另测后台，不含 GUI。Windows 客户端验证、长测和历史分页仍待完成。

<a id="pr-073"></a>

## 2026-12-14 · 计划 073 · Pulse 复用指标写入会话

[#78](https://github.com/zemeng5208/winstrata/pull/78) 合并为 `ba596b0f8b5ac6cfe8f32bfd1ca9511cb3a75f78`。复核父提交、文件树、链接、待办和[主线检查](https://github.com/zemeng5208/winstrata/actions/runs/49198213891)。已读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `40e042ea2e743472a56bcfd9c4b2ce6a5fc8ceda`。[U03](OPEN_ITEMS.md#pr-067)，REQ-08/11/14，E2E-08/10/15。[Pulse](../architecture/PULSE.md) 复用[只追加指标的写入端](../architecture/CORE-STORAGE.md#plugin-metric-writer)，暂停和退出即释放。桌面性能页、实时计数时机、保险库限制与 Disk 单次提交接口不变。同时回退写入端和调用即可恢复逐批打开，无须迁移。

本地 Linux 调试构建临时加计数器。单写入者从空日志开始，每批 12 个序列，每序列 8 点，共 120 批。两版重开后均逐点核对 11,520 个值。写入时 Hybrid 打开 120 → 1 次，重放日志帧 7,140 → 0，取锁 240 → 120 次，计时含初始化，取锁共 10,719 → 2,123 微秒。每次追加仍有两处索引复制，新路径无需复制历史查询表。单轮用时 956 → 116 毫秒，进程读取字符计数 5,976,177 → 112。含测量开销，不能据此推算整机性能或介质读写。其他写入者改变日志后仍会恢复。

Linux 通过 Core 库 102 项、Pulse 单元 9 项、真实采集暂停、禁用和重开测试以及 9 项合并策略检查。覆盖跨分段、外部混合写入、旧接口、出现保险库、状态目录失效、非指标操作与 Linux 指标目录替换。[Windows 对照](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) 使用独立测试分支，检查退出和重开后的值。U03 客户端、私有历史保护、分页和长测仍待验证。

[ERR-104](modules/desktop.md#err-104) · 初版候选在 Windows 上两次遇到共享冲突。复读 AG-65 修订 `097d2f64a30d8b428af3f3c67b62904170246af3`。修订版只缓存目录身份，不保留打开的句柄。重跑同一调试探针，打开 1 次，重放 0 帧，索引复制 240 次，取锁 120 次共 2,273 微秒，用时 139 毫秒，进程读取字符计数 111，逐点核对一致。此前 Windows 对照仅针对初版。

[Windows 同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49198389990) 在 25 个插件同时运行时对比 072 和初版 `e5c9069`。空闲 Pulse 每分钟平均逻辑读 988,597 → 0 字节，逻辑写 1,290,210 → 1,289,395 字节，CPU 0.01654 → 0.01419 核，RSS 12.039 → 11.691 MB。四次主动禁用均保存了尾批并核对所有提交点。未开 GUI。这组数据早于句柄与[暂停](modules/core.md#err-106)修复。已读 AG-65 修订 `65afeb9a82dd9a586860d44f4e8f380a7a5b811e`。

<a id="pr-072"></a>

## 2026-12-14 · 计划 072 · Pulse 有界批量写入

[#77](https://github.com/zemeng5208/winstrata/pull/77) 合入 `994a6fc75af30d20510c9ef5416a36fe9576f8b7`。已核对文件树、双亲和文档。[主线 CI](https://github.com/zemeng5208/winstrata/actions/runs/49197279971)。主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `d4da1b5a8f249ea48a565bd517fbb6e565dc1d62`。[U03](OPEN_ITEMS.md#pr-067)，REQ-08/11/14，E2E-08/10/15。复查实时读取、文件使用方、轮转、既有保险库规则、错误和待办。[Pulse](../architecture/PULSE.md) 保留 200 毫秒采样、内存实时读数、原文件格式和现有 Hybrid 事务，调整写入时机。回退时一同还原写入逻辑及测试。两个版本均能读出所有已提交的点。强制退出可能丢失未提交的样本。

[U02 同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49161617692/job/151231608057) 按旧、新、新、旧顺序只更换进程、启动项和服务三个程序。每秒确认 25 个插件均在运行，三项采样计数均增长。每个版本预热后各测两轮空闲 60 秒。平均占用逻辑核 0.434375 → 0.357162，常驻内存合计 364.279 → 353.257 MB，逻辑写入 97.797 → 3.432 MB（下降 96.49%），逻辑读取 194.162 → 195.647 MB。虚拟机全盘写入 63.303 → 31.468 MB。平均观察到进程树替换 168 → 2 次，启动清单 281 → 0 次，新版空闲时未观察到服务摘要替换。轻载和重载各测一轮，逻辑写入分别为 107.062 → 3.259 和 103.101 → 4.657 MB。新版重载时虚拟机全盘写入达 1,118.393 MB，含其他活动。不能借此推算硬盘磨损。

[Windows Server 2022 Release 独立复测](https://github.com/zemeng5208/winstrata/actions/runs/49162616596) 使用 `06391df`，含 Pulse `8ffc9b3`。25 个插件均报告运行。空闲、轻载、重载各 60 秒，进程逻辑写入总量分别为 2.471、7.152、2.394 MB，Pulse 为 1.277、1.248、1.288 MB。观察到最新快照替换 36、35、36 次。空闲平均 0.38490 个逻辑核，常驻内存合计 360.85 MB。另用一台虚拟机，未测界面与退出，不能与同机对照直接比较。

Linux 通过 9 个单元测试和 1 个真实采集器集成测试。覆盖首样本起算期限、相同与乱序时间戳、单次提交、禁用时不足一批的尾部、暂停、逐帧峰值及重新打开后的全部测量点。桌面性能页仍从内存读取实时摘要。完整客户端验证、既有私有 JSON 历史策略和 U03 后续工作保持开放。

<a id="pr-071"></a>

## 2026-12-13 · 计划 071 · 服务和驱动摘要

[#76](https://github.com/zemeng5208/winstrata/pull/76) 合入 `4d6f8c70f7ac9cc7c04b0501c6dfb96c5c73f698`。核对双亲、内容及引用。[主线 CI](https://github.com/zemeng5208/winstrata/actions/runs/49162429852)。主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `fdca0470462163665be30e8fc907e6cc29f185c3` 和 `d4c9b896831beebec5ee8ec3b9fd7619f6b1030e` 中的 070 更新。[U02](OPEN_ITEMS.md#pr-067)，REQ-05–07、13，E2E-02/03/14。复查跟踪器、服务与驱动事件、摘要读取、释放流程、待办及错误登记。[服务](../architecture/SERVICES.md) 先追加变更事件再判断摘要是否需要保存。实时计数沿用现有调用。无新用户操作、权限、依赖或格式。回退时一同还原会话写入逻辑及相应测试。

修正 [ERR-103](modules/strata-services.md#err-103) 后，Linux 通过 13 项库测试、1 项摘要测试、1 项真实集成测试及 9 项门禁测试。300 次相同快照未更新文件，错误标志变化触发更新，文件删除后可重建。模块数据缺失时记录缺口，与成功读取空列表明确区分。未安装或变更任何服务和驱动。[Windows 同机对照](https://github.com/zemeng5208/winstrata/actions/runs/49161617692) 仅更换 3 个采集器程序并核对采样持续推进。验收性能对比前记录实测结果。客户端与长周期仍待验。

<a id="pr-070"></a>

## 2026-12-13 · 计划 070 · 启动清单

[#75](https://github.com/zemeng5208/winstrata/pull/75) 合入 `29519e301467b05e658c51d952490a9eacea3688`。核对双亲、候选树和文档。[合并后 CI](https://github.com/zemeng5208/winstrata/actions/runs/49161947561)。主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `fdca0470462163665be30e8fc907e6cc29f185c3`。[U02](OPEN_ITEMS.md#pr-067)，REQ-05–07、13，E2E-02/03/14。核对已有采集器、跟踪器、清单、摘要、实时调用、错误及场景。[启动项](../architecture/STARTUP.md) 保留 200 毫秒间隔和文件格式，不新增用户操作。回退时一起还原插件写入逻辑及测试，保留有效版本 1 历史。

Linux 通过 6 项库测试、1 项真实会话高版本清单测试、2 项集成测试和 9 项门禁测试。因沙箱内用户目录只读，临时启动项测试最初无法写入，在云机上重试两项集成均通过，含停用期间的变化。覆盖 300 次重排采样、恢复历史、部分元数据变化、拒绝读取、替换失败后重试、清单缺失与实际删除。高版本文件保持原样并报告缺口。

[Release 复测](https://github.com/zemeng5208/winstrata/actions/runs/49161183243) 使用[同一套测试](#pr-068)，分支 `ac68183` 中进程与启动项版本为 `39f851a`。25 个插件每秒均报告运行。空闲、轻载和重载各窗口逻辑写入分别为 3.44、7.89、4.13 MB。启动项各写入 6 字节，预热后均未观察到清单或摘要替换。空闲平均 0.40182 个逻辑核，常驻内存合计 360.27 MB，虚拟机全盘写入 43.54 MB。启动项仍有 156.25 MB 逻辑读取。不同虚拟机，未覆盖界面、退出或 NAND，U02 保持开放。

<a id="pr-069"></a>

## 2026-12-13 · 计划 069 · 进程树按需保存

[#74](https://github.com/zemeng5208/winstrata/pull/74) 合入 `aabb3da64d53ac0979ca6f384c088e54ef9e2af3`。核对双亲、文件树、文档与[主线 CI](https://github.com/zemeng5208/winstrata/actions/runs/49160693252)。主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `b9d3a0c09c8c3657729142a31cdf3af2756c2be3`。[U02](OPEN_ITEMS.md#pr-067)，REQ-05–07、13，E2E-02/03/14。已检查跟踪器、[私有文件](../architecture/PROCESS.md)、调用方、配置、界面、错误和待办。桌面“实时进程与活动”独立读取。无新开关或界面。回退时一起还原会话写入逻辑及测试，文件格式兼容。

Linux 通过 2 项进程插件、5 项核心跟踪器及 9 项门禁测试。验证 150 次相同采样和重开会话不重写树、时间边界、即时事件、线程变化、PID 重用、文件缺失与无效目标、真实父子进程、暂停、恢复与释放。通过实际插件接口验证实时计数，暂停和停止时仍验证文件计数。

[Windows Server 2022 Release](https://github.com/zemeng5208/winstrata/actions/runs/49160565244) 使用测试分支 `c4d4739` 中的产品代码 `fef7b4a`，之后插件仅变动测试和排版。25 个插件每秒均报告运行。空闲、轻载、重载各 60 秒，全程序逻辑写入分别为 18.53、18.35、19.53 MB，进程插件分别为 1.07、0.96、2.61 MB。观测到树替换 2、2、5 次，[改前](#pr-068)分别为 102、128、102 次。空闲平均逻辑核数从 0.39453 增到 0.51693，常驻内存合计从 362.49 变为 360.87 MB，虚拟机全盘写入 41.02 MB。不同虚拟机短测，未覆盖界面、退出和 NAND，不能据此认定 CPU 改善或推算 SSD 寿命。同机对照和真实客户端仍待验。

<a id="pr-068"></a>

## 2026-12-13 · 计划 068 · 桌面实时自身监控

[067](#pr-067) 经 [#73](https://github.com/zemeng5208/winstrata/pull/73) 合入 `1c80a733d92ba6ae2aa70cd6ed79be503c725509`。合并树与已核准候选一致。复查主线与既有登记。主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `05261b904f6d18eced5f25da8556c7766244fd27`。所有者按 AG-24 授权持续实施并委托审批、合并 PR。未永久修改权限或绕过保护。

[U01](OPEN_ITEMS.md#pr-067) · REQ-08、13、19.17、27 · E2E-08、15。[设置 → 自身监控](../architecture/FRONTEND.md) 复用桥接与进程树，按 PID 和启动时间仅保留上次计数，沿用 512 个进程上限。不增加日志、后台线程或任意 PID 参数。回退时一同撤回路由、桥接读取和遍历回调，无需迁移数据。

[Windows Server 2022 Release 基线](https://github.com/zemeng5208/winstrata/actions/runs/49158843235) 使用 `0670930`，产品基于 067。25 个插件每秒检查均启用且正在运行，22 个独立进程，3 个计入核心，不含界面。每组预热 5 秒再测 60 秒。空闲、每秒写 2 次和 100 次 4096 字节时，平均逻辑核数、常驻内存合计 MB、进程逻辑写入 MB 分别为 0.39453 / 362.49 / 62.97、0.42604 / 369.73 / 74.27、0.45260 / 371.93 / 62.81。虚拟机全盘写入分别为 48.25、42.62、65.80 MB。每 50 毫秒读取文件元数据，空闲观测到进程树替换 102 次合计 44.57 MB，启动清单替换 280 次合计 15.86 MB。文件长度采样可能漏掉变更，无法反映 SSD 介质写入，也不能证明所有按需操作都执行了。

Linux 开发环境通过桌面测试、6 项界面测试、9 项门禁测试、界面和工作区构建。当地内核不支持 Landlock，沙箱内外运行 `cargo dev verify` 均停在语言运行时隔离测试，保留 Linux CI 检查。Chromium 连接真实桌面桥接，在 640、780、920、1024 和 1340 宽度验证中英文及三套主题，核对复用设置与遥测页排版、暂停、模拟读取失败、重试、排序、恢复、切走和重新打开。[Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49159989730) 在 1044 × 788 下运行相同产品代码，[ERR-102](ERRORS.md#err-102) 修正后验证双样本、暂停、手动刷新、恢复、排序和重新进入。Windows 10/11、独立服务与长周期仍由 U01 跟踪。

<a id="pr-067"></a>

## 2026-12-13 · 计划 067 · 增量升级方案

[PR #72](https://github.com/zemeng5208/winstrata/pull/72) 通过 [Linux 与 Windows 检查](https://github.com/zemeng5208/winstrata/actions/runs/49156239257)和所有者评论门禁后，合并为 `18bbc7acf05b2d6180fed62d6990311c2076e662`。重新拉取的 main 与已审核的 `95ae327` 文件树一致。已复核合并的两个父提交、42 处新增本地引用和计划顺序。计划 067 基于此次合并。

[设计与验证方案](../roadmap/UPGRADE.md) · [待办工作](OPEN_ITEMS.md#pr-067)。[计划 067](../roadmap/PLAN.md#pr-067) 在 [066](#pr-066) 后提交。产品基线为 `b5ddbde5e37cf2fa2f312e6ddd7dc69d04251d46`。已主动阅读 [AG-65 平台规范](../standards/PLATFORM_ISOLATION.md) 修订 `05261b904f6d18eced5f25da8556c7766244fd27`。核对工作区差异、现有读写路径、未验收事项、错误及前序计划 064–066。方案执行更新后的 GUI 规范，保留已有验收状态。

用 `git show` 核对测试入口，用 Python 复算含逐秒合计在内的 8,280 行既有 Windows [基线采样](../roadmap/UPGRADE.md#baseline)。空闲 60 秒总逻辑写入 90.115625 MB，Process 与 Startup 合计 87.784429 MB。未推算设备磨损。此次仅涉及双语方案、索引和追踪记录。未重跑基线性能测试，未更改产品、批准依赖或调整实施顺序。拟先在相同输入下执行 U01。

文档在 Linux 工作区执行 `git diff --check` 通过。用 Python 核对新增本地链接和锚点、25 个官方插件身份以及双语章节与工作包编号。Pandoc 在两个语言版本中均解析出 10 张表格。`node --test .github/scripts/merge-policy.test.mjs` 通过 9/9。产品与 GUI 仍待实测验收。

<a id="pr-066"></a>

## 066 · 官方功能交付规范

[计划 066](../roadmap/PLAN.md#pr-066) 在 065 的基础上细化 [AG-64](../AGENTS.md#ui-completion)。原规则已要求复用指定组件，现补充每项功能从正常导航到实际结果的验证、失败恢复和排版对照。现有 [E2E-11](OPEN_ITEMS.md#e2e-11) 仍需完整实测。改动只覆盖双语规范、索引、需求与验收依据、工作流和 PR 模板。Linux 工作区核对链接、计划顺序和合并策略测试。平台规范阅读版本为 `05261b904f6d18eced5f25da8556c7766244fd27`。不改变产品实现、授权或现有验收状态。

<a id="baseline"></a>

## 仓库基线

2026-11-27，所有者创建公开仓库 [zemeng5208/winstrata](https://github.com/zemeng5208/winstrata)。Git 和 GitHub API 已核验默认分支 `main`、提交 `fafe461abadfdee477ffef14f8bae549bddd5872`、初始 README 和 Apache-2.0 许可证。

所有者保存了 [Protect main](https://github.com/zemeng5208/winstrata/rules/28217627)。GitHub 分支及生效规则接口确认已激活保护，要求经 PR、解决审查对话，阻止强推和删除分支。纯文档基线阶段尚无强制状态检查。个人维护阶段由所有者审核并合并。PR 002 验证并增设适用的 CI 和顺序检查。

## 进度

2026-12-12 更新。所有者已将 [#47](https://github.com/zemeng5208/winstrata/pull/47) 合入主分支。[#50](https://github.com/zemeng5208/winstrata/pull/50) 负责更新下表 033 的草稿记录。034 至 050 的计划中，[034](#pr-034) 已进入草稿，须等 061 先合并。

| 工作 | 状态 | 证据与下一步 |
|---|---|---|
| PR 000 | 已验收 | 所有者合并 [GitHub PR #1](https://github.com/zemeng5208/winstrata/pull/1)，提交为 `c3e8abf07895edbdd1f84792dbab5c48b00c25e8`。核验 main 与送审文件树一致，分支保护生效。 |
| PR 001 | 已验收 | 所有者合并 [GitHub PR #2](https://github.com/zemeng5208/winstrata/pull/2)，提交为 `e0a3bbf2ec8c6b3f322d3f0379e47618fd129c3c`。合并后的文件树与送审分支一致，Linux 的环境检查、构建和验证通过。 |
| PR 002 | 已验收 | 已核验生效规则及 PR 004 的结果。两项 GitHub Actions 检查和分支保持最新均已强制，见 ERR-004。 |
| PR 003 | 已合并，验收仍有待项 | 所有者将 [GitHub PR #4](https://github.com/zemeng5208/winstrata/pull/4) 合并为 `f8809cc68c97ea841ca02ebe5e8c7a17a6287994`。合并树与送审树一致，Linux 工作区回归和两个 x64 链接探针复验通过。打包、签名及实际驱动加载仍待验证。 |
| PR 004 | 平台可行性验证已验收 | 所有者将 [GitHub PR #5](https://github.com/zemeng5208/winstrata/pull/5) 合并为 `36c12ddf45b6f2eb3b0f3ec401e0942f3fce14ee`。文件树与送审提交一致，合并后 Linux、Windows 及策略检查均通过。 |
| PR 005 | 已验收 | 所有者已合并[公共协议 PR #6](https://github.com/zemeng5208/winstrata/pull/6)。主分支提交 `14a8ec6` 与送审提交 `e446453` 的文件树相同。 |
| PR 006 | 已验收 | 所有者将 [GitHub PR #7](https://github.com/zemeng5208/winstrata/pull/7) 合并为 `6e601ed6dc8bec5769b3f28cc6790be57a58b78d`。合并树 `9cd3c33c49919c7e82f73824f9e5581148d5ff62` 与送审树一致。主分支 CI 和合并策略通过。Windows 10/11 客户端和 ReFS 仍未验证。计划 013 后来在 Linux 和 Windows Server 2022 送审头上执行了加密迁移。那次执行不关闭客户端和 ReFS 缺口。 |
| PR 007 | 已验收 | 所有者将 [GitHub PR #9](https://github.com/zemeng5208/winstrata/pull/9) 合并为 `3e0097a44f54d552662b39ab3621002ebce59505`。父提交为 `6e601ed6dc8bec5769b3f28cc6790be57a58b78d` 与 `a95bb7005d014cc4872b56c78fc869a3e0705540`。文件树为 `faf3878360e09dd679e0f2ebe9aacb019ae37d72`。 |
| PR 008 | 已合并，验收仍有待项 | 所有者于 2026-11-27T13:03:10Z 将 [GitHub PR #12](https://github.com/zemeng5208/winstrata/pull/12) 合并为 `9f70e62a01bbedcdcbb09af956945eef2e23dcd5`。父提交为 `3e0097a44f54d552662b39ab3621002ebce59505` 与 `8eff3a84901eb430728b8d6d744a40d3d7e66155`。文件树为 `e745b6af56936bfc0971218cb9c692542122d940`。送审提交 `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795` 已通过 Linux、Windows 和合并策略。该合并提交上的主分支 Linux、Windows 和 Workspace 检查成功，合并策略工作流也成功。没有进行已签名驱动的加载或卸载。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46003769444) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46003769631) |
| PR 009 | 已合并，验收仍有待项 | 所有者于 2026-11-27T14:01:49Z 将 [GitHub PR #15](https://github.com/zemeng5208/winstrata/pull/15) 合并为 `8fe3014846605a726249f64d58eaca9362eaacd4`。父提交为 `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` 与送审头 `e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0`。已记录的 Windows 证据属于提交 `565599ed4f6125fdfa737d4e83087027211879c2`。该合并提交上的主分支 Linux、Windows 和 Workspace 检查成功，合并策略工作流也成功。没有运行 Windows 10/11、已签名驱动、故意缓冲区溢出和 E2E-02。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46012223713) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46012223697) |
| PR 010 | 已合并，验收仍有待项 | 所有者于 2026-11-27T14:16:11Z 将 [GitHub PR #13](https://github.com/zemeng5208/winstrata/pull/13) 合并为 `145617f466fbb446085ec237a0593da50422e5d7`。父提交为 `8fe3014846605a726249f64d58eaca9362eaacd4` 与送审头 `788440e421a78a95424a8d828cc914111cd985b4`。已记录的检查属于 `84e8d7b09360d118ce4e3b798a765540c7668eee`。该合并提交上的主分支 Linux、Windows 和 Workspace 检查成功，合并策略工作流也成功。计划 011 写记录时，`145617f466fbb446085ec237a0593da50422e5d7` 的提交状态接口没有返回上下文，因此不为该提交声称发布说明。没有运行已签名 `strata-proc` 加载、ETW、命令行、服务停止记录、Windows 10/11、E2E-02 和 E2E-03。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46014395187) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46014395234) |
| PR 011 | 已合并，验收仍有待项 | 所有者将 [GitHub PR #14](https://github.com/zemeng5208/winstrata/pull/14) 合并为 `8c3ff461885360ed3450760ecd616615d6d3e77a`。父提交为 `145617f466fbb446085ec237a0593da50422e5d7` 与送审头 `88ced75049be795e05b7b2d9da815428921164d3`。主分支 Linux、Windows 和 Workspace 检查分别于 Asia/Shanghai 22:55:43、22:56:18 和 22:56:24 成功，合并策略工作流也成功。没有运行已签名 `strata-net.sys` 加载、拓扑、发现、PCAPNG 导出、未标记元数据留存和 E2E-04。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46020232461) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46020232474) |
| PR 012 | 已接受 | 所有者于 2026-11-27T23:11:33+0800 将 [GitHub PR #10](https://github.com/zemeng5208/winstrata/pull/10) 合并为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af`。父提交为 `8c3ff461885360ed3450760ecd616615d6d3e77a` 与 `457e3fb6da9dd1bbc88ad32c4bd38a650f63e0d2`。文件树为 `f2178864f4417a496f70da8111ccc15d3e868e95`。 |
| PR 013 | 已合并，验收仍有待项 | 所有者于 2026-11-27T15:48:53Z 将 [GitHub PR #16](https://github.com/zemeng5208/winstrata/pull/16) 合并为 `a2471d5fc13f0a307ee39d2629c454aea4537809`。父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与 `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`。文件树 `68a5db4598a9659a437368289d368ce60dd5b7d2` 与第二父提交相同。主分支 Linux 通过。主分支 Windows 的 `real_process_tree_pid_lifecycle_and_dedup` 失败，Workspace 因 Windows 失败而失败。见 [ERR-005](modules/core.md#err-005)。密钥轮换不是崩溃安全的。没有运行 Windows 10/11、ReFS、第二台设备、第二个账户、界面锁定和 E2E-10。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46028223956) |
| PR 052 | 已合并，验收仍有待项 | 所有者将 [GitHub PR #17](https://github.com/zemeng5208/winstrata/pull/17) 合并为 `004974215e239f96160b47d3eef40a84c316e802`。父提交为 `a2471d5fc13f0a307ee39d2629c454aea4537809` 与 `a6a22c200eca6d67f5cffff6f370d0537567850e`。进程树测试仍然要求一次真实退出，并等到完整采样能够报告这次退出。该合并提交的 Windows 工作区检查通过。计划 051 不实现这项修复。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46036724064) |
| PR 051 | 已合并，验收仍有待项 | 所有者于 2026-11-27T17:19:35Z 将 [GitHub PR #18](https://github.com/zemeng5208/winstrata/pull/18) 合并为 `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637`。被合并的头是 `b855c188c85bb9916bc388232f1469e9b849fcad`。只包含标准和记录。UI Moments 已指定且未验证。这一行不是对 UI Moments 的验收。这份记录不为该合并提交附加 CI 地址。 |
| PR 014 | 已合并，验收仍有待项 | 所有者将 GitHub PR #20 合并为 `0accacbaa2dac43db3845cc8c08f23b4e831c413`。父提交是 `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637` 和 `6744e0e0fbdc222fbea19851db5f5e2ed5e8cf25`。这份规范记录不附加 CI 地址，也不关闭 E2E-06。较早的审查头 `8778b09a853b18816517186e94aeb33e7b272869` 通过了 Linux 和已发布的 `winstrata/merge-policy` 状态，随后 Windows 插件生命周期测试因共享冲突失败。合并后的树保留已经固定的插件目录。 |
| PR 053 | 已合并 | 所有者将 [GitHub PR #24](https://github.com/zemeng5208/winstrata/pull/24) 合并为 `90601459c3662a586cc335c234315d54b20422be`。仅规范。它紧接在 014 之后，直接前置是 014。015 和 016 的直接依赖格未改。 |
| PR 015 | 已合并，验收仍有待项 | 所有者于 2026-11-27T18:50:26Z 将 [GitHub PR #22](https://github.com/zemeng5208/winstrata/pull/22) 合并为 `58b7d4fb13f5084222bb985c5c4a81a8b82692de`。父提交是 `90601459c3662a586cc335c234315d54b20422be` 和 `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`。审查头 `13483c1eb7750795bf042a1d12e00cdb51f34d8c` 通过了 Linux、Windows、Workspace 和已发布的 `winstrata/merge-policy` 状态。E2E-06、E2E-07 和 E2E-12 仍开放。 |
| PR 016 | 已合并，验收仍有待项 | 所有者将 [GitHub PR #25](https://github.com/zemeng5208/winstrata/pull/25) 合并为 `ad10523d81870d106eeef553a426beeb250e94ff`。父提交是 `58b7d4fb13f5084222bb985c5c4a81a8b82692de` 和 `e028aa0af006a777a8080afbe8cf15e88ebb37ad`。已关闭的 PR #21 和 `pr/016-desktop-gui` 不是那个分支。E2E-11、E2E-17、E2E-18 和 E2E-19 没有关闭。 |
| PR 017 | 已合并，验收仍有待项 | 所有者将 [GitHub PR #28](https://github.com/zemeng5208/winstrata/pull/28) 合并为 `88249119943516437819d93eb7f7bcd50c3b45b8`。父提交是 `ad10523d81870d106eeef553a426beeb250e94ff` 和 `cf7e7067ebcb248de3b1191852c84ace1236a36d`。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-01 和 E2E-11 没有关闭。 |
| PR 018 | 已合并，验收仍有待项 | 所有者于 2026-11-27T20:02:11Z 将 [GitHub PR #26](https://github.com/zemeng5208/winstrata/pull/26) 合并为 `857115ebbdc364358e6487609b59c56be80b2e3c`。父提交是 `88249119943516437819d93eb7f7bcd50c3b45b8` 和 `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`。文件树 `e3504f162f67459ddfed19ffa0e17ed71186f551`。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-02 和 E2E-03 没有关闭。 |
| PR 019 | 已合并，验收仍有待项 | 所有者于 2026-11-27T20:14:12Z 将 [GitHub PR #27](https://github.com/zemeng5208/winstrata/pull/27) 合并为 `2b4912a715a957b48e5451514a3a6d8393203545`。父提交是 `857115ebbdc364358e6487609b59c56be80b2e3c` 和 `6b07f3f1240622a38f39f11f79abe60a9855a005`。文件树 `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`。这份记录不为该合并提交附加 CI 地址。E2E-02 未完成。 |
| PR 020 | 已合并，验收仍有待项 | 所有者于 2026-11-27T20:44:17Z 将 [GitHub PR #31](https://github.com/zemeng5208/winstrata/pull/31) 合并为 `ac37d400c338fe4364260db76a43eeea6226f792`。父提交是 `2b4912a715a957b48e5451514a3a6d8393203545` 和 `579f85d63b338e4502f95abdbd122c3a815e2902`。文件树 `eaf2cb961158b3cf0c76fc7c7685f8339e8817b8`。随后 [OI-039](OPEN_ITEMS.md#oi-039) 已在 Windows Server 2022 上关闭（`main` 作业 `141358973597` / PR #43 作业 `141382471227`）；Windows 10/11 客户端仍属 [OI-001](OPEN_ITEMS.md#oi-001)，E2E-02 未完成。 |
| PR 021 | 已合并，验收仍有待项 | 所有者于 2026-11-27T20:59:05Z 将 [GitHub PR #29](https://github.com/zemeng5208/winstrata/pull/29) 合并为 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`。父提交是 `ac37d400c338fe4364260db76a43eeea6226f792` 和 `8a1a2483dfa148645469eceeee055d2a01e2a878`。文件树 `9b7b5a0d6288a36052ad294b8e92507b1606ebe1`。这份记录不为该合并提交附加 CI 地址。OI-016 和 OI-018 保持关闭。[ERR-019](ERRORS.md#err-019) 是计划 021 的 `OVERLAPPED` 缺陷，由换基头 `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386` 的 Windows 复测解决，不是由 `dc9d9e3` 解决。E2E-02 未完成。 |
| PR 022 | 已合并，验收仍有待项 | 所有者于 2026-11-27T21:20:12Z 将 [GitHub PR #30](https://github.com/zemeng5208/winstrata/pull/30) 合并为 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`。父提交是 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 和 `4b2d8bde503dbc1080def8bb74cad0de23dce8cb`。文件树 `c5325e78a4c88bad49bb0fa62730ab5568d5af99`。[ERR-020](modules/strata-services.md#err-020) 保持已解决；[ERR-021](modules/strata-services.md#err-021) 现已由 Windows Server 2022（`main` 作业 `141358973597` / PR #43 作业 `141382471227`）实测解决并关闭 [OI-043](OPEN_ITEMS.md#oi-043)。Windows 10/11 客户端仍属 [OI-001](OPEN_ITEMS.md#oi-001)，E2E-03 和 E2E-14 保持开放。 |
| PR 023 | 已合并，验收仍有待项 | 所有者于 2026-11-28T06:06:17+0800 将 [GitHub PR #35](https://github.com/zemeng5208/winstrata/pull/35) 合并为 `99ee221c74f22da63268462d8373c70b2047145f`。父提交是 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` 和 `791258b5374e84c20e420c12c4a3ac972e93ac4a`。[OI-049](OPEN_ITEMS.md#oi-049) 记录了 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` 上的 Windows Server 2022 探测。Windows 10 和 Windows 11 仍属于 [OI-001](OPEN_ITEMS.md#oi-001)。E2E-03 和 E2E-14 保持开放。 |
| PR 024 | 已合并，验收仍有待项 | 所有者于 2026-11-28T06:18:07+0800 将 [GitHub PR #33](https://github.com/zemeng5208/winstrata/pull/33) 合并为 `d34d8cadb052270a2db9c3b299847f5e6d591d9b`。父提交是 `99ee221c74f22da63268462d8373c70b2047145f` 和 `7c84ef909ae811aedcf78bb75cf8a426d4e3bfc7`。这份记录不为该合并提交附加 CI 地址。[OI-046](OPEN_ITEMS.md#oi-046) 保持开放。[ERR-023](modules/core.md#err-023) 保持已解决。这次换基不复测它们。E2E-08 保持开放。 |
| PR 025 | 已合并，验收仍有待项 | 所有者于 2026-11-28T06:26:27+08:00 将 [GitHub PR #32](https://github.com/zemeng5208/winstrata/pull/32) 合并为 `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07`。父提交是 `d34d8cadb052270a2db9c3b299847f5e6d591d9b` 和 `21aed39dcbf4f59dc91929485d4a9b0591e9ec87`。文件树 `15515fe599215c000649b8cf193c63fff4c7b832`。作者 zemeng5208。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-08 和 E2E-15 保持开放。 |
| PR 026 | 已合并 | 所有者于 `2026-11-28T06:57:17+08:00` 将 [GitHub PR #36](https://github.com/zemeng5208/winstrata/pull/36) 合并为 `5ec88a15db88c3f323445123d60733b89103cddc`（`plugins/strata-budget`）。[OI-050](OPEN_ITEMS.md#oi-050) 已在 `windows-2022` 与 Windows 11 本机关闭；存储清理节流与 GUI 刷新限额仍属 [OI-051](OPEN_ITEMS.md#oi-051)；E2E-08 与 E2E-15 保持开放。 |
| PR 027 | 已合并 | 所有者于 `2026-11-28T07:06:59+08:00` 将 [GitHub PR #34](https://github.com/zemeng5208/winstrata/pull/34) 合并为 `4ed6298d4e6eb927d564472ff3122d4f12bd8f05`（`plugins/strata-script`）。[OI-044](OPEN_ITEMS.md#oi-044)、[OI-045](OPEN_ITEMS.md#oi-045)、E2E-07 与 E2E-12 保持开放。 |
| PR 028 | 已合并 | 所有者于 `2026-11-28T07:36:26+08:00` 将 [GitHub PR #37](https://github.com/zemeng5208/winstrata/pull/37) 合并为 `f63fcb887898b1c8d409c1ab442b7f99439b900f`（`plugins/strata-filter`）。[OI-052](OPEN_ITEMS.md#oi-052) 已在 Server 2022 关闭；[OI-053](OPEN_ITEMS.md#oi-053) 保持部分实测；E2E-04/05/07/08 保持开放。 |
| PR 029 | 已合并 | 所有者于 `2026-11-28T07:57:44+08:00` 将 [GitHub PR #38](https://github.com/zemeng5208/winstrata/pull/38) 合并为 `cce7f6d1ed6b58cfd6ab12fb28e778a2782a2f6b`（`plugins/strata-tag`）。[OI-054](OPEN_ITEMS.md#oi-054) 在 Windows 11 空闲页面关闭，[OI-055](OPEN_ITEMS.md#oi-055) 与 [ERR-024](modules/strata-script.md#err-024) 已在 Server 2022 关闭/解决；[OI-056](OPEN_ITEMS.md#oi-056)、E2E-04 与 E2E-05 保持开放。 |
| PR 030 | 已合并 | 所有者于 `2026-11-28T09:51:08+08:00` 将 [GitHub PR #39](https://github.com/zemeng5208/winstrata/pull/39) 合并为 `4f257aee948d10af41e7fbddb96d8cfaa46697af`（`plugins/strata-storage`）。[OI-057](OPEN_ITEMS.md#oi-057) 已在 PR 054 关闭；[ERR-025](modules/strata-storage.md#err-025) 与 [OI-058](OPEN_ITEMS.md#oi-058) 已解决/关闭；[OI-024](OPEN_ITEMS.md#oi-024)、[OI-059](OPEN_ITEMS.md#oi-059)、[OI-060](OPEN_ITEMS.md#oi-060)、E2E-05 与 E2E-15 保持开放。 |
| PR 055 | 已合并 | 仅标准与记录：[AG-65](../AGENTS.md#ag-65)、双语[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)（基线 `4f257aee948d10af41e7fbddb96d8cfaa46697af`）、强制主动阅读入口与 [OI-061](OPEN_ITEMS.md#oi-061)。所有者已将 [GitHub PR #40](https://github.com/zemeng5208/winstrata/pull/40) 合并为 `27585604b198e663ee8fd542dac3db0cf7036e26`。 |
| PR 054 | 已合并 | 分支 `pr/054-windows11-remediation` 上的 Windows 11 本机实测补齐、AppContainer/WebView2/托盘修复、外部 PCAPNG 核验、`ERR-029` 修复及前置条件处置。所有者已将 [GitHub PR #41](https://github.com/zemeng5208/winstrata/pull/41) 合并为 `9fa7f5c1d92ff03c52bbd8343b86c26317779da9`。依据 [AG-65](../AGENTS.md#ag-65) 注明并同步更新[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)。关闭 [ERR-026](modules/core.md#err-026)、[ERR-027](modules/desktop.md#err-027)、[ERR-029](modules/core.md#err-029)、[OI-006](OPEN_ITEMS.md#oi-006)、[OI-013](OPEN_ITEMS.md#oi-013)、[OI-021](OPEN_ITEMS.md#oi-021) 与 [OI-057](OPEN_ITEMS.md#oi-057)；登记 [ERR-028](modules/core.md#err-028) / [OI-062](OPEN_ITEMS.md#oi-062)；记录本机暂缓项（[OI-001](OPEN_ITEMS.md#oi-001) 至 [OI-004](OPEN_ITEMS.md#oi-004)、[OI-007](OPEN_ITEMS.md#oi-007)、[OI-012](OPEN_ITEMS.md#oi-012)、[OI-014](OPEN_ITEMS.md#oi-014)）。 |
| PR 031 | 已合并 | 所有者于 `2026-11-29T13:20:45Z` 将 [GitHub PR #42](https://github.com/zemeng5208/winstrata/pull/42) 合并为 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`；合并后主分支 [WinStrata CI 46266963465](https://github.com/zemeng5208/winstrata/actions/runs/46266963465) 与 [WinStrata merge policy 46266963552](https://github.com/zemeng5208/winstrata/actions/runs/46266963552) 全部通过（[ERR-030](modules/strata-net.md#err-030) 已解决；[OI-025](OPEN_ITEMS.md#oi-025)、[OI-034](OPEN_ITEMS.md#oi-034)、[E2E-04](OPEN_ITEMS.md#e2e-04) 仍开放）。 |
| PR 032 | 已合并 | 所有者已将 [GitHub PR #43](https://github.com/zemeng5208/winstrata/pull/43) 合并入 `main`（`1cea6963225f72a93056bdb78758ac637d80a44c`），合入后 `main` [WinStrata CI 46655414356](https://github.com/zemeng5208/winstrata/actions/runs/46655414356) 与 [WinStrata merge policy 46655414422](https://github.com/zemeng5208/winstrata/actions/runs/46655414422) 全数通过（`ERR-021`、`ERR-031` 已解决；`OI-039`、`OI-043`、`OI-050` 在 Server 2022 关闭）。 |
| PR 056 | 已合并 | 所有者已将 [GitHub PR #44](https://github.com/zemeng5208/winstrata/pull/44)（`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9`）合并入 `main`（`7be379a8245d77e448cc6e2b0f1304e602e9e254`）；合并后 `main` [WinStrata CI 46851485654](https://github.com/zemeng5208/winstrata/actions/runs/46851485654) 与 [WinStrata merge policy 46851485651](https://github.com/zemeng5208/winstrata/actions/runs/46851485651) 全部通过（[OI-023](OPEN_ITEMS.md#oi-023) 已关闭，[ERR-032](modules/desktop.md#err-032) 已解决）。 |
| PR 057 | 已合并 | 所有者合并了 [#45](https://github.com/zemeng5208/winstrata/pull/45) 于 2026-12-08 (`8bdba929481beb9e7f90d1221e7cc4e825292373`). 合并文件树与送审头 `7ba65de` 一致。Linux、Windows、工作区及合并策略检查均已通过。 [CI](https://github.com/zemeng5208/winstrata/actions/runs/48062237841) · [Policy](https://github.com/zemeng5208/winstrata/actions/runs/48062237988) |
| PR 058 | 已合并 | 所有者将 [#46](https://github.com/zemeng5208/winstrata/pull/46) 合入 7652bdf，main 两个平台作业通过。[自动门禁已验证](OPEN_ITEMS.md#oi-064)。 |
| PR 059 | [#48 已合并](https://github.com/zemeng5208/winstrata/pull/48) | `c40e1bf` · [复核及测量](#pr-059) · [主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) |
| PR 060 | [#49 已合并](https://github.com/zemeng5208/winstrata/pull/49) | `552b3dc` · [复核](#pr-060) · [合并后验证](#pr-033-after-060) · [驱动待验收](OPEN_ITEMS.md#oi-007) |
| PR 033 | [已合并 #47](https://github.com/zemeng5208/winstrata/pull/47) | [StrataTrust 与共享存储](#pr-033-implementation) · [与 060 集成](#pr-033-after-060) · [客户端覆盖](OPEN_ITEMS.md#oi-065) |
| PR 061 | [已合并 #50](https://github.com/zemeng5208/winstrata/pull/50) | `7eaa198` · [补缺与实测](#pr-061) |
| PR 034 | [已合并 #51](https://github.com/zemeng5208/winstrata/pull/51) | `d20f3af` · [StrataDependency](#pr-034) · [Windows 客户端待验](OPEN_ITEMS.md#oi-066) · [独立客户端实测](CLIENT_061.md) |
| PR 062 | [已合并 #52](https://github.com/zemeng5208/winstrata/pull/52) | `a151f99` · [官方 V1 新前端落地](#pr-062) |
| PR 063 | [已合并 #53](https://github.com/zemeng5208/winstrata/pull/53) | `ef46aa2` · [全机实时进程与软件分组监控](#pr-063) |
| PR 035 | 草稿（`pr/035-strata-apps`） | [StrataApps](#pr-035) · `plugins/strata-apps` 与 `core/src/plugins/apps.rs`（Windows 11 宿主集成测试 `4/4` 通过）。 |
| PR 036 | 草稿（`pr/036-strata-update`） | [StrataUpdate](#pr-036) · `plugins/strata-update` 与 `core/src/plugins/update.rs`（Windows 11 宿主集成测试 `3/3` 通过）。 |
| PR 037 | 草稿（[PR #56](https://github.com/zemeng5208/winstrata/pull/56)） | [StrataSecurity](#pr-037) · `plugins/strata-security` 与 `core/src/plugins/security.rs`（双平台 CI 全绿）。 |
| PR 038 | 草稿（[PR #57](https://github.com/zemeng5208/winstrata/pull/57)） | [StrataSnapshot](#pr-038) · `plugins/strata-snapshot` 与 `core/src/plugins/snapshot.rs`（`4/4` 快照测试 + `6/6` 生命周期测试通过）。 |
| PR 039 | 草稿（[PR #58](https://github.com/zemeng5208/winstrata/pull/58)） | [StrataRules](#pr-039) · `plugins/strata-rules` 与 `core/src/plugins/rules.rs`（`2/2` 规则测试 + `6/6` 生命周期测试通过）。 |
| PR 040 | 草稿（[PR #59](https://github.com/zemeng5208/winstrata/pull/59)） | [共享索引、统一画像、搜索与关系图](#pr-040) · `core/src/index.rs` 与 `apps/desktop/src/bridge.rs`。 |
| PR 041 | 草稿（[PR #60](https://github.com/zemeng5208/winstrata/pull/60)） | [StrataTimeline](#pr-041) · `plugins/strata-timeline` 与 `core/src/plugins/timeline.rs`（`host.rs` + `6/6` 生命周期测试通过）。 |
| PR 042 | 草稿（[PR #61](https://github.com/zemeng5208/winstrata/pull/61)） | [动态仪表盘组件与真实 JSON/CSV/HTML 导出](#pr-042) · `core/src/export.rs` 与 `apps/desktop/src/bridge.rs`。 |
| PR 043 | 草稿（[PR #62](https://github.com/zemeng5208/winstrata/pull/62)） | [本地优先统一扩展市场与复合包](#pr-043) · `core/src/market.rs` 与 `apps/desktop/src/bridge.rs`。 |
| PR 044 | 草稿（[PR #63](https://github.com/zemeng5208/winstrata/pull/63)） | [独立版本化、签名更新、锁定与事务回退](#pr-044) · `core/src/updates.rs`。 |
| PR 045 | 草稿（[PR #64](https://github.com/zemeng5208/winstrata/pull/64)） | [StrataMCP](#pr-045) · `plugins/strata-mcp` 与 `core/src/plugins/mcp.rs`（`host.rs` + `6/6` 生命周期测试通过）。 |
| PR 046 | 草稿（[PR #65](https://github.com/zemeng5208/winstrata/pull/65)） | [MCP 插件与脚本开发、热重载与发布工作流](#pr-046) · `core/src/mcp_dev.rs`（双平台 CI 全绿）。 |
| PR 047 | 草稿（[PR #66](https://github.com/zemeng5208/winstrata/pull/66)） | [StrataRescue](#pr-047) · `plugins/strata-rescue` 与 `core/src/plugins/rescue.rs`（全部 25/25 官方内置插件完成；`host.rs` + `6/6` 生命周期测试通过）。 |
| PR 048 | 草稿（[PR #67](https://github.com/zemeng5208/winstrata/pull/67)） | [性能、I/O、存储与资源预算基准套件](#pr-048) · `core/src/bench.rs` 与 `core/tests/perf_budgets.rs`。 |
| PR 049 | 草稿（[PR #68](https://github.com/zemeng5208/winstrata/pull/68)） | [跨模块安全、兼容性与端到端回归验证](#pr-049) · `core/tests/security_regressions.rs`。 |
| PR 050 | 草稿（[PR #69](https://github.com/zemeng5208/winstrata/pull/69)） | [开发构建交付、OI-061 自动化平台隔离门禁与 25 插件 / 65 规则总对账](#pr-050) · `toolchains/dev/src/isolation.rs` 与 `isolation_gate.rs`（双平台 CI 全绿）。 |
| PR 064 | 草稿（[PR #70](https://github.com/zemeng5208/winstrata/pull/70)） | [Zstandard 1.6.0 + 结构化日志字典自动压缩存储](#pr-064) · `core/src/hybrid/compress.rs` 与 `core/src/storage_policy.rs`（双平台 CI 全绿）。 |
| PR 065 | 草稿（`pr/065-dev-sec-audit-detail-ui`） | [开发者与网络安全审计深度信息展示及 Zstd 遥测界面优化](#pr-065) · `apps/desktop/src/{processes,bridge}.rs` 与 `packages/ui/compose/`。 |
| Core 与 PL-01 至 PL-25 | 工作区已有 Core 与全部 25 个官方内置插件实现 | 计划 007 已在 Linux 验证进程内调度和事件总线。计划 008 增加不含采集的服务控制面。计划 009 增加用户态文件和注册表监视。计划 010 采样进程、线程和模块，不加载驱动。计划 011 增加用户态网络观测和选择性报文留存。计划 012 已在 Linux 验证混合存储的写入、查询、分段、索引、容量和损坏回退。计划 013 已在 Linux 验证口令、锁定、加密、备份、恢复和跨位置迁移。计划 052 等待完整采样，并且仍然要求那次退出。计划 014 保留 25 个官方身份，并以独立进程运行原生第三方包。计划 017 记录启用选择，不启动采集器。计划 018 运行进程采集，并在启用前保持禁用。计划 019 在进程内运行 `strata.registry`。计划 020 在进程内运行 `strata.env`。计划 021 在进程内运行 `strata.trace`。计划 022 在 `winstrata-strata-services` 位于运行时旁边时运行 `strata.services`，并且在启用前保持禁用。计划 023 在 `winstrata-strata-startup` 位于运行时旁边时运行 `strata.startup`，并且在启用前保持禁用。计划 024 在 `winstrata-strata-pulse` 位于运行时旁边时运行 `strata.pulse`，并且在启用前保持禁用。计划 025 读取已附着运行时的故障、队列、延迟和丢失，并在启用前保持禁用。计划 026 在 `winstrata-strata-budget` 位于运行时旁边时运行 `strata.budget`，并且在启用前保持禁用。计划 027 只有在 `winstrata-strata-script` 位于运行时旁边时才登记 `strata.script`，并在启用前保持禁用。计划 028 只有在 `winstrata-strata-filter` 位于运行时旁边时才登记 `strata.filter`，并在启用前保持禁用。计划 029 只有在 `winstrata-strata-tag` 位于运行时旁边时才登记 `strata.tag`，并在启用前保持禁用。计划 030 只有在 `winstrata-strata-storage` 位于运行时旁边时才登记 `strata.storage`，并在启用前保持禁用。计划 031 只有在 `winstrata-strata-net` 位于运行时旁边时才登记 `strata.net`，并在启用前保持禁用。计划 032 只有在 `winstrata-strata-disk` 位于运行时旁边时才登记 `strata.disk`，并在启用前保持禁用。计划 033 登记 StrataTrust，[PR 034](#pr-034) 登记 StrataDependency，[PR 035](#pr-035) 登记 StrataApps，其余采集实现属于计划 036–047。 |

<a id="pr-065"></a>

## 计划 065 · 开发者与网络安全审计深度信息展示及 Zstd 遥测界面优化

2026-12-13。按所有者要求面向开发者与网络安全审计者深化软件/进程/网络/存储信息展示并持续优化 UI，基于 `pr/064-zstd-log-compression`（`f5c6c92`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `f5c6c92`（[AG-65](../AGENTS.md#ag-65)）。

- **只读进程与安全审计遥测（`apps/desktop/src/processes.rs`、`apps/desktop/Cargo.toml`）**：
  - 复用已锁定 `windows-sys = "=0.61.2"`（仅在 Windows 依赖段启用 `Win32_Security`）并同步维护 Linux `/proc` 技术储备；零新增 crate、零后台轮询线程、零提权。
  - 逐进程采集父进程名称（`PID ← parentName(PPID)`）、会话 ID（`TokenSessionId`）、进程架构（`x64`/`wow64-x86`）、提权令牌（`TokenElevation`）、强制完整性级别（`system`/`high`/`medium`/`low`/`untrusted`/`restricted`）、启动时间与运行时长、内核/用户态 CPU 毫秒、工作集峰值、缺页中断次数、总 I/O 操作数、客观路径安全区（`system32`/`program_files`/`appdata_temp`/`user_profile`/`windows_other`/`other`）及客观非定性审计特征（`temp_or_downloads_exec`、`elevated`、`session0_non_system_path`、`wow64_32bit`、`high_handles`、`high_memory`、`restricted_handle`），并在软件组与整机快照层级完成聚合。
- **取证与压缩遥测界面升级（`apps/desktop/src/bridge.rs`、`packages/ui/compose/`）**：
  - 在 `GET /state` 中实时暴露 `winstrata_core::compression_stats()`，在 `/storage` 页面新增 **Zstandard（RFC 8878）自动日志压缩引擎** 实时卡片，并在 `/` 总览 Bento 驾驶舱底部增加零增高 Zstd 状态胶囊。
  - 升级 `/activity` 页面：6 联开发者/审计者 KPI 栏、安全姿态筛选（审计关注/已提权/Temp执行/WOW64）、句柄与 IOPS 排序、可展开取证详情面板（支持一键复制路径与取证 JSON）以及 28 列取证级 CSV 导出。
  - 升级 `/network` 页面：网络安全外联筛选（全部/公网外联/出站/监听）、搜索框、客观 `EXT`/`LAN`/`Local` 端点分类与一键复制网络取证摘要。
  - 严格遵守 `AG-64`（仅使用四套已批准 MIT 来源、严格 `style-src 'self'` CSP、三套主题与中英双语同步、零新增前端依赖）。

<a id="pr-064"></a>

## 计划 064 · Zstandard（RFC 8878）+ 结构化日志字典自动压缩存储

2026-12-13。依据所有者批准的方案 A+（[AG-08](../standards/DEPENDENCIES.md#ag-08) / [AG-39](../standards/DEPENDENCIES.md#ag-39)），基于 `pr/050-delivery-isolation`（`2a9890c`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `2a9890c`（[AG-65](../AGENTS.md#ag-65)）。

- **已批准依赖**：锁定 `zstd = "=0.14.5"`（`zstd-safe 8.4.0` / `zstd-sys 2.2.0+zstd.1.6.0`，BSD-3-Clause 静态链接；经 `isolation_gate.rs` 验证 Windows 零 `libc`/`openssl`、Linux 零 `windows-sys`、零外部动态库）。
- **`Hybrid` 自动透明压缩（`core/src/hybrid/compress.rs`、`core/src/hybrid/mod.rs`）**：
  - `<= 8 KiB` 结构化记录自动使用内置 `LOG_DICT_V1` 日志字典帧（`WSD1`），更大载荷/快照/批次块使用标准 Zstd 帧（`WSZ1`，level 6）；
  - 始终在 `WSE1` AES-256-GCM 加密**之前**压缩，确保加密存储同样大幅减容且完全兼容密钥轮换（`change_password`）、历史未压缩数据与明文 Wireshark `.pcapng` 抓包段；
  - 严守绝不反向膨胀（压缩后不小于原文自动存原文）及解压前上限拦截防压缩炸弹（AG-23）。
- **RFC 8878 多帧 `.log.zst` 日志文件（`core/src/storage_policy.rs`、`core/src/lib.rs`）**：新增 `Core::append_compressed_log` 与透明 `Core::read_saved_log`（兼容既有 `.log` 明文）。
- **实测证据**：
  - `core/tests/zstd_compression.rs`（`2/2` 通过）：单条结构化 `Hybrid` 记录综合省空间 **67.66%**（`62,582 B -> 20,242 B`，120 条 JSON 事件明文 `45,612 B -> 13,648 B`、AES-256-GCM 加密含随机数与认证标签 `17,488 B`）；多帧 `.log.zst` 省空间 **97.47%**（`30,930 B -> 783 B`，**39.5×** 压缩比）；密钥轮换、不可压缩零膨胀与压缩炸弹拦截全部通过。
  - `hybrid::tests`（`10/10`）、`dashboard_export`、`perf_budgets`、`security_regressions`、`updates_rollback`、`isolation_gate`（`3/3`）及 `merge-policy.test.mjs`（`9/9`）全部通过。

<a id="pr-050"></a>

## 计划 050 · 开发构建交付、平台构建/打包隔离自动门禁（OI-061）与总对账

2026-12-13。基于 `pr/049-security-regressions`（`4980556`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `4980556`（[AG-65](../AGENTS.md#ag-65)）。

- **机器可验证平台隔离与治理自动门禁（`toolchains/dev/src/isolation.rs`、`toolchains/dev/tests/isolation_gate.rs`、`cargo dev check-isolation` 并接入 `cargo dev verify`）**：
  - 校验目标三元组 `cargo tree --locked --workspace --target <triple> -e normal` 隔离：Windows（`x86_64-pc-windows-msvc`）零 `libc`/`openssl` 依赖；Linux（`x86_64-unknown-linux-gnu`）零 `windows-sys`/`windows-targets`/`windows-link` 依赖。
  - 审计暂存运行时交付目录：阻断非运行工程文档（`docs/`、`AGENTS.md`、`PLATFORM_ISOLATION.md`）、按魔数与扩展名阻断异构二进制（Windows 产物中含 ELF/`.so`/`libwinstrata_shim`；Linux 产物中含 MZ/`.exe`/`.dll`/`.sys`/`.inf`/`.cat`）、阻断符号链接及超 `250 MiB` 产物（`ACCEPTANCE.md §10`）。
  - 自动对账工作区全部 **25/25 个官方内置插件**与中英文 `AGENTS.md` 全部 **65/65 条治理规范**（`AG-01`..`AG-65`）。
- **验证证据**：
  - `cargo test --locked -p winstrata-dev --test isolation_gate`（`3/3` 通过，`0.46s`，零警告）。
  - Windows 11 x64 真实 `--release` 构建与交付目录审计（`winstrata-dev check-isolation` + `winstrata-dev audit-deliverable windows`）：`windows_crates=46`（零 `libc`/`openssl`）、`linux_crates=45`（零 `windows-sys`）、`builtin_plugins=25/25`、`governance_rules=65/65`；暂存交付目录共 `33` 个文件（25 个发布 `.exe` 覆盖全部 25 个内置插件 + 桌面 + 运行时 + 服务，以及 8 个 `packages/ui/dist` 资源），**总计 `21,562,359 B`（`20.56 MiB` ≤ `250.00 MiB`）**，零异构二进制、零 `docs/`。
  - Windows 11 x64 真实 `--release` `perf_budgets` 基准：明文提交 `62 ms` / 查询 P95 `27 ms` / 峰值 RSS `9,976 KiB`（`9.74 MiB`）；AES-256-GCM 加密提交 `65 ms` / 查询 P95 `53 ms` / 峰值 RSS `10,384 KiB`（`10.14 MiB`），未标记落盘 `0 B`、禁用插件活跃数 `0`、刷新写盘增量 `0 B`。
- **诚实保留待所有者实机与最终合并的未结项**：Windows 10 x64 实机（`OI-001`）、ReFS（`OI-002`）、签名内核驱动与 Secure Boot/HVCI（`OI-007`）、Windows 系统服务安装（`OI-014`）、3×10 分钟参考硬件稳态压测，以及所有者按序审阅并合并草稿 PR 035–050（`#54–#69`）。

<a id="pr-049"></a>

## 计划 049 · 跨模块安全、兼容性与端到端回归验证

2026-12-13。基于 `pr/048-perf-benchmarks`（`50ef7e4`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `50ef7e4`（[AG-65](../AGENTS.md#ag-65)）。

- **跨模块安全回归套件（`core/tests/security_regressions.rs`）**：在同一端到端场景中联动验证 AES-256-GCM 保险库锁定后 `search_index`/`object_profile`/`export_report` 全线失效保护、错误口令拦截、明文导出确认门禁、路径穿越与超范围拒绝、HTML XSS 转义、HMAC/SHA-256 签名更新篡改拦截与保留加密历史的事务回退、仅本机 MCP 远程与凭据泄漏拦截、第三方 `rescue: true` 越权隔离（`rescue_isolated`）、全部 25/25 内置插件默认禁用与 `strata.rescue` `batch == false`，以及 `PacketLedger` 仅内存未标记报文零写盘拒绝。
- **验证证据**：`cargo test --locked -p winstrata-core --test security_regressions` 零警告通过。诚实边界：Windows 10 客户端（`OI-001`）与已签名内核驱动（`OI-007`）保持开放。

<a id="pr-048"></a>

## 计划 048 · 性能、I/O、存储与持续稳定性基准及预算核验

2026-12-13。基于 `pr/047-strata-rescue`（`166d1a9`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `166d1a9`（[AG-65](../AGENTS.md#ag-65)）。

- **可重复基准与预算核验套件（`core/src/bench.rs`、`core/tests/perf_budgets.rs`）**：在明文与 AES-256-GCM 加密两种工作区下实测持续 `Hybrid` 批量提交（60 对象 + 240 事件）、20 次 `search_index` 查询、有界 `EventBus` 突发背压丢弃统计（192 发布 → 64 送达 + 128 明确丢弃计数）、`PacketLedger` 未标记报文零写盘（`0 B`）及全部 25/25 禁用插件零活跃进程/零刷新落盘。
- **Windows 11 x64 本机实测数据（`cargo test --locked -p winstrata-core --test perf_budgets -- --nocapture`）**：
  - 明文模式：提交 `82 ms`，查询中位 `41.7 ms` / P95 `45 ms`，峰值 RSS `11,448 KiB`（`11.2 MiB` ≤ `150 MiB` 预算），未标记落盘 `0 B`，禁用插件活跃数 `0`，刷新写盘增量 `0 B`。
  - 加密模式（CNG AES-256-GCM）：提交 `295 ms`，查询中位 `82.6 ms` / P95 `131 ms`，峰值 RSS `11,948 KiB`（`11.7 MiB` ≤ `150 MiB` 预算），未标记落盘 `0 B`，禁用插件活跃数 `0`，刷新写盘增量 `0 B`。
  - 诚实边界：10 分钟参考硬件持续稳态监测窗口与 5 次冷启动矩阵仍待所有者最终实机验收。

<a id="pr-047"></a>

## 计划 047 · StrataRescue 受限临时本机救援通道（25/25 内置插件全部落地）

2026-12-13。基于 `pr/046-mcp-dev-workflows`（`412aa12`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `412aa12`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-rescue`、`core/src/plugins/rescue.rs`）**：落地第 25/25 个官方内置插件 `strata.rescue`（`winstrata-strata-rescue`，`batch: false`、`rescue: true`），默认禁用且排除在批量启用外，零预设规则、零恶意软件库、零自动修复。强制仅本机 `stdio`/环回显式用户授权（远程拒绝 `remote_rejected`）、严格白名单有限动作（`quarantine_file`、可逆 `restore_file`、`terminate_process`、确认归属 `cleanup_remnant`）、宿主与插件双重受保护系统路径与系统/自身 PID 拦截（`protected_target`）、任意 Shell/PowerShell/注册表/服务命令拒绝（`action_denied`）、关闭即撤销（`session_inactive`）、全量审计记录与 `EventBus` 事件投影。
- **验证证据**：`cargo test --locked -p winstrata-strata-rescue --test host`（`1/1`）与 `cargo test --locked -p winstrata-runtime --test lifecycle`（`6/6`，验证全部 25/25 内置插件）零警告通过。

<a id="pr-046"></a>

## 计划 046 · MCP 插件/脚本开发、热重载与发布工作流

2026-12-13。基于 `pr/045-strata-mcp`（`e9164ca`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `e9164ca`（[AG-65](../AGENTS.md#ag-65)）。

- **Core MCP 开发工作流（`core/src/mcp_dev.rs`）**：实现仅本机外部 Agent 的扩展脚手架、编辑、校验构建、`PluginHost` 安装与热更新及市场打包发布流程（无需重编译 Core），强制拦截远程来源、外部模型凭据/API Key 与监测数据外泄，并要求公开市场发布前显式 `confirm_public_release` 同意。
- **验证证据**：`cargo test --locked -p winstrata-core --test mcp_dev_workflows` 通过（零警告）。

<a id="pr-045"></a>

## 计划 045 · StrataMCP 仅本机连接、动态工具与受审计历史查询

2026-12-13。基于 `pr/044-updates-rollback`（`19669e9`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `fc755d5`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-mcp`、`core/src/plugins/mcp.rs`）**：新增默认禁用的 `strata.mcp`（`winstrata-strata-mcp`），提供 `mcp.auth`、`mcp.tools` 与 `mcp.call` 能力，强制仅本机 `stdio`/环回认证与远程拒绝（`remote_rejected`）、禁用通用管理/Shell 工具（`policy_rejected`）、动态工具注册与撤回、按代理调用预算（`budget_exceeded`）、全量审计日志、加密 `Hybrid` 本机历史摘要注入、保险库门禁与 `EventBus` 事件投影。
- **验证证据**：`cargo test --locked -p winstrata-strata-mcp --test host` 与 `cargo test --locked -p winstrata-runtime --test lifecycle`（`6/6`）全部通过（零警告）。[MCP.md](../architecture/MCP.md) · [模块错误登记](modules/strata-mcp.md)。

<a id="pr-044"></a>

## 计划 044 · 独立组件版本化、签名更新校验、锁定与事务回退

2026-12-13。基于 `pr/043-extension-market`（`4498127`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `4498127`（[AG-65](../AGENTS.md#ag-65)）。

- **Core 签名更新与回退（`core/src/updates.rs`）**：实现 Core、服务、驱动与运行时组件独立版本化与版本锁定、基于 OS CNG/OpenSSL 3 的 SHA-256 + HMAC-SHA256 签名更新信封验证、应用失败自动回退与手动回退（全程保留 `Settings` 与 `Hybrid` 历史）以及驱动更新显式重启提示（不静默重启系统）。
- **验证证据**：`cargo test --locked -p winstrata-core --test updates_rollback` 通过（零警告）。

<a id="pr-043"></a>

## 计划 043 · 本地优先统一扩展市场、复合包与发布同意规则

2026-12-13。基于 `pr/042-dashboard-exports`（`949d8cc`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `949d8cc`（[AG-65](../AGENTS.md#ag-65)）。

- **Core 统一市场（`core/src/market.rs`）**：实现本地优先官方/社区/已安装/更新统一市场、本地与自定义来源、复合包安装（强制内置脚本初始未激活）、自动校验（官方保留 ID、救援隔离、禁止夹带监测/隐私数据、依赖与能力冲突、未签名告警）、权限撤销、内置不可卸载保护与 `confirm_public_release` 显式发布同意。
- **桌面桥接（`apps/desktop/src/bridge.rs`）**：新增只读 `market-query` 命令。
- **验证证据**：`cargo test --locked -p winstrata-core --test market` 与 `cargo test --locked -p winstrata-desktop --lib` 全部通过（零警告）。

<a id="pr-042"></a>

## 计划 042 · 可定制动态仪表盘组件、历史模式与真实 JSON/CSV/HTML 导出

2026-12-13。基于 `pr/041-strata-timeline`（`a3755ae`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `a3755ae`（[AG-65](../AGENTS.md#ag-65)）。

- **Core 报告导出（`core/src/export.rs`）**：新增 `Core::export_report`，支持带 SHA-256 摘要的真实 JSON、RFC-4180 CSV 及 HTML 转义防注入独立报告，强制加密工作区明文导出 `confirm_plaintext` 授权、授权范围/重解析点路径核验并支持历史模式运行。
- **桌面桥接（`apps/desktop/src/bridge.rs`）**：新增 `dashboard-widgets`（动态插件组件清单与持久化布局/语言同步）与 `export-report` 命令。
- **验证证据**：`cargo test --locked -p winstrata-core --test dashboard_export` 与 `cargo test --locked -p winstrata-desktop --lib` 全部通过（零警告）。Phase 3 全部计划收尾。

<a id="pr-041"></a>

## 计划 041 · StrataTimeline 多轨时间线、仅供分析回放与区间导出

2026-12-13。基于 `pr/040-shared-index-search`（`5d78301`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `5d78301`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-timeline`、`core/src/plugins/timeline.rs`）**：新增默认禁用的 `strata.timeline`（`winstrata-strata-timeline`），基于加密 `Hybrid` 历史窗口提供 `timeline.query`、`timeline.playback`（`analysis_only: true`、`system_side_effects: 0`）与 `timeline.export`（`json`/`csv`），保留缺口与置信度标记、来源溯源跳转、越界导出拦截、保险库锁闭门禁与 `EventBus` 投影。
- **验证证据**：`cargo test --locked -p winstrata-strata-timeline --test host` 与 `cargo test --locked -p winstrata-runtime --test lifecycle`（`6/6`）全部通过（零警告）。[TIMELINE.md](../architecture/TIMELINE.md) · [模块错误登记](modules/strata-timeline.md)。

<a id="pr-040"></a>

## 计划 040 · Core 与桌面共享索引、统一对象画像、检索与关系图

2026-12-13。基于 `pr/039-strata-rules`（`1c4ca44`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `1c4ca44`（[AG-65](../AGENTS.md#ag-65)）。

- **Core 共享索引（`core/src/index.rs`、`core/src/hybrid/mod.rs`）**：新增 `Hybrid::{list_objects, relations_involving, all_events_in_time}` 与 `Core::{search_index, object_profile, relation_graph}`，强制保险库锁定校验、`CollectionScope` 越界排除（`unauthorized_excluded`）、来源/置信度/证据追溯、缺失来源诚实展示（`REQ-26.02`）及查询耗时统计（`elapsed_us`）。
- **桌面桥接（`apps/desktop/src/bridge.rs`）**：新增受限只读 `index-search` 与 `object-profile` 命令。
- **验证证据**：`cargo test --locked -p winstrata-core --test shared_index` 与 `cargo test --locked -p winstrata-desktop --lib` 全部通过（零警告）。

<a id="pr-039"></a>

## 计划 039 · StrataRules 只读可视化规则、多源关联与本机通知

2026-12-13。基于 `pr/038-strata-snapshot`（`a4d02be`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `a4d02be`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-rules`、`core/src/plugins/rules.rs`）**：新增默认禁用的 `strata.rules`（`winstrata-strata-rules`），提供 `rules.manage`、`rules.eval` 与 `rules.notify` 能力；仅允许只读动作（`record`/`analyze`/`notify`，其余动作以 `read_only_violation` 拦截），零内置预设（`presets: 0`），支持多源滑动时间窗关联、数值/字符串阈值、冷却防抖、授权范围 JSON 导入导出、保险库与权限撤回校验及 `EventBus` 事件投影。
- **验证证据**：`cargo test --locked -p winstrata-strata-rules` 通过 `2/2`，`cargo test --locked -p winstrata-runtime --test lifecycle` 通过 `6/6`（零警告）。[RULES.md](../architecture/RULES.md) · [模块错误登记](modules/strata-rules.md)。

<a id="pr-038"></a>

## 计划 038 · StrataSnapshot 手动全量/增量快照、差异与授权导入导出

2026-12-13。基于 `pr/037-strata-security`（`e2dd774`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `e2dd774`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-snapshot`、`core/src/plugins/snapshot.rs`）**：新增默认禁用的 `strata.snapshot`（`winstrata-strata-snapshot`），在 1,024 字节帧上限内提供 `snapshot.capture`、`snapshot.diff`、`snapshot.transfer` 与 `snapshot.policy` 能力；宿主侧强制执行保险库锁定拒绝、加密工作区明文导出 `confirm_plaintext` 与导入 `confirm_import` 显式授权、重解析点与路径穿越拦截、FIPS 180-4 SHA-256 完整性校验、默认关闭且零预设的持久化自动化策略，以及跨插件重启的单调事件序列与 `EventBus` 投影。
- **验证证据**：`cargo test --locked -p winstrata-strata-snapshot` 通过 `4/4`（`1/1` NIST SHA-256 单元测试 + `3/3` 宿主集成测试），`cargo test --locked -p winstrata-runtime --test lifecycle` 通过 `6/6`（零警告）。[SNAPSHOT.md](../architecture/SNAPSHOT.md) · [模块错误登记](modules/strata-snapshot.md)。

<a id="pr-037"></a>

## 计划 037 · StrataSecurity 只读安全配置、权限与证书观测

2026-12-13。基于 `pr/036-strata-update`（`f27a79c`）顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `f27a79c`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-security`、`core/src/plugins/security.rs`）**：新增默认禁用的 `strata.security`（`winstrata-strata-security`），提供 1,024 字节有界分页的 `security.observe`、`security.items` 与 `security.audit` 能力，在宿主侧强制核验授权范围、加密锁定、权限与暂停状态，并将安全变化投影为版本 1 `EventBus` 事件。
- **验证证据**：`cargo test --locked -p winstrata-strata-security` 在 Windows 11 x64 实机通过 `2/2` 项集成测试（`0.52s`，零警告），覆盖 Defender/防火墙/UAC/提权/LSA/Secure Boot/TPM/BitLocker/证书库只读观测、实时权限属性变化检测、非系统模块观测及加密锁定/越界/暂停/撤权拒绝。[SECURITY_PLUGIN.md](../architecture/SECURITY_PLUGIN.md) · [模块错误登记](modules/strata-security.md)。

<a id="pr-036"></a>

## 计划 036 · StrataUpdate 只读更新、功能、驱动、错误与缓存观测

2026-12-13。基于 `pr/035-strata-apps` 顺次构建。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `50912be`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-update`、`core/src/plugins/update.rs`）**：新增默认禁用的 `strata.update`（`winstrata-strata-update`），提供 1,024 字节有界分页的 `update.observe`、`update.items` 与 `update.cache` 能力，在宿主侧核验授权范围、加密锁定、权限与暂停状态，并将更新变化投影为版本 1 `EventBus` 事件。
- **验证证据**：`cargo test --locked -p winstrata-strata-update` 在 Windows 11 x64 实机通过 `3/3` 项集成测试（`0.60s`，零警告），覆盖 KB/驱动/可选功能/错误/待重启增量检测、全部 5 类总线事件、真实 Windows 11 CBS/WU/驱动/缓存只读观测及加密锁定/越界/暂停/撤权拒绝。[UPDATE.md](../architecture/UPDATE.md) · [模块错误登记](modules/strata-update.md)。

<a id="pr-035"></a>

## 计划 035 · StrataApps 软件生命周期、归因、残留与磁盘占用

2026-12-13。基于 `main`（`ef46aa2e33407cfba1b29e05d417cd8afecf38e4`）实施。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `ef46aa2e33407cfba1b29e05d417cd8afecf38e4`（[AG-65](../AGENTS.md#ag-65)）。

- **原生插件与 Core 宿主边界（`plugins/strata-apps`、`core/src/plugins/apps.rs`）**：新增默认禁用的 `strata.apps`（`winstrata-strata-apps`），提供 1,024 字节有界分页的 `apps.observe`、`apps.session` 与 `apps.profile` 能力，在宿主侧强制核验授权范围、加密锁定、权限与暂停状态，并将生命周期变化投影为版本 1 `EventBus` 事件。
- **验证证据**：`cargo test --locked -p winstrata-strata-apps` 在 Windows 11 x64 实机通过 `4/4` 项集成测试，覆盖重建基线、真实编译可执行文件安装/运行/更新/卸载、只读残留证据、防时间重合误归因手动会话（`ambiguous` / `timing_overlap_only`）、硬链接去重与 NTFS 稀疏文件 9 类逻辑/物理磁盘占用分离、跨应用共享所有权、真实 OS 卸载注册表/MSIX 只读扫描及加密锁定/越界/暂停/撤权拒绝。[APPS.md](../architecture/APPS.md) · [模块错误登记](modules/strata-apps.md)。

<a id="pr-063"></a>

## 计划 063 · 全机实时进程与软件分组监控

2026-12-13。基于最新 `main`（`a151f99`）实施。开发前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `a151f99052bd2e3c0181fcf78254bdd18284d24c`（[AG-65](../AGENTS.md#ag-65)）。

- **跨平台只读进程采样（`apps/desktop/src/processes.rs`、`bridge.rs`）**：新增严格白名单命令 `process-query`（拒绝任何多余参数、零后台线程、零落盘）。Windows 复用已锁定 `windows-sys`（`CreateToolhelp32Snapshot`、`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`、`K32GetProcessMemoryInfo`、`GetProcessTimes`、`GetProcessIoCounters`、`GetProcessHandleCount`、`QueryFullProcessImageNameW`）；Linux 保留 `/proc` 只读技术储备；系统保护进程诚实标注 `restricted`。
- **软件分组与逐进程玻璃态界面（`packages/ui/compose/{activity-page.tsx,bento-widgets.tsx,shell.tsx}`）**：`/activity` 新增 2 秒自动刷新的按软件分组折叠树（点击展开子 PID）与全部进程明细表，展示实时 CPU%、工作集/专用内存、实时磁盘读/写速率、线程/句柄、软件分类过滤、正则检索、列排序与 CSV 导出；首页 `/` CPU 卡片同步展示实时 Top 占用进程及全机线程/句柄总数。

<a id="pr-062"></a>

## 计划 062 · 官方 V1 新前端彻底重构落地

2026-12-13。已同步至包含 PR #50（061）与 PR #51（034）的最新 `main`（`d20f3af`）。同步前主动阅读 [PLATFORM_ISOLATION.md](../standards/PLATFORM_ISOLATION.md) 修订 `d20f3afb511d191fcc71fddca29a68e7bc9d5e91`（[AG-65](../AGENTS.md#ag-65)），严格仅复用四套已批准 MIT 开源组件源（[GUI_SOURCES.md](GUI_SOURCES.md)、[AG-64](../AGENTS.md#ag-64)），零新增第三方依赖并保持严格 CSP（`style-src 'self'`）。

- **从零重构官方外壳（`packages/ui/compose/{shell.css,shell.tsx,bento-widgets.tsx,data-viz.tsx,entry.tsx,api.ts}`）**：移除旧贴边白板侧栏与多余顶部工具栏，落地与 V1 方案 1:1 对齐的 2C 悬浮圆角玻璃侧栏岛、1C 悬浮全圆角胶囊顶栏（`Ctrl+K`、运行时 `中文/EN` 切换、三套主题分段胶囊、背景切换、Win11 原生无边框窗口控制、零设计工坊控件）、Glasswork 真实液态玻璃光学折射与棱镜底板，以及严格绑定真实宿主与插件状态、带实时自适应 CPU/网络双曲线波形的一屏零滚动 5 卡 Bento 玻璃驾驶舱。
- **本机具体应用 3D/2D 网络拓扑、全量单页磁盘与全站可视化**：在 `apps/desktop/src/bridge.rs` 新增只读内存流表聚合（`enrich_net_snapshot`），直连 `strata.net` 内存流表在 3D/2D 拓扑中呈现本机各个联网应用程序与按应用分类卡片网格；将 `/disks` 合并为全量单页同时呈现逻辑卷卡片、可展开明细表与柱状图、物理硬盘 SMART 健康、进程 I/O 归因与采集预算；使用 `StructuredDataView` 取代所有裸 JSON 输出（原始载荷默认折叠），并完成 13 页 `1320×840` 布局审查。
- **本机 Windows 11 x64 验证**：`node packages/ui/build.mjs` 成功构建 `dist/shell.js`（1,260,341 字节）；`node --test packages/ui/tests/first-use.test.mjs` 与 `.github/scripts/merge-policy.test.mjs` 15/15 通过；`cargo test --locked -p winstrata-desktop --test official_gui` 21/21 通过（含真实 Edge WebView2 挂载、严格 CSP、`480×700` 窄窗缩放、托盘隐藏与退出）；`cargo test --locked -p winstrata-desktop --test plugin_activation` 8/8 通过；真实 `winstrata-desktop.exe` 已在本机 Windows 11 x64 成功启动并挂载真实窗口与 WebView2 进程树。Windows 10（[OI-001](OPEN_ITEMS.md#oi-001)）、签名驱动（[OI-007](OPEN_ITEMS.md#oi-007)）及持续性能矩阵（[OI-009](OPEN_ITEMS.md#oi-009)）保持开放。

<a id="pr-061"></a>

## 计划 061 · 已合并功能补缺验证

### 2026-12-12 Windows 11 补测

[客户端报告](CLIENT_061.md) · [错误 091–100](ERRORS.md#err-091)。所有者要求修复插件启停、首次设置、重复确认、第三方兼容、终端弹窗和右边框显示问题。基于 061 待审分支 `4a449f2` 修复，按 AG-65 主动阅读修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。正式客户端同时运行七项监控，通过加密锁定后暂停、停止、历史回放和安全重启验证。原配置已恢复，三份哈希一致。下文为本轮修复前的基线记录。

### 原候选

2026-12-12 UTC。所有者批准 033 → 061 → 034。#47 由所有者合入 `ad4a14f`，[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48902836468) 通过 Linux 265 项、Windows Server 285 项。实现前主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `7ffd7d9370da83e6773dfa56b54712047d3cf564`，并核对路线图、安全、来源、错误和待项登记。所有者批准共享 Windows 内部 AppContainer 启动器及 SCM 入口。没有新增外部库、注册服务、签名、加载驱动或改变开机启动。

- [服务与进程](../architecture/SERVICE-KERNEL.md) · [ERR-068–070](modules/services.md#err-068)。模块筛选在扫描过程中有上限。半帧请求原先拖延退出 1.9645 秒，新测试连续三轮中断、关闭和重新监听。查询默认端点保留活动套接字。Windows 界面缩短了服务缺失时的连接重试期限。
- [恢复](../architecture/CORE-STORAGE.md) · [OI-008](OPEN_ITEMS.md#oi-008)。真实子进程分别在准备中、替换首个文件后及清理前退出。损坏暂存密钥文件后重新打开被拒绝，恢复正确镜像后可恢复访问。验证涵盖索引分段、日志、轮换、保留与迁移。暂存区需要额外空间。
- [脚本](../architecture/SCRIPT.md) · [OI-045](OPEN_ITEMS.md#oi-045)、[ERR-073](modules/strata-script.md#err-073)。工作台回归覆盖授权区外真实同级文件、拒绝修改预设、私有写入和撤销权限。隔离失败无直接启动回退。4 MiB 输出文件读入前 4 KiB。
- [桌面](../architecture/FRONTEND.md) · [ERR-071–072](modules/desktop.md#err-071)。Linux 无头 Chromium 逐项检查中英文各 12 个真实页面、三种主题、错误输入、重启保留天数、加密、错密、自动锁定、范围编辑、暂停、历史、停止及清理确认。无浏览器错误和横向溢出。16 个已实现插件默认关闭，无进程自启。另在临时工作区由 Core 预先启用四个内置插件。用户进入实时监控后，健康、预算、磁盘、留存策略、发现状态及网络查询复用相同进程。发现保持关闭且扫描次数为零。每次暂停、切换历史和停止后四个进程全部退出。页面未获得驱动控制或授权权限。

[Linux](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423494912) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48909902258/job/150423490479) · `c71a97c` 通过 273 和 293 项测试。原生复测覆盖加密中断恢复、脚本隔离和调试。WebView2 首跑超时，同一提交重跑通过，原因未知。另修复初始引用未释放，空闲定时器不再每 200 毫秒复制两个字符串。见 [ERR-074–079](ERRORS.md) 和 [#50](https://github.com/zemeng5208/winstrata/pull/50) 最新结果。

### 本地检查与资源开销

Debian 13 x64、Rust 1.100.0。执行 `cargo dev doctor`、`cargo dev cross-probe`、面向 x86_64 Linux GNU 与 Windows MSVC 的 `cargo check --locked --offline --workspace --all-targets --target <target>` 和 `node packages/ui/build.mjs`。合并策略 9 项通过。锁定依赖后内核与服务在调试及优化构建各通过 45 项。加上 Core 和桌面，调试构建合计通过 159 项。脚本程序 5 项通过。新增最后一项脚本测试前，`cargo test --locked --offline --workspace --no-fail-fast` 全量运行通过 266 项，5 项与本地基线同样失败。云机缺少运行时、过滤器和工作台所需的 Landlock、磁盘测试所需的物理设备以及服务插件所需的模块或服务清单。未放宽断言。原生作业结果见 PR。

[启动统计](../architecture/BUDGET.md) 在已选存储时每次启动写一条。主分支与 061 使用优化构建、相同插件清单，各启动本地桌面八次，读取资源及状态后刷新 20 次。去掉首轮，宿主峰值 RSS 中位数从 4,884 变为 5,076 KiB，资源与首次状态耗时从 12.75 变为 16.02 毫秒，每次刷新从 0.91 变为 0.85 毫秒，单轮 CPU 时间从 17.55 变为 17.37 毫秒。刷新阶段均无写盘。新构建此处峰值增加 192 KiB。仅为本机观测，未计入外部浏览器、WebView2 或长期压力。

复读 AG-65 版本 `849c46e03bb117de743b47016f517701a3fff86d`。同版本 Linux 优化构建另做三分钟监测，四个已授权插件持续运行，读取状态 181 次并发出 724 次查询。五个进程在测量区间共用 0.87 秒 CPU 时间，写盘 76 KiB。每隔十秒采样，19 个采样点均为 10 个线程、27 个文件描述符。RSS 合计从 12,888 KiB 起，最高 13,004，结束时 12,480。共享页可能重复统计。经过六轮暂停、历史和停止后，宿主回到两个线程、五个文件描述符。未计外部浏览器。

桌面直接将插件和标记列表序列化到响应，借用请求字段，空闲时不分配监测宿主。没有子进程时，Core 跳过遍历队列分配。安装 16 个插件且全部关闭，优化前的 `849c46e` 与本次优化构建各交替启动 12 次，每次读状态 120 次。去掉首对后，首次状态的匿名内存中位数从 880 降到 832 KiB，单次运行 CPU 时间中位数从 52.03 降到 45.54 毫秒，刷新中位数从 0.91 降到 0.79 毫秒。刷新期间两版均无写盘。逐次记录与复测见 [#50](https://github.com/zemeng5208/winstrata/pull/50)。这组比较仅衡量刷新优化，前述新增启动统计另计。

[存储读取](../architecture/CORE-STORAGE.md) 复测中启动实时监测，暂停和恢复 60 次后停止，每次刷新核对全部 122 条记录和顺序。两版优化构建在同一临时工作区各交替启动十次，每次刷新 30 次。排除第一对后，各次刷新中位耗时的中位数从 `849c46e` 的 5.836 毫秒降到 2.852 毫秒，单次启动含刷新所用宿主 CPU 时间中位数从 152.70 降到 58.33 毫秒。30 次刷新读取调用从 25,951 次降到 20,371 次，均无物理写盘。另在加密工作区删除一个分段，再生成 12 条标记，重启解锁后确认内容与顺序一致，重新锁定。空历史复测耗时有波动，单轮 CPU 时间从 39.93 增到 46.44 毫秒，首次状态匿名内存中位数从 876 降到 832 KiB。

[ERR-085](modules/desktop.md#err-085) · 为本次启动单独创建随机命名的 WebView2 临时目录。完全退出并释放 COM 后尝试清理，保留原始目录句柄防止误删替换目录。强制退出、外部占用或身份不符时仍可能残留。程序不扫描或删除旧目录。Windows 窗口测试保留 10 秒连接上限，另等真实页面写出首次状态样本，随后检查退出清理。调试构建分别记录创建环境、请求控制器和完成连接三个阶段。此前偶发超时继续观察。

历史读取优化后的本地全量测试通过 269 项，仍有同样五项环境失败。061 的脚本与桌面改动没有放宽这些要求。ERR-080 至 ERR-084 由草稿 #51 占用。

`5914428` 的 [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48916620178/job/150445093462) 首轮通过 274 项，[Windows Server](https://github.com/zemeng5208/winstrata/actions/runs/48916620178/job/150445093694) 首轮通过 296 项。WebView2 约 4.94 秒完成连接。调试测试进程的首次页面样本用时 6.24 秒，七个进程、无已知缺口、RSS 合计 288,304 KiB。生命周期测试核对仅一条记录，完全退出后已清理本次临时目录。Windows 客户端性能仍待实测。[ERR-086](modules/desktop.md#err-086) 另记窗口交接漏存启动样本问题。Linux 七次启动复测和 Chromium 双语操作均通过。

[客户端矩阵](OPEN_ITEMS.md#oi-001) · 所有者只有 Windows 11。需用普通用户验证正式 WebView2、缩放、托盘、退出、重启及包含实际进程树的启动记录。Windows 10 单独待验。[服务安装](OPEN_ITEMS.md#oi-014)、[签名驱动及安全启动与 HVCI](OPEN_ITEMS.md#oi-007)、[持续压力](OPEN_ITEMS.md#oi-051)、硬件专项及剩余端到端场景仍需独立证据。

<a id="pr-060"></a>

## 计划 060 · 内核与服务复核

**范围与验收。** 2026-12-11 所有者批准在已合并的 059 后、草稿 033 前执行 060。基线 `c40e1bf5e8028dc5732184f5ffd501cdc05cda47` 与 #48 已测文件树一致。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) 在 Linux 和 Windows 分别通过 241 和 257 项，[策略](https://github.com/zemeng5208/winstrata/actions/runs/48894513562)通过。[草稿 #47](https://github.com/zemeng5208/winstrata/pull/47) 已解决九处冲突，`004f496` 的 [CI](https://github.com/zemeng5208/winstrata/actions/runs/48897428385) 分别通过 253 和 271 项。其改动及截至 ERR-060 的相关错误单独保留。所有者合并 060 并复核实际主分支后才推进 033。

已复核路线图、错误与待项登记、安全及平台边界。改动前主动阅读 [PLATFORM_ISOLATION](../standards/PLATFORM_ISOLATION.md) 修订 `87496a49268b2a408e77190d4364f83be08a4f8c`。检查 `kernel/src` 全部模块、服务分派、SCM 测试与 WDK 探针。依照所有者批准的[顺序](../roadmap/PLAN.md#pr-060)，顺序测试改为 61 项。未改变策略逻辑、依赖、桌面启动日志或权限。管理器类型现在明确沿用其现有操作的 `DriverHost` 约束。工作区所有使用方编译通过。

**发现。** [ERR-061 至 ERR-067](modules/kernel.md#err-061) 覆盖[驱动](../architecture/SERVICE-KERNEL.md)及[采集通道](../architecture/FILE-REGISTRY.md)退出、[载荷与流向](../architecture/NETWORK-SOURCES.md)、[进程内存与枚举](../architecture/PROCESS.md)、Windows 原生范围和 SCM 测试隔离。七个新增回归用例在旧实现上失败。Windows 缓冲区与服务所有权风险来自代码审查。未观察到服务损坏或系统崩溃。

### 本地验证

Debian 13 x64，Rust 和 Cargo 1.100.0，Node 24.22.3，pnpm 11.25.0。使用项目固定工具链。独立测试进程只记录轮次、耗时和句柄数。

- `cargo dev doctor` 与 `cargo dev cross-probe` 通过。已核对 SDK 与 WDK 哈希。两个 PE32+ 映像链接成功。原生探针仅导入 `KeQueryTimeIncrement` 并返回不支持。
- `cargo test --locked --offline -p winstrata-kernel -p winstrata-service` 及增加 `--release` 的同一命令各通过 33 项内核测试、1 项独立生命周期测试、8 项服务测试。真实主机测试需要本机 IPC 与接口访问。没有忽略测试。
- `cargo clippy --locked --offline -p winstrata-kernel -p winstrata-service --no-deps --all-targets --target TARGET -- -D warnings` 与 `cargo check --locked --workspace --all-targets --offline --target TARGET` 对 `x86_64-unknown-linux-gnu` 和 `x86_64-pc-windows-msvc` 均通过。用 `cargo tree --locked --offline --target TARGET -e normal` 核对常规依赖树，Linux 图不含 Windows 系统绑定，Windows 图不含 Linux libc 或 OpenSSL。
- `node --test .github/scripts/merge-policy.test.mjs packages/ui/tests/first-use.test.mjs` 通过全部 12 项。`cargo test --locked --workspace --offline --no-fail-fast` 通过 248 项，失败 5 项，忽略 0 项。与此前相同，缺少 Landlock 影响语言、过滤和脚本测试，缺少块设备影响磁盘测试，缺少典型内核模块及服务可见性影响服务清单测试。托管环境完整结果另见 PR。

### 启动与采样测量

两个版本交替成对启动，各五次。用 `rustc -O`、同一锁定版 libc 及同一 `kernel/tests/lifecycle.rs` 编译。每个进程先预热两轮，再采样进程和网络 32 轮，报文预算和等待时间均为零。父进程每 2 毫秒读取 `VmHWM`，耗时覆盖启动至退出。描述符计数包括读取自身目录的句柄。未记录报文字节或端点身份。

| 轮次 | 主分支峰值 KiB | 060 峰值 KiB | 主分支毫秒 | 060 毫秒 | 两版本描述符初始 / 最大 / 最后 |
|---|---:|---:|---:|---:|---|
| 1 | 2080 | 2032 | 192 | 175 | 4 / 4 / 4 |
| 2 | 2048 | 2048 | 178 | 165 | 4 / 4 / 4 |
| 3 | 2096 | 2008 | 168 | 166 | 4 / 4 / 4 |
| 4 | 2100 | 2032 | 311 | 175 | 4 / 4 / 4 |
| 5 | 2112 | 2048 | 190 | 168 | 4 / 4 / 4 |

两版峰值中位数分别为 2,096 和 2,032 KiB，耗时中位数分别为 190 和 168 毫秒。Linux 小样本无法证明持续提速，也无法推断桌面或内核池占用。320 轮有效测量的描述符均为 4 个。首次沙箱尝试在完成采样前被拒绝枚举接口。对照仅使用具备本机接口访问能力的十次完整启动。

**发布判断。** 签名驱动验收仍阻塞。`CatalogHost` 拒绝全部四个缺失映像。仓库没有产品驱动或已签名 INF/CAT。仍需在授权的 Windows 10/11 x64 矩阵记录防护状态、签名包身份、实际加载、按需订阅、卸载、故障清理、持续和突发资源数据及已安装服务恢复。[OI-007](OPEN_ITEMS.md#oi-007) · [OI-014](OPEN_ITEMS.md#oi-014) · [OI-017](OPEN_ITEMS.md#oi-017) · [E2E-02](OPEN_ITEMS.md#e2e-02) · [E2E-04](OPEN_ITEMS.md#e2e-04) · [E2E-14](OPEN_ITEMS.md#e2e-14) · [E2E-15](OPEN_ITEMS.md#e2e-15)。

<a id="pr-059"></a>

## 计划 059 · 已合并功能复核与桌面资源占用

2026-12-11，所有者批准将 [059](../roadmap/PLAN.md#pr-059) 排在已合并的 058 之后、033 之前，随后要求记录每次启动的资源占用并进行优化。基线 `7652bdf8696008643188b537c5e159e8f86aa7f7` 通过了 [Linux 和 Server 2022 CI](https://github.com/zemeng5208/winstrata/actions/runs/48737180928)。已核对未结事项和错误登记，构建和优化前主动阅读了[平台隔离规范](../standards/PLATFORM_ISOLATION.md)修订 `fc2ee948d8517b72675596541c1a6c54dcabdf52`。[ERR-037](ERRORS.md#err-037) 已有 #47 的托管通知和策略运行凭证。

### 审查范围与回归证据

环境为 Debian 13 x86_64 普通用户，Rust/Cargo 1.100.0、Node 24.22.3、pnpm 11.25.0、Python 3.12.14、Chromium 156。[开发环境指南](../architecture/DEVELOPMENT_TOOLCHAIN.md)列出了命令与前置条件。`cargo dev doctor`、`init`、`build` 和 Linux 上的 `cross-probe` 均通过。探针使用 SDK/WDK 10.0.26100.6584 完成 x64 控制台及内核链接，未加载驱动。`cargo check --locked --workspace --all-targets --offline` 在 Linux 宿主和添加 `--target x86_64-pc-windows-msvc` 后均通过。两端正常依赖树按平台隔离。冻结解析后两个锁文件均未变化。

| 范围 | 检查及结果 |
|---|---|
| Core、协议、服务及内核 | Linux 分别通过 87、16、7、23 项测试。覆盖范围、事件缺口、队列压力、回放、备份完整性、权限、服务传输及普通用户观测。 |
| 官方桌面 | Rust 通过 18 项。临时账户配置下连接真实宿主，检查两种语言各 12 个页面、三套主题、独立存储和监测目录、30 天保留并启用或跳过加密、重启、错误口令、解锁、基线、实时、暂停、恢复、历史与停止。快捷搜索及清理保留原 CSP，最终复测无浏览器错误。 |
| 运行时及 15 项已实现插件 | 新工作区有 25 个登记身份、15 项就绪、0 项启用。工作区测试覆盖进程、服务、启动项、注册表、环境变量、追溯、脉搏、自检、预算、脚本、过滤、标记、存储、网络和磁盘。逐页访问未启用采集器，实际硬件及 Windows 专属场景单独验收。 |
| 本地宿主限制 | `cargo dev verify` 在语言隔离处停止。`cargo test --locked --workspace --offline --no-fail-fast` 从 226 项通过、5 项失败变为 236 项通过、5 项失败，忽略 0 项。语言、过滤和脚本测试查询 Landlock ABI 返回 ENOSYS。磁盘检测不到真实设备挂载卷，服务测试因模块和服务源不可见报告缺口。五项均在基线上复现，未放宽检查。 |
| 前端与门禁 | 用 `node packages/ui/build.mjs` 按锁定来源重建。`node --test --test-isolation=none .github/scripts/merge-policy.test.mjs packages/ui/tests/first-use.test.mjs` 通过 9 项门禁和 3 项界面测试。门禁测试只调整预期顺序和总数。 |

自审确认的首次使用、数据保全、空闲锁定、读数误导、确认和读写问题见 [ERR-047 至 ERR-057](ERRORS.md)。[Core](modules/core.md#err-048) 与[桌面](modules/desktop.md#err-047)记录复现和复测。038 至 046 已由草稿 #47 占用。本轮复用了其中的拒绝回放错误分类，未带入信任插件、密钥代次或并发改造。

### 桌面宿主测量

相同 Linux 调试构建配置和最终界面资源，优化前后各用一份隔离目录。首次创建配置，后七次重开同一工作区，插件均关闭。回环客户端依次获取页面、三个样式表、JavaScript 和首次状态。各项按优化前 → `24ebd10` → 补齐提前退出记录后列示。耗时从启动进程计至收到首份状态，峰值为此时进程驻留内存高水位。CPU 时间覆盖整次调用，包括后续 20 次刷新和 500 毫秒空闲窗口。没有清空系统缓存，未计入浏览器渲染、服务或驱动开销。

| 启动次序 | 资源与首次状态（毫秒） | 峰值驻留内存（KiB） | CPU（毫秒） |
|---|---:|---:|---:|
| 1 | 140.87 → 18.41 → 13.65 | 6524 → 6432 → 6436 | 68.98 → 32.14 → 40.69 |
| 2 | 132.64 → 14.88 → 17.29 | 6920 → 6852 → 6848 | 41.22 → 26.56 → 39.34 |
| 3 | 133.7 → 11.45 → 14.09 | 6980 → 6908 → 6840 | 39.31 → 26.97 → 24.32 |
| 4 | 133.21 → 11.25 → 19.67 | 6984 → 6860 → 6708 | 43.43 → 38.85 → 19.97 |
| 5 | 129.67 → 14.97 → 13.84 | 6924 → 6768 → 6728 | 36.59 → 43.63 → 34.25 |
| 6 | 129.95 → 12.08 → 13.83 | 7044 → 6872 → 6856 | 44.66 → 35.95 → 35.73 |
| 7 | 130.52 → 11.24 → 13.81 | 6988 → 6816 → 6864 | 45.61 → 35.07 → 25.23 |
| 8 | 133.46 → 15.72 → 20.54 | 6988 → 6876 → 6876 | 46.8 → 14.86 → 32.35 |

重复启动中位数分别为资源及首次状态 132.64 → 12.08 → 14.09 毫秒、峰值驻留 6984 → 6860 → 6848 KiB、进程 CPU 43.43 → 35.07 → 32.35 毫秒。状态读取中位耗时从 20.11 降至 1.70 毫秒。20 次不变刷新对应的写入计数从 81920 字节降至 0。空闲时 500 毫秒内主动上下文切换从 25 次降至 0。监听线程阻塞等待连接，静态文件流式传输，隐藏页停止轮询，数据不变时跳过渲染，空标记列表跳过回放。[数值型启动日志](../architecture/BUDGET.md#desktop-startup)在两轮优化版试验中均为 8 次启动、8 条记录，不含会话地址、密码、用户名和路径。

[PR #48](https://github.com/zemeng5208/winstrata/pull/48) 首个候选 `cdda50d` 对应提交 `24ebd10`，[Linux 240 项通过](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150362109888)。Server 2022 [首次运行](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150362109329)中，WebView2 在页面导航前连接超出既有的 10 秒限制。[原提交重跑](https://github.com/zemeng5208/winstrata/actions/runs/48892410811/job/150363124596) 256 项全部通过，包括连接、调整大小、托盘、恢复和退出。首次超时原因尚未确认，未改超时或断言。[ERR-057](modules/desktop.md#err-057) 单独跟踪提前退出时漏记样本的问题。后续提交的结果记录在 PR 中。

### 交接

开发分支 `pr/059-onboarding-review`。实际托管候选和任务结果随 PR 记录。门禁涉及的当前提交仍需所有者确认，由所有者决定合并。合并后复核实际 main、未结登记及[草稿 #47](https://github.com/zemeng5208/winstrata/pull/47)的新基线。033 合并前协调共享存储、密钥代次、顺序和记录。未改依赖、采集权限、驱动或验收规则。工具和原始测量留在 Git 跟踪范围外。原生客户端、完整进程树和交付验证继续由 [E2E-01](OPEN_ITEMS.md#e2e-01)、[08](OPEN_ITEMS.md#e2e-08)、[10](OPEN_ITEMS.md#e2e-10)、[11](OPEN_ITEMS.md#e2e-11)、[15](OPEN_ITEMS.md#e2e-15)、[16](OPEN_ITEMS.md#e2e-16) 跟踪。

## PR 000 验证

在 Linux 开发环境中，Pandoc 以 GFM 渲染全部 45 份 Markdown 文档。本地引用检查解析了 1,184 个相对链接及锚点，核对了双语的 90 项原子需求编号及映射、25 个插件编号与名称、61 项 Agent 规范编号、51 个计划编号及直接前置关系和 16 个验收场景编号。Git 检查了暂存差异的空白和范围。Windows 构建、驱动加载、GUI 和性能验证按路线图推进。

## PR 001 验证

在 Linux x86_64 环境，用 Rust 与 Cargo 1.100.0、GCC 14.2、Node.js 24.22.3 和 pnpm 11.25.0 运行 `cargo dev doctor`、`cargo dev init`、`cargo dev build` 和 `cargo dev verify` 均成功。Cargo 实际编译了开发工具。本阶段测试框架报告 0 个单元测试，另已直接执行开发工具和包管理流程。

分别从命令搜索路径移除 Node.js 与 pnpm 时，预检以状态码 1 退出并指出缺失工具。将干净源码副本移动到名称包含空格的目录后，从 Rust crate 子目录运行命令，确认使用迁移后的 Cargo 工作区、构建目录和 pnpm 存储。复用了外部宿主工具链。Windows 宿主执行待验证。Git 忽略检查覆盖 Rust 构建产物、pnpm 安装目录与工作区本地缓存。

## PR 002 验证

在 Linux x86_64，CI 初始化验证了官方 Node 发行包的校验和，安装了固定版本的 pnpm，并加载已批准的 Rust 工具链。7 项 Node 测试覆盖合并顺序、缺陷阻断、所有者确认绑定精确提交，以及测试合并与当前基线校验。本地状态适配测试核对结果与 GitHub Actions 检查记录在同一头提交。工作区脚本执行了策略测试与已批准的开发命令。现有 Protect main 规则生效。托管运行结果和规则激活状态通过 PR 和有效规则核验。

## PR 003 验证

Linux x86_64 使用 Rust 1.100.0、附带的 LLD 23.1.5 和 Binutils 2.44，运行 `cargo dev cross-probe` 两次，生成 COFF 对象并链接控制台与内核 PE32+ 映像，两次产物逐字节一致。验证了真实导入、两个子系统及非零入口，并检查驱动校验和与空签名目录。核验两个官方包的 SHA-512 和提取库摘要。在路径含空格的迁移副本中，分别验证库缺失和摘要不符时失败，恢复获批库后从工具子目录复验通过。映像和微软输入均留在忽略目录。本阶段未运行任何 Windows 程序或驱动。

## PR 004 验证

Windows Server 2022 x64 实测覆盖 CIM、事件日志、Job Object、AppContainer 文件授权与撤销、本机 MCP 子进程和三个上游组件的离线 WebView2 渲染。这三个组件是 Amicro、Glasswork 和 shadcn-admin。UI Moments 是后来指定的，不属于这次验证。Linux 复验覆盖工作区、两个链接探针、本机协议、依赖查找和上游组件。所选依赖仅用于临时研究。指标、控件、原始运行链接及限制见[平台报告](../architecture/PLATFORM_FEASIBILITY.md)。

Phase 0 验收范围为实测工具链、已生效的合并门禁和可行性探针。三个工作流均在 PR 004 的实际合并提交上通过。后续阶段的产品及客户端验证见 AS-001 和 AS-002。[Linux CI](https://github.com/zemeng5208/winstrata/actions/runs/45969082288) · [Windows 可行性](https://github.com/zemeng5208/winstrata/actions/runs/45969082284) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45969082364)

## PR 005 验证

在提交 `995d148` 的候选上，Linux 通过了 11 个库测试和 2 个集成测试；Windows Server 2022 x64 还通过了第 14 项真实系统日志往返测试。第二次查询按记录号核对了同一条记录的提供方和原生时间。真实 Node 子进程核验了 PID，Rust 和 Node 交换事件和错误数据，并保留超出 JavaScript 安全整数范围的精度。自审发现默认解码可接受位置数组或数字枚举标签；增加对象与标签检查后，原复现用例在两个系统均通过。两种语言的文档共 6 个 JSON 代码块均通过协议解码、编码和再解码。Linux 另对 Windows MSVC x64 目标执行了测试代码类型检查。[Linux 工作区](https://github.com/zemeng5208/winstrata/actions/runs/45971619572/job/140413162125) · [Windows 协议测试](https://github.com/zemeng5208/winstrata/actions/runs/45971619572/job/140413162795)

合并后复验了工作区、Windows 协议和平台探针。两项必需状态检查及最新基线要求仍生效。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/45972348949) · [Windows 平台](https://github.com/zemeng5208/winstrata/actions/runs/45972349084) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45972348858)

## PR 006 验证

在候选代码 `b3f56ab` 上，Linux 通过 21 项 Core 测试，Windows Server 2022 x64 通过 20 项 Core 测试。两个平台也通过原有协议测试。Windows 以实际受限令牌读取获准的对照文件，访问用户私有文件时被拒绝；测试还覆盖当前 SID、NTFS 权限、联接点、大小写别名和命名数据流。两端验证会话锁随进程退出释放、配置损坏或版本不支持时保留原文件，以及迁移后重读文件并保留原目录。[Linux 工作区](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947697) · [Windows 工作区](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947209)

Windows 早期候选在替换配置文件时遇到共享冲突，测试也发现长时间锁定公共祖先会影响同级目录更名。修复后，持久会话只持有定位锁文件。NTFS 回归确认私有目录保持固定、普通同级目录仍可改名。缺盘测试使用系统报告未挂载的盘符；空间不足通过真实可用容量与超额写入预算触发，未填满物理磁盘。开发环境还通过两个 Linux 交叉链接探针及 Core 的 rustfmt 检查。整个工作区的格式检查仍报告早于此 PR 的开发工具源码排版差异。Windows 10/11 与 ReFS 的行为尚未实测。

合并后，本地 Git 确认父提交 `14a8ec6b9fda65c8bea3fcaf9d8af1093c830d98` 与 `4fbf9d64bd15aa3236f4ffad0a987a035304b3d7`，文件树为 `9cd3c33c49919c7e82f73824f9e5581148d5ff62`。该提交上的[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/45978807885)和[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45978807889)均成功。加密迁移仍属于后续计划。

## PR 007 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`cargo test --workspace --locked` 通过 27 项 Core 测试、11 项协议库测试和 2 项协议集成测试。新增测试经由调度器与总线发布协议事件，覆盖连续投递、准入等待、满队列拒绝、合并后的 `lost` 与 `filtered` 缺口、跨批次空洞、重复序号、优先级、合作式取消、超时信号、panic 隔离、订阅上限和线程汇合。Linux 确认汇合后的线程 ID 不再带有该调度器的线程名。该检查记录线程启动时间，因此被复用的线程号不算泄漏，并最多等待两秒让内核删除任务项。Release 在 39.925 毫秒内投递 20,000 条观测，约每秒 501,000 条，且无丢失。该测试的 Debug 运行处于 10 秒界限内。`cargo build --locked -p winstrata-core` 没有警告。锁文件只把既有的 `winstrata-protocols` 加入 Core，没有新增外部包。

GitHub Actions 在 `58452bd` 的 Linux 工作区检查中，`unsubscribe_and_shutdown_release_queues_without_keeping_threads` 失败。当时 `live_threads` 已是 0，但汇合后立刻仍有一个线程号带有该调度器的名称。同一提交的 Windows 工作区检查通过，合并策略评估也通过。[Linux 失败记录](https://github.com/zemeng5208/winstrata/actions/runs/45982561210/job/140450010980) 修正后，本机连续八次 `cargo test --locked -p winstrata-core --lib -- --test-threads=16` 通过，其中包括线程释放测试。提交 `0dceae00c8693cd84c6c061538206233622a27da` 上，GitHub 的 Workspace、Linux 工作区和 Windows 工作区检查成功，`winstrata/merge-policy` 的说明为 “Merge order, blockers, and policy files checked”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/45983311774) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45983311774/job/140452443114) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45983311774/job/140452444036) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45983326195) 这里的 Windows 检查是 GitHub 工作区作业，不是 Windows 10/11 客户端、ReFS、加密迁移或已签名驱动测试。

当前 Node.js 为 v22.23.4，固定版本为 24.22.3，因此未运行 `cargo dev doctor`。verify 所调用的工作区测试命令已直接执行。本机尚未运行计划 007 的 Windows 测试。Windows 10/11 客户端、GUI 延迟、持续压力、动态预算、带认证的 IPC、ReFS 和加密迁移均未执行。E2E-08 与 E2E-15 仍待完成。

所有者将 PR #9 合并为 `3e0097a44f54d552662b39ab3621002ebce59505`，文件树为 `faf3878360e09dd679e0f2ebe9aacb019ae37d72`。该提交上的[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/45994424551)和[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45994424565)均成功。

## PR 008 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`cargo test --workspace --locked` 通过 28 项 Core 测试、6 项内核管理器测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。服务测试使用真实 Unix 套接字。它们拒绝 `gui`、`plugin` 和 `script` 的订阅，并在 Linux 进程尝试订阅时保持每个模块为 `idle`，同时检查身份、版本、重复键、未知驱动、多余字段、损坏的 JSON 和超过 16 KiB 的帧。服务库测试在 0.01 秒内结束，其中包括 64 次状态往返和随后的审计调用，处于该测试 5 秒界限内。审计页报告丢弃了 1 条记录，且不再保留最旧的 id。同一组内核和服务测试在 `RUSTFLAGS="-Dwarnings"` 下也通过。`cargo check --locked --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-service` 对 Windows 管道、令牌和服务控制管理器测试做了类型检查。这些测试没有执行。`CatalogHost` 返回 `image_absent`，不调用服务控制管理器。没有加载或卸载已签名驱动。锁文件只加入这两个路径包，没有新增外部包版本。

当前 Node.js 为 v22.23.4，固定版本为 24.22.3，因此未运行 `cargo dev doctor`。工作区测试命令已直接执行。

在提交 `4f7dbf1254b647e92d1b06110cc3f4dfe86c8a8d` 上，Linux 工作区检查通过，Windows 工作区检查失败。Windows 通过了 27 项 Core 测试、9 项内核测试和协议测试。这 9 项内核测试包括枚举现有驱动服务、拒绝启动指向不存在文件 `C:\Windows\Temp\WinStrata008-missing.sys` 的 `WinStrata008MissingImage`、删除该探针，以及拒绝受限令牌的 SCM 创建权限。四项服务管道测试失败。三个客户端在 `listen` 返回时管道尚不存在，因而得到 Win32 错误 2。第四项测试中，受限令牌被拒绝访问，随后的普通客户端在 200 毫秒等待关闭实例后得到 Win32 错误 232。[Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140503975068) · [Linux 通过](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140503975617) · [工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/45998537771/job/140504351262) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45998537937) 监听器现在会在返回前创建实例，并在轮询期间保持它打开。

在提交 `c056e32389f0e2a75ec0e1407d0e253a5cdde8ab` 上，Linux 工作区检查再次通过。Windows 管道测试已经连上，但在交换数据时失败。三个客户端看到流结束，或看到没有原生代码的传输错误。受限令牌被拒绝后，普通客户端再次得到 Win32 错误 232。客户端没有请求模拟权限，服务因此关闭管道而不是应答。客户端现在以 `SECURITY_IMPERSONATION` 打开管道。[第二次 Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506021647) · [第二次 Linux 通过](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506021252) · [第二次工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/45999133804/job/140506340654)

在提交 `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795` 上，Linux、Windows 和合并策略均成功。Linux 通过 28 项 Core 测试、6 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。Windows 通过 27 项 Core 测试、9 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。内核测试再次拒绝启动缺失映像，并拒绝受限令牌的 SCM 创建权限。服务测试在命名管道上交换了帧，受限令牌被拒绝访问该管道。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140507919189) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140507919585) · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/45999706617/job/140508248861) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45999704275) 该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端、交互式未提升 GUI，也不是在 Secure Boot 与 HVCI 启用时加载已签名驱动。`winstrata-service` 没有注册到服务控制管理器。没有加载或卸载已签名驱动。E2E-14 与 E2E-15 仍待完成。文件和注册表采集属于 PR 009。进程采集属于 PR 010。两者都已在 main 上。验收尚未完成。

所有者将 PR #12 合并为 `9f70e62a01bbedcdcbb09af956945eef2e23dcd5`。父提交为 `3e0097a44f54d552662b39ab3621002ebce59505` 与 `8eff3a84901eb430728b8d6d744a40d3d7e66155`。文件树为 `e745b6af56936bfc0971218cb9c692542122d940`。`8eff3a84901eb430728b8d6d744a40d3d7e66155` 包含 `fe4b59117f7b3948f2e1a6ecdcc181ab11ea9795`。

## PR 011 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`RUSTFLAGS="-Dwarnings" cargo test --workspace --offline` 通过了 31 项 Core 测试、13 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。新增测试打开真实环回 TCP 连接，写入一条 TLS 记录，并读取当前接口列表和连接表。它们要求同时看到环回和另一种接口、一个监听端点，以及本进程的推断出站和推断入站流。私有临时目录保持为空。另一项测试用 `create_new` 写入一个已标记报文，并证明默认策略和未标记调用都不创建文件。`cargo test --workspace --locked --offline` 通过了同样的计数。锁文件只给 `winstrata-kernel` 增加已经锁定的 `libc` 0.2.191 边，并给 `winstrata-core` 增加 `winstrata-kernel` 开发依赖边。没有 crate 版本变化。

未提权的现场测试记录 `capture_inaccessible`，因为 `AF_PACKET` 返回 `EPERM`。以 root 运行同一项已提交测试，在 0.42 秒内通过，这段时间就是采样等待。在删除临时断言之前，另一次 root 运行要求客户端帧被分类为 `tls-record-header`，同样在 0.42 秒内通过。该断言不在已提交测试中，因此 CI 可以记录采样缺口而不是失败。root 结果是本机证据，不是 CI 结果。

`RUSTFLAGS="-Dwarnings" cargo check --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-core -p winstrata-service -p winstrata-protocols` 完成了 Windows 连接表、适配器和原始套接字代码的类型检查。这些测试没有在本机执行。当前 Node.js 为 v22.23.4，固定版本为 24.22.3，因此未运行 `cargo dev doctor`。

在提交 `fcb7e3d61881a87e05d92f76846df86d6fdd7778` 上，GitHub Linux 工作区检查通过，Windows 工作区检查失败。Windows Server 2022 运行了 `cargo test --locked --workspace`。Core 进入现场交换后，`Observer::collect` 返回 Winsock 错误 10022（`WSAEINVAL`）。未绑定的 `SOCK_RAW` 在 `recv` 时返回该错误，于是连接表在测试读取之前被丢弃。汇总的工作区检查随后因为 Windows 失败而失败。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560322) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560835) · [工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533943936) 修正会把原始套接字绑定到一个非环回 IPv4 地址，并把采样错误留在缺口列表中。该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端，也不是已签名驱动加载。

在提交 `ab01883653187bbebd5e9197a80a92b784d89e36` 上，Linux 工作区检查、Windows 工作区检查和汇总的工作区检查均通过。拉取请求作业检出的是 `GITHUB_SHA`。这次事件中它是合并提交 `9cbde2c6364482b17a9006da2b9ac7b52e9f15f0`，父提交为 `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` 与 `ab01883653187bbebd5e9197a80a92b784d89e36`，文件树 `1438ea55d6b733baf93ac4a87ef3a9e5972a0b51` 与分支头相同。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 30 项 Core 测试、15 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。两项现场网络测试都通过，其中包括上一头失败的 Core 测试。内核现场测试度过了采样等待。日志没有打印当时记录的是 TLS 记录还是采样缺口；这次环回交换对 Windows 原始套接字不可见，因此不把该次运行说成已观察到加密。服务测试再次拒绝受限令牌打开管道，内核测试再次拒绝启动缺失映像。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140535599347) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140535599069) · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/46007891774/job/140536000163)

发布的提交状态 `winstrata/merge-policy` 在 `fcb7e3d61881a87e05d92f76846df86d6fdd7778` 上失败，说明是 “Plan 009 must merge before plan 011”。[第一次策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46007292445) 同一状态在 `ab01883653187bbebd5e9197a80a92b784d89e36` 上再次失败，说明同样是 “Plan 009 must merge before plan 011”。两次的工作流检查 “Evaluate merge policy from main” 都成功；以状态上下文为准。[第二次策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46007911416) 这些说明早于计划 009 的合并。计划 010 其后已经合并。本计划没有绕过这道门禁。没有运行 Windows 10/11 客户端、HVCI、已签名 `strata-net.sys` 加载、拓扑、发现和 PCAPNG 导出。未标记连接元数据没有落盘。E2E-04 未完成。没有加载已签名驱动。

在提交 `65c39fe2f27444a21eb7c132b0acf24beeaf5595` 上，Linux 工作区检查、Windows 工作区检查和汇总的工作区检查均通过。拉取请求作业检出的是 `GITHUB_SHA`。这次事件中它是合并提交 `af2a472294fca8efdceb888b347feedc8b40852d`，父提交为 `8fe3014846605a726249f64d58eaca9362eaacd4` 与 `65c39fe2f27444a21eb7c132b0acf24beeaf5595`，文件树 `424babfc6bb83c1fca26ed2a966db3a47254e739` 与分支头相同。Linux 通过 40 项 Core 测试、20 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 41 项 Core 测试、22 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。两项现场网络测试都通过。三项 Windows 文件和注册表测试再次通过，包括真实文件的创建、重命名和删除，以及一个易失的 HKCU DWORD。`SourceFailure` 缺口没有被当成成功。内核现场测试度过了采样等待。日志没有打印当时记录的是 TLS 记录还是采样缺口；这次环回交换对 Windows 原始套接字不可见，因此不把该次运行说成已观察到加密。内核测试再次拒绝启动缺失映像。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554172239) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554171840) · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/46013354975/job/140554788086)

发布的提交状态 `winstrata/merge-policy` 在 `65c39fe2f27444a21eb7c132b0acf24beeaf5595` 上失败，说明是 “Plan 010 must merge before plan 011”。工作流检查 “Evaluate merge policy from main” 成功。以状态上下文为准。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46013406302) 该说明出现在计划 010 合并之前。本计划没有绕过这道门禁。该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端，也不是 HVCI 或已签名 `strata-net.sys` 加载。E2E-04 未完成。未标记连接元数据没有落盘。`CatalogHost` 仍然返回 `image_absent`。没有加载已签名驱动。

在提交 `34385e9ad0c097d236dc2fce3a2bb675bd4042cb` 上，Linux 工作区检查通过，Windows 工作区检查失败。拉取请求作业检出的是 `GITHUB_SHA`。这次事件中它是合并提交 `5ac2c9a51b9d2def92f396181afa9dd88932a93a`。Windows Server 2022 运行 `cargo test --locked --workspace`。Core 通过 45 项测试，包括两项现场网络测试和三项文件与注册表测试。内核测试 23 项通过、1 项失败。`service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 创建了 `WinStrata008MissingImage`，`StartService` 失败，`DeleteService` 成功，但下一次 `OpenServiceW` 仍能打开该探测服务，同时 `service_control_manager_lists_existing_driver_services` 正在枚举驱动。测试以 “probe service still exists” 失败。汇总的工作区检查因 Windows 失败而失败。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018382) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018902) · [工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561538349) 删除检查现在最多等待 2 秒，直到出现 `ERROR_SERVICE_DOES_NOT_EXIST`；探测服务仍在时测试仍然失败。该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端，也不是已签名驱动加载。这次修正尚未在 Windows 上执行。

在提交 `e0abe645789b1f32173612d22ce4459d42191dee` 上，Linux 工作区检查、Windows 工作区检查和汇总的工作区检查均通过。拉取请求作业检出的是 `GITHUB_SHA`。这次事件中它是合并提交 `dd320140c986bf2404822b4b4e5722adfb223e46`，父提交为 `145617f466fbb446085ec237a0593da50422e5d7` 与 `e0abe645789b1f32173612d22ce4459d42191dee`，文件树 `96a0bd60d5e0b101c309d24c2c62c42ff77e2b8e` 与分支头相同。Linux 通过 44 项 Core 测试、23 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 45 项 Core 测试、24 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。两项现场网络测试都通过。三项 Windows 文件和注册表测试通过。`service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 在关闭探测句柄后最多等待 2 秒并得到 `ERROR_SERVICE_DOES_NOT_EXIST`，测试通过。进程树测试通过。日志没有打印当时记录的是 TLS 记录还是采样缺口；这次环回交换对 Windows 原始套接字不可见，因此不把该次运行说成已观察到加密。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564015455) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564014932) · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/46016249107/job/140564426419)

发布的提交状态 `winstrata/merge-policy` 在 `e0abe645789b1f32173612d22ce4459d42191dee` 上成功。说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46016285056) `792117c4f948ff6c3fe8e5ef161e12d8699ddf26` 最多等待 5 秒。它发布的说明同样是 “Merge order, blockers, and policy files checked”。[较早的策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46016008053) 上面记录的是 2 秒上限。该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端，也不是 HVCI 或已签名 `strata-net.sys` 加载。E2E-04 未完成。未标记连接元数据没有落盘。`CatalogHost` 仍然返回 `image_absent`。没有加载已签名驱动。

## PR 012 验证

在 Linux 6.12.113+ x86_64、Rust 与 Cargo 1.100.0、4 个 Intel Xeon 虚拟 CPU 上，`cargo test --locked -p winstrata-core --lib -- --test-threads=8` 通过 35 项 Core 测试，其中 7 项是混合存储测试。`cargo test --locked --workspace -- --test-threads=8` 同时通过这 35 项、11 项协议库测试和 2 项协议集成测试。`cargo build --locked -p winstrata-core` 没有警告。`cargo check --locked --target x86_64-pc-windows-msvc -p winstrata-core` 完成 Windows 类型检查，没有运行 Windows 测试，也没有链接 Windows 程序。

混合存储测试实际写入并读回对象、关系、事件、时序、带风险标签的 PCAPNG 抓包和快照元数据。分段测试把分段上限设为 256 字节。索引测试确认载荷标记在目录树中只出现一次，日志不保存第二份正文。容量测试比较六个目录的普通文件长度。损坏测试改写已提交载荷中的标记，同进程查询返回 `InvalidData` 且不返回正文；重新打开后该提交被回退（`rolled_back_commits` 至少为 1），更早的对象仍在，文件中不再保留损坏标记。实现会把失败提交之后、日志里尚未应用的完整帧一并回退；这次测试没有在损坏提交之后再写入另一个成功提交。截断的日志尾部和截断的分段尾部在重新打开时被截掉，`rolled_back_commits` 为 0。没有标签的抓包在写入前被拒绝，抓包目录保持为空。保留天数会保存并在重新打开后读回，测试数据没有被删除。重复事件序号和失败批次不会增加已提交字节。把日志改为不可写后，`commit_hybrid` 返回拒绝访问，会话进入 `NeedsDirectory` 并停止实时模式；恢复权限并重新选择目录后，先前对象仍在，被拒绝的对象不在。总线投递的事件可以由调用方写入并再次读出。迁移复制该记录，源目录仍然保留它。

Release 构建中，一次提交写入 2000 条事件耗时 17 毫秒，测试界限为 30 秒。同一测试的 Debug 运行耗时 145 毫秒。这是一次提交和一次同步，不是持续写入测量。`reserve(u64::MAX)` 通过既有容量检查返回空间不足，没有填满物理磁盘。本机没有 `tshark`、`tcpdump` 或 `editcap`，外部 PCAPNG 工具没有运行；测试只检查节头魔数 `0x0A0D0D0A` 并用库内解析器回读包字节。

当前 Node.js 为 v22.23.4，固定版本为 24.22.3，因此本机没有运行 `cargo dev doctor` 或 `cargo dev verify`。verify 所调用的 `cargo test --locked --workspace` 已直接执行。锁文件没有新增外部包。本机没有运行 Windows 测试。Windows 10/11 客户端、ReFS、加密、E2E-05、E2E-09 和 E2E-10 均未执行。

提交 `dfe59001d1647d8093fe8a90881efdc9a397f045` 上，GitHub 的 Workspace、Linux 工作区和 Windows 工作区检查成功。Linux 作业运行仓库的工作区脚本。Windows Server 2022 作业运行 `cargo test --locked --workspace` 并成功；不可写日志那一项只在 Linux 编译。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/45998179293) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45998179293/job/140502774850) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45998179293/job/140502775240)

提交 `53408d7e2ba450b5cacc15923c513f9fc9e1881b` 只补充了上述记录。它的 Linux 工作区检查成功，Windows 工作区检查失败：`writes_query_segments_index_and_capacity` 在 `Hybrid::create` 返回 Windows 错误 1305，说明为 “The revision level is unknown.”。同一测试在前一个 Windows 作业中通过。Workspace 检查因 Windows 失败而失败。`winstrata/merge-policy` 的说明仍为 “Plan 008 must merge before plan 012”。[失败的工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/45998553679) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504031911) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504032301) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45998573050)

`53408d7e2ba450b5cacc15923c513f9fc9e1881b` 与 `dfe59001d1647d8093fe8a90881efdc9a397f045` 的 Rust 代码相同，因此这不是那次文档提交引入的回归。同一次 Windows 进程里其余混合存储创建都通过了，失败的是其中一次 `Hybrid::create`。返回的 1305 说明为 “The revision level is unknown.”，这是安全描述符修订暂时无法读取，不是 DACL 条目比较失败；条目不符会返回拒绝访问。`ae67295c44f077e60f1de19d509d65e11c9a9fda` 把重试放在 `FileIdInfo` 上，而该查询发生在安全描述符检查之后，所以那次重试覆盖不到这次错误。该提交的 Linux、Windows 和 Workspace 检查仍然成功，33 项 Windows Core 测试里包含原先失败的那一项；`winstrata/merge-policy` 仍是 “Plan 008 must merge before plan 012”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/45999114566) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999114566/job/140505957251) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999114566/job/140505958054) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45999134216)

随后的修正在创建私有目录和重新读取安全描述符时，只对 1305 最多重试四次。所有者和 ACE 的原有拒绝条件不变。该修正 `5243b91d50948f89d92635adb7a02f169f89c54f` 的 Linux、Windows 和 Workspace 检查成功。Windows Core 测试 33 项全部通过，其中包含原先失败的 `writes_query_segments_index_and_capacity`。`winstrata/merge-policy` 仍是 “Plan 008 must merge before plan 012”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/45999546267) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/45999546267/job/140507373140) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/45999546267/job/140507373627) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/45999573630)。Windows 10/11 客户端、ReFS、加密、E2E-05、E2E-09 和 E2E-10 均未执行。

合并 main `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` 后，提交 `3a4136ece12b511b225812cad51b42d64ffd4649` 的 Linux 工作区检查通过。Windows 上混合存储 Core 测试为 33 项通过、0 项失败。Windows 失败在 `scm::service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed`，位置 `kernel/src/scm.rs:234`，说明为 “probe service still exists”。内核测试 8 项通过、1 项失败。`kernel/src/scm.rs` 与 main 相同，该测试在 main 上通过。`DeleteService` 已成功且句柄已关闭，但 `OpenServiceW` 立刻仍能打开 `WinStrata008MissingImage`。检查现在最多等待两秒，期间打开的句柄会关闭，最终仍要求条目不存在且错误为 `ERROR_SERVICE_DOES_NOT_EXIST`。测试没有跳过，也没有接受残留服务。提交 `804576c7e64fe13685982a59f59e1ad8cb8257cf` 的 Linux、Windows 和 Workspace 检查成功。Windows 内核测试 9 项通过、0 项失败，其中包括 `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed`。Windows Core 测试仍是 33 项通过、0 项失败。该提交在 2026-11-27T13:12:06Z 发布的 `winstrata/merge-policy` 说明是 “Plan 009 must merge before plan 012”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46005008401) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46005008401/job/140525861744) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46005008401/job/140525862091) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46005031606)。先前的 Windows 失败是 [作业 140524531045](https://github.com/zemeng5208/winstrata/actions/runs/46004612235/job/140524531045)。

提交 `9aa4a889493cf32942b4160b53a158bccb5bdc08` 的 Linux、Windows 和 Workspace 检查成功。工作流检出的是 GitHub 合并提交 `810f3bdcdf1b90d56bf5a9406e53f9abb4477af8`，它的文件树与这个头相同。Windows Server 2022 通过 44 项 Core 测试、16 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。`windows_file_watch_reports_real_changes_without_content` 创建、重命名并删除了真实文件。`windows_registry_watch_reports_exact_values` 报告了准确的注册表值。`SourceFailure` 没有被当成成功的文件事件。内核测试包含 `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed`，它仍然要求 `ERROR_SERVICE_DOES_NOT_EXIST`。该提交在 2026-11-27T14:09:26Z 发布的 `winstrata/merge-policy` 说明是 “Plan 010 must merge before plan 012”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46013292016) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013292016/job/140553958840) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013292016/job/140553959197) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46013321543)。这个 Windows 作业是 Windows Server 2022。Windows 10/11 客户端、ReFS、加密、外部 PCAPNG 工具、E2E-05、E2E-09 和 E2E-10 均未执行。

提交 `5438a0638029451b413414920a3a16a93c943919` 的 Linux、Windows 和 Workspace 检查成功。工作流检出的是 GitHub 合并提交 `66a0638d01069f95624a0f2e9b9a135ed535fe3e`，它的文件树与这个头相同。Linux 通过 48 项 Core 测试、16 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。Windows Server 2022 通过 48 项 Core 测试、18 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。`windows_file_watch_reports_real_changes_without_content` 创建、重命名并删除了真实文件。`windows_registry_watch_reports_exact_values` 报告了准确的注册表值。`windows_registry_failure_leaves_the_file_watch_running` 在注册表键缺失时保持文件监视继续运行。`SourceFailure` 没有被当成成功的文件事件。`service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 仍然要求 `ERROR_SERVICE_DOES_NOT_EXIST`。提交状态 `winstrata/merge-policy` 为失败。其在 2026-11-27T14:21:55Z 发布的说明是 “Plan 011 must merge before plan 012”。工作流检查 “Evaluate merge policy from main” 成功完成，并写入了该状态。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46015210229) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46015210229/job/140560472914) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46015210229/job/140560473492) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46015228164)。该说明是路线图顺序门禁，不是工作区测试失败。Windows 10/11 客户端、ReFS、加密、外部 PCAPNG 工具、E2E-05、E2E-09 和 E2E-10 均未执行。

提交 `b6481384b0796c1dccd526202613036cba346c69` 的 Linux 工作区检查成功，Windows 工作区检查失败。工作流检出的是 GitHub 合并提交 `589045bd100c7bb15b8aff43890b12357f1f1d39`，它的文件树与这个头相同。`hybrid::tests::measured_event_batch_round_trips` 在 `Hybrid::create` 返回 Windows 错误 1336，说明为 “The access control list (ACL) structure is invalid.”。同一次进程里其余混合存储创建都通过了，包括 `writes_query_segments_index_and_capacity`。文件监视、注册表监视、注册表失败、网络和进程测试通过。内核和服务测试没有运行，因为 Core 在这次失败处停止。1336 来自安全描述符读取，发生在所有者和 ACE 比较之前。所有者和 ACE 不符仍返回拒绝访问，并且不会重试。同一次读取现在对 1305 和 1336 最多重试四次；错误如果持续存在，仍会返回。提交 `b6481384b0796c1dccd526202613036cba346c69` 的状态 `winstrata/merge-policy` 为成功。其在 2026-11-27T15:01:37Z 发布的说明是 “Merge order, blockers, and policy files checked”。该头的 Windows 工作区检查失败，所以它不是审查头。[失败的工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46021115653) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685037) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685441)。

提交 `31f15a72cc2ff4d63136caa8517dd64a448a0001` 的 Linux、Windows 和 Workspace 检查成功。工作流检出的是 GitHub 合并提交 `70ccbfb5a9ba8a0296c83cbea86e847278166552`，它的文件树与这个头相同。Linux 于 2026-11-27T15:05:09Z 完成，通过 51 项 Core 测试、23 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。Windows Server 2022 于 2026-11-27T15:05:57Z 完成，通过 51 项 Core 测试、24 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。`measured_event_batch_round_trips` 通过。`windows_file_watch_reports_real_changes_without_content` 创建、重命名并删除了真实文件。`windows_registry_watch_reports_exact_values` 报告了准确的注册表值。`windows_registry_failure_leaves_the_file_watch_running` 在注册表键缺失时保持文件监视继续运行。`SourceFailure` 没有被当成成功的文件事件。`service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 仍然要求 `ERROR_SERVICE_DOES_NOT_EXIST`。Workspace 检查在两个平台作业之后于 2026-11-27T15:06:04Z 完成。提交状态 `winstrata/merge-policy` 为成功。其在 2026-11-27T15:05:04Z 发布的说明是 “Merge order, blockers, and policy files checked”。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46021609862) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140582388769) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140582388175) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46021609862/job/140583101255) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46021644582)。这份记录自己的 Linux、Windows 和 Workspace 检查尚未返回，所以这份记录还不是审查头。Windows 10/11 客户端、ReFS、加密、外部 PCAPNG 工具、E2E-05、E2E-09 和 E2E-10 均未执行。

## 决策与技术假设

| ID | 状态 | 依据与后续 |
|---|---|---|
| ADR-000 | 所有者已确认 | 以 Apache-2.0 开放 `zemeng5208/winstrata`。初始提交包含许可证并予保留。后续材料带来实际 NOTICE 义务时增设。 |
| ADR-001 | 随 PR 000 生效 | 采用 `docs/` 和 `docs/zh-CN/` 双语关联文档、稳定计划及规范编号、统一工程记录和候选目录布局。 |
| ADR-002 | 所有者已确认 | 固定 Rust 与 Cargo 1.100.0、Node.js 24.22.3 LTS、pnpm 11.25.0。采用 Cargo 和 pnpm 根工作区，本阶段无第三方 Rust 或 JavaScript 软件包。 |
| ADR-003 | 所有者已确认 | 按各自工具许可，在本地开发环境使用官方 Microsoft WDK 与 Windows SDK x64 10.0.26100.6584 导入库验证 Linux 探针。 |
| ADR-004 | 所有者已确认 | 以初版事件、对象、错误及版本契约启动 Phase 1。使用启用 `derive` 的 `serde` 1.0.229、`serde_json` 1.0.154 及其锁定的间接依赖进行 JSON 编解码。[协议契约](../architecture/PROTOCOLS.md) |
| ADR-005 | 所有者已确认 | Windows 以当前令牌 SID 隔离数据，默认使用 D 盘。Local AppData 保存位置指针和会话锁。固定 windows-sys 0.61.2、windows-link 0.2.1 与 Linux 开发依赖 libc 0.2.191。三者均为 MIT OR Apache-2.0；2026-11-27 的 OSV 查询未返回已知公告。[存储接口](../architecture/CORE-STORAGE.md) |
| ADR-006 | 所有者已确认 | 2026-11-27，所有者把 UI Moments（`guanmo-ai/ui-moments`）指定为额外的指定 UI 来源。三个内置主题保持不变。这次指定复用已有的交互组件和动效。它不批准 Fluent UI 或 Astryx 作为产品依赖，不启动计划 016，也不取代计划 004 对 Amicro、Glasswork 和 shadcn-admin 的测量。UI Moments 在集成前仍需要同样的来源、许可证、WebView2 和性能审查。[前端标准](../architecture/FRONTEND.md#section-9)。[OI-009](OPEN_ITEMS.md#oi-009) |
| ADR-007 | 已生效 | 2026-11-28，所有者决定 GUI 必须可替换，并且官方 GUI 必须保留四个来源、三套主题和来源追踪。规则是 [AG-64](../AGENTS.md#ag-64)，指定为计划 053，紧接 014 之后。所有者将它合并为 `90601459c3662a586cc335c234315d54b20422be`。它不选定技术栈。015 和 016 的直接依赖格不写 053。[来源登记](GUI_SOURCES.md)。[OI-036](OPEN_ITEMS.md#oi-036)。 |
| AS-001 | 部分已验证 | Linux 已链接两个 x64 探针。计划 008 和 011 都没有增加 INF/CAT 包，也没有加载已签名驱动。在启用 Secure Boot 与 HVCI 的 Windows 上做代表性加载和卸载仍待完成。PR 050 需验证完整 Linux 交叉构建。 |
| AS-002 | 部分已验证 | [平台报告](../architecture/PLATFORM_FEASIBILITY.md)记录 Server 2022 探针结果。后来的 Windows Server 2022 作业已经执行计划 008 的令牌、管道和 SCM 拒绝检查。计划 015 已在 Linux 运行语言隔离。它的 Windows 容器测试尚未运行。普通用户 GUI 仍属于 PR 016，持续性能属于 PR 048，Windows 10/11 客户端属于 PR 049。 |
| AS-003 | 待决策 | 确认计量与清理语义、无标记元数据留存、WebView2 主题、Windows 支持和性能方法。见[待决事项](../roadmap/PLAN.md#section-19)。计划 011 不持久化未标记连接元数据。 |
| AS-004 | 已记录的约束 | 计划 007 的工作者池使用 Rust 标准库，因为尚未批准异步运行时包。更换运行时须单独决定依赖。[Core 运行时](../architecture/CORE-RUNTIME.md) |
| AS-005 | 已记录的限制 | 服务认证的是操作系统用户，不是进程角色。以服务所有者身份运行的进程可以发送角色 `core`。`GuiClient` 只提供状态查询，服务端拒绝 `gui`、`plugin` 和 `script` 的订阅、释放和审计。Linux 语言插件不能打开套接字，因此到不了该端点。未进入沙箱的同一用户进程仍然可以。[服务 IPC](../architecture/SERVICE-KERNEL.md) |
| AS-006 | 已记录的限制 | 计划 009 在用户进程中使用 `ReadDirectoryChangesW` 和 `RegNotifyChangeKeyValue`。这些 API 不报告变更时刻的精度，也不报告操作进程，因此省略 `precision_ns` 和进程字段。没有加载已签名的 minifilter 或注册表回调。该限制不禁止以后经批准的内核回调。[文件与注册表采集](../architecture/FILE-REGISTRY.md) |
| AS-007 | 已记录的限制 | 计划 010 对进程采样。只在两次采样之间出现并退出的进程不是事件，跟踪器也不为它编造序号缺口。退出时间是采样时间。ETW、内核回调、命令行和服务停止记录不属于本计划。计划 010 分支最初把这项限制记为 AS-006；main 上的 AS-006 已经属于计划 009。[进程来源](../architecture/PROCESS.md) |
| AS-008 | 已记录的约束 | 计划 012 没有引入 SQLite 或其他新包。结构化对象、事件、时序、快照和抓包使用版本化分段，索引只保存位置和 CRC。换成 SQLite 须单独决定依赖。已合并的计划 010 记录已经使用 AS-007，因此这条约束记为 AS-008。[Core 存储](../architecture/CORE-STORAGE.md) |
| AS-009 | 已记录的约束 | 计划 013 使用操作系统的 AES-256-GCM 和 PBKDF2-HMAC-SHA256。Linux 调用 OpenSSL 3 的 `libcrypto.so.3`。Windows 调用 CNG。没有增加密码学包。可迁移的保险库不使用 DPAPI，因为那份密文绑在一个 Windows 配置文件上。[Core 存储](../architecture/CORE-STORAGE.md) |

## 错误与交接

完整字段在[全局错误登记](ERRORS.md)和模块登记中。本表是索引，不能代替那些记录。

| ID | 状态 | 发现、影响与复验 |
|---|---|---|
| ERR-000 | 已解决 | 2026-11-27，GitHub HTTPS 开发分支推送返回 403，个人账号下无覆盖该仓库的安装。所有者配置后，开发分支推送试运行成功。 |
| ERR-001 | 所有者配置后已解决 | 集成创建规则集返回 403。所有者保存保护规则，随后查询分支、规则集及有效规则已确认启用。集成仍缺设置权限。 |
| ERR-002 | Linux 工作区已解决 | PR 001 预检发现 PATH 缺少 Rust 与 Cargo。验证 Rustup 安装器校验和后，将已批准的官方工具链安装至项目的忽略目录。工具版本与真实构建均通过验证。 |
| ERR-003 | 已解决 | 所选 x64 WDK 导入库未导出 `KeQueryInterruptTime`，第一次内核映像链接失败。检查归档后改用文档所列的真实导出 `KeQueryTimeIncrement`，重跑两项探针和 PE 检查。 |
| ERR-004 | 已在 PR 004 复验并关闭 | PR 003 合并时策略检查失败，当时仅强制 Workspace checks，最新基线选项关闭。PR 004 的送审提交 `1788410` 通过两项检查。生效规则已要求 `Workspace checks`、`winstrata/merge-policy` 以及分支保持最新，两项检查的来源均为 GitHub Actions，绕过名单为空。[PR 003 策略失败](https://github.com/zemeng5208/winstrata/actions/runs/45964752411) · [PR 003 主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/45965182726) · [PR 004 策略通过](https://github.com/zemeng5208/winstrata/actions/runs/45968732577) · [生效规则](https://api.github.com/repos/zemeng5208/winstrata/rules/branches/main) |
| ERR-005 | 已解决 | main `a2471d5` 上 `real_process_tree_pid_lifecycle_and_dedup` 在 `core/src/process.rs:905` 失败。计划 052 保留退出断言并等到完整采样。合并提交 `004974215e239f96160b47d3eef40a84c316e802` 的 Windows 工作区检查通过。[ERR-013](modules/core.md#err-013) 是同一次缺陷。[Core](modules/core.md#err-005) |
| ERR-006 | 已解决 | 头 `d180ae5` 发布的 `winstrata/merge-policy` 是 “PR title and branch must identify a plan ID in the roadmap”，因为当时 main 的路线图没有 052。修复已在 main `0049742` 上，并且仍然拒绝删除或重排已有编号。该合并的 “Evaluate merge policy from main” 检查成功。[错误](ERRORS.md#err-006) |
| ERR-007 | 已解决 | 计划 011 在 `fcb7e3d` 上的 Windows `WSAEINVAL`。已在 `ab018836` 复测。[内核](modules/kernel.md#err-007) |
| ERR-008 | 已解决 | `DeleteService` 之后探测服务仍然存在。计划 011 和 012 合并前已复测。[内核](modules/kernel.md#err-008) |
| ERR-009 | 已解决 | 计划 012 在 `53408d7` 上的 Windows 错误 1305。已在 `5243b91` 复测。[Core](modules/core.md#err-009) |
| ERR-010 | 已解决 | 计划 012 在 `b6481384` 上的 Windows 错误 1336。已在 `31f15a72` 复测。[Core](modules/core.md#err-010) |
| ERR-011 | 已解决 | 计划 009 在 `83cd443` 和 `798b91f` 上的 Windows 文件监视失败。已在 `565599e` 复测。[Core](modules/core.md#err-011) |
| ERR-012 | 已解决 | 计划 013 在 `62b7bc1` 上的 Windows 备份 ACL 失败。已在 `36b5cd6` 复测。[Core](modules/core.md#err-012) |
| ERR-013 | 已解决 | 与 ERR-005 是同一次缺陷，不是第二个错误。[Core](modules/core.md#err-013) |
| ERR-014 | 已解决 | 计划 006 的 Windows 共享冲突。失败提交未知。已在 `b3f56ab` 复测。[Core](modules/core.md#err-014) |
| ERR-015 | 已解决 | 计划 005 的默认解码接受位置数组或数字标签。已在 `995d148` 候选上复测。[协议](modules/protocols.md#err-015) |
| ERR-016 | 已解决 | 计划 007 在 `58452bd` 上的 Linux 线程释放失败。合并前已复测。[Core](modules/core.md#err-016) |
| ERR-017 | 已解决 | 计划 008 在 `4f7dbf1` 和 `c056e32` 上的 Windows 管道失败。已在 `fe4b591` 复测。[服务](modules/services.md#err-017) |
| ERR-018 | 已解决 | 计划 017 在 `df34c74` 上把当前用户的 8.3 配置目录排除出范围。已在 `f4c95f2` 复测。[Core](modules/core.md#err-018) |

## PR 009 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`cargo test --workspace --locked` 通过 36 项 Core 测试、13 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。新增的 Core 测试解码文件通知、配对重命名、拒绝截断名称、比较注册表值、仅在 SDDL 能放入标识符时保留它、省略 `precision_ns`，并确认 Linux 订阅返回 `unsupported` 且不发布事件。新增的内核测试覆盖一次启动、归零停止、故障隔离、停止失败、64 个订阅上限、不支持的启动、丢弃会话和不安全细节文本。同一组 Core 和内核库测试在 `RUSTFLAGS="-Dwarnings"` 下通过。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-kernel -p winstrata-service` 完成了 Windows 监视器的类型检查。这些测试没有在本机执行。锁文件只把已有的 `winstrata-kernel` 路径包加入 Core，没有新增外部 crate 版本。Core 启用了已固定的 `windows-sys` 0.61.2 的 `Win32_System_Registry` 特性。

由于当前 Node.js 为 v22.23.4，固定引擎为 24.22.3，没有运行 `cargo dev doctor`。工作区测试命令是直接运行的。

本机 Linux 没有执行的 Windows 测试是 `windows_file_watch_reports_real_changes_without_content`、`windows_registry_watch_reports_exact_values` 和 `windows_registry_failure_leaves_the_file_watch_running`。它们创建、重命名和删除真实文件，拒绝子目录变化，在最后一次释放时停止，写入并删除易失的 HKCU DWORD，并在注册表键缺失时保持文件监视继续运行。没有故意撑满 16 KiB 文件缓冲区。没有加载已签名驱动。没有运行 Windows 10 和 Windows 11 客户端、Secure Boot、HVCI、E2E-02、进程归因和插件呈现。

在提交 `83cd44377fd4588c7706a6f227ca6e819a7e177e` 上，Linux 工作区检查通过，`winstrata/merge-policy` 报告“Merge order, blockers, and policy files checked”。Windows Server 2022 运行 `cargo test --locked --workspace`，`winstrata-core` 为 34 项通过、4 项失败。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533973394) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533972873) · [工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140534358882) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46007410135) `linux_and_invalid_scope_publish_nothing` 用 `/tmp/winstrata-009-unused` 调用 `open`。在 Windows 上该字符串不是绝对路径，因此 `open` 在订阅前返回 `collector_fault` / `invalid collection scope`。注册表断言同时要求 `registry.value_added`、证据 `t=4;a=11000000`，以及 JSON 中未转义的主体 `HKCU\...`。JSON 会转义反斜杠，所以即使字段正确，这个主体检查也不会成功。该失败本身不能证明 DWORD 事件不存在。两项文件测试都等到 8 秒截止，仍没有主体包含新建文件名的事件。`ReadDirectoryChangesW` 把字节数指针放在栈上。重叠完成可能在调用返回后写入该地址。现在改为传入空指针，并由 `GetOverlappedResult` 读取字节数。范围测试已拆开：每个宿主都拒绝相对目录和 `..\Software`，Linux 仍检查订阅返回 `unsupported` 且不发布事件。注册表断言改为比较事件类型、主体标识和证据字段。拆分之后，本机 Linux 用 `cargo test --workspace --locked` 通过 37 项 Core 测试、13 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。该修正已用 `RUSTFLAGS="-Dwarnings"` 针对 `x86_64-pc-windows-msvc` 做类型检查，尚未在 Windows 上执行。

在提交 `798b91ff5a394d6fec2820fe0142ecac873fcb35` 上，Linux 工作区检查通过，`winstrata/merge-policy` 再次报告“Merge order, blockers, and policy files checked”。Windows Server 2022 通过 36 项 Core 测试，包括 `invalid_scope_is_rejected` 和 `windows_registry_watch_reports_exact_values`。两项文件测试失败。它们只看到 `gap:SourceFailure`，没有看到新建文件。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537031986) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537032504) · [工作区失败](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537559877) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46008333018) 第一次 `ReadDirectoryChangesW` 把完成状态写进随后被移动的 `OVERLAPPED`。`GetOverlappedResult` 读到的是移动后的副本，因此真实目录变化被报成 `source_failure`，监视随之停止。重叠结构、字节数和缓冲区现在留在第一次调用使用的地址上。文件监视停止并不是因为注册表键缺失。

在提交 `565599ed4f6125fdfa737d4e83087027211879c2` 上，Linux 工作区检查、Windows 工作区检查和工作区检查均通过。`winstrata/merge-policy` 报告“Merge order, blockers, and policy files checked”。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 38 项 Core 测试、16 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。`windows_file_watch_reports_real_changes_without_content` 创建、重命名并删除了真实文件。`windows_registry_watch_reports_exact_values` 新增、修改并删除了易失的 HKCU DWORD，证据包含 `t=4;a=11000000`。`windows_registry_failure_leaves_the_file_watch_running` 在注册表键缺失时保持文件监视继续运行。内核测试再次拒绝启动缺失映像。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140539785857) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140539785271) · [工作区](https://github.com/zemeng5208/winstrata/actions/runs/46009118783/job/140540125932) · [合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46009138740) 该 Windows 作业是 Windows Server 2022。它不是 Windows 10/11 客户端，也不是在 Secure Boot 与 HVCI 下加载已签名驱动，也没有故意撑满 16 KiB 缓冲区。`precision_ns` 仍然省略。进程归因仍属于 PR 010。插件呈现仍属于 PR 021。E2E-02 仍待完成。没有加载已签名驱动。

所有者于 2026-11-27T14:01:49Z 将 PR #15 合并为 `8fe3014846605a726249f64d58eaca9362eaacd4`。父提交为 `9f70e62a01bbedcdcbb09af956945eef2e23dcd5` 与 `e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0`。`e3d6b609fc9c6b58cf30ebf33c4b3a51261abbf0` 包含 `565599ed4f6125fdfa737d4e83087027211879c2`。主分支工作流 [Linux、Windows 和工作区](https://github.com/zemeng5208/winstrata/actions/runs/46012223713) 与[合并策略](https://github.com/zemeng5208/winstrata/actions/runs/46012223697) 均成功。计划 011 写记录时，`8fe3014846605a726249f64d58eaca9362eaacd4` 的合并提交状态接口没有返回状态上下文，因此不为该提交声称发布说明。上面的验收限制仍然存在。计划 008 的已签名驱动加载和卸载、把 `winstrata-service` 注册到服务控制管理器、交互式未提升 GUI，以及 E2E-14 和 E2E-15 也仍待完成。测试宿主返回的 `ready` 不是已加载的驱动。

## PR 010 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`RUSTFLAGS="-Dwarnings" cargo test --workspace` 通过 32 项 Core 测试、9 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。新增测试读取真实进程表。一个真实子进程是本次测试进程的子进程，只有一条启动事件；第二次采样仍保持该身份；回收后只有一条退出事件。进程表中存在至少三个进程的链。这些事件发布到 Core 总线后序号连续，且没有记录丢失。内核采样包含当前进程映像、至少一条线程，以及名称含测试可执行文件的模块；两次采样的设备和启动标识相同。本机这次采样有 33 个进程、0 条服务行和 0 条服务事件，服务枚举可用。cgroup 树没有 `.service` 单元，因此服务测试确认没有创建 `process.service` 事件。PID 复用规则把两个真实启动时间先后放到同一个 PID 上。这是跟踪器输入，测试期间操作系统没有回收 PID。

`cargo check --target x86_64-pc-windows-msvc --tests -p winstrata-kernel -p winstrata-core -p winstrata-service` 在拒绝警告的条件下对 Toolhelp、注册表、服务控制管理器、管道和令牌测试做了类型检查。这次本机检查没有执行 Windows 测试。没有加载已签名驱动。由于当前 Node.js 是 v22.23.4，锁定版本是 24.22.3，没有运行 `cargo dev doctor`。工作区测试命令是直接运行的。锁文件把 `winstrata-kernel` 加到 Core，并把 `libc` 加到 kernel 包。这两个 crate 原本已锁定。没有新增外部包版本。

在头提交 `5bff80632ccdf9567d249fcdf8d526bd8f4065f9` 上，GitHub 记录的 Linux 工作区、Windows 工作区和 Workspace 检查均成功。这些作业执行的是测试合并 `a21f6c7964744bcf01642ca82edb64be5ab256e6`。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140531964285) 通过 32 项 Core 测试、9 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140531964652) 是 Windows Server 2022，版本 10.0.20348。它通过 31 项 Core 测试、11 项内核测试、11 项协议库测试、2 项协议集成测试、1 项实时系统事件测试和 7 项服务测试。`real_process_tree_pid_lifecycle_and_dedup` 与 `service_associations_are_indirect_and_deduplicated` 在该主机上通过。Windows 服务测试要求服务控制管理器枚举可用、至少有一个 Win32 服务进程、一条推断的 `service:` 事件，并且下一次采样不重复该事件。Cargo 把采样计数留在通过的测试输出里，因此这里不写服务行总数。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46006824539/job/140532328842) 在两个平台作业成功后通过。提交状态 `winstrata/merge-policy` 为失败。其发布说明是 “Plan 009 must merge before plan 010”。工作流检查 “Evaluate merge policy from main” 成功完成，并写入了该状态。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46006824031)。该说明是路线图顺序门禁，不是工作区测试失败，本 PR 不绕过它。已签名 `strata-proc` 加载、ETW、命令行、服务停止记录、Windows 10/11 客户端运行，以及 E2E-02 和 E2E-03 仍待完成。

在提交 `84e8d7b09360d118ce4e3b798a765540c7668eee` 上，分支已包含 main `8fe3014846605a726249f64d58eaca9362eaacd4`。工作区作业执行的是测试合并 `0290921eb516fb01c192a5f867f28504cd85d67e`。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554172168) 通过 41 项 Core 测试、16 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554171637) 是 Windows Server 2022，通过 42 项 Core 测试、18 项内核测试、11 项协议库测试、2 项协议集成测试、1 项实时系统事件测试和 7 项服务测试。进程树、PID 生命周期、服务间接事件和去重测试通过，`windows_file_watch_reports_real_changes_without_content`、`windows_registry_watch_reports_exact_values` 和 `windows_registry_failure_leaves_the_file_watch_running` 也通过。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46013354816/job/140554529820) 在两个平台作业成功后通过。提交状态 `winstrata/merge-policy` 为成功。其发布说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46013377149)。已签名 `strata-proc` 加载、ETW、命令行、服务停止记录、Windows 10/11 客户端运行，以及 E2E-02 和 E2E-03 仍待完成。

所有者将 PR #13 合并为 `145617f466fbb446085ec237a0593da50422e5d7`。父提交为 `8fe3014846605a726249f64d58eaca9362eaacd4` 与 `788440e421a78a95424a8d828cc914111cd985b4`。主分支工作流 [Linux、Windows 和工作区](https://github.com/zemeng5208/winstrata/actions/runs/46014395187) 与[合并策略工作流](https://github.com/zemeng5208/winstrata/actions/runs/46014395234) 均成功。更新本记录时，`145617f466fbb446085ec237a0593da50422e5d7` 的提交状态接口没有返回上下文，因此不为该提交声称发布说明。已签名 `strata-proc` 加载、ETW、命令行、服务停止记录、Windows 10/11 客户端运行，以及 E2E-02 和 E2E-03 仍待完成。

## PR 013 验证

在 Linux x86_64、Rust 1.100.0 上，`cargo test --locked --workspace` 通过 59 项 Core 测试、23 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。新增测试启用加密，拒绝过短口令和已经有记录的存储，确认明文标记和口令不出现在用户目录和备份包中，锁定后读取失败而实时提交仍然成功，拒绝错误口令，修改口令，轮换数据密钥，迁移目录后在新位置解密且源目录仍在，然后恢复完整包及其增量包。伪造的 `../` 包在写出文件之前被拒绝。改动包内一个字节会使校验失败。自动锁定挡住下一次读取，提交仍然可以写入。

`cargo check --locked --tests --target x86_64-pc-windows-msvc --workspace` 对 Windows CNG 路径做了类型检查。它没有执行这些测试。当前 Node.js 是 v22.23.4，锁定版本是 24.22.3，因此没有运行 `cargo dev doctor` 和 `cargo dev verify`。工作区测试命令是直接运行的。`Cargo.lock` 没有变化。唯一的依赖编辑是启用已经锁定的 `windows-sys` 0.61.2 特性 `Win32_Security_Cryptography`。没有新增包版本。Linux 链接 OpenSSL 3.0.13 的 `libcrypto.so.3`。这个内核没有 AF_ALG。

在 `62b7bc1dde69cd793373e48abcdd8891e2a5c022` 上，拉取请求作业检出的是合并提交 `7194a17723440535cd880ddce353b38d1c6ce164`。父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与 `62b7bc1dde69cd793373e48abcdd8891e2a5c022`，文件树 `207de4a0a7ef7945f63ae734f064537345e6f60d` 与该头相同。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824466) 成功。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824049) 是 Windows Server 2022，版本 10.0.20348。它通过 58 项 Core 测试，`backup_and_restore_keep_ciphertext_integrity` 失败。篡改包是用默认 ACL 写出的，私有文件检查返回 `PermissionDenied`，校验值还没有机会返回 `InvalidData`。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140601291295) 因 Windows 失败而失败。已发布的 `winstrata/merge-policy` 说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46026990533)。篡改包现在改用与真实备份相同的私有文件创建，测试仍然要求 `InvalidData`。

在 `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd` 上，拉取请求作业检出的是合并提交 `f5f00dac8b669a033329d1703cfdeabf391681b6`。父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与 `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd`，文件树 `c36bd9afcd1c7d73d8698422e12423b4aa6f9bde` 与该头相同。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443948) 成功。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474) 是 Windows Server 2022，版本 10.0.20348。`cargo test --locked --workspace` 通过 59 项 Core 测试，其中包括 `backup_and_restore_keep_ciphertext_integrity`，以及 24 项内核测试、11 项协议库测试、2 项协议集成测试、1 项真实系统事件测试和 7 项服务测试。`service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 通过。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140603096459) 在两个平台作业成功后通过。2026-11-27T15:44:06Z 发布的 `winstrata/merge-policy` 说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46027478356)。该头的拉取请求 `mergeable_state` 是 `clean`。这份记录自己的三项检查尚未返回，所以这份记录还不是审查头。所有者合并计划 013 之后，main `a2471d5fc13f0a307ee39d2629c454aea4537809` 的 Windows 工作区检查失败。见 [ERR-013](modules/core.md#err-013)。那次结果属于计划 013 的 main 提交。计划 052 后来修复了它。送审头通过不是对那次失败的复测。

没有运行 Windows 10/11 客户端、ReFS、第二台物理设备、第二个操作系统账户、界面锁定、外部 PCAPNG 工具和 E2E-10，也不把它们标成通过。密钥轮换不声称崩溃安全。上面的 Windows 作业不是 Windows 10/11 客户端。计划 052 后来修复了计划 013 在 main 上的进程退出失败，并且仍然要求那次退出。

## PR 014 验证

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过 59 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、5 项运行时测试和 7 项服务测试。新增协议测试覆盖清单往返、未知权限、救援标记、位置 JSON 和主版本 0 的兼容规则。运行时测试安装真实的 `winstrata-runtime` 进程。它们在依赖缺失时加载失败，只在依赖启用后启用插件，把私有文件留在各自插件内，转发能力调用，撤销并重新授予 `plugin.call`，暂停订阅，在依赖故障时让调用方继续运行，恢复最后一份健康的包，拒绝启动失败的更新和损坏的清单，遵守版本锁定，替换能力提供者，卸载后保留历史，批量启动只重启已经启用的插件，并在活动清单和恢复副本都消失时报告 `dependency_unrecoverable`。互相依赖的两个插件都不会留下进程。另一种类型的事件不会作为观测交给已订阅的插件。尚未选择存储时打开插件返回 `storage_unavailable`。25 个官方身份保持安装，只有 `strata.rescue` 被排除在批量启用之外。

`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-protocols -p winstrata-core -p winstrata-runtime` 对 Windows 进程路径做了类型检查。这些测试没有在本机执行。当前 Node.js 是 v22.23.4，锁定版本是 24.22.3，因此没有运行 `cargo dev doctor` 和 `cargo dev verify`。工作区测试命令是直接运行的。`Cargo.lock` 增加路径包 `winstrata-runtime`。没有新增外部包版本。

上面的本地计数取自这次变基之前。分支现在变基到 main `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637`。

在 `f3e9685091079599843b0cb29ca63de8352f648b` 上，[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140650820484) 成功。已发布的提交状态 `winstrata/merge-policy` 为成功。说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46041744383)。名为 “Evaluate merge policy from main” 的工作流检查成功，并不是这份已发布状态。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140650820130) 是 Windows Server 2022，版本 10.0.20348。Core 通过 60 项测试，其中包括 `real_process_tree_pid_lifecycle_and_dedup`。四项运行时生命周期测试失败。并行的临时目录共用同一个时间戳，`create_dir` 返回操作系统错误 183。随后 `open_plugins` 以 `invalid_input` 拒绝 canonicalize 得到的 `\\?\` 路径，因为目录锚点只接受普通盘符路径。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46041722758/job/140651621090) 因 Windows 失败而失败。那个头给每个临时目录加上了进程号和计数器。进程退出断言没有改动。

在 `8778b09a853b18816517186e94aeb33e7b272869` 上，[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653078009) 于 2026-11-27T17:31:09Z 成功。已发布的提交状态 `winstrata/merge-policy` 为成功。说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46042411289)。名为 “Evaluate merge policy from main” 的工作流检查成功，并不是这份已发布状态。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653078516) 是 Windows Server 2022，版本 10.0.20348，于 2026-11-27T17:31:33Z 结束。Core 通过 60 项测试，其中包括 `real_process_tree_pid_lifecycle_and_dedup`。四项运行时生命周期测试在 `open_plugins` 失败，操作系统错误 32，提示文件被另一个进程占用。按路径重新打开插件目录，与已经固定该目录的句柄发生共享冲突。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46042377051/job/140653560062) 因 Windows 失败而失败。宿主现在保留这个已固定的目录。生命周期断言没有改动。没有运行 Windows 10/11 客户端、操作系统隔离、25 个采集实现、界面选择启用、签名更新，以及 E2E-06、E2E-11 和 E2E-15，也不把它们标成通过。这份记录自己的 Linux、Windows、Workspace 和已发布 `winstrata/merge-policy` 检查尚未返回，所以这份记录还不是审查头。顺序是 013、052、051，然后 014。本 PR 不修改策略文件。

所有者于 2026-11-27T15:48:53Z 将 PR #16 合并为 `a2471d5fc13f0a307ee39d2629c454aea4537809`。父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与送审头 `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`。两个提交的文件树都是 `68a5db4598a9659a437368289d368ce60dd5b7d2`。主分支 Linux 通过。主分支 Windows 的 `real_process_tree_pid_lifecycle_and_dedup` 失败，Workspace 因 Windows 失败而失败。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/46028223956) 同一文件树在几分钟前的送审头上通过了 Windows。[送审 CI](https://github.com/zemeng5208/winstrata/actions/runs/46027962309) 见 [ERR-013](modules/core.md#err-013)。计划 052 的记录把这次失败标成 ERR-005。计划 052 承接这项修复，并且仍然要求那次退出。计划 014 不修改这项测试。

## PR 052 验证

计划 052 从 main `a2471d5fc13f0a307ee39d2629c454aea4537809` 的分支 `pr/052-process-exit-sample` 开始。它插入在 013 之后、014 之前。要求的顺序是 013、052，然后 014，015–050 保持不变。路线图文件里还没有计划 051，因此本计划不写它的行。跟踪器在 PID 仍然可见但没有正的启动时间时，或采样被截断时，仍然拒绝发出 `process.exited`。真实子进程测试仍然断言一次退出、下一次采样不重复该退出，以及该实例离开进程树。`unreadable_or_truncated_sample_is_not_an_exit` 检查读不到启动时间、启动时间为零和被截断的采样都不是退出，而随后一次不再包含该 PID 的完整采样是一次退出。

在 Linux x86_64、Rust 1.100.0 和 Intel Xeon 主机上，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过 60 项 Core 测试、23 项内核测试、11 项协议库测试、2 项协议集成测试和 7 项服务测试。`real_process_tree_pid_lifecycle_and_dedup` 另外单独通过 20 次。Node.js v22.23.4 上的 `node --test .github/scripts/merge-policy.test.mjs` 通过 9 项测试。这些测试接受把 052 插在 013 和 014 之间，并拒绝复用已合并的 013、在 052 之前合并 014、删除 014，以及把 014 相对 015 和相对 050 重排。草稿、合并阻断、过期基线、标题不匹配和缺少所有者评论仍然失败。同一个脚本对着本地 GitHub 替身读取测试合并路线图，并把这些结果写到头提交。那个头上两份路线图读出的顺序都是 013、052、014，行数是 52。计划 051 把自己的行插到 052 后面。合并后的顺序是 013、052、051、014，行数是 53。当前 Node.js 是 v22.23.4，锁定版本是 24.22.3，因此没有运行 `cargo dev doctor` 和 `cargo dev verify`。工作区测试命令是直接运行的。`Cargo.lock` 没有变化。没有新增包。见 [ERR-006](ERRORS.md#err-006)。在 `d180ae58afdfff1ce826875abb577792159e98a7` 上，Linux、Windows 和 Workspace 成功，已发布的策略状态失败，因为当时的 main 没有 052。所有者随后将计划 052 合并为 `004974215e239f96160b47d3eef40a84c316e802`。该合并的 Linux、Windows 和 Workspace 检查通过，“Evaluate merge policy from main” 也成功。写这份记录时，该合并提交的提交状态 API 没有返回状态上下文。没有运行 Windows 10/11 客户端、ETW、已签名 `strata-proc` 加载、E2E-02 和 E2E-03。这台 Linux 主机没有执行 Windows Toolhelp 路径。

## PR 015 验证

计划 015 从 main `90601459c3662a586cc335c234315d54b20422be` 开始，该提交是 GitHub PR #24 的合并。这个 main 已经包含计划 014 的 `0accacbaa2dac43db3845cc8c08f23b4e831c413` 和计划 053。分支是 `pr/015-language-runtimes-5b20`。路线图顺序是 014、053、015、016。它增加 Python、JavaScript 和 TypeScript SDK，按项目文件绑定 Node.js 24.22.3 和同一主版本上不低于 3.11 的 Python，并且只在版本匹配后启动这些解释器。每个插件使用自己的模块。目录模块只有在 `modules.json` 点名后才可见。禁用会删除 Python 环境和进程。撤销 `event.subscribe` 会移除该插件的总线订阅。

在 Linux x86_64、Rust 1.100.0、Python 3.12.3 和 Node.js 24.22.3 上，`WINSTRATA_NODE` 指向该 Node 二进制，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过，包括原有的原生生命周期测试和新增的语言测试。真实 Python 脚本和真实 Node 脚本被拒绝读取规则集之外的文件、打开 TCP 套接字、打开 Unix 套接字和调用 `execve`。继承的描述符得到 `EBADF`。脚本在自己的状态目录里打开的句柄仍然可读。TypeScript `plugin.ts` 通过 Node 的类型剥离返回了载荷。报告版本 1.2.3 的 Node 二进制被拒绝。`cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-runtime -p winstrata-shim` 对 AppContainer 和作业路径做了类型检查。这些 Windows 测试没有执行。默认 PATH 上的 Node.js 是 v22.23.4，锁定版本是 24.22.3，因此没有运行 `cargo dev doctor` 和 `cargo dev verify`。工作区测试命令是直接运行的，并使用了锁定的 Node 二进制。`Cargo.lock` 增加路径包 `winstrata-shim`，并把已经锁定的 `libc` 列到 `winstrata-runtime`。没有新增外部包版本。启用了 `windows-sys` 0.61.2 的作业对象、AppContainer 配置文件、环境块和管道功能。

在 `bf9a67b6d0d1e779dfc63fd93597dea7095c6f09` 上，Linux 工作区检查成功，已发布的 `winstrata/merge-policy` 说明是 “Merge order, blockers, and policy files checked”。Windows 工作区检查在 `windows_language_plugins_enforce_the_container_boundary` 失败，Win32 错误 1336，“The access control list (ACL) structure is invalid.” Workspace 因 Windows 失败而失败。授权现在把一条允许项合并进现有 DACL，并应用到已经存在的文件树。

在 `91a5f1dab6157510fb1a4e027fefe8becebbbd47` 上，Linux 工作区检查成功，已发布的 `winstrata/merge-policy` 说明仍是 “Merge order, blockers, and policy files checked”。Windows 通过了 ACL 合并，随后同一测试在打开 `stderr.log` 时失败，Win32 错误 32，“The process cannot access the file because it is being used by another process.” 父进程已经打开了该文件。Windows 现在把日志留给沙箱进程创建。

在 `f29022e0729b4b6f82efc961bf2cdb4025fd48b5` 上，Linux 工作区检查成功，已发布的 `winstrata/merge-policy` 说明仍是 “Merge order, blockers, and policy files checked”。Windows 随后同一测试失败，Win32 错误 203，“The system could not find the environment option that was entered.” `CreateEnvironmentBlock` 使用了空令牌。现在改为当前用户令牌，这是计划 004 记录为可以启动的做法。

在 `b4f782e67e40adc6e8d3b48b2df967bba884bda7` 上，Linux 工作区检查成功，已发布的 `winstrata/merge-policy` 说明仍是 “Merge order, blockers, and policy files checked”。Windows 已经创建进程，随后 venv 启动器报 “Unable to create process using” 项目 Python。作业只允许一个进程，而该启动器还需要第二个。Windows 现在直接启动项目 Python。一个进程的限制，以及测试对再创建子进程的拒绝，都保持不变。

在 `d8dcc7c77ea10229bd0c2c30b7272f9678f28c56` 上，Linux 工作区检查成功，已发布的 `winstrata/merge-policy` 说明仍是 “Merge order, blockers, and policy files checked”。Windows 已经启动项目解释器，随后同一测试失败，错误是 `permission_denied: storage must be owned by the current user with its private DACL`。合并包允许项时清掉了 `SE_DACL_PROTECTED`，并多了一条 ACE，宿主下次打开该私有对象就被拒绝。授权现在会在原来已受保护时保留这个保护位。私有 DACL 检查仍然要求所有者的完全控制项，并仍然拒绝其他额外 SID。只有 SID 属于该插件自己的 AppContainer 配置文件时，才接受额外的一条允许项。规范化后变成卷根的授权会被拒绝。分支也包含 main `90601459c3662a586cc335c234315d54b20422be`。

在 `13483c1eb7750795bf042a1d12e00cdb51f34d8c` 上，[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140683485683) 于 2026-11-27T18:43:01Z 成功。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140683485996) 于 2026-11-27T18:44:13Z 成功。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46051444715/job/140684225933) 于 2026-11-27T18:44:20Z 成功。已发布的提交状态 `winstrata/merge-policy` 为成功。说明是 “Merge order, blockers, and policy files checked”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46051468945)。名为 “Evaluate merge policy from main” 的工作流检查成功，并不是这份已发布状态。那个头是审查头。这份较晚的记录只是写下该结果，所以它自己的四项门禁不是那些结果。

没有运行 Windows 10/11 客户端、脚本编辑器，以及 E2E-06、E2E-07 和 E2E-12，也不把它们标成通过。

## PR 016 验证

计划 016 从 main `58b7d4fb13f5084222bb985c5c4a81a8b82692de` 开始，即 2026-11-27T18:50:26Z 合并的 GitHub PR #22。父提交是 `90601459c3662a586cc335c234315d54b20422be` 和 `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`。分支是 `pr/016-official-default-gui`。它不复用已关闭的 PR #21 或 `pr/016-desktop-gui`。路线图顺序仍是 015，然后 016，然后 017。`PLAN.md` 未改。

在 Linux x86_64、Rust 1.100.0、Node.js 24.22.3 和 Python 3.12.3 上，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 61 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试和 4 个桌面测试。桌面测试通过 `gui.json` 保存主题，拒绝 subscribe 命令，用 `GuiClient` 读取服务状态，并核对入库文件的 SHA-256 登记。`cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-desktop` 对窗口、托盘和 WebView2 加载器路径做了类型检查。这些 Windows 测试没有执行。没有运行普通用户的 Windows GUI 会话。E2E-11 未完成。`Cargo.lock` 增加路径包 `winstrata-desktop`。没有新增外部 crate 版本。官方外壳用 esbuild 从已批准来源自己的锁文件打包。它挂载 UI Moments 修订 `c9eece0fe425ee7dfe97d162d39d1665c3bf9368` 的 Ink Switch 和 Signal Return。没有采用 Vite。

这份记录自己的 Linux、Windows、Workspace 和已发布的 `winstrata/merge-policy` 检查还没有回来，所以这份记录不是审查头。

## PR 017 验证

计划 017 从 main `ad10523d81870d106eeef553a426beeb250e94ff` 开始，即 GitHub PR #25 的合并。父提交是 `58b7d4fb13f5084222bb985c5c4a81a8b82692de` 和 `e028aa0af006a777a8080afbe8cf15e88ebb37ad`。分支是 `pr/017-onboarding-modes`。它不复用已关闭的 PR #21 或 `pr/016-desktop-gui`。路线图顺序仍是 016，然后 017，然后 018。`PLAN.md` 未改。

在 Linux x86_64、Rust 1.100.0 上，`WINSTRATA_NODE` 指向 Node.js 24.22.3。`cargo build --locked --workspace` 之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 66 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试和 5 个桌面测试。新增的桌面测试通过环回桥执行位置、启用选择、范围、保留期限、登录启动、加密、基线、实时、暂停、继续和历史。缺失的父目录不会被替换。救援不进入批量选择。插件保持未启用。暂停、历史和丢失保持可区分。这台主机没有服务端点，驱动记录是 `not_configured`。Node.js 24.22.3 上的 `node --test .github/scripts/merge-policy.test.mjs` 通过 9 项测试。本机默认 `node` 是 v22.23.4，因此没有运行 `cargo dev doctor`。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-desktop` 对 Windows 文件监视和窗口停止路径做了类型检查。这些 Windows 测试没有执行。没有运行普通用户的 Windows GUI 会话。E2E-01 和 E2E-11 未完成。没有新增外部 crate 版本。官方外壳用 esbuild 从已批准来源重新构建。没有加入 Fluent UI 或 Astryx。

在 `df34c741e80d02e711dc97b8b8eeec34eae05f24` 上，Linux 工作区检查通过，Windows 工作区检查失败。Windows Server 2022 运行了 `cargo test --locked --workspace`。三个 Core 测试失败：`scope::tests::foreign_profiles_and_unselected_types_stay_out`、`scope::tests::registry_process_and_interface_choices_are_explicit` 和 `onboarding::tests::baseline_scope_pause_history_and_loss_stay_distinct`。运行器的临时目录位于当前用户的配置目录下，Windows 用与 `USERPROFILE` 不一致的 8.3 短路径写出该目录。范围过滤把这些路径当成其他用户的私有配置目录，基线快照因此没有任何条目。[Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706127654) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706126963)。修正会比较当前配置目录的长路径和短路径，并继续排除其他用户的配置目录。所选范围没有匹配文件时，基线保存对象，不写空快照。[ERR-018](modules/core.md#err-018)。

在 `f4c95f2d0e0077d765ede17278348a679c75e165` 上，Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。拉取请求作业检出合并提交 `5d8e81711740c84fab7d32bdc5270a5cdd5e89aa`。父提交是 `ad10523d81870d106eeef553a426beeb250e94ff` 和 `f4c95f2d0e0077d765ede17278348a679c75e165`，文件树 `89b473da381c91a748bfa01e025b394650d87326` 与该头相同。Linux 通过 66 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试和 5 个桌面测试。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 66 个 Core 测试，包括在 `df34c74` 上失败的三项，以及 24 个内核测试、14 个协议库测试、2 个协议集成测试、1 个实时系统事件测试、1 个 Windows 语言测试、5 个运行时生命周期测试、7 个服务测试和 5 个桌面测试。桌面环回桥测试在那里通过。这次运行不是 Windows 10/11 客户端，也不是 WebView2 会话。E2E-01 和 E2E-11 未完成。已发布的提交状态 `winstrata/merge-policy` 为成功。说明是 “Merge order, blockers, and policy files checked”。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708787222) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708786928) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140709323825) · [策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46059132995)。名为 “Evaluate merge policy from main” 的工作流检查成功，并不是这份已发布状态。那个头是审查头。这份较晚的记录只是写下该结果，所以它自己的四项门禁不是那些结果。

## PR 025 验证

计划 025 从 main `2b4912a715a957b48e5451514a3a6d8393203545` 开始，即 GitHub PR #27 的合并。父提交是 `857115ebbdc364358e6487609b59c56be80b2e3c` 和 `6b07f3f1240622a38f39f11f79abe60a9855a005`。文件树 `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`。分支是 `pr/025-strata-health`。`PLAN.md` 未改。请求的合并位置是紧接计划 024 之后、计划 026 之前。较早的一次换基包含到计划 022 的 main `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`。计划 023 和 024 当时不在该 main 上。较后的一次换基包含到计划 023 的 main `99ee221c74f22da63268462d8373c70b2047145f`。计划 024 当时不在那个 main 上。这次换基包含到计划 024 的 main `d34d8cadb052270a2db9c3b299847f5e6d591d9b`。本计划不实现计划 026。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3。`cargo dev doctor` 通过。`PATH` 上原有的 `node` 是 22.23.4，因此 doctor 和语言测试通过 `PATH` 和 `WINSTRATA_NODE` 使用固定二进制。这个分支纳入计划 020 的合并之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 70 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个 `winstrata-strata-health` 集成测试、1 个进程插件测试和 3 个注册表测试。健康集成测试把真实总线填到事件丢失，让一个调度任务留在队列里，用 `queue_full` 拒绝另一个任务，并等到一个正在运行的任务被计为超时。插件报告与这些实时计数一致，并包含一次测得的 IPC 延迟。暂停没有再追加报告行。恢复追加了一行。禁用向 `released` 写入 `joined`。同目录被登记的进程采集器保持禁用，并且没有写 `events.jsonl`。`node --test .github/scripts/merge-policy.test.mjs` 通过 9 项测试。`Cargo.lock` 增加路径包 `winstrata-strata-health`，没有新增外部 crate 版本。计划 020 的包 `winstrata-strata-env` 仍在。`pnpm-lock.yaml` 没有变化。

服务、驱动、存储和界面读数是 [OI-047](OPEN_ITEMS.md#oi-047)。分开的采集器总线是 [OI-048](OPEN_ITEMS.md#oi-048)。E2E-08 和 E2E-15 未完成。本计划没有改动官方壳，[GUI_SOURCES.md](GUI_SOURCES.md) 没有变化。没有加入 Fluent UI 或 Astryx。

在 `4b152ccbaee5346a7f76f55b99ee1efa4c55d0c9` 上，文件树 `2fc04f89c529471eac56736c3f75c480393c68c6`，Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。拉取请求作业检出合并提交 `cf6d7cee42c0f65f873e264713c8a4c137d4c26c`。父提交是 `ac37d400c338fe4364260db76a43eeea6226f792` 和该头，文件树与该头相同。Windows Server 2022 运行 `cargo test --locked --workspace`。健康测试通过，包括 `live_faults_queues_latency_and_loss_match_the_runtime`。这次运行不是 Windows 10 或 Windows 11 客户端。[OI-042](OPEN_ITEMS.md#oi-042) 已按该作业关闭。[OI-001](OPEN_ITEMS.md#oi-001) 仍开放。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734667702) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140734668243) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46067012974/job/140735180772)。已发布的提交状态 `winstrata/merge-policy` 失败。说明是 “Plan 021 must merge before plan 025”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46067012244)。该运行上名为 “Evaluate merge policy from main” 的工作流检查成功。那个工作流检查不是已发布状态。在那个头上，计划 021 至 024 还不在 main 上，因此那次前驱失败是预期结果，不是缺陷。这四项结果只属于 `4b152cc`。这次换基不沿用它们，它自己的四项门禁也不是那些结果。

这次换基到 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 之后，同一台 Linux 主机在 Node.js 24.22.3 下运行 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`。它通过了 71 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个 `winstrata-strata-health` 集成测试、1 个进程插件测试、3 个注册表测试和 8 个 `winstrata-strata-trace` 测试。`Cargo.lock` 保留 `winstrata-strata-health` 和计划 021 的路径包 `winstrata-strata-trace`。没有新增外部 crate 版本。这台主机没有运行 Windows 测试。这次本地运行对应后来的头 `8e41ff2cc01f4485c069ce8df914d8010118dc6c`。随后记在 `8e41ff2` 上的四项门禁只属于那个头。这次更新的换基不沿用它们。

这次换基到 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` 之后，同一台 Linux 主机在 Node.js 24.22.3 下运行 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`。它通过了 71 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个 `winstrata-strata-health` 集成测试、1 个进程插件测试、3 个注册表测试、13 个 `winstrata-strata-services` 单元测试、1 个服务观测测试和 8 个 `winstrata-strata-trace` 测试。`Cargo.lock` 保留 `winstrata-strata-health` 和计划 022 的路径包 `winstrata-strata-services`。没有新增外部 crate 版本。这台主机没有运行 Windows 测试。仍开放的健康缺口是 [OI-047](OPEN_ITEMS.md#oi-047) 和 [OI-048](OPEN_ITEMS.md#oi-048)。[OI-042](OPEN_ITEMS.md#oi-042) 仍只对 `4b152cc` 的 Server 2022 作业关闭，那次通过不关闭 [OI-001](OPEN_ITEMS.md#oi-001)。[OI-043](OPEN_ITEMS.md#oi-043) 和 [ERR-021](modules/strata-services.md#err-021) 保持开放。随后的编号头 `55240ac57d1108e6aea58f23c9fc52288219ed32` 记下了它自己的四项门禁。Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。已发布状态 `winstrata/merge-policy` 失败，说明是 “Plan 023 must merge before plan 025”。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748334569) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748334955) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46071214827/job/140748918974) · [策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46071235609)。这四项结果只属于 `55240ac`。

这次换基到 `99ee221c74f22da63268462d8373c70b2047145f` 之后，同一台 Linux 主机在 Node.js 24.22.3 下运行 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`。它通过了 71 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个 `winstrata-strata-health` 集成测试、1 个进程插件测试、3 个注册表测试、13 个 `winstrata-strata-services` 单元测试、1 个服务观测测试、5 个 `winstrata-strata-startup` 库测试、2 个启动观测测试和 8 个 `winstrata-strata-trace` 测试。`tests/probes.rs` 在这台主机上编译出 0 项测试。`Cargo.lock` 保留 `winstrata-strata-health`，并加入计划 023 的路径包 `winstrata-strata-startup`。没有新增外部 crate 版本。这台主机没有运行 Windows 测试，也没有复测 [OI-049](OPEN_ITEMS.md#oi-049)。仍开放的健康缺口仍是 [OI-047](OPEN_ITEMS.md#oi-047) 和 [OI-048](OPEN_ITEMS.md#oi-048)。[OI-042](OPEN_ITEMS.md#oi-042) 仍只对 `4b152cc` 的 Server 2022 作业关闭。E2E-08 和 E2E-15 保持开放。头 `fe8438eff53f2a9bd1821587b69f87515bb67556` 随后记下了它自己的四项门禁。Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。已发布状态 `winstrata/merge-policy` 失败，说明是 “Plan 024 must merge before plan 025”。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140760911938) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140760911702) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46075112734/job/140761563716) · [策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46075150783)。这四项结果只属于 `fe8438e`。

这次换基到 `d34d8cadb052270a2db9c3b299847f5e6d591d9b` 之后，同一台 Linux 主机在 Node.js 24.22.3 下运行 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`。它通过了 71 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个 `winstrata-strata-health` 集成测试、1 个进程插件测试、3 个注册表测试、8 个 `winstrata-strata-pulse` 单元测试、1 个脉冲观测测试、13 个 `winstrata-strata-services` 单元测试、1 个服务观测测试、5 个 `winstrata-strata-startup` 库测试、2 个启动观测测试和 8 个 `winstrata-strata-trace` 测试。`tests/probes.rs` 在这台主机上编译出 0 项测试。`Cargo.lock` 保留 `winstrata-strata-health`，并加入计划 024 的路径包 `winstrata-strata-pulse`。没有新增外部 crate 版本。这台主机没有运行 Windows 测试，也没有复测 [OI-046](OPEN_ITEMS.md#oi-046) 或 [OI-049](OPEN_ITEMS.md#oi-049)。仍开放的健康缺口仍是 [OI-047](OPEN_ITEMS.md#oi-047) 和 [OI-048](OPEN_ITEMS.md#oi-048)。[OI-042](OPEN_ITEMS.md#oi-042) 仍只对 `4b152cc` 的 Server 2022 作业关闭。E2E-08 和 E2E-15 保持开放。这次换基的四项门禁还没有回来。

## PR 019 验证

计划 019 换基到 main `857115ebbdc364358e6487609b59c56be80b2e3c`，即 GitHub PR #26 的合并。父提交是 `88249119943516437819d93eb7f7bcd50c3b45b8` 和 `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`。文件树 `e3504f162f67459ddfed19ffa0e17ed71186f551`。签名验证为 GitHub。分支仍是 `pr/019-strata-registry`。`PLAN.md` 未改。请求的合并位置是紧接计划 018 之后、计划 020 之前。计划 018 已在这个 main 上。本计划不实现 020。

在先前的头 `18a5bf8a44ebeb363dba05ddb7b346eb2f903950` 上，父提交是 `88249119943516437819d93eb7f7bcd50c3b45b8`。Linux 工作区检查、Windows 工作区检查和 Workspace 检查成功。已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 018 must merge before plan 019”。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140712736878) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140712737247) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46060324821/job/140713283732) · [策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46060594152)。Windows 作业运行了 `cargo test --locked --workspace`，通过 67 个 Core 测试。`product_keys_open_and_the_baseline_is_not_a_change`、`current_user_and_system_values_keep_before_and_after`、`an_incomplete_snapshot_does_not_invent_a_value_diff` 和 `registry_is_in_process_and_other_official_plugins_stay_absent` 在那里通过。注册表包报告 5 项通过。同一次运行里，工作流检查 “Evaluate merge policy from main” 成功。那不是已发布状态。那些结果属于 `18a5bf8`，不属于这次换基。这台主机没有打开 HKCU 或 HKLM。

这次 Linux 换基使用 Rust 1.100.0 和 Node.js 24.22.3。`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 67 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、1 个 `winstrata-strata-process` 测试和 3 个 `winstrata-strata-registry` 测试。

这次换基自己的 Linux、Windows、Workspace 和已发布的 `winstrata/merge-policy` 检查还没有回来，所以这份记录不是审查头。OI-016 和 E2E-02 仍开放。

## PR 020 验证

计划 020 从 main `2b4912a715a957b48e5451514a3a6d8393203545` 开始，该提交是 GitHub PR #27 的合并。父提交是 `857115ebbdc364358e6487609b59c56be80b2e3c` 和 `6b07f3f1240622a38f39f11f79abe60a9855a005`。分支是 `pr/020-strata-env`。`PLAN.md` 没有改动。请求的合并位置是紧接计划 019 之后、计划 021 之前。所有者将它合并为 `ac37d400c338fe4364260db76a43eeea6226f792`。

在这台 Linux x86_64 主机上，Rust 1.100.0，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。`cargo build --locked --workspace` 之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 68 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、5 项桌面测试、1 项 `winstrata-strata-process` 测试、3 项 `winstrata-strata-registry` 测试和 3 项 `winstrata-strata-env` 测试。Linux 上 `Session::start` 返回 `unsupported`，并且不发布事件。Node.js 24.22.3 上的 `node --test .github/scripts/merge-policy.test.mjs` 通过 9 项测试。默认 `node` 是 v22.23.4，因此没有运行 `cargo dev doctor`。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-env -p winstrata-core -p winstrata-runtime` 对 Windows 环境监视做了类型检查，包括易失键测试和 `environment_is_in_process_and_linux_does_not_publish`。这些 Windows 测试没有执行。[OI-039](OPEN_ITEMS.md#oi-039) 仍开放。E2E-02 未完成。`Cargo.lock` 增加路径包 `winstrata-strata-env`，没有新增外部 crate 版本。`windows-sys` 仍是 0.61.2。官方外壳没有改动，[GUI_SOURCES.md](GUI_SOURCES.md) 没有改动。没有加入 Fluent UI 或 Astryx。

这个头的 Linux 工作区检查、Windows 工作区检查、Workspace 检查和已发布的 `winstrata/merge-policy` 状态还没有回来。

## PR 021 验证

计划 021 是分支 `pr/021-strata-trace` 上的进程内 `strata.trace`。基线是 `ac37d400c338fe4364260db76a43eeea6226f792`，即 GitHub PR #31（计划 020）的合并。这次变更不修改 `PLAN.md`，也不重新实现计划 020。请求的合并位置是紧接计划 020 之后、计划 022 之前。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上的 `node` 是 v22.23.4）。`RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` 和 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 68 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、1 个 `winstrata-strata-process` 测试、3 个 `winstrata-strata-registry` 测试和 8 个 `winstrata-strata-trace` 测试。跟踪测试覆盖范围拒绝、不含文件字节的大小和权限证据、放不下的 SDDL、不为删除编造所有者、逃出根目录的名称、精确路径历史关联、通知分类，以及 Linux 启动返回 `unsupported`。`trace_is_in_process_and_linux_cannot_start_it`、`registry_is_in_process_and_other_official_plugins_stay_absent` 和 `official_plugins_stay_absent_until_their_own_plans` 通过。`Cargo.lock` 增加路径包 `winstrata-strata-trace`，没有新增外部 crate 版本。`windows-sys` 仍是 0.61.2。

`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-trace -p winstrata-core -p winstrata-runtime` 对 Windows 监视做了类型检查。`PATH` 上的 `node` 是 v22.23.4，锁定引擎是 24.22.3，因此没有运行 `cargo dev doctor`。

在头 `0b46a2edba97a587d774d1b721f714dde840f6a6` 上，Linux 工作区检查通过。Windows 工作区检查失败：`windows_trace_records_metadata_without_content` 看到 `gap:SourceFailure`，没有 `file.added`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687)。该缺陷是 [ERR-019](ERRORS.md#err-019)。修复是先把 `OVERLAPPED` 放定，再发出读取。同一作业里 `windows_file_watch_overflow_records_a_lost_gap` 通过，因此 [OI-018](OPEN_ITEMS.md#oi-018) 已关闭。Workspace 检查失败，因为 Windows 失败。[Workspace 作业](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140727555931)。

在头 `dc9d9e378f9f585929f6acfc18944411f1bbcc75` 上，Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981281) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140728981512) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46065282125/job/140729687776)。Windows Server 2022 通过 `windows_trace_records_metadata_without_content`：观察到创建、大小变化和删除，秘密字节没有出现，`precision_ns` 被省略，进程字段被省略。这次通过不能关闭换基之后的 ERR-019。它关闭了 [OI-016](OPEN_ITEMS.md#oi-016)。这是用户态元数据，不是内核归因。该头的已发布 `winstrata/merge-policy` 状态失败，说明是 “Plan 020 must merge before plan 021”，因为当时计划 020 还不在 main 上。“Evaluate merge policy from main” 成功，它不是已发布状态。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46065298950)。这些结果属于 `dc9d9e3`。换基头 `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386` 的 Linux 工作区检查通过，Windows 工作区检查通过了 `windows_trace_records_metadata_without_content`。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532555) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532200)。该头已发布的 `winstrata/merge-policy` 状态成功。[策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46066382831)。该头的 Workspace 检查通过。[Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732982382)。这四项结果属于 `2b0ad8d`。记录这次复测的提交不声称自己的四项门禁。没有运行 GUI 会话。E2E-02 未完成。E2E-03 仍属于计划 035。没有加载已签名的文件微过滤驱动。
## PR 024 验证

计划 024 从 main `2b4912a715a957b48e5451514a3a6d8393203545` 开始，即 GitHub PR #27 的合并。这份记录在并入 main `99ee221c74f22da63268462d8373c70b2047145f`（GitHub PR #35 的合并）之后更新。该 main 的父提交是 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` 和 `791258b5374e84c20e420c12c4a3ac972e93ac4a`。分支仍是 `pr/024-strata-pulse`。`PLAN.md` 未改。请求的合并位置是紧接计划 023 之后、计划 025 之前。计划 020、021、022 和 023 已在这个 main 上。本计划不重新实现 020、021、022 或 023，也不实现 025、026、027 或 032。脉冲在 Windows 上的 GPU、显存和温度缺口仍是 [OI-046](OPEN_ITEMS.md#oi-046)。已解决的脉冲指标路径缺陷仍是 [ERR-023](modules/core.md#err-023)。计划 022 保留 ERR-020 和 ERR-021。计划 023 保留 [OI-049](OPEN_ITEMS.md#oi-049)。计划 025 占用 OI-040、OI-041 和 OI-042。开放的计划 027 分支占用 OI-044、OI-045 和 ERR-022。E2E-08 保持开放。这次换基的四项门禁不是先前那些结果。

在并入之后的这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3 和 Node.js 24.22.3。`cargo build --locked --workspace` 之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 69 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、1 个 `winstrata-strata-process` 测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-registry` 测试、8 个 `winstrata-strata-trace` 测试、8 个 `winstrata-strata-pulse` 单元测试和 1 个 `winstrata-strata-pulse` 观测测试。`WINSTRATA_NODE` 指向 Node.js 24.22.3。`PATH` 上原有的 `node` 是 v22.23.4。观测测试要求测得的内存总量、不超过总量的可用内存、等于二者之差的已用内存、0 到 1,000,000 ppm 的 CPU 差分、至少为 1 的进程数、首行历史里没有数值的 CPU 基线、内存总量峰值、已提交的混合序列 `pulse.memory.total.bytes`，以及不支持的 GPU 读数没有对应的混合序列。暂停期间采样计数不变。禁用写入了 `joined`。

这台主机没有 cpufreq、温度区、hwmon、电源、RAPL 或 DRM 目录，因此这些读数是不支持。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-runtime -p winstrata-strata-pulse -p winstrata-strata-env -p winstrata-strata-trace` 对 Windows 的 CPU、内存、频率、电池和进程路径，以及环境和跟踪监视，做了类型检查。这些 Windows 测试没有执行。Windows 上的 GPU 利用率、显存和温度保持 `unsupported`，原因是 `reader_absent`。见 [OI-046](OPEN_ITEMS.md#oi-046)。E2E-08 未完成。`Cargo.lock` 增加路径包 `winstrata-strata-pulse`，没有新增外部 crate 版本。官方外壳没有改动。[GUI_SOURCES.md](GUI_SOURCES.md) 没有变化。没有加入 Fluent UI 或 Astryx。

在 `a2606194d44534b1e9f0791711e5fc93c6c1704f` 上，Linux 工作区检查通过，Windows 工作区检查失败。脉冲观测测试已经测得 CPU 和内存，随后把 `store` 记成 `failed`，因为规范化后的 `\\?\` 路径被传给了工作区锚点。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46067628416/job/140736681773)。Workspace 检查失败，因为 Windows 失败。已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 022 must merge before plan 024”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46067646832)。计划 022 还不在 main 上时，这个顺序结果是预期的。它不是 [ERR-023](modules/core.md#err-023)。`c827132aa9d072a0239594d12729e53c2ec81eff` 去掉了这个前缀。该头的 Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171180) · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171555) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738791133)。已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 022 must merge before plan 024”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46068086984)。“Evaluate merge policy from main” 成功，它不是这份已发布状态。这四项结果属于 `c827132`。这份较晚的记录只是写下它们，所以它自己的四项门禁不是那些结果。该 Windows 运行解决了 [ERR-023](modules/core.md#err-023)。

这份记录自己的 Linux、Windows、Workspace 和已发布的 `winstrata/merge-policy` 检查还没有回来，所以这份记录不是审查头。头 `78aa824729553a021bdb87967f0ff90df8c8b3d4` 不是这次合并。


## PR 022 验证

在更新到 main `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 之前的头 `be55f03b39a45c2118285ddc2f434b97a56c6e42` 上，这台 Linux x86_64 主机使用 Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。`cargo build --locked --workspace` 之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 67 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、5 项桌面测试、1 项 `winstrata-strata-process` 测试、3 项 `winstrata-strata-registry` 测试、12 项 `winstrata-strata-services` 库测试和 1 项服务观测测试。该观测测试启用了 `strata.services`，采样到空的实时清单，暂停期间采样计数保持不变，禁用时写入 `joined`。pid 1 是 `tini`。`/proc/modules` 是 0 字节。没有正在运行的 cgroup `.service` 单元，因此这次实时采样没有发出 `service.state`、`driver.state`、`service.created` 或 `service.stopped`。Node.js 24.22.3 上的 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` 通过 9 项测试。默认 `node` 是 v22.23.4，因此没有运行 `cargo dev doctor`。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-services` 对服务控制管理器采集和 Windows 探测测试做了类型检查。这些 Windows 测试没有执行。这台主机没有打开服务控制管理器，没有创建 `WinStrata022Probe`，也没有观察到真实的驱动加载或进入停止的真实转换。该限制是 [OI-043](OPEN_ITEMS.md#oi-043)。E2E-03 和 E2E-14 未完成。`Cargo.lock` 增加路径包 `winstrata-strata-services`，没有新增外部 crate 版本。`strata.process` 和 `strata.registry` 的采集不变。[GUI_SOURCES.md](GUI_SOURCES.md) 不变。在头 `20b7bb1502fafde469dbec45d02294ecd1d21d0a` 上，Linux 工作区检查通过。Windows 工作区检查失败。Workspace 检查因 Windows 失败而失败。已发布状态 `winstrata/merge-policy` 失败，说明是 “Plan 020 must merge before plan 022”。工作流检查 “Evaluate merge policy from main” 成功，它不是该已发布状态。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727119199) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727118812) · [Workspace 失败](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727885057) · [策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46064709684)。Windows Server 2022 运行了 `cargo test --locked --workspace`。`missing_image_probe_records_creation_start_type_and_deletion` 通过。`service_control_manager_observes_a_driver_and_denies_a_restricted_token` 失败，因为 `capture` 在打开服务控制管理器之前返回了 Win32 错误 5。[ERR-020](modules/strata-services.md#err-020)。修正后，身份读取被拒绝时仍然打开管理器。管理器能打开时，服务行和驱动行保留，快照记录 `identity:5`。在那个头上，该修正尚未在 Windows 上重测。OI-043 保持开放。

从 main `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 更新之后，同一台 Linux 主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、5 项桌面测试、1 项 `winstrata-strata-process` 测试、3 项 `winstrata-strata-registry` 测试、3 项 `winstrata-strata-env` 测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试和 8 项 `winstrata-strata-trace` 测试。`an_identity_gap_keeps_the_service_and_driver_rows` 通过：`identity:5` 缺口保留服务行。`official_plugins_stay_absent_until_their_own_plans` 通过：`strata.registry`、`strata.env` 和 `strata.trace` 在进程内，`strata.services` 只在采集程序位于运行时旁边时登记。pid 1 是 `tini`，`/proc/modules` 是 0 字节。这台主机没有打开服务控制管理器，因此 [OI-043](OPEN_ITEMS.md#oi-043) 保持开放，E2E-03 和 E2E-14 保持开放。Node.js 24.22.3 通过 9 项 `merge-policy.test.mjs` 测试。`RUSTFLAGS="-Dwarnings" cargo check --locked --offline --tests --target x86_64-pc-windows-msvc -p winstrata-strata-services -p winstrata-core -p winstrata-runtime` 对这些 crate 做了类型检查。Windows 测试没有在这台主机上执行。在头 `1987f4826f92aaf5794d4678d3d4b43872932a97` 上，Linux 工作区检查通过。Windows 工作区检查中 `missing_image_probe_records_creation_start_type_and_deletion` 失败：`WinStrata022Probe` 的 `service.start-type` 计数是 0，期望是 1。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899946) · [Windows 失败](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687) · [Workspace 失败](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140738578743)。Workspace 检查因 Windows 失败而失败。已发布的 `winstrata/merge-policy` 状态成功，说明是 “Merge order, blockers, and policy files checked”。[策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46068030319)。“Evaluate merge policy from main” 成功，它不是那个已发布状态。同一 Windows 作业通过了 `service_control_manager_observes_a_driver_and_denies_a_restricted_token`，因此 [ERR-020](modules/strata-services.md#err-020) 已解决。启动类型失败是 [ERR-021](modules/strata-services.md#err-021)。`OpenServiceW` 使用的服务名没有被 `wide` 补上 NUL，配置读取可能失败，两次采样的启动类型都停在 `Unknown`。修正补上这个 NUL，并保持配置缓冲区对齐。探测测试仍然只采集一次，并且仍然要求一条 `service.start-type`。这台主机不能重测该探测。Windows 类型检查不是这次复测。OI-043 保持开放。E2E-03 和 E2E-14 保持开放。记录这次修正的提交，其四项门禁还没有回来。

## PR 023 验证

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`PATH` 上原有的 `node` 是 v22.23.4）。`cargo dev doctor` 通过，使用的是该 Node.js 和 pnpm 11.25.0。`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、5 项桌面测试、1 项 `winstrata-strata-process` 测试、3 项 `winstrata-strata-registry` 测试、3 项 `winstrata-strata-env` 测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、8 项 `winstrata-strata-trace` 测试、5 项 `winstrata-strata-startup` 库测试和 2 项启动观测测试。`real_startup_and_task_observation_releases_on_disable` 启用了 `strata.startup`，采样了实时主机文件，暂停期间采样计数保持不变，禁用时写入 `joined`。`linux_autostart_and_timer_changes_keep_attribution_across_restart` 写入了一个用户自启动 desktop 文件和一个用户 timer，记录了 `startup.added` 和 `task.added`，改了命令，禁用后重新加载 `inventory.json`，并记录了带 `before=` 的 `startup.changed`，且该 id 没有第二次 `startup.state`。pid 1 是 `tini`。`official_plugins_stay_absent_until_their_own_plans` 通过：只有 `winstrata-strata-startup` 位于运行时旁边时才登记 `strata.startup`。这台主机没有打开 Windows 的 Run 键、启动文件夹、StartupApproved、快捷方式本地路径或任务计划程序。`tests/probes.rs` 在这里编译出 0 项测试。该限制是 [OI-049](OPEN_ITEMS.md#oi-049)。E2E-03 和 E2E-14 未完成。[OI-043](OPEN_ITEMS.md#oi-043) 保持开放。[ERR-021](modules/strata-services.md#err-021) 在服务登记中保持开放。本计划不复测它。Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs` 并通过 9 项测试。`RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-strata-startup -p winstrata-core -p winstrata-runtime` 对这些 crate 做了类型检查。Windows 测试没有在这台主机上执行。`Cargo.lock` 增加路径包 `winstrata-strata-startup`，没有新增外部 crate 版本。`windows-sys` 仍是 0.61.2。`pnpm-lock.yaml` 没有变化。[GUI_SOURCES.md](GUI_SOURCES.md) 没有变化。`PLAN.md` 没有变化。这次本地运行不是送审头上的四道门。只在审查头 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` 上，Windows 工作区检查通过，镜像是 `windows-2022`，系统是 Windows Server 2022。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957334)。2026-11-27T21:55:44Z（北京时间 05:55:44）的日志显示 `windows_run_folder_link_and_task_changes_are_attributed ... ok` 和 `real_startup_and_task_observation_releases_on_disable ... ok`。[OI-049](OPEN_ITEMS.md#oi-049) 记录这次探测。同一头上的 Linux 工作区检查、Workspace checks 和已发布状态 `winstrata/merge-policy` 也通过，这些结果留在该 SHA。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140754957065) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46073259939/job/140755477979) · [策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46073270745)。已发布说明是 “Merge order, blockers, and policy files checked”。本次提交是更后的头。那四项结果不是这个头的门。Windows 10 和 Windows 11 仍属于 [OI-001](OPEN_ITEMS.md#oi-001)。E2E-03、E2E-14、[OI-043](OPEN_ITEMS.md#oi-043) 和 [ERR-021](modules/strata-services.md#err-021) 保持开放。头 `67eeb5f48163574d60ea317a2172473623e8419e` 不是这份证据。

## 交接

所有者于 2026-11-27T15:48:53Z 将计划 013 合并为 `a2471d5fc13f0a307ee39d2629c454aea4537809`。父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与 `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`。文件树为 `68a5db4598a9659a437368289d368ce60dd5b7d2`。当时的 main Windows 工作区检查失败。见 [ERR-005](modules/core.md#err-005)。

所有者随后将计划 052 合并为 `004974215e239f96160b47d3eef40a84c316e802`。该提交的 Windows 工作区检查通过。进程树测试仍然要求一次真实退出。计划 051 不修改这项测试。

所有者随后于 2026-11-27T17:19:35Z 将计划 051 合并为 `3deab7c21b3a6f3f0bcb72360f65fe2417bd6637`。它的头是 `b855c188c85bb9916bc388232f1469e9b849fcad`。这份记录不为该合并提交附加 CI 地址。不要关闭 [GitHub PR #11](https://github.com/zemeng5208/winstrata/pull/11)。未验收事项在 [OPEN_ITEMS.md](OPEN_ITEMS.md)。密钥轮换不是崩溃安全的，也没有被验收。Windows 10/11、ReFS、第二台物理设备、第二个操作系统账户、界面锁定、外部 PCAPNG 工具和 E2E-10 仍未核实。

所有者于 2026-11-27T17:41:19Z 将计划 014 合并为 `0accacbaa2dac43db3845cc8c08f23b4e831c413`。所有者随后将计划 053 合并为 `90601459c3662a586cc335c234315d54b20422be`。该 main 是计划 015 的基线。路线图顺序是 014、053、015、016。

所有者于 2026-11-27T18:50:26Z 将计划 015 合并为 `58b7d4fb13f5084222bb985c5c4a81a8b82692de`。父提交是 `90601459c3662a586cc335c234315d54b20422be` 和 `824fc49bfa270d8e45ecfa596aed6c73470a4ab9`。该 main 是计划 016 的基线。路线图顺序仍是 015，然后 016，然后 017。

所有者将计划 016 作为 [GitHub PR #25](https://github.com/zemeng5208/winstrata/pull/25) 合并为 `ad10523d81870d106eeef553a426beeb250e94ff`。父提交是 `58b7d4fb13f5084222bb985c5c4a81a8b82692de` 和 `e028aa0af006a777a8080afbe8cf15e88ebb37ad`。该 main 是计划 017 的基线。

所有者将计划 017 作为 [GitHub PR #28](https://github.com/zemeng5208/winstrata/pull/28) 合并为 `88249119943516437819d93eb7f7bcd50c3b45b8`。父提交是 `ad10523d81870d106eeef553a426beeb250e94ff` 和 `cf7e7067ebcb248de3b1191852c84ace1236a36d`。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-01 和 E2E-11 仍开放。

所有者于 2026-11-27T20:02:11Z 将计划 018 作为 [GitHub PR #26](https://github.com/zemeng5208/winstrata/pull/26) 合并为 `857115ebbdc364358e6487609b59c56be80b2e3c`。父提交是 `88249119943516437819d93eb7f7bcd50c3b45b8` 和 `cf8fe8fd213c14c45eddfabeb6400e5e211f47f3`。文件树 `e3504f162f67459ddfed19ffa0e17ed71186f551`。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-02 和 E2E-03 仍开放。

所有者于 2026-11-27T20:14:12Z 将计划 019 作为 [GitHub PR #27](https://github.com/zemeng5208/winstrata/pull/27) 合并为 `2b4912a715a957b48e5451514a3a6d8393203545`。父提交是 `857115ebbdc364358e6487609b59c56be80b2e3c` 和 `6b07f3f1240622a38f39f11f79abe60a9855a005`。文件树 `a7fd4fc430af6f5f4cf864e65de7fff0dcf2e8c7`。这份记录不为该合并提交附加 CI 地址。E2E-02 仍开放。

所有者于 2026-11-27T20:44:17Z 将计划 020 作为 [GitHub PR #31](https://github.com/zemeng5208/winstrata/pull/31) 合并为 `ac37d400c338fe4364260db76a43eeea6226f792`。父提交是 `2b4912a715a957b48e5451514a3a6d8393203545` 和 `579f85d63b338e4502f95abdbd122c3a815e2902`。文件树 `eaf2cb961158b3cf0c76fc7c7685f8339e8817b8`。这份记录不为该合并提交附加 CI 地址。Linux 编写主机没有打开真实环境存储。[OI-039](OPEN_ITEMS.md#oi-039) 仍开放。E2E-02 仍开放。

所有者于 2026-11-27T20:59:05Z 将计划 021 作为 [GitHub PR #29](https://github.com/zemeng5208/winstrata/pull/29) 合并为 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9`。父提交是 `ac37d400c338fe4364260db76a43eeea6226f792` 和 `8a1a2483dfa148645469eceeee055d2a01e2a878`。文件树 `9b7b5a0d6288a36052ad294b8e92507b1606ebe1`。这份记录不为该合并提交附加 CI 地址。OI-016 和 OI-018 保持关闭。[ERR-019](ERRORS.md#err-019) 是计划 021 的 `OVERLAPPED` 缺陷，由换基头 `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386` 的 Windows 复测解决，不是由 `dc9d9e3` 解决。E2E-02 仍开放。

所有者于 2026-11-27T21:20:12Z 将计划 022 作为 [GitHub PR #30](https://github.com/zemeng5208/winstrata/pull/30) 合并为 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471`。父提交是 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 和 `4b2d8bde503dbc1080def8bb74cad0de23dce8cb`。文件树 `c5325e78a4c88bad49bb0fa62730ab5568d5af99`。这份记录不为该合并提交附加 CI 地址。Windows 服务控制管理器观测仍属于 [OI-043](OPEN_ITEMS.md#oi-043)。[ERR-020](modules/strata-services.md#err-020) 已解决。[ERR-021](modules/strata-services.md#err-021) 保持开放。E2E-03 和 E2E-14 保持开放。

所有者于 2026-11-28T06:06:17+0800 将计划 023 作为 [GitHub PR #35](https://github.com/zemeng5208/winstrata/pull/35) 合并为 `99ee221c74f22da63268462d8373c70b2047145f`。父提交是 `6eebc2ab3dcfa0dc975e3cbae3c6c1fedec0b471` 和 `791258b5374e84c20e420c12c4a3ac972e93ac4a`。这份记录不为该合并提交附加 CI 地址。[OI-049](OPEN_ITEMS.md#oi-049) 记录了 `01f26d1a7d09712436b1b27eefdc02a6d49b4e8b` 上的 Windows Server 2022 探测。Windows 10 和 Windows 11 仍属于 [OI-001](OPEN_ITEMS.md#oi-001)。[ERR-021](modules/strata-services.md#err-021) 在服务登记中保持开放。这次换基不复测它。E2E-03 和 E2E-14 保持开放。

所有者于 2026-11-28T06:18:07+0800 将计划 024 作为 [GitHub PR #33](https://github.com/zemeng5208/winstrata/pull/33) 合并为 `d34d8cadb052270a2db9c3b299847f5e6d591d9b`。父提交是 `99ee221c74f22da63268462d8373c70b2047145f` 和 `7c84ef909ae811aedcf78bb75cf8a426d4e3bfc7`。这份记录不为该合并提交附加 CI 地址。[OI-046](OPEN_ITEMS.md#oi-046) 保持开放。[ERR-023](modules/core.md#err-023) 保持已解决。这次换基不复测它们。E2E-08 保持开放。

所有者于 2026-11-28T06:26:27+08:00 将计划 025 作为 [GitHub PR #32](https://github.com/zemeng5208/winstrata/pull/32) 合并为 `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07`。父提交是 `d34d8cadb052270a2db9c3b299847f5e6d591d9b` 和审查头 `21aed39dcbf4f59dc91929485d4a9b0591e9ec87`。文件树 `15515fe599215c000649b8cf193c63fff4c7b832`。作者 zemeng5208。签名验证为 GitHub。这份记录不为该合并提交附加 CI 地址。E2E-08 和 E2E-15 保持开放。较早计划 025 头上记录的检查只属于那些头。

## PR 026 验证

计划 026 从 main `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07` 开始。分支是 `pr/026-strata-budget`。`PLAN.md` 未改。请求的合并位置是紧接计划 025 之后、计划 027 之前。本计划不实现计划 027。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。`RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` 完成。随后 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过了 74 个 Core 测试、23 个内核测试、14 个协议库测试、2 个协议集成测试、3 个语言测试、5 个运行时生命周期测试、7 个服务测试、5 个桌面测试、6 个 `winstrata-strata-budget` 单元测试、3 个 `winstrata-strata-budget` 集成测试、3 个 `winstrata-strata-env` 测试、3 个 `winstrata-strata-health` 单元测试、2 个健康集成测试、1 个进程插件测试、8 个 `winstrata-strata-pulse` 单元测试、1 个脉冲观测测试、3 个注册表测试、13 个 `winstrata-strata-services` 单元测试、1 个服务观测测试、5 个 `winstrata-strata-startup` 库测试、2 个启动观测测试和 8 个 `winstrata-strata-trace` 测试。`tests/probes.rs` 在这台主机上编译出 0 项测试。限额集成测试分配了 8 MiB，把事件总线填到出现丢失，在 1 KiB 内存限额下暂停，恢复天花板后恢复，在队列限额为 0 时暂停，在测得 CPU 高于 1 ppm 时暂停，帧暂停期间 `regulation.jsonl` 不变，并且在 `budget_paused` 时拒绝 `emit`，同时 `EventBus::publish` 仍然入队。重复暂停没有再增加一条限额缺口。每条限额缺口都是没有 range 的 `GapReason::Lost`。禁用写入了 `joined`。Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`，通过 9 项测试。`Cargo.lock` 增加路径包 `winstrata-strata-budget`，没有新增外部 crate 版本。`windows-sys` 仍是 0.61.2。新增特性是 `Win32_System_ProcessStatus`。`pnpm-lock.yaml` 没有变化。[GUI_SOURCES.md](GUI_SOURCES.md) 没有变化。本计划不加入 Fluent UI 或 Astryx。

第一次 Windows 类型检查拒绝了限额集成测试里未使用的 `std::thread` 导入。该导入现在只在 Linux 上编译。三个限额集成测试已在这台主机上复测并通过。随后 `RUSTFLAGS="-Dwarnings" cargo check --locked --tests --target x86_64-pc-windows-msvc -p winstrata-core -p winstrata-strata-budget -p winstrata-runtime` 完成。这些 Windows 测试没有执行。[OI-050](OPEN_ITEMS.md#oi-050) 保持未测试。[OI-051](OPEN_ITEMS.md#oi-051) 保持未实现。[OI-047](OPEN_ITEMS.md#oi-047) 和 [OI-048](OPEN_ITEMS.md#oi-048) 保持开放。[OI-046](OPEN_ITEMS.md#oi-046) 和 [OI-049](OPEN_ITEMS.md#oi-049) 没有复测。E2E-08 和 E2E-15 保持开放。这个头上的四项门禁还没有回来。所有者合并。本 Agent 不合并。

## PR 018 验证

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`PATH` 上原有的 `node` 是 22.23.4）。换基到 `88249119943516437819d93eb7f7bcd50c3b45b8` 后的树通过 `RUSTFLAGS="-Dwarnings" cargo build --locked --workspace` 和 `RUSTFLAGS="-Dwarnings" cargo test --locked --workspace`：66 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、5 项桌面测试和 1 项进程插件测试。进程测试启动了 `/bin/sleep 120`。它为该子进程记录了一次带有 `procfs` 观察归属和完整时间的 `process.started`，同一身份至少各有一次 `process.thread.started` 和 `process.module.loaded`，并且 `tree.json` 将该子进程的父节点连到测试进程。随后一次采样没有重复这条启动。暂停期间采样计数保持不变。子进程被回收后出现一次完整性为部分的 `process.exited`，下一次采样没有重复它。禁用向 `released` 写入 `joined`，采集进程已经退出，采样计数不再变化。`Cargo.lock` 增加路径包 `winstrata-strata-process`，没有新增外部 crate 版本。

这台主机没有运行 Windows 测试、普通 Windows GUI 会话或已签名驱动。E2E-02 和 E2E-03 没有完成。本计划没有改动官方壳，[GUI_SOURCES.md](GUI_SOURCES.md) 没有变化。ETW、内核回调、命令行，以及只存在于两次采样之间的进程仍开放在 [OI-015](OPEN_ITEMS.md#oi-015)。

## PR 027 验证

计划 027 基于 main `2b4912a715a957b48e5451514a3a6d8393203545`，即 GitHub PR #27（计划 019）的合并，随后并入 main 直至 `5ec88a15db88c3f323445123d60733b89103cddc`，使分支在计划 020 至 026 进入 main 之后仍可合并。分支是 `pr/027-strata-script`。`PLAN.md` 没有改动。请求的合并位置是紧接计划 026 之后、计划 028 之前。本计划不实现 028。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-toolchain/node/bin/node` 的 Node.js 24.22.3（`PATH` 上原有的 `node` 是 22.23.4）。并入 `bf99de7cc834dc0db0ad62d399a3bcb588f420f9` 之后，`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过：69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、1 项进程插件测试、3 项注册表测试、3 项环境测试、8 项跟踪测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试创建、编辑、着色、补全并诊断了脚本，运行了 Python、JavaScript 和 TypeScript，暂停并继续了调试器，触发了手动、事件、定时和条件，执行了发布、订阅和私有存储权限，拒绝了缺失模块，让死循环超时，拒绝读取 `/etc/passwd` 和写入 `presets/`，并且该目录保持为空。禁用写入了 `joined`。进程采集测试仍然记录了一个真实子进程，采样行为没有改变。`Cargo.lock` 保留计划 020 和 021 的路径包，并增加 `winstrata-strata-script`。没有新增外部 crate 版本。

并入 main `6eebc2a` 之后，同一台主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试仍然运行了 Python、JavaScript 和 TypeScript，并且预设保持为空。`official_plugins_stay_absent_until_their_own_plans` 通过：只有程序位于运行时旁边时才登记 `strata.script` 和 `strata.services`。进程、注册表、环境、跟踪和服务的采集测试仍然通过。`Cargo.lock` 同时保留 `winstrata-strata-services`。没有新增外部 crate 版本。

并入 main `99ee221c74f22da63268462d8373c70b2047145f` 之后，同一台主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试仍然运行了 Python、JavaScript 和 TypeScript，并且预设保持为空。`official_plugins_stay_absent_until_their_own_plans` 通过：只有程序位于运行时旁边时才登记 `strata.script` 和 `strata.startup`。`Cargo.lock` 同时保留 `winstrata-strata-startup`。没有新增外部 crate 版本。OI-044、OI-045、E2E-07 和 E2E-12 保持开放。OI-049 仍是计划 023。

并入 main `d34d8cadb052270a2db9c3b299847f5e6d591d9b` 之后，同一台主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 69 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、8 项 `winstrata-strata-pulse` 测试、1 项脉冲观测测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试仍然运行了 Python、JavaScript 和 TypeScript，并且预设保持为空。`official_plugins_stay_absent_until_their_own_plans` 通过：只有程序位于运行时旁边时才登记 `strata.script` 和 `strata.pulse`。`Cargo.lock` 同时保留 `winstrata-strata-pulse`。没有新增外部 crate 版本。OI-044、OI-045、E2E-07 和 E2E-12 保持开放。OI-046 仍是计划 024。OI-049 仍是计划 023。

并入 main `27f5d3c0d04947c88e0fb2946d88eb6e1ed08d07` 之后，同一台主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 71 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、8 项 `winstrata-strata-pulse` 测试、1 项脉冲观测测试、3 项 `winstrata-strata-health` 测试、2 项自身诊断测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试仍然运行了 Python、JavaScript 和 TypeScript，并且预设保持为空。`official_plugins_stay_absent_until_their_own_plans` 通过：只有程序位于运行时旁边时才登记 `strata.script` 和 `strata.health`。`Cargo.lock` 同时保留 `winstrata-strata-health`。没有新增外部 crate 版本。OI-044、OI-045、E2E-07 和 E2E-12 保持开放。OI-042 仍在 Windows Server 2022 上关闭。OI-046 仍是计划 024。OI-047 和 OI-048 仍是计划 025。OI-049 仍是计划 023。

无头 Chrome 加载了官方壳，打开脚本页，并点击了检查预设。唯一发出的命令是带 `{"op":"empty"}` 的 `script-workbench`。页面显示预设为 0，并且工作台没有在运行。选择存储位置之前的桥接测试返回同样的空闲结果，也没有创建插件目录。桥接上的 `enable` 仍然返回 403。

头 `e08cf7ee2dfe42303276a0426d7cec46a6f02867` 的 Linux 工作区检查通过，Windows 工作区检查失败。工作台测试在脚本运行前要求 `winstrata_shim.dll`。这是 [ERR-022](modules/strata-script.md#err-022)。头 `a66da7b749ef5657d55f72cccd2d699783dd4a6f` 的 Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。Windows 工作台测试通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46069484949/job/140742722189)。ERR-022 由该作业解决。Windows 上的官方脚本页和 Windows AppContainer 仍是 [OI-044](OPEN_ITEMS.md#oi-044) 和 [OI-045](OPEN_ITEMS.md#oi-045)。[OI-039](OPEN_ITEMS.md#oi-039) 仍是计划 020 的环境事项。OI-040 至 OI-042 仍属于计划 025。[OI-043](OPEN_ITEMS.md#oi-043) 仍是计划 022。E2E-07 和 E2E-12 未完成。所有者合并。本 Agent 不合并。

并入 main `5ec88a15db88c3f323445123d60733b89103cddc` 之后，同一台主机运行了 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。它通过了 74 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、6 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、8 项 `winstrata-strata-pulse` 测试、1 项脉冲观测测试、3 项 `winstrata-strata-health` 测试、2 项自身诊断测试、6 项 `winstrata-strata-budget` 单元测试、3 项限额调节测试、3 项脚本单元测试和 1 项脚本工作台测试。工作台测试仍然运行了 Python、JavaScript 和 TypeScript，并且预设保持为空。`official_plugins_stay_absent_until_their_own_plans` 通过：只有程序位于运行时旁边时才登记 `strata.script` 和 `strata.budget`。`Cargo.lock` 同时保留 `winstrata-strata-budget`。没有新增外部 crate 版本。OI-044、OI-045、E2E-07 和 E2E-12 保持开放。OI-042 仍在 Windows Server 2022 上关闭。OI-046 仍是计划 024。OI-047 和 OI-048 仍是计划 025。OI-049 仍是计划 023。OI-050 和 OI-051 仍是计划 026。

## PR 028 验证

计划 028 从 main `4ed6298d4e6eb927d564472ff3122d4f12bd8f05` 开始，即计划 027 的合并。分支是 `pr/028-strata-filter`。`PLAN.md` 没有改动。本计划不实现计划 029、030 或任何更后的计划。拉取请求保持草稿。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node-24/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。`RUSTFLAGS="-Dwarnings" cargo test --locked --workspace` 通过：74 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、7 项桌面测试、3 项环境测试、1 项进程插件测试、3 项注册表测试、8 项跟踪测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、8 项 `winstrata-strata-pulse` 测试、1 项脉冲观测测试、3 项 `winstrata-strata-health` 测试、2 项自身诊断测试、6 项 `winstrata-strata-budget` 单元测试、3 项限额调节测试、3 项脚本单元测试、1 项脚本工作台测试、4 项 `winstrata-strata-filter` 库测试和 1 项过滤集成测试。这台主机上的 `tests/probes.rs` 编译出 0 项测试。过滤集成测试丢掉了标记为自身的写入、日志和 IPC，保留了外部修改，丢掉了未标记的原始包，应用了 GUI 排除，对整个批次运行了一次 Python 脚本，写入了一个 `WFB1` 文件，忽略了随后对该文件的自身观察，并在脚本标识缺失时记录了回退。禁用写入了 `joined`。`official_plugins_stay_absent_until_their_own_plans` 通过：只有 `winstrata-strata-filter` 位于运行时旁边时才登记 `strata.filter`。Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`，9 项测试通过。`Cargo.lock` 增加路径包 `winstrata-strata-filter`，没有新增外部 crate 版本。`pnpm-lock.yaml` 没有改动。

无头 Chrome 加载了官方壳，打开过滤页，输入 `/tmp/gui-noise`，并点击了保存规则和显示计数。发出的命令是该排除规则的 `filter-apply` 和 `show` 的 `filter-apply`。页面显示 kept 0、avoided 0、overhead 0，并且过滤没有在运行。选择存储位置之前的桥接测试返回同样的空闲结果，也没有创建插件目录。页面不发送 `enable`。这次 Linux 会话不关闭 [OI-053](OPEN_ITEMS.md#oi-053)。

这台主机没有安装 `x86_64-pc-windows-msvc` 目标，也没有执行 Windows 过滤测试。[OI-053](OPEN_ITEMS.md#oi-053) 保持未测试。

头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 的 Linux 工作区检查、Windows 工作区检查和 Workspace 检查通过。[Linux 作业](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784425938) · [Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140784426136) · [Workspace 作业](https://github.com/zemeng5208/winstrata/actions/runs/46082494823/job/140785027756)。Windows 日志在 2026-11-27T23:28:02Z 显示 `gui_script_batch_io_and_self_recursion ... ok`，过滤库测试通过 4 项。这关闭该头上的 [OI-052](OPEN_ITEMS.md#oi-052)。已发布的 `winstrata/merge-policy` 状态失败，描述是 “PR is in draft”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46082494828)。该状态是草稿门禁。这份记录不把拉取请求标为可审查。[OI-052](OPEN_ITEMS.md#oi-052) 只对这次记录的作业关闭。[OI-053](OPEN_ITEMS.md#oi-053) 保持未测试。[OI-039](OPEN_ITEMS.md#oi-039) 仍是计划 020。[OI-042](OPEN_ITEMS.md#oi-042) 仍在 Windows Server 2022 上关闭。[OI-043](OPEN_ITEMS.md#oi-043) 仍是计划 022。[OI-044](OPEN_ITEMS.md#oi-044) 和 [OI-045](OPEN_ITEMS.md#oi-045) 仍是计划 027。[OI-046](OPEN_ITEMS.md#oi-046) 仍是计划 024。[OI-047](OPEN_ITEMS.md#oi-047) 和 [OI-048](OPEN_ITEMS.md#oi-048) 仍是计划 025。[OI-049](OPEN_ITEMS.md#oi-049) 仍是计划 023。[OI-050](OPEN_ITEMS.md#oi-050) 和 [OI-051](OPEN_ITEMS.md#oi-051) 仍是计划 026。[ERR-021](modules/strata-services.md#err-021) 保持开放。没有新的错误记录。E2E-04、E2E-05、E2E-07 和 E2E-08 保持开放。拉取请求保持草稿时，没有一次新的已发布 `winstrata/merge-policy` 成功。所有者把草稿标为可审查并合并。本 Agent 不合并。

## PR 029 验证

计划 029 从 main `4ed6298d4e6eb927d564472ff3122d4f12bd8f05` 开始，这次换基包含 main `f63fcb887898b1c8d409c1ab442b7f99439b900f`，即计划 028 的合并。分支是 `pr/029-strata-tag`。`PLAN.md` 没有改动。请求的合并位置是紧接计划 028 之后、计划 030 之前。这里不开始计划 030。计划 028 的 OI-052 和 OI-053 按该计划写下的内容保留。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。pid 1 是 `tini`。`RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace` 完成。随后 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace` 通过了 74 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、7 项桌面测试、6 项 `winstrata-strata-budget` 单元测试、3 项限额调节测试、3 项环境测试、3 项 `winstrata-strata-health` 单元测试、2 项自身诊断测试、1 项进程插件测试、8 项 `winstrata-strata-pulse` 单元测试、1 项脉冲观测测试、3 项注册表测试、3 项脚本单元测试、1 项脚本工作台测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、8 项跟踪测试和 2 项 `winstrata-strata-tag` 测试。`tests/probes.rs` 和仅 Windows 的测试二进制在这台主机上编译出 0 项测试。文档测试编译出 0 项。`manual_script_and_plugin_tags_keep_untagged_packets_off_disk` 给一条真实环回流和一个真实文件打了标记，通过持有 `plugin.call` 的已启用脚本标记了同一条流的依据，并通过 `fixture.tagger` 标记了一个进程。伪造的 actor 被覆盖。默认的仅内存策略没有写报文文件。未标记和被拒绝的标记也没有写。一次合格标记只写了一个捕获文件。对已释放编号的后续标记返回 `unavailable` 并发布 `tag.late`。模式 `all` 返回 `policy_rejected`。禁用写入了 `joined`。`uninstall` 返回 `builtin_retained`。`tag_stays_absent_until_the_binary_is_beside_the_runtime` 返回 `implementation_absent`。`official_plugins_stay_absent_until_their_own_plans` 通过：只有 `winstrata-strata-tag` 位于运行时旁边时才登记 `strata.tag`。

Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`，通过 9 项测试。默认 `node` 是 v22.23.4，因此没有运行 `cargo dev doctor`。`Cargo.lock` 增加路径包 `winstrata-strata-tag`，没有新增外部 crate 版本。`pnpm-lock.yaml` 没有变化。官方壳从已批准来源重新构建。无头 Chrome 加载了这个壳，打开标记页，并点击了提交标记。唯一发出的命令是 `tag-apply`。页面显示 `safety none`，并且 StrataTag 没有在运行。选择存储位置之前的桥接测试返回 `enabled` false 和 `safety` `none`，没有创建插件目录，`enable` 仍然返回 403。这台主机没有 `x86_64-pc-windows-msvc` 目标，因此没有执行 Windows 测试，也没有做 Windows 类型检查。该缺口是 [OI-055](OPEN_ITEMS.md#oi-055)。Windows 标记页是 [OI-054](OPEN_ITEMS.md#oi-054)。本机 Agent 标记是 [OI-056](OPEN_ITEMS.md#oi-056)。计划 028 保留 OI-052 和 OI-053。这份记录不改写它们。[E2E-04](../roadmap/ACCEPTANCE.md#e2e-04) 和 [E2E-05](../roadmap/ACCEPTANCE.md#e2e-05) 未完成。[ERR-021](modules/strata-services.md#err-021) 仍留在服务登记中。`plugins/strata-tag` 没有错误。已被取代的头 `e3dcdd2a89df501b885f3941f4d5312c035126d8` 上，Linux 工作区检查通过，Windows 工作区检查失败。`debug-start` 返回 `faulted`。这是 [ERR-024](modules/strata-script.md#err-024)。Workspace 检查因 Windows 失败而失败。已发布的 `winstrata/merge-policy` 状态失败，描述是 “PR is in draft”。这个草稿结果是预期的。这份记录不把拉取请求标为可审查。ERR-024 的 Windows 复测还没有记录。当前头上的四项门禁还没有回来。所有者合并。本 Agent 不合并。

本分支纳入 main `f63fcb887898b1c8d409c1ab442b7f99439b900f` 之后，同一台 Linux 主机在 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3 下运行了 `RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace`，随后运行 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace`。这次通过了 74 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、8 项桌面测试、6 项 `winstrata-strata-budget` 单元测试、3 项限额调节测试、3 项环境测试、4 项 `winstrata-strata-filter` 库测试、1 项过滤集成测试、3 项 `winstrata-strata-health` 单元测试、2 项自身诊断测试、1 项进程插件测试、8 项 `winstrata-strata-pulse` 单元测试、1 项脉冲观测测试、3 项注册表测试、4 项脚本单元测试、1 项脚本工作台测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、2 项 `winstrata-strata-tag` 测试和 8 项跟踪测试。`tests/probes.rs` 和仅 Windows 的测试二进制编译出 0 项测试。文档测试编译出 0 项。`official_plugins_stay_absent_until_their_own_plans` 通过：只有各自的程序位于运行时旁边时才登记 `strata.filter` 和 `strata.tag`。桌面测试包含空闲的过滤页和空闲的标记页。脚本单元测试包含 `a_partial_pause_file_is_read_after_it_is_complete`。这次 Linux 结果不关闭 [ERR-024](modules/strata-script.md#err-024)。Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`，通过 9 项测试。`Cargo.lock` 同时保留两个路径包，没有新增外部 crate 版本。`pnpm-lock.yaml` 没有变化。官方壳从已批准来源重新构建，同时包含 `/filters` 和 `/tags`。这台主机仍然没有 `x86_64-pc-windows-msvc` 目标。[OI-054](OPEN_ITEMS.md#oi-054)、[OI-055](OPEN_ITEMS.md#oi-055) 和 [OI-056](OPEN_ITEMS.md#oi-056) 保持开放。[OI-052](OPEN_ITEMS.md#oi-052) 和 [OI-053](OPEN_ITEMS.md#oi-053) 按计划 028 写下的内容保留。这次换基头上的四项门禁还没有回来。拉取请求保持草稿。所有者把它标为可审查并合并。本 Agent 不合并。

头 `a4f2edd6efd32a504723664f037677f294279592` 上，Linux 工作区检查于 2026-11-27T23:46:51Z 成功（[作业 140790097932](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790097932)），Windows 工作区检查于 2026-11-27T23:47:48Z 成功（[作业 140790098053](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053)），Workspace 检查于 2026-11-27T23:47:54Z 成功（[作业 140790639964](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790639964)）。三项都属于运行 46084283846。这些结果只属于那个头。这次登记提交不携带它们。Windows 日志显示 `editor_languages_debug_triggers_logs_permissions_and_empty_presets ... ok` 和 `a_partial_pause_file_is_read_after_it_is_complete ... ok`，这只对那次复测解决 [ERR-024](modules/strata-script.md#err-024)。同一份日志显示 `manual_script_and_plugin_tags_keep_untagged_packets_off_disk ... ok` 和 `tag_stays_absent_until_the_binary_is_beside_the_runtime ... ok`，这只对那个头和那个作业关闭 [OI-055](OPEN_ITEMS.md#oi-055)。这次关闭不是超出关闭条件的编写主机通过，也不是豁免。[OI-054](OPEN_ITEMS.md#oi-054) 和 [OI-056](OPEN_ITEMS.md#oi-056) 保持开放。[OI-052](OPEN_ITEMS.md#oi-052) 仍只对头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 关闭，[OI-053](OPEN_ITEMS.md#oi-053) 保持开放。这两行仍是计划 028 的原文。头 `a4f2edd6efd32a504723664f037677f294279592` 上最新的已发布 `winstrata/merge-policy` 状态仍是草稿失败，状态 60084632535，时间 2026-11-27T23:49:51Z，[运行 46084623319](https://github.com/zemeng5208/winstrata/actions/runs/46084623319)，描述是 “PR is in draft”。“Evaluate merge policy from main” 不是这个已发布门禁。这次登记提交自己的 Linux、Windows、Workspace 和已发布 `winstrata/merge-policy` 结果还没有回来。拉取请求保持草稿。

## PR 030 验证

计划 030 从 main `cce7f6d1ed6b58cfd6ab12fb28e778a2782a2f6b` 开始，其中包含计划 029 在审查头 `b078344da68ccd4f34bbdb7703707ee0b1c1027f` 的合并。分支是 `pr/030-strata-storage`。`PLAN.md` 没有改动。请求的合并位置是紧接计划 029 之后、计划 031 之前。这里不开始计划 031。OI-039 至 OI-056 和 ERR-019 至 ERR-024 保持已有记录。[OI-024](OPEN_ITEMS.md#oi-024) 仍是待所有者决定的事项。本计划不关闭它。

在这台 Linux x86_64 主机上，Rust 1.100.0、Python 3.12.3，以及 `/tmp/winstrata-node/bin/node` 的 Node.js 24.22.3（`WINSTRATA_NODE`；`PATH` 上原有的 `node` 是 v22.23.4）。pid 1 是 `tini`。`RUSTFLAGS="-Dwarnings" cargo build --locked --offline --workspace` 完成。随后 `RUSTFLAGS="-Dwarnings" cargo test --locked --offline --workspace` 通过了 78 项 Core 测试、23 项内核测试、14 项协议库测试、2 项协议集成测试、3 项语言测试、5 项运行时生命周期测试、7 项服务测试、9 项桌面测试、6 项 `winstrata-strata-budget` 单元测试、3 项限额调节测试、3 项环境测试、4 项 `winstrata-strata-filter` 库测试、1 项过滤集成测试、3 项 `winstrata-strata-health` 单元测试、2 项自身诊断测试、1 项进程插件测试、8 项 `winstrata-strata-pulse` 单元测试、1 项脉冲观测测试、3 项注册表测试、4 项脚本单元测试、1 项脚本工作台测试、13 项 `winstrata-strata-services` 库测试、1 项服务观测测试、5 项 `winstrata-strata-startup` 库测试、2 项启动观测测试、1 项 `winstrata-strata-storage` 测试、2 项 `winstrata-strata-tag` 测试和 8 项跟踪测试。`tests/probes.rs` 和仅 Windows 的测试二进制在这台主机上编译出 0 项测试。文档测试编译出 0 项。

`thresholds_survive_restart_and_confirmed_deletion_updates_indexes` 通过持有 `plugin.call` 的已启用脚本配置了十进制阶梯，重启后仍保留等待中的警告和一次拒绝，拒绝了过期、容量和伪造的确认，然后只在 `confirm_storage` 之后删除一个捕获分段。重新打开没有恢复该捕获。受保护的原因保留了它的分段。已保存日志只在确认之后删除。`<user>/logs` 以外的文件仍然存在。禁用插件后仍然返回 `storage` `ready`。`confirmed_segment_drop_updates_the_index_after_reopen` 移除了指向已删除对象的关系。`official_plugins_stay_absent_until_their_own_plans` 通过：只有 `winstrata-strata-storage` 位于运行时旁边时才登记 `strata.storage`。

Node.js 24.22.3 运行 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`，通过 9 项测试。默认 `node` 是 v22.23.4，因此没有运行 `cargo dev doctor`。官方壳用这个默认 Node 和已批准来源重新构建。`packages/ui/dist/shell.js` 包含 `/storage` 和 `storage-status`。`Cargo.lock` 增加路径包 `winstrata-strata-storage`，没有新增外部 crate 版本。`pnpm-lock.yaml` 没有变化。选择存储位置之前的桥接测试返回 `enabled` false 和 `storage` `unavailable`，没有创建插件目录，页面源码不发送 `enable`。头 `f4b27ac0f128ecf5548f9b32f0aab888112bff06` 上，Linux 工作区检查通过。Windows 第 1 次尝试，[作业 140801875313](https://github.com/zemeng5208/winstrata/actions/runs/46087953366/job/140801875313)，在存储集成测试运行之前于 `plugins/strata-process` 超时。本计划不修改那个包。Windows 第 2 次尝试，[作业 140803723177](https://github.com/zemeng5208/winstrata/actions/runs/46087953366/job/140803723177)，于 2026-11-28T00:35:38Z 完成，`thresholds_survive_restart_and_confirmed_deletion_updates_indexes` 在 `cleanup.rs:253` 失败，错误是 `storage must be owned by the current user with its private DACL`。这是 [ERR-025](modules/strata-storage.md#err-025)。Workspace 检查因 Windows 失败而失败。已发布的 `winstrata/merge-policy` 状态失败，描述是 “PR is in draft”。这些结果只属于那个头。[OI-058](OPEN_ITEMS.md#oi-058) 保持开放。Windows 存储页是 [OI-059](OPEN_ITEMS.md#oi-059)。托盘提示仍是产品名（[OI-057](OPEN_ITEMS.md#oi-057)）。MCP 配置是 [OI-060](OPEN_ITEMS.md#oi-060)。[E2E-05](../roadmap/ACCEPTANCE.md#e2e-05) 和 [E2E-15](../roadmap/ACCEPTANCE.md#e2e-15) 未完成。拉取请求保持草稿。所有者把它标为可审查并合并。本 Agent 不合并。

修复按 Core 私有文件所用的显式所有者和受保护 DACL 创建插件文件。`open_existing` 没有放宽。计划 018 没有改动。在这台 Linux 主机上，`RUSTFLAGS="-Dwarnings" cargo test --locked --offline -p winstrata-strata-storage --test cleanup` 通过了 `thresholds_survive_restart_and_confirmed_deletion_updates_indexes`。这次通过不关闭 [ERR-025](modules/strata-storage.md#err-025) 或 [OI-058](OPEN_ITEMS.md#oi-058)。`RUSTFLAGS="-Dwarnings" cargo check --target x86_64-pc-windows-msvc --offline -p winstrata-strata-storage` 编译了插件。`Cargo.lock` 给这个路径包增加了 `windows-sys`，没有新增 crate 版本。下一段的 Windows 复测只属于头 `2b4a20271a626607cdff60f1b97db62de930cda7`。拉取请求保持草稿。

头 `2b4a20271a626607cdff60f1b97db62de930cda7` 上，Linux 工作区检查于 2026-11-28T01:42:59Z 成功（[作业 140822369632](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822369632)），Windows 工作区检查于 2026-11-28T01:44:07Z 成功（[作业 140822369803](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822369803)），Workspace 检查于 2026-11-28T01:44:12Z 成功（[作业 140822961595](https://github.com/zemeng5208/winstrata/actions/runs/46094411828/job/140822961595)）。三项都属于运行 46094411828。Windows 日志显示 `thresholds_survive_restart_and_confirmed_deletion_updates_indexes ... ok`。这只对那个头和那个 Windows 作业关闭 [ERR-025](modules/strata-storage.md#err-025) 和 [OI-058](OPEN_ITEMS.md#oi-058)。这不是豁免。这次登记提交不携带那些结果。头 `2b4a20271a626607cdff60f1b97db62de930cda7` 上已发布的 `winstrata/merge-policy` 状态是失败，状态 60088250937，时间 2026-11-28T01:42:20Z，描述是 “PR is in draft”，[运行 46094430077](https://github.com/zemeng5208/winstrata/actions/runs/46094430077)。这个草稿结果是预期的。[OI-057](OPEN_ITEMS.md#oi-057)、[OI-059](OPEN_ITEMS.md#oi-059)、[OI-060](OPEN_ITEMS.md#oi-060) 和 [OI-024](OPEN_ITEMS.md#oi-024) 保持开放。拉取请求保持草稿。

## PR 055 验证

计划 055 从 `main` `4f257aee948d10af41e7fbddb96d8cfaa46697af` 开始，位于隔离工作树 `.winstrata/worktrees/pr-055-platform-isolation` 的分支 `pr/055-platform-isolation`。本次新增双语[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)（核对基线 `4f257aee948d10af41e7fbddb96d8cfaa46697af`）、[AG-65](../AGENTS.md#ag-65)、根 `AGENTS.md` 与中文根规范的强制主动阅读入口、关联文档及 [OI-061](OPEN_ITEMS.md#oi-061)。不修改运行时代码、既有 Linux 技术储备或锁文件。已用 Node.js 24.22.3 通过 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`、`git diff --check` 及双语相对链接/锚点核验。依据 [AG-12](../standards/GIT_AND_PR.md#ag-12) 与 [AG-60](../AGENTS.md#ag-60)，需由所有者发表 `Approve gate policy at <full head SHA>` 评论审批后合并。

## PR 054 验证

计划 054 起步于 `4f257ae`，随后在分支 `pr/054-windows11-remediation` 同步合并 `main` `27585604b198e663ee8fd542dac3db0cf7036e26`（[计划 055](../roadmap/PLAN.md#pr-055)），请求合并位置紧接 055 之后、031 之前（`030` -> `055` -> `054` -> `031`）。依据 [AG-65](../AGENTS.md#ag-65)，本记录引用基线提交 `27585604b198e663ee8fd542dac3db0cf7036e26` 的[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)，并在本 PR 内同步更新中英文版 `PLATFORM_ISOLATION.md` 的 Windows 11 AppContainer 与桌面宿主变更及实测结果，同时保留全部 Linux 技术储备不动。缺失工具仅安装于项目忽略目录 `.winstrata/` 内，未新建本地用户、未注册系统服务、未加载驱动或调整磁盘分区：为 `1.100.0-x86_64-pc-windows-msvc` 安装 `rustfmt` 组件，并在 `.winstrata/toolchain/wireshark/App/Wireshark` 安装便携版 `TShark (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)` 与 `Editcap (Wireshark) 4.6.10 (v4.6.10-0-geac916f07299)`。

在 Windows 11 家庭中文版 x64（`10.0.26200`，内部版本 `26200`，普通未提权用户 `windows_ordinary`，无管理员令牌）上的实测结果如下：
- `4f257ae` 基线与可行性实测：`cargo dev doctor`（`rustc 1.100.0`、`Node.js 24.22.3`、`pnpm 11.25.0`）、`cargo dev build`、`pnpm install --frozen-lockfile --lockfile-only`、`.github/scripts/pr004-windows.ps1`（`cim-os` 180 ms、`event-log` 8 条记录 49 ms、`job-object` win32Error 1816 / 2 个成员退出 42 ms、`administratorToken: false`）、`.github/scripts/pr004-appcontainer.ps1`（`readExitCodes: [5,0,5]`、`requestedExtraCapabilities: 0`、5092 ms）与 `.github/scripts/pr004-mcp.test.mjs`（1/1 通过）全部通过。嵌入式 Edge WebView2 `158.0.4370.45`（微软签名 `WebView2Loader.dll` `1.0.2903.40`）离线通过 UI Moments 检查（`packages/ui/vendor/ui-moments/gallery/originals/index.html`、`startupMs: 531`、`blockedExternalRequests: 0`、`samples: 30`、`intervalMedianMs: 6.1`、`intervalP95Ms: 54.6`），并完成真实官方 GUI 会话验证（`startupMs: 685`、初始主题未写入、三套主题写入 `gui.json`、`zh-CN` 切换、`/service` 显示 `windows_ordinary`、D 盘引导与 `live`/`pause`/`resume`/`history`、`/scripts` `presets: 0`、`/filters` `kept: 0`、`/tags` `safety: "none"`、`/storage` 阈值 `1000000000`、`480x700` `scrollWidth: 480`）。
- 工作区基线 `cargo test --locked --workspace --no-fail-fast` 通过 17 个目标（`winstrata-desktop` 9、`winstrata-protocols` 14+2+1、`winstrata-runtime::lifecycle` 5、`winstrata-service` 7、`winstrata-strata-budget` 6+3、`winstrata-strata-filter` 4+1、`winstrata-strata-health` 3+2、`winstrata-strata-process` 1、`winstrata-strata-pulse` 5+1、`winstrata-strata-script` 4+1、`winstrata-strata-services` 14+1+1/2 `scm`、`winstrata-strata-startup` 6+1、`winstrata-strata-storage` 1、`winstrata-strata-tag` 2、`winstrata-strata-trace` 8）；6 个需管理员令牌的目标仅报 Win32 Error 5（`拒绝访问`：`winstrata-core` 76/78、`winstrata-kernel` 22/24、`winstrata-strata-env` 2/6、`winstrata-strata-registry` 3/5、`winstrata-strata-services --test scm` 1/2 含未解决的 [ERR-021](modules/strata-services.md#err-021)、`winstrata-strata-startup --test probes` 0/1）。
- 分支 `pr/054-windows11-remediation` 的修复与验证（已在合并 `27585604b198e663ee8fd542dac3db0cf7036e26` 后重测）：
  - 完成 `toolchains/dev` 格式化（[OI-021](OPEN_ITEMS.md#oi-021)），`cargo fmt --check -p winstrata-dev` 退出码为 0。
  - 修复 `plugins/strata-process/tests/observe.rs` 未使用变量告警（`assert!(plugin_pid > 0);`）。
  - 修复 Windows AppContainer Python/Node 前缀授权与 `sys._base_executable` venv 解析（[ERR-026](modules/core.md#err-026)），`cargo test --locked -p winstrata-runtime --test languages_windows` 通过 2/2（`windows_language_plugins_enforce_the_container_boundary` 与 `declared_windows_node_and_python_match_project_pins`），共享运行时目录无 `S-1-15-2-*` 残留。
  - 修复 `apps/desktop` 通过 `vswhere.exe`（`CREATE_NO_WINDOW`）校验并发现 x64 `WebView2Loader.dll`、`ICoreWebView2Controller` `AddRef`/存储/`Close`/`Release`、`WM_SIZE` 缩放、`WM_PAINT` 回退地址绘制、`WM_DESTROY` 资源释放以及存储待确认托盘提示（[ERR-027](modules/desktop.md#err-027)、[OI-057](OPEN_ITEMS.md#oi-057)）；`cargo test --locked -p winstrata-desktop` 全部 11 项通过，含 `tray_tip_shows_pending_storage_categories_and_keeps_files` 与 `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`。
  - 通过 `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment`（`WINSTRATA_REQUIRE_PCAP_TOOLS=1`）使用 `TShark` 4.6.10 与 `Editcap` 4.6.10 核验风险标记 PCAPNG 分段（`"reason": "risk.connection"` 与 `0x0A0D0D0A`，[OI-006](OPEN_ITEMS.md#oi-006)）。
  - 登记 [ERR-028](modules/core.md#err-028) / [OI-062](OPEN_ITEMS.md#oi-062)（开放）：`node.exe` 静态导入 `USER32.dll`/`SHELL32.dll`/`ole32.dll`，当继承桌面 DACL 仅授予 `AC` `CCDTCRRC` 权限时，零能力 AppContainer 启动以 `0xC0000142`（`STATUS_DLL_INIT_FAILED`）退出。
  - 同步更新双语 `PLATFORM_ISOLATION.md`（[AG-65](../AGENTS.md#ag-65)），并通过 `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`、`cargo dev doctor`、`cargo dev build` 与 `cargo check --locked --workspace --all-targets`。
  - 按 2026-11-28 所有者本机约束暂缓 Windows 10（[OI-001](OPEN_ITEMS.md#oi-001)）、ReFS 卷（[OI-002](OPEN_ITEMS.md#oi-002)）、第二台物理机（[OI-003](OPEN_ITEMS.md#oi-003)）、第二个本地账户（[OI-004](OPEN_ITEMS.md#oi-004)）、签名驱动/HVCI（[OI-007](OPEN_ITEMS.md#oi-007)）、仅 Linux `cross-probe`（[OI-012](OPEN_ITEMS.md#oi-012)）和 SCM 服务注册（[OI-014](OPEN_ITEMS.md#oi-014)）。已提交至分支 `pr/054-windows11-remediation` 并发起 pull request，待所有者发表 `Approve gate policy at <full head SHA>` 后由所有者合并；未向 `main` 推送或合并。

在头 `78126971cc4b18ef08f9285dc10d04842becd598`（GitHub PR #41）上，[Linux 工作区检查](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171643)通过，而 `windows-2022`（`20261123.376.1`）上的 [Windows 工作区检查](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171830)在 `runtimes/tests/languages_windows.rs:208` 因 `PluginError { code: "unhealthy", detail: "plugin timed out" }`（`EXCHANGE_WAIT = 3s`）失败，已登记为 [ERR-029](modules/core.md#err-029)。依据 [AG-65](../AGENTS.md#ag-65)，本次修复主动阅读了 `main` 提交 `27585604b198e663ee8fd542dac3db0cf7036e26` 与分支提交 `78126971cc4b18ef08f9285dc10d04842becd598` 的[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)，并在本分支原位同步双语规范。在不修改 `EXCHANGE_WAIT`、`sock.settimeout(1)`、沙箱安全边界及任何既有测试断言的前提下，`core/src/plugins/sandbox.rs` 对非继承节点（`prefix`、`Lib` 及单文件）改用单句柄 `SetKernelObjectSecurity`（保留 `SE_DACL_PROTECTED` 与 `SE_DACL_AUTO_INHERITED`）以杜绝 Win32 `ntmarta` 向 `Lib\site-packages` 递归重传播 ACL，恢复对 `Lib\__pycache__` 预编译字节码的只读执行授权并继续隔离 `site-packages` 及跳过非运行时标准库目录（`test`、`tests`、`idlelib`、`tkinter`、`turtledemo`、`ensurepip`、`venv`），在 `S-1-15-2-1` 已覆盖只读权限时跳过冗余写，通过 `ACL_LOCK` 串行化前缀 DACL 读改写，并补充 `core/src/plugins/sandbox.rs` Windows SDDL 单元测试与 `runtimes/tests/languages_windows.rs` 真实 AppContainer 回归测试 `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets`。在 Linux x86_64 验证主机（`Rust 1.100.0`、`Python 3.12.16`）上，`RUSTFLAGS="-Dwarnings" cargo check --locked --target x86_64-pc-windows-msvc --workspace --all-targets`、`RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-core`（79/79）及 `node --test .github/scripts/merge-policy.test.mjs` 均已通过，`Cargo.lock` 与 `pnpm-lock.yaml` 无变更。在头 `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec`（运行 `46178533505`）上，`Linux workspace checks` 于 `2026-11-28T18:57:37Z` 成功（[作业 141082630282](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630282)），`windows-2022` 上的 `Windows workspace checks` 于 `2026-11-28T18:58:21Z` 成功（[作业 141082630472](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630472)，2 项 `sandbox::windows::tests` 单元测试与 3/3 项 `languages_windows.rs` 测试在 `3.55s` 内通过），`Workspace checks` 于 `2026-11-28T18:58:27Z` 成功（[作业 141083102888](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141083102888)），解决 [ERR-029](modules/core.md#err-029)。本次记录提交用于落盘上述复测证据，由所有者在当前最新头 SHA 上发表策略确认评论并合并。

<a id="pr-031-验证"></a>

## PR 031 验证

计划 031（`strata.net` / `StrataNet`，`PL-02`）从已合并 `PR 054` 的 `main` 提交 `9fa7f5c1d92ff03c52bbd8343b86c26317779da9` 检出分支 `pr/031-strata-net`。依据 [AG-65](../AGENTS.md#ag-65)，本次开发先在基线提交 `9fa7f5c1d92ff03c52bbd8343b86c26317779da9` 主动阅读[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)，修改平台与共享代码（`plugins/strata-net/src/{platform.rs,windows.rs,linux.rs}` 与 `core/src/{network.rs,hybrid/pcap.rs,plugins/net.rs}`）后同步更新中英文 `PLATFORM_ISOLATION.md`，并保持既有 Linux 技术储备不动，同步维护双语 `NET.md`、`PLUGINS.md`、`NETWORK-SOURCES.md`、`DATA.md`、`REQUIREMENTS.md`、`ERRORS.md`、`OPEN_ITEMS.md`、`STATUS.md` 与 `modules/strata-net.md`。`Cargo.lock` 仅新增 13 行工作区成员 `winstrata-strata-net`（零新增外部依赖），`pnpm-lock.yaml`、`packages/ui/dist` 与 `GUI_SOURCES.md` 未修改。

Windows 11 家庭中文版 x64（`10.0.26200`，普通未提权用户）实测结果如下：
- `cargo dev doctor`（`rustc 1.100.0`、`cargo 1.100.0`、`Node.js 24.22.3`、`pnpm 11.25.0`）、`cargo fmt --check -p winstrata-strata-net`、`rustfmt --edition 2024 --check core/src/plugins/net.rs`、`RUSTFLAGS="-Dwarnings" cargo check --locked --workspace --all-targets` 与 `cargo dev build` 全部退出码 `0` 且零告警。
- `RUSTFLAGS="-Dwarnings"` `WINSTRATA_REQUIRE_PCAP_TOOLS=1` `cargo test --locked -p winstrata-strata-net -- --nocapture`：通过 `1/1` 单元测试（`proto::tests::port_numbers_never_override_wire_headers`）与 `3/3` 集成测试（`net_stays_absent_until_beside_runtime_and_isolates_faults`、`live_traffic_attribution_scope_topology_discovery_and_zero_untagged_disk_writes`、`risk_only_captures_commit_to_hybrid_integrate_with_storage_and_export_valid_pcapng`），验证真实环回 TCP 进程 PID 与启动时间关联、接口范围过滤、过滤与预算丢包分账、`observed`/`inferred` 拓扑链路与缺口、默认关闭授权发现保护边界、未标记包与连接元数据零落盘（`stats.json` 仅存聚合计数与受保护 DACL `O:<user>D:P(A;;FA;;;<user>)`）、`Hybrid` + `strata.storage` 联动及外部 `TShark (Wireshark) 4.6.10`（2 帧验证）+ `Editcap 4.6.10`（`-F pcapng`）。
- `WINSTRATA_REQUIRE_PCAP_TOOLS=1` `cargo test --locked -p winstrata-core --lib`：通过 `79/81`（含 `network::tests::*` 与 `hybrid::tests::external_pcapng_tools_read_risk_tagged_capture_segment`）；仅 2 项需管理员令牌的既有 HKLM 注册表测试（`plugins::env::tests::environment_is_in_process_and_linux_does_not_publish` 与 `plugins::registry::tests::registry_is_in_process_and_other_official_plugins_stay_absent`）在普通用户下报预期 Win32 Error 5。
- `cargo test --locked -p winstrata-desktop`：通过 `tests\official_gui.rs` 全部 `11/11` 项。
- `node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`（`9/9` 通过）、`git diff --check` 与中英文 Markdown 相对链接/锚点核验全部退出码 `0`。
- 仍保持开放的边界：[OI-025](OPEN_ITEMS.md#oi-025)（未标记连接元数据持久化待所有者决定）、[OI-007](OPEN_ITEMS.md#oi-007)（已签名内核驱动 `strata-net.sys`）、[OI-034](OPEN_ITEMS.md#oi-034)（授权提权/驱动现场非环回 TLS 抓包）、界面 `/network` 页面（[PR 042](../roadmap/PLAN.md#pr-042)）、MCP 暴露（[PR 045](../roadmap/PLAN.md#pr-045)）、持续负载实测（[PR 048](../roadmap/PLAN.md#pr-048)）与完整 [E2E-04](OPEN_ITEMS.md#e2e-04)。因同步更新 `PLATFORM_ISOLATION.md`，依据 [AG-65](../AGENTS.md#ag-65) 需由所有者发表 `Approve gate policy at <full head SHA>` 评论审批后合并。

在 [GitHub PR #42](https://github.com/zemeng5208/winstrata/pull/42) 首个头 `1ec5ac1eebe692133224a3a4f6cc405c182a3012`（运行 `46264995800`）上，`Linux workspace checks`（[作业 141352900229](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900229)）与 `Windows workspace checks`（[作业 141352900147](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900147)）均通过 `winstrata-core`、`winstrata-desktop`、`winstrata-kernel`、`winstrata-protocols` 与 `languages_windows.rs`，但因 `official_plugins_stay_absent_until_their_own_plans` 尚未列入 `winstrata-strata-net` 而在 `runtimes/tests/lifecycle.rs:167` 失败（已登记 [ERR-030](modules/strata-net.md#err-030)）。补齐 `runtimes/tests/lifecycle.rs` 并在 Windows 11 本机以 `-Dwarnings` 通过 `5/5` `lifecycle` 及全部 11 个无特权下游 crate（`winstrata-service`、`strata-budget`、`strata-filter`、`strata-health`、`strata-net`、`strata-process`、`strata-pulse`、`strata-script`、`strata-storage`、`strata-tag`、`strata-trace`）后，修复提交 `fc75e7e80abd5602e222fc4a7738536ccd759b3b`（运行 `46265775559`）的双端 CI 全部成功：`Linux workspace checks` 于 `2026-11-29T13:08:28Z` 通过（[作业 141355286531](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286531)），`windows-2022` 上的 `Windows workspace checks` 于 `2026-11-29T13:09:38Z` 通过（[作业 141355286845](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286845)），`Workspace checks` 于 `2026-11-29T13:09:44Z` 通过（[作业 141355913792](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355913792)），解决 [ERR-030](modules/strata-net.md#err-030)。所有者随后于 `2026-11-29T13:20:45Z` 将 PR #42 合并入 `main`（`96503e3a5b870c658f7fcbf04610a6a2efabb7c4`），合并后 `main` CI（[WinStrata CI 46266963465](https://github.com/zemeng5208/winstrata/actions/runs/46266963465) 与 [WinStrata merge policy 46266963552](https://github.com/zemeng5208/winstrata/actions/runs/46266963552)）全部通过。

<a id="pr-032-验证"></a>

## PR 032 验证

计划 032（`strata.disk` / `StrataDisk`，`PL-19`）从已合并 `PR 031` 的 `main`（`96503e3a5b870c658f7fcbf04610a6a2efabb7c4`）检出分支 `pr/032-strata-disk`。依据 [AG-65](../AGENTS.md#ag-65)，本次工作先在基线 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` 主动阅读[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)，完成 `plugins/strata-disk/src/{windows,linux}.rs`、`core/src/platform/windows.rs` 与 `core/src/{lib.rs,storage_policy.rs,plugins/disk.rs}` 修改后，同步更新双语 `PLATFORM_ISOLATION.md`、[DISK.md](../architecture/DISK.md)、[OWNER_CONFIRMATIONS.md](OWNER_CONFIRMATIONS.md)、[modules/strata-disk.md](modules/strata-disk.md)、`PLUGINS.md`、`PULSE.md`、`HEALTH.md`、`DATA.md`、`REQUIREMENTS.md`、`ERRORS.md`、`modules/core.md`、`OPEN_ITEMS.md` 与 `STATUS.md`，并保持全部 Linux 技术储备不动。`Cargo.lock` 仅新增 `winstrata-strata-disk` 工作区成员（零外部依赖变化），`pnpm-lock.yaml`、`packages/ui/dist` 与 `GUI_SOURCES.md` 未修改。

Windows 11 本地验证 `budget_warnings_pause_gap_hybrid_persist_and_locked_vault` 时暴露出 `core/src/platform/windows.rs`（`Anchor::open_child`）既有 `PrivateAccess` 提前析构悬垂指针缺陷（[ERR-031](modules/core.md#err-031)，`os error 1305`）；改为借用 `&access` 并在 `Core::write_plugin_private` 规范化 `drive_path` 后，本机以 `RUSTFLAGS="-Dwarnings"` 通过 `winstrata-strata-disk`（3/3 单元 + 3/3 集成）与 `winstrata-runtime --test lifecycle`（5/5）。提交与合入前完整工作区实测、链接检查与云端 GitHub Actions CI 结果见 PR 提交记录与评论门禁。因更新 `PLATFORM_ISOLATION.md`，合入前需所有者发表 `Approve gate policy at <full head SHA>`（[AG-65](../AGENTS.md#ag-65)）。

在 [GitHub PR #43](https://github.com/zemeng5208/winstrata/pull/43) 提交 `5acae798b051abdf4119467f8a809b2cbc971d75` 上，[WinStrata CI 46274462593](https://github.com/zemeng5208/winstrata/actions/runs/46274462593) 全部三项云端 CI 通过（`Linux workspace checks` [作业 141382471478](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471478)、`Windows workspace checks` [作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227) 通过 `winstrata-core` 81/81、`winstrata-strata-disk` 3/3、`winstrata-strata-services::scm` 2/2、`winstrata-strata-budget` 6+3 与 `winstrata-runtime::lifecycle` 5/5，以及 `Workspace checks` [作业 141383068957](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141383068957)）。结合上述实测与已合并主分支 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（[运行 46266963465 / 作业 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)），本次台账核销同步将 `PR 026`–`PR 030` 更新为 `已合并`，关闭 [ERR-021](modules/strata-services.md#err-021)，在 Windows Server 2022 上关闭 [OI-039](OPEN_ITEMS.md#oi-039)、[OI-043](OPEN_ITEMS.md#oi-043) 与 [OI-050](OPEN_ITEMS.md#oi-050)（客户端 Windows 10/11 仍归 [OI-001](OPEN_ITEMS.md#oi-001)），并同步更新 [OWNER_CONFIRMATIONS.md](OWNER_CONFIRMATIONS.md)。

<a id="pr-056-验证"></a>

## PR 056 验证

计划 056（官方桌面端前端彻底重构与中文语言选择修复 `ERR-032`）已基于 `1cea6963225f72a93056bdb78758ac637d80a44c` 通过 [GitHub PR #44](https://github.com/zemeng5208/winstrata/pull/44)（`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9`）正式合并入 `main`（`7be379a8245d77e448cc6e2b0f1304e602e9e254`）；合入后 `main` [WinStrata CI 46851485654](https://github.com/zemeng5208/winstrata/actions/runs/46851485654) 与 [WinStrata merge policy 46851485651](https://github.com/zemeng5208/winstrata/actions/runs/46851485651) 全部通过，正式关闭 [OI-023](OPEN_ITEMS.md#oi-023) 并解决 [ERR-032](modules/desktop.md#err-032)。

<a id="pr-057-验证"></a>

## PR 057 验证

计划 057（方案 A 组件槽位工坊、Win11 无边框亚克力窗体及 `ERR-033` 侧栏遮挡/折叠修复）从已合并 `PR 056` 的 `main`（`7be379a8245d77e448cc6e2b0f1304e602e9e254`）检出分支 `pr/057-style-studio-and-chrome`。依据 [AG-65](../AGENTS.md#ag-65)，先在基线 `7be379a8245d77e448cc6e2b0f1304e602e9e254` 主动阅读[平台实现记录与构建隔离规范](../standards/PLATFORM_ISOLATION.md)，随后完成 `apps/desktop/Cargo.toml`（`Win32_Graphics_Dwm`、`Win32_UI_Controls`、`Win32_UI_Input_KeyboardAndMouse`）、`apps/desktop/src/{lib,main,host,prefs,bridge}.rs`、`apps/desktop/tests/official_gui.rs`、`packages/ui/build.mjs`、`packages/ui/compose/*`、`packages/ui/vendor/*`、`packages/ui/upstream.json`、`packages/ui/dist/*`、`.github/scripts/merge-policy.test.mjs` 及双语文档（`PLAN.md`、`PLATFORM_ISOLATION.md`、`FRONTEND.md`、`GUI_SOURCES.md`、`ERRORS.md`、`modules/desktop.md`、`OWNER_CONFIRMATIONS.md`、`STATUS.md`）。

- **所有者 P0 方案 A 决策落地**：于 `2026-12-02` 按所有者最新确认落地**方案 A（内置 MIT 组件槽位注册表与设置样式工坊）**，严格仅复用四套锁定版 MIT 上游源码（`shadcn-admin`、`recharts`、`Amicro`、`Glasswork`、`UI Moments`；仅展示真实后端数据，零新增上游库或 Fluent UI / Astryx），并将所有者选定预设（`1C/2C/3C/4C/5C/6C/7C/8A`、`desktop` 透底、`fade-in`、`card-hover`、`ink-switch`、`dialog`、`signal-return`、`radiusPx: 14`、`blurPx: 18`、`opacityPct: 68`）持久化至 `Preferences.ui_style`。
- **Win11 无白边无边框与 `ERR-033` 修复**：在 `apps/desktop/src/host.rs` 实现 `WM_NCCALCSIZE` + `WM_NCHITTEST` 无边框拖动/缩放、`DwmExtendFrameIntoClientArea` + `DWMWCP_ROUND` + `DWMSBT_TRANSIENTWINDOW` 亚克力材质、`ICoreWebView2Controller2::put_DefaultBackgroundColor(0)` 透明背景及顶栏 `— □ ×` 自绘窗控；修复 `packages/ui/build.mjs` `candidatesFrom` 圆括号分词，确保 Tailwind v4 `w-(--sidebar-width)` / `w-(--sidebar-width-icon)` 正常编译，分离 `--ws-radius-px` 与长度 `--radius`，透明化主表面透出 `.ws-backdrop` 并隐藏折叠态标签（解决 [ERR-033](modules/desktop.md#err-033)）。
- **严格 CSP 清理实证**：在 `packages/ui/compose/moments.tsx` 中新增 `HoldConfirmButton` 与 `MomentsLoader`（全部 18 套原始加载器），全部采用 Shadow DOM + `<link rel="stylesheet" href="./moments.css">` + CSSOM 属性赋值（零内联 `<style>` 与 `style="..."` 属性），全程保留严格 `style-src 'self'`（不含 `'unsafe-inline'`）。
- **`node packages/ui/build.mjs`**：退出码 `0`，生成 `packages/ui/dist/{shell.js (1169572 B), layout.css (96870 B), glass.css (11019 B), shell.css (11428 B), moments.css (27000 B), index.html (638 B), NOTICES.txt (5856 B), stamp.json (11228 B)}`，无残留临时目录或 `esbuild.exe` 进程。
- **`RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-desktop -- --nocapture`**：**17/17 全部通过**（含全部 15 项基线测试及新增 `layout_css_compiles_sidebar_width_utilities` 与 `ui_style_persists_validates_and_window_commands_respond`）。
- **`RUSTFLAGS="-Dwarnings" cargo check --locked --workspace --all-targets`**：工作区全目标零警告通过。
- **`node --test --test-isolation=none .github/scripts/merge-policy.test.mjs`**：**9/9 通过**（路线图数量同步更新为 58 项，`057` 位于 `056` 与 `033` 之间）。
- **无头 Microsoft Edge CDP 实测临时 `Bridge`**：`ok: true`，初始 `lang: "zh-CN"`、`theme: "white-acrylic"`，展开态侧栏 `sbLeft: 0, sbRight: 256, sbWidth: 256, mainLeft: 256, headerLeft: 268`、折叠态 `sbWidth: 66, sbRight: 66, mainLeft: 72, labelWidth: 0`，样式工坊切换 `1B` 与 `paper-fold` 写入 `gui.json` 并正常重置回 `1C`，顶栏 `EN` -> `"en"` 与 `中文` -> `"zh-CN"` 切换并持久化到 `gui.json`，3 套主题切换与落盘通过，12/12 路由正常渲染，`480×700` 下设置页与总览页均满足 `480 <= 480` 无横向溢出，且运行时异常 `0`、控制台错误 `0`、CSP 拦截错误 `0`。因本 PR 修改了 `PLAN.md`、`PLATFORM_ISOLATION.md` 与 `.github/scripts/merge-policy.test.mjs`，合并前须由所有者发表 `Approve gate policy at <full head SHA>` 评论审批。

<a id="phase-2-review"></a>

## 第二阶段验收核对

**2026-12-12 补测。** [Windows 客户端报告](CLIENT_061.md)在以下核对基础上补充了普通账户实测。061 本机修复版同时运行七项监控，实测三种语言脚本、文件夹选择、取消与确认清理、托盘恢复、加密重启和历史回放。[需求矩阵](../roadmap/REQUIREMENTS.md)和[未验收登记](OPEN_ITEMS.md)分别记录本轮、原候选和 034 草稿的结果。第二阶段仍需完成跨模块整体验收、特权及硬件覆盖、持续测量和所有者确认。

### 2026-12-11 基线

所有者将[计划 058](../roadmap/PLAN.md#pr-058)排在 057 与 033 之间。本次以主分支 `8bdba92` 为基线，核对[需求矩阵](../roadmap/REQUIREMENTS.md)、[验收场景](../roadmap/ACCEPTANCE.md#section-15)和每项[开放记录](OPEN_ITEMS.md)。实施前主动阅读了 [AG-65 平台隔离规范](../standards/PLATFORM_ISOLATION.md)，文档修订为 `61674543ba510d3a7d8e354559d3b2c64ef6f083`。基线上已按序合并 40 项计划，19 项完整端到端场景均待验收。

| 计划与能力 | 已有证据 | 尚需验收 |
|---|---|---|
| 018–023 进程、注册表、环境、文件、服务和启动项 | 已记录真实进程生命周期、注册表与 PATH 事件、文件元数据、SCM 读取与启动项探测。见[进程](../architecture/PROCESS.md)、[文件追踪](../architecture/TRACE.md)和[服务](../architecture/SERVICES.md)。 | E2E-02/03/14 仍需验证关联后的 GUI 历史和客户端覆盖。签名驱动加载与服务注册需要专用 Windows 环境，见 OI-001/007/014/015/049。 |
| 024–026 资源计数、健康和预算 | 已有实际计数与预算调节记录，见[资源采样](../architecture/PULSE.md)和[资源预算](../architecture/BUDGET.md)。 | E2E-08/15 仍需代表性持续负载、内存与 I/O 计量及恢复验证。GPU、温度、综合健康和界面刷新预算见 OI-046/047/048/051。 |
| 027–030 脚本、过滤、标记和存储 | SDK 执行、事件过滤、标记留存和确认清理已有模块证据，见[脚本](../architecture/SCRIPT.md)和[存储](../architecture/STORAGE.md)。 | E2E-05/06/07 仍需真实用户流程、重启与完整阈值验证。Windows 用户脚本子进程隔离（OI-045）、界面流程和 MCP 联动仍待实现或验收。 |
| 031–032 网络和磁盘 | 已有用户态拓扑、外部工具读取选择性 PCAPNG、磁盘 I/O 及 SMART 不支持状态的记录。见[网络](../architecture/NET.md)和[磁盘](../architecture/DISK.md)。 | E2E-04/08 仍需获授权的非环回抓包、提权及指定硬件 SMART 和交互界面，见 OI-034/063。 |
| 055、054、056–058 平台和桌面 | 已批准平台隔离规范，已有 Win11 WebView2、语言、主题、布局持久化和侧栏验证。计划 058 增加真实 JS/TS 插件测试。 | E2E-11 仍需完整 Windows GUI 流程。E2E-17–19 仍需替换 GUI、可信授权和来源核对的证据，并由所有者指定计划位置。运行时环境覆盖见 OI-019/062。 |

**第二阶段仍待整体验收。** 所有者将 [059](#pr-059) 排在 058 与 033 之间。058、059 及直接前置 018、021、028 均已合并。客户端、驱动、GUI 和负载验收仍按 AG-49 推进。033 负责本机签名、证书链、完整性和来源核查。完整软件生命周期与跨插件搜索仍依赖后续计划。

在 PR #46 首轮合并候选 03861153921f3431d280c4fe1750c2e23a6bb641（头提交 544aed5）上，Windows Server 2022 通过 246 项 Rust 测试，Linux 通过 231 项，两端均为零失败、零忽略。Windows 完整执行了需要机器注册表、SCM 或计划任务权限的 12 项用例，五项语言测试覆盖普通与受限桌面的 JS/TS。两种目标的生产依赖树、九项合并策略回归及禁止编译警告的全目标检查通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174) · [Linux 作业](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800561671)。

后续复测通过 Windows 桌面对象确认两个独立桌面均未接收用户输入，申请切换权限均被拒绝。作业分配和恢复线程失败时，已验证先回收进程，再返回原始 Windows 错误。[ERR-036](modules/core.md#err-036)。

Windows 11 普通用户复跑 `cargo test --workspace --locked --offline --no-fail-fast` 共执行 247 项，235 项通过，其中包含全部 5 项 Windows 语言测试、5 项生命周期、17 项桌面及新增的回收测试。其余 12 项在创建 HKLM、SCM 或计划任务测试对象时被拒绝访问。隔离 Windows 作业在同一版本上执行这些用例。[PR #46 检查](https://github.com/zemeng5208/winstrata/pull/46/checks)。

第二轮合并候选 2e8d20b0b33c952b2907ce1882c3cd49abfab1c3（头提交 fc2ee94）在 Windows Server 2022 上通过全部 247 项 Rust 测试，包含两种启动失败路径。Linux 通过全部 231 项，两端均为零失败、零忽略。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808504203) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808503891)。

12 月 11 日，GitHub 阻止原 PR 事件后，所有者批准在 058 内修复自动触发。已从受保护 main 对 PR #46 手动运行原策略，实际发布了预期的草案阻断。新的通知载荷通过九项策略回归。在 033 合并前须完成新 main 的托管接收核验。[ERR-037](ERRORS.md#err-037) · [OI-064](OPEN_ITEMS.md#oi-064)。

058 的最终合并候选 f292ef106745a9b5ea25f9b9586d1eb7a9c8f8e6 由 main 8bdba92 和头提交 cf95c28 组成。Windows 通过 247/247 项、Linux 通过 231/231 项 Rust 测试，九项策略回归通过。只读通知在真实 PR 上成功。受保护 main 对同一头提交运行策略并发布预期的草案阻断。合并后首次自动衔接核验见 OI-064。[工作区](https://github.com/zemeng5208/winstrata/actions/runs/48735080146) · [只读通知](https://github.com/zemeng5208/winstrata/actions/runs/48735080391) · [策略](https://github.com/zemeng5208/winstrata/actions/runs/48736087511)。

所有者于 12 月 11 日将 #46 合入 7652bdf。[合并后的 main](https://github.com/zemeng5208/winstrata/actions/runs/48737180928) 再次通过 Windows 和 Linux CI。受保护 main 7652bdf 自动验证测试合并提交 22b06887eefdaeebb7f109b380be790fd8146b5d，并向头提交 b25031cd509e2975d257112dcadab9fc79d09fbb 发布 failure / PR is in draft。[只读通知](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [自动策略](https://github.com/zemeng5208/winstrata/actions/runs/48737531052)。

<a id="pr-033-preflight"></a>

### 计划 033 验收准备

在 Windows 11 26200 上通过 WinVerifyTrust 检查真实样本，仅使用本机 URL 缓存，本轮关闭吊销检查。已安装的 Python 程序签名有效，发布者为 Python Software Foundation，证书链含四张证书。在测试副本中改动一处文本后，签名校验返回 TRUST_E_BAD_DIGEST（0x80096010），本机 SHA-256 随之改变。工作区内的未签名程序返回 TRUST_E_NOSIGNATURE（0x800B0100）。从测试自建的 Zone.Identifier 数据流读取到 ZoneId=3。临时样本已清理，文件和哈希均保留在本机。这些结果验证了 PL-22 所需的三类输入。目录签名、离线吊销证据、插件生命周期、来源关联及更新前后对比仍需在 033 验证。[WinTrust 标志说明](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data)。

在衔接 058 的 033 准备分支中，另以普通用户核验本机 Windows 签名目录。cmd.exe 的嵌入检查返回 TRUST_E_NOSIGNATURE，通过 WinTrust 对打开文件的目录成员验证成功，发布者为 Microsoft Windows，证书链含三张证书。工作区未签名程序在 SHA-256 和 SHA-1 目录中均无成员记录。已主动重读 AG-65，文档修订为 fc2ee948d8517b72675596541c1a6c54dcabdf52。插件实现见 [OI-065](OPEN_ITEMS.md#oi-065)。[033 验收条件](../architecture/TRUST.md)。

<a id="pr-033-implementation"></a>

### 计划 033 实现与共享写入回归

首轮实现 9de0926 已通过[双平台候选检查](https://github.com/zemeng5208/winstrata/actions/runs/48740784777)。随后在本机扩大验收，复现了 Core 指标重开丢失以及中文长路径被拒。所有者批准在 #47 内修复共享混合存储提交和恢复。依 AG-65 重读的平台标准修订为 9de092678c1e6e8af85661147d35045e0c08e0ed。真实宿主启用插件后可核验嵌入签名、目录签名、被改动及未签名文件，读取来源区域和原始文件事件，并按用户的保险库策略持久化更新前后证据。

Windows 11 x64 26200 通过 8 项宿主、10 项混合存储、6 项加密备份、5 项语言运行时和 5 项生命周期测试。原 Core 句柄、四个并发写入端、两份真实核验结果逆序送达、中文长路径、加密数据及过期清理选择均有明确断言。已检查两个目标的生产依赖树。实际 Windows x64 插件导入 wintrust.dll、crypt32.dll 和 bcrypt.dll。[ERR-039](modules/core.md#err-039) · [ERR-040](modules/strata-trust.md#err-040) · [ERR-041](modules/core.md#err-041)。

测试合并提交 0875848 的两个托管平台均发现新增分段样本的权限断言失败。Windows 11 在相同提交上还发现最终授权复核误拒已完成结果。修复保留私有文件要求与调用者范围检查。[ERR-042](modules/core.md#err-042) · [ERR-043](modules/strata-trust.md#err-043) · [候选检查](https://github.com/zemeng5208/winstrata/pull/47/checks)。

候选 a638a217eab62125d54b2b492a2ee22fecc752a3 通过 [Windows 258 项](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846372294)与 [Linux 240 项](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846371864)。单独的 Windows 11 实测发现取消竞态，额外的加密清理场景复现换钥失败。两处修复后，本机宿主连续八轮各通过 8/8，保护测试通过 7/7。最终头提交、经过核实的合并父提交、运行和计数见 [PR #47](https://github.com/zemeng5208/winstrata/pull/47)。[ERR-044](modules/strata-trust.md#err-044) · [ERR-045](modules/core.md#err-045)。

在 Windows 11 实际检出 8886caa 复测时，测试工具用时间戳生成的目录名出现重复。改用原子序号创建目录后，八线程连续十二轮共 96 次宿主场景全部通过。[ERR-046](modules/strata-trust.md#err-046)。

包含两处产品修复的候选 8886caa81d44dc132e42c9bef551276ae55ce36a 已通过 [Windows Server 2022 259 项](https://github.com/zemeng5208/winstrata/actions/runs/48746043324/job/149849772078)和 [Ubuntu 24.04 241 项](https://github.com/zemeng5208/winstrata/actions/runs/48746043324/job/149849772643)，两平台忽略数均为零。后续提交修正并行测试样本并更新工程记录。[最新候选检查](https://github.com/zemeng5208/winstrata/pull/47/checks)。

<a id="pr-033-sync"></a>

### 计划 033 与 059 的集成

2026-12-11 23:03 UTC，所有者将 #48 合入 `c40e1bf5e8028dc5732184f5ffd501cdc05cda47`。文件树与已测头提交 `87496a4` 一致。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48894513511) 在 Ubuntu 通过 241 项、Windows Server 2022 通过 257 项，均无忽略项。本地 main 通过 Core 87 项、桌面 18 项、Node 12 项。已复核两个登记表和路线图。早前候选首次出现的 WebView2 超时未重现。

将 `1911c18` 与上述 main 集成前，已阅读 PLATFORM_ISOLATION 的 `87496a49268b2a408e77190d4364f83be08a4f8c` 修订及 `1bb5c2db001b98a592c3947944404e8db2928f66` 中 033 的增量。已协调保险库构造和八份双语登记。在 Debian 13 x64 复现 [ERR-058](modules/core.md#err-058) 和 [ERR-059](modules/strata-trust.md#err-059)。修复后运行 `cargo test --locked --offline -p winstrata-core -p winstrata-strata-trust -p winstrata-desktop --no-fail-fast`，Core 92 项、信任插件宿主 6 项、桌面 18 项均通过。合并策略和首次使用 Node 测试 12 项通过。[最新托管结果](https://github.com/zemeng5208/winstrata/pull/47/checks)。既有 Windows 11 结果仅适用于原修订。[OI-065](OPEN_ITEMS.md#oi-065) 保留。

两个 x64 目标均通过 `cargo check --locked --workspace --all-targets --offline --target <triple>`，生产依赖树保持隔离。Debian 完整运行 `cargo test --locked --workspace --offline --no-fail-fast`，通过 247 项，失败的 5 项与本地 main 一致，未忽略测试。本机仍缺少 Landlock、块设备卷和服务可见性。两种语言的 60 个错误编号、82 个事项和场景编号一致。

`7284ac7` 候选在 Windows Server 2022 通过 270 项测试。[Ubuntu CI](https://github.com/zemeng5208/winstrata/actions/runs/48896436135) 在独立写入方回归中返回 `WouldBlock`。[ERR-060](modules/core.md#err-060) 记录修复。本地 Core 93 项和四方并发重复 30 轮均通过。2026-12-11 所有者批准 060 排在 033 前。#47 保持草稿，集成后在下一合并候选重跑双平台检查。

<a id="pr-033-after-060"></a>

### 计划 033 同步已合并的 060

2026-12-11 23:46 UTC，所有者将 [#49](https://github.com/zemeng5208/winstrata/pull/49) 合并为 `552b3dc50c44422f643ae1b9f00000bc5eb6ef65`。拉取后核对父提交为 `c40e1bf` 和 `3fa9889`，文件树与已审头提交一致。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48900621404) 在 Linux 通过 253 项、Windows Server 2022 通过 270 项，零忽略，包含生命周期清理与 Windows 缺失映像测试。[OI-007](OPEN_ITEMS.md#oi-007) 和 [OI-014](OPEN_ITEMS.md#oi-014) 仍待验收。

验证前主动阅读 PLATFORM_ISOLATION 修订 `3fa9889602e6b4fb7ebf6f12945aded4c54849b2` 及草稿新增内容 `7284ac719a8b862f0fa6441b67c975bfca6e7e69`。复核两份登记表后，在 `c4221e9` 将 main 无冲突地同步到 `004f496`。文件树与预演一致，内核、服务与门禁文件均与 main 相同。[此前的策略检查](ERRORS.md#pr-047-policy-recheck) 未能验证旧候选。

Debian 13 x64 的 `cargo dev doctor` 通过。Linux x64 和 Windows x64 MSVC 均通过工作区检查及常规依赖树核对。[UTF-16 调整](modules/strata-trust.md#after-060) 后，信任插件、内核和服务均通过严格 Clippy。沿用上文的锁定依赖全量测试命令，通过 260 项，忽略 0 项，受环境限制失败的 5 项与 060 一致。通过项包含 Core 93、桌面 18、内核 34、服务 8、信任宿主 6。Node 策略与首次使用 12 项全部通过。实际候选运行见 [#47 检查](https://github.com/zemeng5208/winstrata/pull/47/checks)。[OI-065](OPEN_ITEMS.md#oi-065) 保留。

<a id="pr-034"></a>

## 计划 034 · StrataDependency 草稿

2026-12-12 UTC。开发基线 `ad4a14f71ba50b1948fff625bbe8402568a84db7` 已含所有者合并的 [#47](https://github.com/zemeng5208/winstrata/pull/47) 及前置 018、021、022、033。[主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/48902836468) 通过 Linux 265 项、Windows Server 285 项。所有者授权推进下一份草稿。合并顺序为 033 → [061 #50](https://github.com/zemeng5208/winstrata/pull/50) → 034 → 035。061 合入后须复核实际主分支。开发前主动阅读 [AG-65](../standards/PLATFORM_ISOLATION.md) 修订 `7ffd7d9370da83e6773dfa56b54712047d3cf564`，并复查路线图、待验项、错误记录、插件契约及安全边界。

[PL-21 和 REQ-07.03](../roadmap/REQUIREMENTS.md) 由[原生插件](../architecture/DEPENDENCY.md)提供。Core 核验既有授权、路径和文件身份。插件观察加载库、进程及服务和驱动配置，负责依赖图和一次前后对比，回复在内存中有明确上限。未引入第三方依赖、界面控件、安装、提权或删除操作。[工程记录](modules/strata-dependency.md) 包含逐次启动测量、ERR-080–084 和 ERR-087–089。[OI-066](OPEN_ITEMS.md#oi-066) 记录客户端与集成证据。E2E-03、E2E-09 保持开放。

Debian 13 x64、Rust 1.100.0，工作区锁定依赖后调试及发布构建通过。Linux GNU 和 Windows MSVC 均通过新插件的 Clippy 检查，参数为 `--all-targets --no-deps -- -D warnings`。Linux 两种构建各通过 5 项依赖测试，调试构建另通过 6 项运行时生命周期和 6 项信任宿主测试。首次修复清单后本地全量通过 265 项，已有的 5 项环境失败涉及 Landlock、磁盘设备及服务或模块清单。没有为通过而跳过或放宽断言。托管结果见草稿。

复读 AG-65 修订 `2d45527424501046d77b59427dbe6da71e2ba9b4`。[上一版草稿](https://github.com/zemeng5208/winstrata/actions/runs/48914432346) 通过 Linux 271 项和 Windows Server 292 项。与 #50 的 `4a449f2` 组合预检通过 Linux 179 项、MSVC 检查和双语 Chromium 流程。[ERR-087](modules/strata-dependency.md#err-087) 修复长路径翻页。Linux 调试和优化构建分别通过六项依赖测试，覆盖真实 942 字节请求、完整翻页和调换路径顺序后拒绝旧页。本地全量通过 267 项，仍有同样五项环境失败。ERR-085 和 ERR-086 属于 #50。所有者合并 #50 后还需重新核对实际合并树。

收尾时复核 AG-65 的 034 修订 `2d45527424501046d77b59427dbe6da71e2ba9b4` 和 061 修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`，核对两份登记。[上轮 CI](https://github.com/zemeng5208/winstrata/actions/runs/48918664638) 通过 Linux 272 项和 Windows Server 293 项。随后复现并修复[无关插件撤权中断当前查询](modules/strata-dependency.md#err-088)和[文件放回后可读旧页](modules/strata-dependency.md#err-089)。Linux 调试和发布构建各通过 7 项依赖测试，另通过 6 项生命周期、6 项信任测试及 9 项策略检查。两目标严格插件检查通过。`cargo test --locked --offline --workspace --no-fail-fast` 通过 268 项，忽略 0 项，仍有同样 5 项环境失败。逐次启动记录见[模块实测](modules/strata-dependency.md)。

与 #50 的 `4a449f2` 组合预检通过 MSVC 全目标检查、Linux 工作区构建和 181 项回归。两个便携程序同时运行时，移除一方的测试库不会影响另一方。替换程序后 StrataTrust 识别变化，重开宿主保留信任历史并丢弃临时依赖图。Linux 的 StrataTrace 不支持文件事件归因。Chromium 中英文各 12 个页面、三种主题、窗口交接、加密重启、自动锁定、清理确认和四个监测进程的退出均通过。真实客户端验收仍按 [OI-066](OPEN_ITEMS.md#oi-066) 跟进。

草稿 `a2674e1` 的 [Linux 检查](https://github.com/zemeng5208/winstrata/actions/runs/48950782621/job/150557214877)通过 273 项。Windows Server 的依赖测试均通过，随后健康插件测试遇到[临时目录重名](modules/strata-health.md#err-090)。修复仅涉及测试目录分配与释放。Linux 预占目录复测通过 32 项，组合预检另通过 5 项健康测试。运行时代码、启动测量、权限和断言均未更改。最终双平台结果见 [#51 检查](https://github.com/zemeng5208/winstrata/pull/51/checks)。
