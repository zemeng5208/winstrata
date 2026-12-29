# 前端设计规范

[English](../../architecture/FRONTEND.md) · [文档索引](../INDEX.md)

<a id="section-9"></a>

## GUI、初始化及运行状态

### 9.1 指定开源组件、动效与排版规范（已确认）

前端必须复用所有者指定的开源项目，不自行创造或重写已有 UI 组件，不擅自引入其他设计体系。以下为指定来源与用途，而非已经完成集成的声明。内置主题仍只有 9.2 的三套。

| 指定项目 | 源码仓库 | 用途及约束 |
|---|---|---|
| Amicro — Micro transitions | [Subhan-code/Amicro--Micro-transitions-](https://github.com/Subhan-code/Amicro--Micro-transitions-) | 复用已有 UI 组件及微交互动效；优先使用上游现有实现，不重新创造同类组件或动效。 |
| Glasswork | [kubai087/glasswork](https://github.com/kubai087/glasswork) | Apple Liquid Glass 风格的液态玻璃按钮、玻璃材质及毛玻璃效果；使用上游可复用实现，不自行重新设计玻璃组件。 |
| shadcn-admin | [satnaing/shadcn-admin](https://github.com/satnaing/shadcn-admin) | 统一应用框架及排版参考，复用侧边导航、顶部区域、内容区、仪表盘、表格及设置页面等适用布局；允许根据 WinStrata 功能进行小幅布局调整。 |
| UI Moments | [guanmo-ai/ui-moments](https://github.com/guanmo-ai/ui-moments)，站点 [guanmo-ai.github.io/ui-moments](https://guanmo-ai.github.io/ui-moments/) | 追加的指定来源，用于复用已有交互组件与动效：原创控件、原创加载动效，以及仅在完成许可与版本审查后可采用的适用组件示例。指定本身不构成集成，也不预先批准将 Fluent UI 或 Astryx 作为产品依赖。 |

Amicro、Glasswork、shadcn-admin 三个仓库的 GitHub 许可证元数据均显示 MIT。UI Moments 由观默（Guanmo）维护，是可直接操作的界面交互与动效图鉴；其项目代码采用 MIT 许可，部分组件示例基于第三方组件库，不能把整个图鉴描述为仅有 MIT 许可。实际引入任一来源前，仍须核对所选版本的 LICENSE、第三方素材与传递依赖许可，保留原始版权和许可声明。

UI Moments 的分类、数量与署名取自 2026-11-27 读取的默认分支 `c9eece0fe425ee7dfe97d162d39d1665c3bf9368` 上的 [README.zh-CN.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/README.zh-CN.md)、[README.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/README.md) 与 [CREDITS.md](https://github.com/guanmo-ai/ui-moments/blob/c9eece0fe425ee7dfe97d162d39d1665c3bf9368/CREDITS.md)。首发收录 884 个示例，卡片打开即可操作。下表名称使用简体中文 README；英文文档使用英文 README 的名称。个别条目两侧并不互为直译，例如英文 Code Shake 与中文“验证码输入”。

| 分类 | 上游所列示例 |
|---|---|
| 基础控件 | 墨滴开关、刻度旋钮、长按确认、滚轮步进器、翻页标签、潮汐进度 |
| 图形交互 | 磁吸点阵、果冻方块、融合水滴、涟漪画板、花朵开关 |
| 手势与物理 | 滑动确认、下拉刷新、弹弦、多米诺、翘板开关、波形拖动、吸附网格、扇形菜单、步骤条、呼吸球 |
| 操作反馈 | 复制按钮、点赞爆发、纸飞机发送、下载进度环、验证码输入、通知铃 |
| 表单输入 | 划线清单、石子评分、档位滑块、密码强度、标签输入、方案卡片 |
| 多彩控件 | 色轮、拉绳灯、抛硬币 |
| 原创加载动效 | 纸张折叠、信号回转及 16 款加载动效。支持调参，可导出 HTML 或 JSX。 |
| 组件示例 | 抽屉、表单、菜单、数据表格、图表、日程、代码编辑等 830 个可交互示例，基于第三方组件库 |

| 内容 | 归属及版本 | 许可 |
|---|---|---|
| 原创控件、加载动效、站点与集成示例 | 观默（Guanmo） | MIT |
| Fluent UI React | Microsoft，锁定 `@fluentui/react-components@9.75.2`。示例采用系统字体。 | 发行包与上游许可位于 `gallery/fluent-ui/vendor/` |
| Meta Astryx | Meta Platforms, Inc.。Core、Neutral 主题和 CLI 固定为 0.7.17；Charts、Lab 和 Vega 沿用 0.7.17-canary.g72f2d7c。 | MIT |
| Geist / Geist Mono | Vercel，随项目提供 Latin 可变字体 | OFL 1.1 |

Fluent UI 与 Astryx 的名称仅用于署名。UI Moments 与 Microsoft、Meta 无关联。开发 Agent 应检查真实源码、适用组件、可复用方式、WebView2 兼容性、性能与依赖，提交具体版本及集成方案；不得把上游演示页面或未验证的接口直接当作已可用组件。指定项目的设计方向已获确认，具体版本、额外依赖和超出范围的修改仍遵守 AG-08、AG-39 审批规则。计划 004 的组件实测只覆盖 Amicro、Glasswork、shadcn-admin。UI Moments、Fluent UI 与 Astryx 尚未做同等验证，见[平台报告](PLATFORM_FEASIBILITY.md)。

### 9.2 三套内置默认主题

| 主题 | 强制视觉要求 |
|---|---|
| 白色圆角亚克力（White Acrylic） | 白色/浅色为主，圆角、亚克力质感，统一按钮、面板与控件。 |
| 黑色圆角亚克力（Black Acrylic） | 黑色/深色为主，圆角、亚克力质感，保证文本、边界与状态的可辨识性。 |
| 液态玻璃（Liquid Glass） | Apple Liquid Glass 风格按钮与毛玻璃面板结合，使用 Glasswork 的适用材质实现。 |

三个主题必须完整内置，覆盖主窗口、仪表盘、官方插件页面、设置、插件市场、初始化向导及弹窗。通过共享组件与项目级主题配置实现运行时切换并保存用户选择，不维护三套重复的业务页面。根据所有者于 2026-12-01 的正式确认（`OI-023`），未保存个人偏好时的初始默认主题定为**白色圆角亚克力**（`white-acrylic`），用户主动选择后持久化跨重启保留。根据所有者于 2026-12-02 确认的 **方案 A（内置 MIT 组件槽位工坊）**，内置官方界面与设置工坊在保留以上四套锁定 MIT 上游源的前提下，支持在真实核验的组件槽位变体间自由切换并持久化保存至 `Preferences.ui_style`（默认预设：Win11 无白边无边框窗口 `1C` + 桌面直透背景 `desktop`、`2C` 内嵌可折叠侧栏、`3C` / `4C` / `5C` 主题材质、`6C` 细线卡片、`7C` 细网格表格、`8A` 标准表单控件、`fade-in` 入场、`card-hover` 悬停、`ink-switch`、`dialog` 确认、`signal-return` 加载器、`radiusPx: 14`、`blurPx: 18`、`opacityPct: 68`）。主题不等同于仪表盘布局，仍仅保存一套首页布局。

### 9.3 组件复用与排版边界

<a id="shared-ui"></a>

**同一份共享实现。** 按 [AG-64](../AGENTS.md#ui-completion)，官方页面与插件视图直接组合 `packages/ui` 现有外壳、插槽、控件、主题变量与双语文案。通用变体只在共享组件中扩展一次。禁止复制到插件后单独维护，禁止用页面私有 CSS、硬编码视觉参数或第二套依赖仿制。获批新增的组件纳入共享库和[来源登记](../records/GUI_SOURCES.md)。第三方替换 GUI 的既有契约不变。

**美观与排版一致性。** 以现有同类页面或弹窗为参照，沿用 `packages/ui/compose` 的侧栏、顶栏、内容网格和响应式断点。仪表盘组件沿用现有 Bento 卡片网格。保持字号层级、间距、对齐、控件尺寸与信息密度一致。关联内容就近分组，主操作醒目，次要信息不抢占主操作位置。窄窗口按现有规则重排，不得靠缩小文字或隐藏关键操作硬塞内容。

常用操作直接可见，提供可用的默认选项。可选细节收进高级设置，复杂任务分步引导。按场景展示进度、成功、空数据、不可用和失败状态，并提供恢复操作。按[真实用户路径](../roadmap/ACCEPTANCE.md#ui-completion)验收。

- UI 基础组件、按钮、表单、弹窗、导航、动效等必须直接复用上述指定项目的真实已有实现；禁止自行创造替代组件、重复造轮子或引入未经批准的组件库。
- UI Moments 只提供已有交互组件与动效的复用范围。原创控件和原创加载动效须先核对所选修订、许可、兼容性、性能与依赖；基于第三方库的组件示例还须先完成许可与版本审查。将 Fluent UI 或 Astryx 纳入产品依赖不因本次指定而获得批准。
- 允许组合现有组件、绑定真实后端数据、添加业务逻辑适配及必要主题参数；允许对 shadcn-admin 的排版、间距、密度及内容区布局进行小幅适配，保留总体设计体系，不将该许可扩大为重新设计基础组件。
- 指定资源确实缺少所需组件或无法满足功能、安全、兼容性、性能要求时，报告缺口、复用候选及证据，取得所有者批准后再实施替代方案；不得自行创造组件填补缺口或使用假入口。
- 官方 GUI 内的官方插件页面接入该 GUI 的统一主题、共享组件及页面注册；项目级集中管理这些组件源码、依赖及主题资源，禁止在官方插件中复制整套 UI。第三方 GUI 可以按 [AG-64](../AGENTS.md#ag-64) 替换界面呈现，不要求复用这四个来源。
- 玻璃模糊、折射及微动效须通过真实 Windows WebView2 运行验证；控制持续渲染、GPU/CPU、内存和 I/O 开销，非可见区域停止无效动效，遵守 [§10](../roadmap/ACCEPTANCE.md#section-10) 性能目标。必要兼容或低动效处理不得擅自取消已确认的主题能力。
- 真实 GUI 验收必须覆盖三主题切换、保存与恢复、同一业务页面的数据/功能一致性、插件动态页面、窗口缩放及不同语言下的可读性；上游组件来源与修改写入 [GUI 来源登记](../records/GUI_SOURCES.md)。

### 9.4 GUI 通用行为

[059](../records/STATUS.md#pr-059) 在状态不变时保留草稿，页面隐藏时暂停轮询，返回后刷新。未观测到的容量和插件读数显示为不可用。存储页读取已保存阈值，预览与实时摘要分开。改选时旧确认失效。界面展示日志名和分段 ID，受信任宿主再次验证提案。弹窗在现有内容安全策略下通过外部样式锁定背景滚动。[启动诊断](BUDGET.md#desktop-startup)无需启用插件。

前端与业务逻辑、数据状态及插件协议解耦；所有入口真实可用，不能用假数据填补未实现能力。中英文完整翻译，支持运行时切换、英文回退与插件语言资源；不出现无意中英文混杂。

首次启动向导包括语言、有效存储位置、插件启用选择、监视范围、保留期限（默认永久）、开机自启动（默认关）、可选加密、MCP 选择及初始基线；非必要项可跳过、可中断继续。StrataRescue 排除在批量启用外，自动快照和预设脚本不启动。仅启动用户启用的采集。初始基线按选择范围建立，不对未选磁盘重复扫描。

计划 017 将自定义引导接入同一条 Core 会话。缺失位置不会被替换，重建基线保留 `reconstructed` 标记。最初测试使用 Linux 环回桥，Windows WebView2 核验另见 [061 客户端记录](../records/CLIENT_061.md)。仪表盘拖拽仍属计划 042。

主窗口提供单一自定义仪表盘，插件动态提供组件，添加/移除/拖拽/缩放/排列、独立设置和刷新频率、自动保存、恢复默认。不提供多套仪表盘布局或独立组件市场；不可见组件停止无用渲染，不影响后台监视。

全局搜索支持软件名、路径、注册表、进程、PID、IP/域名/端口等，组合/正则/时间和类型筛选、统一对象档案、关系图、时间线、原始证据跳转及可信度。插件管理独立栏目见 [§5](EXTENSIONS.md#section-5)。

关闭窗口时询问：最小化至托盘继续监视，或完全退出、停止采集、刷新待写入数据并安全释放资源；可记住选择，设置中修改。主动启动、可选开机启动；关闭 GUI 不等同退出。禁止未经授权常驻监视或自动开启插件。

工作模式：实时监视与历史分析运行时切换，无需重启；历史模式停止采集并安全释放非必要驱动，只查询历史/抓包/快照/软件档案，允许历史 MCP 查询；模式切换记录中断区间，保存待写入数据。全局与插件独立暂停/恢复，自定义磁盘、路径、文件类型、进程、软件、注册表及网卡范围，动态配置。区分主动暂停、禁用、故障、数据丢失。所有异常状态（加载、空数据、权限不足、不支持、离线、存储异常等）须真实展示。

### 9.5 可替换 GUI

[AG-64](../AGENTS.md#ag-64) 是规则。计划 053 记录它，不选定技术栈，也不实现 GUI。

官方及第三方插件可以扩展、修改或替换 GUI。插件可以修改全局主题、颜色、材质、字体、动效和交互方式；修改布局、导航栏、侧边栏、顶部区域和仪表盘；替换共享组件及其他插件的界面呈现；并提供完整界面。安装、启用、禁用、更新、卸载和恢复默认界面都走现有市场。同一时间只运行一套完整 GUI 和渲染环境。

官方默认 GUI 完整内置、不可卸载，并作为默认界面和恢复界面。上面的四个来源、三套共享主题和 shadcn-admin 排版边界适用于该 GUI 和官方插件。它们不作为视觉体系约束第三方 GUI 插件。该插件仍须满足安全、兼容性和性能契约。

GUI 与 Core、业务插件、存储、采集服务及内核驱动解耦。更换它不中断后台监视、不重启无关服务、不丢失数据。权限、隔离、救援授权和删除确认留在可信宿主。第三方 GUI 不伪造这些授权。经过授权的能力、数据和事件通过统一前端 SDK/API 获取。

具体方案须先调研、验证并提交所有者批准，然后才能实现。[E2E-11](../roadmap/ACCEPTANCE.md#e2e-11) 仍是官方默认 GUI 场景。[E2E-17](../roadmap/ACCEPTANCE.md#e2e-17)、[E2E-18](../roadmap/ACCEPTANCE.md#e2e-18) 和 [E2E-19](../roadmap/ACCEPTANCE.md#e2e-19) 是新增场景。它们没有实现计划编号。空壳接口、假插件、假主题切换或静态页面都不算完成。

### [061](../records/STATUS.md#pr-061) 桌面交互

**首次使用。** 快速设置需要数据保存目录和要监测的文件夹。Windows 目录选择器只回填路径。点击一次开始按钮，应用提交位置和语言、核对返回的工作区、选择性能、健康和预算监测、设置文件夹范围、启动实时监控并打开性能页。仅当引导位于插件步骤且尚无选择时，才继续快速设置。数据默认在本机长期保存，跳过开机启动、加密、MCP 和基线创建，不开启网络或脚本。八步自定义引导仍可用于在首次记录前设置加密、建立基线和调整其他选项。任一步失败都会停止后续操作并刷新实际进度。

**插件选择。** 勾选或取消一次即向可信宿主提交 `opt-in`。引导期间仅记录意向，完成后由宿主[启用符合条件的选项](PLUGINS.md#desktop-monitors)。已保存但尚未启用的选择可再次点击重试。界面从 `/state` 的 `supportedMonitors` 读取支持项。从插件页选择任一非救援条目，按范围提示补齐先决条件，启用后在服务页开始实时监控。回到插件详情点击“热重载”，核对运行状态和新进程号或进程内标志。该清单仅适用于此处的桌面控件，第三方插件的安装、授权和通用生命周期接口保持独立。宿主核对程序文件、内置清单和已有授权，存在待批权限时拒绝启用。选择操作不授予权限、不执行救援，也不绕过删除审查。日常切换无需二次确认，危险的存储清理仍须确认当前提案。

[078](../records/STATUS.md#pr-078) · Windows 的 `opt-in` 因共享或文件锁冲突而返回 400 时，保留原始 `error` 并附上 `code` 值 `control_busy`。市场刷新真实选择，在开关与救援区域之间用现有 Alert 提示等待解除占用、核对选择再重试，并将提示滚入视野。禁止自动重发授权或切换。沿用市场方块，长名称可在 Strata 后断行，筛选项按可用宽度折行。

<a id="sampler-controls"></a>

[079](../records/STATUS.md#pr-079) · 插件市场 → 选择进程、服务或启动项 → 核对范围并启用 → 服务与模式 → 实时监控 → 回到插件市场。原详情区显示实际成功次数和来源状态。按“暂停此插件”核对计数保持不变，再按“恢复此插件”检查增长。单项操作不替换进程，离开页面取消读数请求。停用、锁定、撤权和全局暂停遵循[宿主生命周期](PLUGINS.md#sampler-controls)。沿用原市场的 Checkbox、Button、Link、文字、间距和三套主题。

**实时状态。** 非实时模式下保存选择，实时监控时仅调整相关实例，保留其他运行实例。监测需要指定目录，网络还需要指定网卡。失去范围时停止受影响的实例。暂停、切换历史、停止、锁定和退出会释放监控会话。锁定期间已获授权的加密写入者仍能写完暂停和停止记录，查看历史和恢复监控仍需解锁。桥接同时处理最多 16 个请求，输入期限两秒。

**数据与布局。** 性能页从内存读取最多八项指标。总览和性能页复用温度计、标签和表格，用本地时间标出[上次测量](PULSE.md#sensor-cadence)。首次读取前显示未观测，读取失败或不支持时移除旧数值。刷新不触发硬件读取。磁盘页分页读取卷容量。两页均按所选频率刷新，支持手动刷新，隐藏时暂停查询。网络页进入时对运行实例读取一次被动快照，更新汇总统计，之后可手动刷新。查看发现状态不会启动扫描。健康报告和预算评估由用户手动触发。实例变化时清除旧值。[脚本工作台](SCRIPT.md) 操作当前实时会话创建的草稿。WebView2 填满客户区，固定顶栏、主区与侧栏独立滚动及主题弹窗复用[已登记外壳](../records/GUI_SOURCES.md)。窗口宽度不超过 560 个 CSS 像素时，顶栏隐藏语言快捷入口，保留同一行内的窗口控件。设置页仍可切换语言。

[075](../records/STATUS.md#pr-075) · 总览沿用现有卡片、栅格、温度计、标签和主区滚动。行高至少容纳完整内容，显存及底栏可换行。温度保留一位小数，无数据时不着色填充。GPU 使用率不标作功耗。Linux 开发宿主第一次选择位置时，仅在默认状态路径复用 Core 的逐级私有目录创建。

<a id="saved-history"></a>

### [076](../records/STATUS.md#pr-076) · 历史检索

从侧栏或命令菜单选择“历史检索”。侧栏隐藏时用左上角导航按钮打开同一菜单。选择存储目录并解锁后，留空检索全部可见对象，或按关键词、对象类型和来源筛选。起止时间按本地分钟输入，包含结束分钟。时间范围限制事件和缺口，保留无事件的匹配对象。来源筛选匹配对象来源或区间内的事件来源。点击对象可查看其来源、证据、原始属性、两层内关联及所选时段内全部来源的事件。点“采集缺口”按来源和时间查看明确记录的缺口。事件和缺口从最后一页开始。刷新重新获取当前结果。离开页面时释放快照。

复用[已登记的外壳与控件](../records/GUI_SOURCES.md)。已认证的 `POST /command` 仅接受 `command: "history-v1"` 和 `request`。操作为 `open`、`page`、`detail`、`events`、`gaps`、`close`。关键词限 128 个 UTF-8 字节，类型和来源各限 256 字节，页长 1 至 50。起止纳秒用十进制字符串。保留原始序号和时间精度，前后页边界原样传回。错误只显示状态和恢复方法。锁定、范围变化或快照过期后清除旧结果。

### [077](../records/STATUS.md#pr-077) · 性能历史

从“性能、自检与预算”或“历史检索”进入性能历史。复用同一套卡片、按钮、下拉框、时间筛选、分页和锁定恢复入口。支持 21 个指标，默认已用内存，首次检索显示最近一页，每页 24 条，页内按时间升序。展示的是本页峰值。时分秒与九位小数保持同行，原始纳秒和整数读数可直接核对。性能页与总览共用[实时曲线](PULSE.md#live-frame)，保留最近看到的最多 24 个 CPU 采样点。重复刷新同一帧不加点，旧采集器按刷新作图并注明。历史峰值只使用已保存的读数。 两页在首帧到达前显示等待提示，超过补读上限时可在性能页刷新。

`history-v1` 增加 `pulse`（指标、时间范围、页长）和 `pulse_page`（快照、方向和边界）。纳秒、读数和提交号以十进制字符串传输。新查询替换旧快照，刷新才引入新提交。`pulse-query` 只读。独立的 `pulse-archive-v1` 仅接收当前 `pid` 和布尔值 `enabled`。向已解锁、已选择并运行的官方实例请求[本次加密保存](PULSE.md)。显示首批等待、实测点数、提交号、首个未确认时间、恢复缺口与停写后的重试方法。

### [068](../records/STATUS.md#pr-068) · 设置 → 自身监控

打开设置，点击“自身监控”，也可以用 Ctrl+K 搜索页面。点击逻辑核、常驻内存或逻辑写入速度，按从高到低排序。手动刷新两次，间隔 100 毫秒到 20 秒才能计算速度。自动刷新沿用仪表盘间隔。暂停刷新只冻结本页，插件继续运行。读取失败可点刷新重试，锁定时请回到设置解锁。切走或隐藏页面停止轮询。

鉴权命令 `self-usage` 不接受参数，只读宿主及当前子孙进程，不允许指定其他 PID，不含独立服务。CPU 秒数和逻辑读写从对应进程启动起累计。每秒消耗一个 CPU 秒为 1 核。常驻内存合计可能重复计算共享页。1 MB 为 1,000,000 字节。逻辑写入包括管道，无法据此确定 SSD 介质写入量。破折号表示覆盖不完整或速率不可用。压缩数据限于宿主处理的记录。

### 080 · 监测范围内的运行软件

从活动页或插件中心的 Process、Apps 详情打开 [共享视图](PLUGINS.md#shared-activity)。设置中选择程序目录并勾选进程观察或列出进程名，启用两个插件并启动实时监控。点击查看，核对采样序号、时间、精度、路径、文件大小和各进程。重新取样、清除和取消均为显式操作。复用原有卡片、表格、徽章、按钮、面包屑与主题，详见[来源登记](../records/GUI_SOURCES.md)。 在样本序号旁核对本次采样的请求数。同一批查看共享一个真实样本。登记已满时提示稍后重试。

[085 程序依赖](DEPENDENCY.md#shared-modules) 位于 `/activity/dependencies`。复用活动页标题、插件详情、监测设置、授权引导、布局和状态更新。按次发现程序，手动勾选和输入路径共用选择列表。依赖图只在当前页面可见，支持筛选、对比和清除。暂停、锁定、范围与实例变化时清除。

[086](DEPENDENCY.md#dependency-readers) 让程序列表和依赖结果在同次采样有多位读者时显示请求数，沿用活动页的双语提示。在原有进度区取消和清除，携带本次读者号释放。撤销后同图的其他读者仍能获取余下各页。

[087 安全状况](SECURITY_PLUGIN.md#live-security) 在 `/activity/security`。沿用插件详情、活动入口、共享卡片和三主题。默认检查系统项，可选择最多四个文件或目录和范围内的加载文件。再次检查即可按类别、文字和区别筛选并查看上次依据。复用同一请求数提示和离页撤销逻辑。缺少权限、实例或范围时引导到设置、插件或服务。

页面可见时每秒只更新宿主状态，仪表盘手动刷新也保持锁定检查。隐藏、离开、锁定、暂停、范围或实例改变时清除。解锁后若均未连接，按提示从服务与模式恢复。单个实例退出时只需在插件中心关闭并重启该项。

[088](../records/STATUS.md#pr-088) 保留原有关闭选择。隐藏到托盘时继续使用当前窗口。完全退出时关闭控制器，在原 STA 中继续处理消息，按[微软目录清理指引](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf)等待本次浏览器退出后再释放 STA。只清理本窗口创建且身份仍匹配的临时目录。替换目录、重解析点和仍被占用的文件均予保留。不得终止浏览器进程或扫描往期目录。

[089](DEPENDENCY.md#program-details) 在程序依赖的「列出运行程序」旁提供「查看占用和进程号」。可从提示进入插件中心启用或重启 StrataApps。复用活动页占用显示、勾选列表、筛选、依赖图和三套主题。失去 Apps 授权时取消未完成的详情请求并清除附加字段。只要其余提供方仍获授权，保留手动选择和独立依赖图。

[090](PLUGINS.md#resource-preview) 在「性能、自检与预算」页提供「预览资源用量」和「清除预览」。复用启用提示与前往设置、插件中心或服务的链接。分列 Pulse 采样时间与诊断时间、整机与宿主用量。页面隐藏、离开、锁定或任一提供方失效后清除结果。独立的 Pulse、Health 和 Budget 操作保留。

[091](PLUGINS.md#disk-preview) 在 `/disks` 与 `/storage` 同源挂载共享组件 `<DiskReading />`（提供「预览磁盘与存储状态」与「清除预览」），并支持 `/disks`、`/storage`、`/telemetry` 互链。严格复用既有 `shadcn-admin` Card、Badge、Button、共享 `providerStep` 恢复指引（设置、引导、插件中心、服务）、`usePrivateView`、三套主题与双语文案，满足 `style-src 'self'`。`/storage` 页面严格按需按钮触发，挂载零自动请求且不含 `enable` 或 `grant` 字面量。预览分列 Disk 采样时间、Pulse 采样时间、诊断核查时间及共享请求数，缺失或无权限的 OS 写入、SMART 写入、温度和磨损如实显示未提供/不支持；页面隐藏、离开、锁定（自动刷新关闭且预览可见时按 1 秒检查状态）、范围变更、PID 变化或提供方退出时即时中止并清空。

[092](PLUGINS.md#shared-persistence) 在 `/activity/security` 独立卡片挂载 `<PersistenceReading />`，在 `/activity/dependencies` 增强 `<DependencyReading />`，并在 `/plugins` 详情抽屉选中 `strata.services` 或 `strata.startup` 时提供直达 `/activity/security` 与 `/activity/dependencies` 链接。全部界面复用既有 `shadcn-admin` Card、Badge、Button、Checkbox 与 Table、`cardSurface`、`providerStep`、`usePrivateView`、`eventTime`、`requestCount`、三套主题、中英双语与 14 档宽度（480–1590 px），严守 `style-src 'self'`，不含任何 `enable`/`grant` 字面量或启发式恶意定性文案。`/activity/security` 支持可选勾选运行中的 `StrataServices`/`StrataStartup`、切换分类（全部/服务/驱动/启动项/计划任务）、「仅看需关注项」客观配置开关（每次重新 `open` 同步重置为 `false`）、24 行零重采服务端翻页（不续期空闲锁）及显式清除/取消（含卸载/隐藏迟到响应 `{ sample, reader }` 兜底释放，以及锁定、范围变更或 PID 变化即时清空）。`/activity/dependencies` 默认不勾选可选服务与启动项（保留 5 键 085/086/089 路径），勾选就绪源后发送 7 键 `trace` 并展示服务/启动项序号与关联启动项/计划任务行，任一可选源暂停或退出仅清除对应绑定。

[ERR-195](../records/modules/desktop.md#err-195) · 网络页复用活动页每秒一次的只读宿主状态检查。关闭仪表盘刷新后仍识别暂停、锁定和退出，不会因此轮询网络采集。用户、位置、保护、范围、选择、实例或运行状态变化后，旧观测、筛选、选中节点和手动查询一起释放。

<a id="idle-dashboard"></a>

## 095 · 总览状态与存储阈值

侧栏用既有图标区分待机、实时、暂停和历史，加载动画仅表示正在切换或执行首次设置。没有丢包计数时不显示“0 丢包”。总览用现有数据卡和一次性动效，页面不可见时暂停动画。未取得卷数据时，风险抓包与日志条按实际用量除以当前警戒值显示，限制在 0 到 100%。缺少可用分母时不填充。两处入口仍进入原存储与磁盘页。

<a id="controller-exit"></a>

## 097 · 退出与重新挂载

选择继续驻留时保留当前会话。只有明确退出才清空该窗口的挂载标记和托盘文字。下次打开以本次控制器回调为准。总览仪表直接显示新的实测比例，保留共享主题和页面动效。

Windows 窗口线程在父窗口有效时取走本次控制器引用，先停绘并关闭，再请求停止后台会话，让浏览器退出和尾批提交同时进行。异常销毁仍释放剩余引用。[临时目录清理](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf)继续核对浏览器进程和本次目录身份。进程等待超时保留目录。见[复测](../records/STATUS.md#pr-097)。

<a id="tray-release"></a>

## 099 · 托盘隐藏停绘、自动释放 WebView2 与重开先鉴权恢复

**隐藏即停绘。** 在 Windows 端关闭行为设为托盘（`close: "tray"`）并隐藏至系统托盘时，`apps/desktop/src/host.rs` 在 `ShowWindow(hwnd, SW_HIDE)` 前立即调用 `ICoreWebView2Controller::put_IsVisible(0)` 停止离屏合成，记录 `hidden_at`，在 `TrayLifecycle` 登记本次隐藏代际，并将 `trayRelease.webviewState` 切至 `hidden_paused`。前端 `packages/ui/compose/shell.tsx` 监听 `visibilitychange` 同步维护 `<html data-window-hidden="true">`（恢复可见时移除该属性）、暂停离屏 `liquidGlass()` 与 `rAF` 并在隐藏期暂停上报 `set-ui-resume`；`packages/ui/compose/shell.css` 通过静态 `html[data-window-hidden='true']` 规则在严格 `style-src 'self'` 下暂停离屏过渡/动画并关闭高开销液态玻璃滤镜（`.ws-shell-glass`、`.ws-card-glass`、`.glass` 置 `backdrop-filter: none` 与 `filter: none`，零内联 `style=`）。

**两阶段页面就绪确认与保守编辑保护。** 隐藏页面仅在 `shell.tsx` 核实 `!edited && canReleaseHiddenPage()` 并经已认证 `tray-hide` / `tray-ready` 命令确认本次隐藏代际后，宿主才允许按延迟释放 WebView2。`packages/ui/compose/api.ts` 中的 `canReleaseHiddenPage()` 在存在在途写/决策命令（`pendingDecisions > 0`）或页面存在打开弹窗、忙碌区或 `data-tray-hold="true"` 节点时保留页面（涵盖总览自定义编辑卡片及 `packages/ui/compose/telemetry-page.tsx` 的 `PulseBuffer` 卡片 `data-tray-hold={!!choice || changed || busy}`）。一旦页面触发输入（`input`、`change`、`compositionstart`、`paste`）或点击 `[role="switch"]`、`[role="checkbox"]`、`[role="radio"]`、`[role="combobox"]`、`[contenteditable="true"]`，`edited` 即置为 `true` 并**保守保留至路由（`pathname`）切换**（即便同页已保存或取消亦不复位），避免丢弃未保存编辑。

**六档延迟、过期回调拦截与非阻塞释放 WebView2。** 持久化偏好 `Preferences`（`gui.json` v1，`#[serde(default)]` 向后兼容旧配置）保存互斥字段 `tray_release_secs: Option<u32>`（白名单 `{0, 60, 300, 900, 1800}`）与 `tray_release_immediate: bool`，在协议与界面上提供六档选项：`'immediate'`（立即释放）、`60`（1 分钟）、`300`（5 分钟，缺省默认）、`900`（15 分钟）、`1800`（30 分钟）与 `0`（保留在内存中，仅隐藏停绘），并支持隐藏期热修改。延迟到期且窗口仍隐藏（且无未收尾的 `retry_at_exit` 目录）时，宿主递增 `webview_generation` 屏蔽过期异步回调，经单所有权 `std::mem::replace` 关闭并释放 `ICoreWebView2Controller`，将当前 `WebViewProfile` 移入 `retiring_profiles` 并在主 STA 的 200 ms 定时器上以非阻塞 `WaitForSingleObject(..., 0)` 渐进回收，退出后沿用 PR 088 的 `file_identity` 与非重解析点校验安全删除临时目录（绝不强杀浏览器、不扫历史目录；清理超时或失败最多保留 1 份受所有权保护的 `retry_at_exit`，`WM_DESTROY` 时交由外层 `exit_profiles` 在 `CoUninitialize` 前收尾）。从托盘恢复（`restore_from_tray`）若处于 `controller.is_null()` 的待重开路径（`reopen_after_cleanup`），宿主会在退役未完成的 `active_profile` 及任何可重入 `ShowWindow` 之前先递增 `webview_generation`，防止迟到异步挂载回调落到正在退役的目录上。WebView2 释放期间，`Bridge`、`Core`、`PluginHost` 与后台插件进程持续独立运行，后台采集零中断。

**重开先鉴权再恢复与手动/自动锁库清空。** 从托盘恢复重建 WebView2 时，宿主以全新独立 nonce 创建新 `WebViewProfile`，仅复用进程内存中的认证 `url`（`GET /?token=...`，严禁写入 stderr/日志、窗口标题、托盘提示、`WM_PAINT` 回退文本或 `gui.json`）换取新会话 Cookie。新页面首帧先请求 `GET /state` 核验认证、权限、存储 `Ready`、已完成引导与未锁定状态，全部通过且 `uiResume.route` 命中静态白名单 `OFFICIAL_ROUTES`（`entry.tsx` 的 19 条官方静态路由，拒绝查询串、动态路径、搜索词或凭据）时，才一次性恢复路由、`sidebarCollapsed` 与 `pluginFilter`。`uiResume` 严格留在进程内存（永不落盘）；显式 `vault-lock`、`choose-location`、存储非 `Ready`，或在 `check_monitor`、`GET /state`、`set-ui-resume` 中检测到空闲超时触发的**自动锁库**时，宿主立即清空 `ui_resume = None` 并返回 `uiResume: null`（锁态写入返回 HTTP 403）。

**共享 UI 入口（AG-64）。** `shell.tsx` 导出 `TrayReleaseControl`（挂载于 `/settings`，并在 `telemetry-page.tsx` 的 `/self-usage` 附「前往设置」链接），复用已登记的 `shadcn-admin 2.2.1` Card、Badge、Button 与 Alert、`cardSurface`、三套主题与中英双语，严守 `style-src 'self'`，零内联 `style=` 且零 `enable`/`grant` 字面量。控件展示六档延迟按钮（立即释放 / 1 分钟 / 5 分钟 / 15 分钟 / 30 分钟 / 保留在内存中）、实时 WebView2 状态（`attached`、`hidden_paused`、`releasing`、`released`、`unavailable` 或 `unsupported`）、本次会话释放次数、上次释放时间、编辑页保守保留提示与后台采集不中断说明（非 Windows 呈只读不支持提示，且后端 `set-tray-release` 同步以 `!cfg!(windows)` 门控拒绝）。契约详见[协议说明](PROTOCOLS.md#tray-release)与[GUI 来源登记](../records/GUI_SOURCES.md)。

<a id="app-archive"></a>

### Plan 101 (U05-C) · 按应用归档档案、共享文件与固定保护预览

`/history/apps`（`packages/ui/compose/archive-page.tsx`，于 `entry.tsx` 注册）可从命令菜单（`shell.tsx` `Ctrl+K`）、历史检索页顶部切换入口（`/history`，`history-page.tsx`）以及程序依赖页只读直达链接（`/activity/dependencies`，`dependency-reading.tsx`）进入。

- **`/history/apps` 三个内置视图**：
  1. **应用档案**：基于结构化 `summary_facts` 由 `archive-query.ts` 渲染中英文 1–2 行折叠摘要，显式标注 `saved`/`pending`/`gap` 与 `observed`/`inferred`/`unknown` 徽章，可展开会话（`boot_id`、`pid`、`started_unix_ns`）、UTC 左闭右开时间窗分段（含迟到修正段提示）与关键事实，并分列 `exclusive_bytes` 与 `shared_referenced_bytes`（标明共享引用全局仅计一次）。
  2. **共享文件与 DLL**：呈现全局单次占用统计（`global_shared_logical_bytes`、`global_shared_actual_bytes`）、双向关系反查（`file_relations`）以及已删除/失效历史引用标识（`deleted`、`stale_deleted`）。
  3. **固定保护**：列出 `active`/`expired`/`released` 保护记录（`pin_list`），提供显式解除确认（`pin_release`，返回 `deleted_history_records: 0`，严守 [OI-024](../records/OPEN_ITEMS.md#oi-024)）。
- **共享 `<PinPreviewDialog />`**（`packages/ui/compose/pin-preview-dialog.tsx`）：同源挂载于 `/history/apps` 与 `/history` 对象详情区。第一步仅调用只读 `pin_preview`（零落盘），展示受影响对象/关系/事件/分段数、`saved_bytes`、`pending_bytes`、`estimated_bytes`、重叠数、`truncated`、`unauthorized_excluded`，并明确提示两项边界：“不恢复已丢弃或 `live_only` 数据”与“不授予删除或抓包权限”（[OI-025](../records/OPEN_ITEMS.md#oi-025)）；第二步经用户显式确认后才携带 `preview_hash` 与 `expected_revision` 提交 `pin_create`，并完整映射 `stale_preview`、`revision_conflict`、`resource_limit`、`unsupported_version`、`locked` 与 `unavailable` 恢复提示。
- **AG-64、CSP 与隐私锁定门禁**：仅复用已登记的 `shadcn-admin 2.2.1` 原语（`Card`、`Tabs`、`Table`、`Select`、`Badge`、`Button`、`Input`、`Label`、`Alert`、`Dialog`、`Checkbox`、`Separator`）、`cardSurface`、`usePrivateView`、`copyFor`、三套主题与中英双语。严守 `style-src 'self'` 零内联 `style=`，且 `archive-page.tsx`、`pin-preview-dialog.tsx`、`archive-query.ts`、`dependency-reading.tsx` 零 `"enable"`/`'enable'`/`"grant"`/`'grant'` 字面量。`shell.tsx` 在 `refreshMs === 0` 时仍对 `/history/apps` 执行 1 秒可见 `checkLock` 轮询，页面隐藏、切页或锁库即刻清空敏感状态；空工作区零落盘、零副作用。
