# Desktop 错误登记

[English](../../../records/modules/desktop.md) · [全局登记](../ERRORS.md) · [未验收事项](../OPEN_ITEMS.md)

`apps/desktop` 的权威错误记录。[AG-63](../../AGENTS.md#ag-63) 要求这些字段。STATUS.md 不能代替本文件。

<a id="err-027"></a>

## ERR-027

- Error ID: ERR-027
- 发现时间: 2026-11-28，在 main `4f257ae` 之后对 `apps/desktop` 的 Windows 11 本机实测期间
- 关联 PR: 计划 054，分支 `pr/054-windows11-remediation`（来源行为源自计划 016 和 030）
- 环境: Windows 11 家庭中文版 x64（10.0.26200，内部版本 26200，普通未提权用户），Microsoft Edge WebView2 Runtime 158.0.4370.45 与 Visual Studio Build Tools x64 `WebView2Loader.dll` 1.0.2903.40
- 复现方法: 检查并运行 `apps/desktop/src/host.rs`（`run_window`）与 `cargo test --locked -p winstrata-desktop`
- 证据: (1) `find_loader` 仅查找可执行目录和 `%ProgramFiles(x86)%\Microsoft\EdgeWebView\Application`（该运行时目录不提供独立 `WebView2Loader.dll`），未能通过 `vswhere.exe` 查找 VS/BuildTools 自带的 x64 `WebView2Loader.dll`；(2) `invoke_controller` 未对 `ICoreWebView2Controller` 调用 `AddRef`，并在回调返回时丢弃指针；(3) `WM_SIZE` 未处理，且 `WM_PAINT` 直接交给 `DefWindowProcW`，未绘制回退页面地址；(4) `WM_DESTROY` 未关闭/释放控制器并泄漏 `WindowData`；(5) `hide_to_tray` 将 `szTip` 硬编码为 `"WinStrata"`，未展示等待中的存储提醒（[OI-057](../OPEN_ITEMS.md#oi-057)）。
- 根因: `apps/desktop/src/host.rs` 和 `prefs.rs` 存在 COM 引用计数管理不完整、缺失 VS/SDK `WebView2Loader.dll` 发现路径、缺失窗口大小/绘制/销毁处理，以及未接入存储状态托盘提示格式化等问题。
- 影响: 在 Windows 11 上，嵌入式 WebView2 挂载、客户区大小重排、回退地址渲染、窗口资源释放和存储待确认托盘提醒均不可用或行为不完整。
- 修复计划: 在 `apps/desktop/src/prefs.rs` 实现 `format_tray_tip` 并在 `lib.rs` 导出；在 `apps/desktop/src/host.rs` 校验 x64 PE 机器码 `0x8664` 并通过 `vswhere.exe`（`CREATE_NO_WINDOW`）发现 `WebView2Loader.dll`，对 `ICoreWebView2Controller` 执行 `AddRef`/保存/`Close`/`Release`，处理 `WM_SIZE`，在未挂载时于 `WM_PAINT` 绘制 `origin`，在 `WM_DESTROY` 回收 `WindowData`，并在隐藏到托盘前请求 `storage-status` 更新托盘提示。已在 `apps/desktop/tests/official_gui.rs` 新增测试。
- 重测结果: 在 `RUSTFLAGS="-Dwarnings"` 下，`cargo test --locked -p winstrata-desktop` 全部 11 项集成测试通过，包括 `tray_tip_shows_pending_storage_categories_and_keeps_files` 与 `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 解决

<a id="err-032"></a>

## ERR-032

- Error ID: ERR-032
- 发现时间: 2026-12-01，所有者在 `main`（`1cea6963225f72a93056bdb78758ac637d80a44c`）打开并使用官方桌面端时反馈无法选择简体中文
- 关联 PR: 计划 056，分支 `pr/056-official-gui-refactor`（来源行为源自计划 016 与 017）
- 环境: Windows 11 家庭中文版 x64（10.0.26200）嵌入式 Edge WebView2
- 复现方法: 在严格 CSP 策略（`style-src 'self'`）下打开桌面端主窗口、进入首次启动向导或设置页尝试切换简体中文
- 证据: (1) `packages/ui/compose/moments.tsx` 通过 `<style>...</style>` 向 `InkSwitch` Shadow DOM 注入内联样式，被 `index.html` 的 `style-src 'self'` 拦截，导致设置页唯一语言控件样式失效；(2) 首次启动引导 `step === 'language'` 未渲染任何中/英文切换按钮且提交 `choose-location` 时硬编码回退 `'en'`；(3) `apps/desktop/src/bridge.rs` 未把 `choose-location` 所选语言同步写入 `gui.json`，也未检测系统语言区域 `systemLocale`；(4) `shell.tsx` 提交 `set-language` 后未立即刷新 `/state`。
- 根因: Shadow DOM 内联 `<style>` 与严格 CSP 冲突、首次引导及顶栏缺少显式中文切换入口、缺失系统区域检测回退及 `gui.json` 持久化未同步。
- 影响: 中文 Windows 用户打开应用无法自动显示中文，也无法稳定切换并保持简体中文界面。
- 修复计划: 在 `packages/ui/build.mjs` 输出外部静态 CSS `moments.css` 与 `shell.css`（保持无 `'unsafe-inline'` 的严格 `style-src 'self'`）；在 `apps/desktop/src/prefs.rs` 新增基于 `Win32_Globalization` `GetUserDefaultLocaleName` / Unix `LANG` 的 `system_locale()`；在 `bridge.rs` 同步 `set-language`、`choose-location` 与 `state_response`；并在前端新增顶栏常驻 `中文 / EN` 开关、首次启动第 1 步语言选择器、设置页明确按钮及修复后的 `InkSwitch`（配合 `resolveLanguage` 自动匹配 `zh*` 系统语言）。
- 重测结果: 已由 PR 056 的 `cargo test --locked -p winstrata-desktop` 与真实 DOM/WebView2 验证通过。
- 当前状态: 已在分支 `pr/056-official-gui-refactor` 解决

<a id="err-033"></a>

## ERR-033

- Error ID: ERR-033
- 发现时间: 2026-12-02，所有者在本地实测已合并 PR 056（`27dc3a5b3d7bb7134ca9ca805eaa712f52b513e9` / `main` `7be379a8245d77e448cc6e2b0f1304e602e9e254`）`winstrata-desktop.exe` 时截图反馈
- 关联 PR: 计划 057，分支 `pr/057-style-studio-and-chrome`
- 环境: Windows 11 家庭中文版 x64（10.0.26200）嵌入式 Edge WebView2（`1280×840`）
- 复现方法: 启动 `winstrata-desktop.exe`，展开及折叠左侧导航栏、切换三套内置主题并观察窗口顶部边框
- 证据: (1) 展开态左侧导航栏盖住主内容区左侧；(2) 点击折叠后侧栏缩窄但未隐藏/收起文字标签，导致字符竖向截断错乱；(3) 无单位 `--radius: 18` 覆盖圆角长度单位且 `body`/`SidebarInset` 不透明背景遮盖 `.ws-backdrop`，三套主题观感趋同；(4) Win32 默认非客户区在顶部呈现一条白色系统标题栏。
- 根因: `packages/ui/build.mjs` 的 `candidatesFrom` 按圆括号 `()` 分词，丢弃了 Tailwind v4 的 `w-(--sidebar-width)` 与 `w-(--sidebar-width-icon)` 类规则；`shell.css` 覆写了无单位 `--radius`、缺少折叠态标签隐藏与透明 `SidebarInset`；`apps/desktop/src/host.rs` 未启用 `WM_NCCALCSIZE`/DWM 亚克力及透明 WebView2 背景合成。
- 影响: 侧栏展开遮挡主界面、折叠态字迹错位、三套主题失真，且桌面窗口带白色系统标题栏。
- 修复计划: 修复 `packages/ui/build.mjs` `candidatesFrom` 以完整编译 `--sidebar-width`/`--sidebar-width-icon` 布局规则；分离 `--ws-radius-px` 与长度 `--radius`；使主容器透明展示 `.ws-backdrop` 并清理折叠态文字；在 `host.rs` 落地 Win11 `WM_NCCALCSIZE` + `WM_NCHITTEST` + `DwmExtendFrameIntoClientArea` / `DWMSBT_TRANSIENTWINDOW` 亚克力 + `ICoreWebView2Controller2::put_DefaultBackgroundColor(0)` + 顶栏拖拽与 `— □ ×` 按钮；并落地所有者确认的方案 A（四套 MIT 源码槽位工坊与默认预设 `1C/2C/3C/4C/5C/6C/7C/8A`、`desktop`、`14/18/68`）。
- 重测结果: 已在分支 `pr/057-style-studio-and-chrome` 全部复测通过：`node packages/ui/build.mjs` 退出码 `0`（`layout.css` `96870 B` 已含 `--sidebar-width` / `sidebar-width-icon`，`moments.css` `27000 B`）；`RUSTFLAGS="-Dwarnings" cargo test --locked -p winstrata-desktop -- --nocapture` **17/17 通过**（耗时 `2.23s`，含 `layout_css_compiles_sidebar_width_utilities`、`ui_style_persists_validates_and_window_commands_respond` 与 Windows 11 WebView2 实机测试）；无头 Edge CDP 实测展开态侧栏 `sbRight=256 <= mainLeft=256`、`headerLeft=268`，折叠态 `sbWidth=66 <= 84`、`sbRight=66 <= mainLeft=72`、`labelWidth=0`，样式工坊切换 `1B` 与 `paper-fold` 真实写入 `gui.json` 并可重置回 `1C`，3 主题与 12 路由正常，`480×700` 无溢出且运行时/控制台/CSP 错误均为 `0`。
- 当前状态: 已在分支 `pr/057-style-studio-and-chrome` 解决

<a id="err-047"></a>

## ERR-047

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 017, 056，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

刷新会清掉范围输入。首次保存空范围后向导仍前进，之后还会隐藏编辑入口。填写目录和扩展名，等待下一轮两秒刷新再保存。表单用每次响应覆盖草稿，Core 又接受了空列表。

仅在已保存范围变化时重置草稿，首次要求选择目录，主动清空后仍可从设置恢复。

已在 [059](../STATUS.md#pr-059) 修复并复测。目录和 *.txt 经两次刷新仍保留，首次空目录停在范围页。完成后清空可停止监控，并能重新添加。重选目录时损坏的引导文件保持原样。

<a id="err-052"></a>

## ERR-052

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 016, 030, 056，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

没有工作区时，仪表盘显示“容量正常”和零字节。用全新用户配置启动。保险库、插件及容量未取得观测数据时显示了默认值，插件筛选将未观测条目算作已实现。

区分未观测与真实零值，无样本时隐藏图表，按实际插件状态筛选。

已在 [059](../STATUS.md#pr-059) 修复并复测。空白配置不再显示容量正常或零字节，已实现筛选不包含未观测项。选定存储后检测到 15 项就绪，启用 0 项。单测区分实测零与缺测。

<a id="err-053"></a>

## ERR-053

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 030, 056，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

返回存储页后阈值框显示默认值，改选清理对象时旧提案仍可确认，可删除项也漏算了日志。设置 12345 字节，离开并返回时宿主返回 12345，表单显示 1000000000。生成提案后编辑 ID，确认按钮仍绑定旧 ID。原因是本地硬编码初始值，且单个缓存结果替代宿主状态，可能误确认先前的选择。

以实测阈值初始化，并将已审阅提案与实时状态分开。改选、手动刷新、锁定或提案 ID 不符时使确认失效。列出目标、计入日志，空提案禁止确认。

已在 [059](../STATUS.md#pr-059) 修复并复测。12345 字节阈值通过页面切换和进程重启。用两份临时日志实测，取消保留两份，改选撤销旧预览，再次明确确认只移除预览中的一份。

<a id="err-054"></a>

## ERR-054

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 016, 030, 056，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

弹窗的滚动锁样式被官方内容安全策略拦截。在 Chromium 156 中打开快捷搜索或清理确认，每次都有一个内联样式元素和一次 style-src 报错。上游滚动条辅助库依赖内联样式锁定弹窗背景。

保留上游滚动锁计数、焦点与事件处理，仅在构建时去掉这一处动态样式注入。由外部 shell.css 管理根滚动区，保持原有严格策略。

已在 [059](../STATUS.md#pr-059) 修复并复测。1100 和 1366 像素宽度下，快捷搜索锁定根滚动区，Esc 可恢复。搜索和清理弹窗使用原安全策略，未出现 CSP 错误。

<a id="err-057"></a>

## ERR-057

2026-12-11 UTC，[059](../../roadmap/PLAN.md#pr-059) 提交 `24ebd10`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

已选工作区时，在首个经认证的状态请求到达前关闭桌面会漏记资源样本。先提前关闭再正常启动，两次启动只有一条记录。原实现依赖页面先向宿主发出请求。

正常退出时，若此前尚未采样，桥接线程在结束前补采一次。Core 复用已选位置，不提供默认目录。提前退出只记录 `closedBeforeStateUs`，`elapsedUs` 为空，避免计入成功启动耗时。采样前被强制终止的进程无法执行此清理。

已在 [059](../STATUS.md#pr-059) 修复并复测。原回归用例只读到一条，现能区分两条记录。未配置工作区时既不写日志，也不代选目录。

<a id="err-071"></a>

## ERR-071

- Error ID: ERR-071
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061)
- 环境: Linux / Windows
- 复现方法: 保持多个 HTTP 请求未完成并退出桌面。
- 证据: 每连接分配一个不回收的线程。提前结束的请求只要已有完整 JSON 就可能执行。
- 根因: 缺少并发上限、退出等待和完整正文检查。
- 影响: 占用增长、退出后仍有操作或设置被改写。
- 修复计划: 限制为 16 个并发请求，检查完整性，先关闭套接字并等待线程退出再记录关闭。
- 重测结果: 截断的主题修改和超额连接均被拒绝，16 个连接在一秒内全部回收。
- 当前状态: 已修复并本地验证

<a id="err-072"></a>

## ERR-072

- Error ID: ERR-072
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061)
- 环境: Linux Chromium
- 复现方法: 勾选已有宿主启用的插件，进入实时监控并查询。
- 证据: 每次查询都创建新宿主，运行进程表为空。
- 根因: 桌面没有保留进程所属会话。
- 影响: 界面始终显示空闲。
- 修复计划: 对已授权的磁盘、网络、健康和预算插件复用会话，限制查询输入，在状态切换时释放。
- 重测结果: 真实进程号刷新时不变，暂停、历史、停止后进程退出。发现保持关闭，扫描计数为零。仅勾选及自定义修改载荷仍受阻。
- 当前状态: 已修复并本地验证

<a id="err-075"></a>

## ERR-075

- Error ID: ERR-075
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows Server 2022 · [150419093957](https://github.com/zemeng5208/winstrata/actions/runs/48908963922/job/150419093957)
- 复现方法: 运行引导与连接饱和退出测试。
- 证据: 92363af 的引导收到 WSAECONNRESET。关闭桥接等待了两秒读取超时。
- 根因: 用线程退出代替连接寿命计数，且关闭复制套接字不能可靠中断阻塞读取。
- 影响: 命令可能丢失回复，慢连接拖延退出。
- 修复计划: 全程使用原套接字，按套接字所有权计数，在两秒总期限内每 100 毫秒检查停止信号，诊断只标识命令、不记录参数。
- 重测结果: Linux 桌面 19 项连续三轮通过，Windows 桌面全目标检查通过。
- 当前状态: 已修复，原生复测结果见 PR

<a id="err-078"></a>

## ERR-078

- Error ID: ERR-078
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows Server 2022 · [run](https://github.com/zemeng5208/winstrata/actions/runs/48909902258)
- 复现方法: 在 `c71a97c` 运行 WebView2 原生生命周期测试。
- 证据: 作业 150422301366 超过控制器 10 秒限制，同一提交在作业 150423490479 通过。
- 根因: 未知。重跑未复现，另见独立的生命周期问题 ERR-079。
- 影响: Windows CI 提前停止。
- 修复计划: 保留限时，加载器、配置目录和 COM 错误只记录原因，不写会话信息。
- 重测结果: 原提交重跑通过 293 项 Windows 测试，后续继续核查原生作业。
- 当前状态: 重跑通过，原因待核查

<a id="err-079"></a>

## ERR-079

- Error ID: ERR-079
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows x64 · `apps/desktop/src/host.rs`
- 复现方法: 逐一核对两个 COM 回调在成功及同步失败时的引用和空闲定时器。
- 证据: 两个回调注册后的初始引用都仍为一，定时器每 200 毫秒复制两个字符串。
- 根因: 调用方未释放初始引用，成功的 COM 初始化也没有配对清理。只有退出需要两个字符串。
- 影响: 窗口关闭后残留分配，空闲时产生额外分配。
- 修复计划: 平衡回调及 COM 生命周期，缓存已验证的加载器，仅退出时复制字符串，拒绝迟到回调。
- 重测结果: 含引用计数回归的 Windows MSVC 交叉检查通过，原生窗口和回调测试见 #50。
- 当前状态: 已修复，原生复测结果见 PR

<a id="err-085"></a>

## ERR-085

- Error ID: ERR-085
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows x64 · `apps/desktop/src/host.rs`
- 复现方法: 沿真实 WebView2 窗口的启动、托盘恢复和完全退出检查目录生命周期。
- 证据: 在 `849c46e`，加载器在临时目录下建立 `winstrata-official-gui-<pid>`，控制器关闭与 COM 释放后没有清理目录的路径。
- 根因: 初始化返回后没有管理目录生命周期的对象。仅按进程号取名，进程号复用时目录也可能复用。
- 影响: 普通启动可能不断留下缓存与会话数据，旧版本的实际磁盘占用量未测。
- 修复计划: 另取独立随机名，独占新建。完全退出时先释放 COM，每次有限重试前用原目录句柄核对当前卷与文件标识。保留身份不明的替换项和以往目录。
- 重测结果: MSVC x64 全目标检查通过。原生身份测试互换两个当前临时目录。窗口测试要求真实页面首次读取状态、仅写一条启动记录并在退出后移除临时目录。强制结束或文件持续被占用仍可能留下目录。
- 当前状态: 已修复，原生复测结果见 PR

<a id="err-086"></a>

## ERR-086

- Error ID: ERR-086
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Linux x86_64 · Debian 13 · `5914428`
- 复现方法: 原窗口占用工作区时打开第二个窗口。在两边读取状态，先退出原窗口，再于下次刷新前退出第二个窗口。
- 证据: 七次真实启动只留下六条记录。针对性集成测试报启动日志不存在。被占用的窗口提示检查目录及权限。
- 根因: 退出路径只要已有样本就会返回。另一个会话持有 Core 独占锁时，内存样本仍可能待保存。
- 影响: 退出时工作区已经可用，却少记一次启动。通用提示还会误导用户排查权限。
- 修复计划: 正常退出时仅对待保存样本再按原规则申请一次独占会话，保持原始计数。锁仍在或此前写入结果不明时不再写。沿用现有双语提醒显示工作区占用状态。
- 重测结果: 七次启动生成七条对应记录，覆盖接手后未再次刷新即退出。另测被占用窗口先关闭时无写入。Chromium 双语界面分别验证占用提示、接手原目录和正常写下两条记录。
- 当前状态: 已修复，原生复测结果见 PR

## 计划 061 · Windows 11 客户端实测

本轮 Windows 客户端验证使用合并候选 `50c90af00775b928d98cb396fa262dd9d79811be`。按 [AG-65](../../AGENTS.md#ag-65) 主动阅读了[平台规范](../../standards/PLATFORM_ISOLATION.md)修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。前三项通过隔离启动器加载候选的原生窗口、WebView2 和 Core，使用独立存储且未连接服务。第四项核对正式入口。

<a id="err-091"></a>

## ERR-091

- Error ID: ERR-091
- 发现时间: 2026-12-12 09:06:18 UTC，09:06:33 UTC 再次复现。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-091)
- 环境: Windows 11 x64 26200.9457，普通账户，WebView2 · `50c90af`
- 复现方法: 将窗口隐藏到托盘。向图标 `1` 发送原生托盘回调 `0x8001`，事件为 `WM_MOUSEMOVE`（`0x0200`），不发送点击。
- 证据: 两次发送前窗口均隐藏，发送后均可见。探针直接向测试窗口投递了系统托盘通知。
- 根因: `window_proc` 对每条托盘消息都调用 `ShowWindow`。恢复时还保留原图标，再次隐藏可能沿用旧提示。
- 影响: 鼠标移过托盘图标就可能弹出窗口，打断用户操作。
- 修复计划: 核对图标 ID，仅在松开主键或用鼠标、键盘激活时恢复。还原时移除图标，再次隐藏时刷新提示。系统无法注册图标时保留任务栏入口。
- 重测结果: 在 Windows 真实托盘上悬停，窗口保持隐藏。鼠标左键和键盘激活均可恢复窗口。宿主测试还验证了悬停、右键释放和其他图标的通知均不会误唤醒。
- 当前状态: Windows 客户端已复测，待所有者确认关闭

<a id="err-092"></a>

## ERR-092

- Error ID: ERR-092
- 发现时间: 2026-12-12 08:59 UTC。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-092)
- 环境: Windows 11 x64 26200.9457，普通账户，WebView2 · `50c90af`
- 复现方法: 在白色圆角亚克力主题下打开存储页，预览测试日志 `qa.log`，在用量图表上方打开最终删除确认框。
- 证据: 08:59:20 UTC 的 WebView2 截图显示图表和阈值标签透过确认文字。取消后两份测试文件均保留。随后明确确认时仅删除 `qa.log`。
- 根因: 共享对话框的内容背景采用了外壳的透明 `--background`。
- 影响: 用户在最终确认时难以看清删除警告和目标。
- 修复计划: 在 `packages/ui/compose/shell.css` 中为 `dialog-content` 复用已有的 `--popover` 背景，保留宿主确认及选区校验。
- 重测结果: 在两种主题下实测 WebView2 确认框，背景均不透明，警告和文件名清晰，控件可用。本次仅验证这两种主题。
- 当前状态: 已复测两种主题，待所有者确认关闭

<a id="err-093"></a>

## ERR-093

- Error ID: ERR-093
- 发现时间: 2026-12-12 09:00 UTC。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-093)
- 环境: Windows 11 x64 26200.9457，普通账户，WebView2 · `50c90af`
- 复现方法: 在新工作区的引导中勾选插件，查找启用操作。保存过滤规则、刷新计数、检查脚本预设并请求语法诊断。
- 证据: 09:00:30 至 09:00:33 UTC，过滤和脚本响应均为 `enabled: false`。脚本页没有运行和调试控件。随后观察到的四个监控进程依赖界面外的 Core 预配置。
- 根因: 引导只记录启用意向。桌面缺少持久启用插件的受信任入口。过滤与脚本命令每次重开宿主，无法使用实时会话。
- 影响: 新用户无法从桌面启动所选插件、向运行中的过滤器下发规则或运行和调试脚本。
- 修复计划: 正式客户端以用户选择作为一次启用确认。宿主核验可用项目及范围，保存选择，并在实时会话中处理过滤和工作台命令。快速设置可调用 Windows 系统目录选择框。按所有者决定取消插件二次弹窗。脚本操作仍限本次会话中新建且无附加权限的脚本。
- 重测结果: 正式客户端已跑通快速设置。取消系统目录选择后原字段不变，确定后返回所选目录。逐项联调 Pulse、Disk、Net、Health、Budget、Filter 和 Script 七个受支持的启用选项。早期 Net 和历史页面偶发 Windows 错误 32。修复 [ERR-098](core.md#err-098) 后，[正式客户端](../CLIENT_061.md)已验证七个进程的启停、历史回放与重启。工作台结果见 [ERR-095](strata-script.md#err-095)。[OI-044](../OPEN_ITEMS.md#oi-044) 和 [OI-053](../OPEN_ITEMS.md#oi-053) 单独跟踪。
- 当前状态: 快速设置及七项插件开关已复测，另见 ERR-098，待所有者确认关闭

<a id="err-094"></a>

## ERR-094

- Error ID: ERR-094
- 发现时间: 2026-12-12 09 时 UTC，确切分秒未知。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-094)
- 环境: Windows 11 x64 26200.9457，普通账户，`winstrata-desktop` · `50c90af`
- 复现方法: 检查 Windows 启动入口，启动时私下捕获标准输出。仅判断是否出现认证地址，不记录其值。
- 证据: 候选的 `apps/desktop/src/main.rs` 在平台分支前打印 `Bridge::url()`。`apps/desktop/src/bridge.rs` 在该地址中包含会话令牌。是否有其他人看过令牌未知。
- 根因: Windows 启动入口共用了 Linux 开发页面的地址输出逻辑。
- 影响: 控制台或重定向输出可能泄露仍有效的会话凭据。
- 修复计划: 使用 Windows 图形子系统，在进程内将地址传给窗口。只有 Linux 开发宿主保留控制台地址输出。
- 重测结果: Windows 可执行文件的 PE 头已标记为 GUI 子系统。正式桌面启动时没有终端输出，也未输出认证地址。子进程控制台另见 [ERR-097](#err-097)。
- 当前状态: Windows 图形程序启动已复测，待所有者确认关闭

<a id="err-097"></a>

## ERR-097

- Error ID: ERR-097
- 发现时间: 2026-12-12 约 17:28（UTC+8，即 09:28 UTC），确切时刻未知。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-097)
- 环境: Windows 11 x64 26200.9457 普通账户，正式桌面客户端。已按 AG-65 阅读[平台规范](../../standards/PLATFORM_ISOLATION.md)修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。
- 复现方法: 从资源管理器启动正式客户端。启用插件、刷新监控并打开脚本工作台，观察是否弹出控制台窗口。
- 证据: 用户反馈大量终端窗口反复弹出。具体数量与每个窗口对应的程序未知。`core/src/plugins/process.rs` 与 `language.rs` 启动原生插件和探测解释器时使用了默认的控制台创建标记。
- 根因: Windows 图形程序启动控制台子进程时，系统可能为每个子进程分配新控制台。[ERR-094](#err-094) 的图形子系统设置仅覆盖主程序。
- 影响: 后台插件活动反复打断用户的前台操作。
- 修复计划: 在 Windows 上启动原生运行时、探测解释器时使用 `CREATE_NO_WINDOW`。保留作业限制、标准流管道和原有已设置该标记的隔离启动路径。
- 重测结果: `background_child_keeps_pipes_without_a_console` 实际启动子进程，确认控制台窗口句柄为空，管道收发正常。运行时生命周期 5/5、脚本 7/7 通过。复测正式 Windows 客户端时未见终端弹窗。
- 当前状态: 子进程和客户端已复测，待所有者确认关闭

<a id="err-099"></a>

## ERR-099

- Error ID: ERR-099
- 发现时间: 2026-12-12 09:44:59 UTC 之前的一轮测试，确切时刻未知。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-099)
- 环境: Windows 11 x64 26200.9457 普通账户，正式客户端和 WebView2。已按 AG-65 阅读[平台规范](../../standards/PLATFORM_ISOLATION.md)修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。
- 复现方法: 启动正式桌面并执行安全退出。确认进程结束后，检查本次实例创建的 WebView2 临时目录是否已清理。
- 证据: PID 14220 的正式客户端安全退出后仍有 WebView2 缓存。该次最后一个文件句柄的持有者和释放时间未知。
- 根因: WebView2 控制器关闭时缓存句柄可能仍被占用，原清理逻辑在最后一个句柄释放前就结束。受控测试复现了这种时序。
- 影响: 即使正常退出，也可能在本机留下临时浏览数据。
- 修复计划: 在 `apps/desktop/src/host.rs` 中限次重试。每次删除前核对目录身份，发现路径已被替换就停止。只有原目录确已消失时才将文件缺失视为清理完成。
- 重测结果: 桌面库测试 6/6 通过。`temporary_profile_retries_until_the_last_cache_handle_is_released` 持有缓存句柄 900 毫秒后释放，随后清理成功。另一项测试验证替换目录不受影响。正式客户端于 10:04:09 UTC 安全退出，重开后于 10:05:01 UTC 再次安全退出。两次退出后，各自进程创建的缓存目录均已消失。早期测试残留目录单独计量。
- 当前状态: 受控锁测试和两次客户端安全退出通过，待所有者确认关闭

<a id="err-100"></a>

## ERR-100

- Error ID: ERR-100
- 发现时间: 2026-12-12，用户提供截图，确切时刻未知。
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11) · [全局登记](../ERRORS.md#err-100)
- 环境: Windows 11 x64 26200.9457 普通账户，正式客户端和 WebView2。已按 AG-65 阅读[平台规范](../../standards/PLATFORM_ISOLATION.md)修订 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。
- 复现方法: 在正式窗口中分别将视口宽度设为 1280 和 480 CSS 像素。比较视口与根元素宽度，检查右侧白边和窄窗标题栏。
- 证据: 用户截图中右侧有白边。WebView2 实测 1280 像素视口的根元素宽 1270 像素，480 像素视口的根元素宽 470 像素，均少 10 像素。
- 根因: `html` 设置了 `scrollbar-gutter: stable`，即使内容区域单独滚动，根元素也预留了滚动条宽度。
- 影响: 客户端右侧露出白边，窄窗标题栏的可用空间也更少。
- 修复计划: 在 `packages/ui/compose/shell.css` 中让根元素占满视口，将滚动条预留空间移入内容区。缩小窄窗标题栏的内边距和操作间距，收起语言快捷入口。
- 重测结果: 三种主题实测根元素与背景右缘均与 1280 和 480 CSS 像素的视口一致。最终版 480 像素宽时，标题、主题和窗口按钮同排可见。
- 当前状态: 两种视口宽度已复测，待所有者确认关闭

<a id="err-104"></a>

## ERR-104

- 发现时间为 2026-12-14 02:30 UTC。[#79](https://github.com/zemeng5208/winstrata/pull/79)，Windows Server 2022，版本 `097d2f6`。
- 复现方式为运行桌面集成测试 `live_network_can_join_five_monitors_after_saving_scope`。五个监控项运行时，选择测试日志预览清理。[首轮作业](https://github.com/zemeng5208/winstrata/actions/runs/49198619546/job/151350553502) 在确认之前的 `storage-propose` 返回 HTTP 400 和 Windows 共享冲突 32。指标会话测试通过。
- 影响与原因。清理预览失败。具体被占用文件和进程未知。该日志没有证据表明发生了删除或 Pulse 故障。
- 修复安排与复测。原版本保留原断言复测。核查 [ERR-098](core.md#err-098) 和目录句柄生命周期。不重试删除或跳过确认。
- [当前状态](../ERRORS.md#err-104) · 已修正句柄生命周期并通过 Windows 复测
- [第二轮](https://github.com/zemeng5208/winstrata/actions/runs/49198619546/job/151352060504) 同一用例在更新网络监控选择时也出现错误 32。原会话在两次提交间保留工作区叶目录的严格共享句柄。现已取消句柄缓存，逐批在写锁内打开新锚点并验证卷和目录身份。具体哪个系统调用返回 32 尚未确认。Windows 与 Linux 均加入目录改名替换回归测试。Linux Core 102 项和 Pulse 全组复测通过。
- [Windows 复测](https://github.com/zemeng5208/winstrata/actions/runs/49199648230/job/151353935576) 在 `65afeb9` 通过原始桌面场景、目录替换与其余工作区检查。

<a id="err-107"></a>

## ERR-107

- 2026-12-14 02:37 UTC 在计划 074 的 [Windows Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49199460396) 发现。保险库开启后启动 Pulse，桌面停止时没有释放标记。新增 Linux 测试在普通工作区暂停时复现。
- 原因与影响。桌面释放监控宿主时直接强制结束运行中的 Pulse，未先请求停止。正常暂停或停止也可能丢失待提交尾批。
- 修正与复测。释放宿主时，运行中的 Pulse 先走已有的限时停止流程，再清理进程。其他插件不变。Linux 桌面回归测试核验暂停和停止两次都写入释放标记和新增历史行。[Windows WebView2 复测](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) 确认已释放且没有明文历史。
- [当前状态](../ERRORS.md#err-107) · 已修正并复测。强制退出仍可能丢失未提交数据。

<a id="err-113"></a>

## ERR-113

- 2026-12-14 10:01 UTC，在计划 075 [Linux 开发宿主](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370311) 为 `XDG_STATE_HOME` 指定全新的绝对路径，启动官方桌面，选择存储位置。首次配置报系统错误 2，无法进入性能页。
- 预建目录[可以继续](https://github.com/zemeng5208/winstrata/actions/runs/49260695910/job/151553633387)。桌面直接调用 `Core::open_at`，要求父目录已存在。为默认位置复用 `Core::open` 的逐级安全创建，保留自定义父目录和 Windows 的显式打开方式。
- [当前状态](../ERRORS.md#err-113) · [新目录复测](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817997) 完成选址、权限检查、保险库启动和温度读取，随后遇到 ERR-114。新增独立进程测试核对默认目录权限和自定义位置无创建。 [独立进程复测通过](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489)。

<a id="err-114"></a>

## ERR-114

- 2026-12-14 10:07 UTC，计划 075 [Linux Chrome 截图](https://github.com/zemeng5208/winstrata/actions/runs/49261150235/job/151555168641) 在 640 像素的总览中只显示温度卡片上半部。界面文字存在，原有高度约束和隐藏溢出使时间、来源和操作不可见。首次修正后 [1024 像素英文复测](https://github.com/zemeng5208/winstrata/actions/runs/49261926938/job/151557817997) 仍有 293 像素的内容挤入 243 像素的卡片。
- 保留已有总览栅格和主区滚动。按内容设置行高下限，显存和操作标签可换行，测量时间放在温度计上方。空值不填充刻度，按实际精度显示温度。检查各断点的内容尺寸、底栏位置和截屏。
- [当前状态](../ERRORS.md#err-114) · [Linux 实机复测](https://github.com/zemeng5208/winstrata/actions/runs/49262263889/job/151558956489) 在 480、640、780、920、1024、1340 像素均通过温度卡片尺寸和底栏边界检查。该机无温度来源，另复测实测温度的时间标签。

<a id="err-115"></a>

## ERR-115

- 2026-12-14 10:02 UTC，计划 075 [Windows WebView2 验证](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370363) 进入性能页后未通过行定位。探针错误地要求地址栏路径随内存路由变化。改用实际标题、八行指标和刷新操作核对页面，保留两种语言、三种主题、五种宽度、重开、停止和保护断言。
- [当前状态](../ERRORS.md#err-115) · [复测通过](https://github.com/zemeng5208/winstrata/actions/runs/49260695910/job/151553633702)。Linux 另使用托管机临时目录中的 CJK 字体验证中文字形，未打入产品。

<a id="err-116"></a>

## ERR-116

- 2026-12-14 10:23 UTC，[075](../STATUS.md#pr-075) 的 Windows Server 2022 补充核验中，[Git Bash 步骤](https://github.com/zemeng5208/winstrata/actions/runs/49264288069/job/151565885514)通过首用测试 6 项后，`node packages/ui/build.mjs` 选到将 Windows 盘符解释为远端主机的 tar。在解开锁定版本的 React 压缩包时失败，未能比较生成物。产品和主线工作流未受影响。
- [当前状态](../ERRORS.md#err-116) · 在同一合并候选上使用原生 PowerShell 和 `C:\Windows\System32\tar.exe` [复测通过](https://github.com/zemeng5208/winstrata/actions/runs/49264774177/job/151567537758)。包含首用 6 项、界面生成物一致性、锁定依赖的发行版编译、依赖树、文件清单与 PE 导入库。Windows 资源重建继续使用原生环境。
- 2026-12-15 14:52:28 UTC · [078](../STATUS.md#pr-078) 的[补测脚本](https://github.com/zemeng5208/winstrata/actions/runs/49568309453/job/152626548175) 又在 Git Bash 下构建，复现相同盘符错误。[改用原生 PowerShell](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627670695) 后构建与实际冲突测试通过。后续界面探测另记 [ERR-135](#err-135)。

<a id="err-119"></a>

## ERR-119

- 2026-12-14 14:21 UTC · [076](../STATUS.md#pr-076) 的[独立测试](https://github.com/zemeng5208/winstrata/actions/runs/49307673446)在 Ubuntu 24.04 和 Windows Server 2022 执行 `saved_history_requires_the_local_session_and_drops_expired_pages`，到 MCP 步骤时提示当前向导步骤不符。用例直接调用 `enable_encryption`，向导仍停在加密步骤。产品流程未失败。
- [复测](../ERRORS.md#err-119) · 按桌面流程使用 `enable_onboarding_encryption` 准备环境。[两端](https://github.com/zemeng5208/winstrata/actions/runs/49307945659)均通过原有锁定、错误输入、翻页、缺口、释放和失效检查，以及四项共享索引和一项安全回归。

<a id="err-120"></a>

## ERR-120

- 2026-12-14 14:30 UTC · [076](../STATUS.md#pr-076)。在 [Ubuntu Chrome](https://github.com/zemeng5208/winstrata/actions/runs/49309423306/job/151722647555) 以英文黑色亚克力主题打开历史检索，缩至 640 像素。两个本地日期时间输入控件均需要 252 像素，实际只有 239 像素。原双列断点未为原生控件与侧栏留足空间。[Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49309423306/job/151722646976) 首轮六种宽度通过。
- [修正](../ERRORS.md#err-120) · 复用原有 Input，窄窗口单列，1,024 像素起两列，1,536 像素起四列。在断点两侧、中英双语和三套主题下复测。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49310611594)在两端覆盖 480 至 1,590 像素、两种语言与三套主题，原溢出断言和日期校验均通过。

<a id="err-121"></a>

## ERR-121

- 2026-12-14 14:32 UTC · [076](../STATUS.md#pr-076) 审查 `packages/ui/compose/shell.css` 和 `shell.tsx`。窗口宽度小于 561 像素时，同时隐藏侧栏和顶栏搜索，导航按钮仍切换不可见的侧栏。折叠后的栅格还可能把可见内容挤进窄列。仅可用键盘切换页面不足以完成验收。
- [修正](../ERRORS.md#err-121) · 当侧栏不可见时，让导航按钮打开原有命令菜单。无论侧栏是否已折叠，均保留一列内容。以 480 像素窗口使用可见控件从设置进入历史检索。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49310611594)在两端 1,024 像素下折叠侧栏，转至设置后缩到 480 像素，通过导航菜单打开历史检索。两种语言和三套主题均显示全新的查询视图。

<a id="err-123"></a>

## ERR-123

- 2026-12-15 04:30 UTC · [077](../STATUS.md#pr-077)。在 [Linux Chrome](https://github.com/zemeng5208/winstrata/actions/runs/49324488844/job/151776491311) 中使用中文白色亚克力主题，检索性能历史并调至 640 像素。九位小数的最后一位单独换行。内容仍在单元格内，原宽度检查未发现此问题。原值和位数完整。
- [修正](../ERRORS.md#err-123) · 两张表复用同一时间显示，允许日期与时间之间换行，时分秒与小数保持完整。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · 在 Chrome 和 WebView2 的 14 种宽度、三套主题、两种语言下，逐行验证 24 条时分秒与小数均保持同行，原始时间完全一致。

<a id="err-124"></a>

## ERR-124

- 2026-12-15 04:34 UTC · [077](../STATUS.md#pr-077)。核对[托管机遥测截图](https://github.com/zemeng5208/winstrata/actions/runs/49324488844)与 8f5a3792 的 `telemetry-page.tsx`。两端待机时仍显示固定波形，只要进程在运行就显示“采集正常”，启动时 RSS 未知时仍有非零填充。可能误导用户。
- [修正](../ERRORS.md#err-124) · 复用总览 CPU 曲线，显示实测指标数，标注启动内存标尺，缺数时保持空条。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49464784528) · 两端至少收到两次真实更新才绘制趋势，模拟展示请求失败时清空，恢复后重绘，停止后移除。未见控制台错误或警告。

<a id="err-127"></a>

## ERR-127

- 2026-12-15 04:39 UTC · [077](../STATUS.md#pr-077)。在两端下一批归档之前撤选 Pulse 或修改范围。复查 f7b140ed 的 `apply_monitor_command`，原流程先持久化新范围。写者随后按新授权拒绝尾批，导致此前已采集的读数未保存。
- [修正](../ERRORS.md#err-127) · 在原授权内停止接收并排空，再写新意向。相同范围不打断保存。复测撤选、重新选择、修改范围和中断控制。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · 两端相同范围未打断保存。修改范围和撤选前均提交新读数，重选后仅实时。撤权时子进程传输中断的故障注入继续跟踪 [E2E-15](../OPEN_ITEMS.md#e2e-15)。

<a id="err-133"></a>

## ERR-133

- 2026-12-15 14:45:37 UTC · [078](../STATUS.md#pr-078) 的[首轮桌面验证](https://github.com/zemeng5208/winstrata/actions/runs/49566685914)，Linux Chrome 和 Windows WebView2 均未等到五个监测实例。测试直接调用 Core 保存意向，遗漏了桌面激活流程。未能开始界面开关验证。
- [修正与复测](../ERRORS.md#err-133) · 测试从空选择进入插件市场，逐个勾选 Pulse、Health、Budget、Filter 和 Script，检查实际启用状态后再开启实时。[两端](https://github.com/zemeng5208/winstrata/actions/runs/49567173522)各完成六轮 Net 开关，另外五个进程号保持不变。无产品授权变更。

<a id="err-134"></a>

## ERR-134

- 2026-12-15 14:54:59 UTC · [078](../STATUS.md#pr-078) [Linux Chrome](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627669599) 黑色亚克力、英语、1590 像素宽。插件市场实测一张卡片仅有 116 像素，内容占 121 像素。长名称缺少合适的断行位置。
- [处理](../ERRORS.md#err-134) · 沿用原方块网格，在 Strata 后提供换行机会，名称可按宽度折行。筛选器沿用共享标签页并允许换行。按两种语言、三种主题和 14 档宽度复测。
- [Linux](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287606)、[Windows](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287518) 各 84 组无越界。早期 Linux 主机缺少中文字形，复用 [075](#err-115) 的临时 Noto CJK 字体后重测，另核对 480 像素中文截图。

<a id="err-135"></a>

## ERR-135

- 2026-12-15 14:56:25 UTC · [078](../STATUS.md#pr-078) [Windows WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49568622707/job/152627670695) 占用引导文件后，脚本未找到重试提示。此前接口断言通过。共享 Alert 没有脚本查找的 `data-variant` 属性，因而不能判断界面是否正确。
- [修正](../ERRORS.md#err-135) · 通过组件实际角色、`data-slot` 和错误样式定位。保留正文、可见区域、进程、状态和重试断言。
- [重测](https://github.com/zemeng5208/winstrata/actions/runs/49569429012/job/152630594492)六组全部找到真实提示。人工复看时另发现 [ERR-136](#err-136)。

<a id="err-136"></a>

## ERR-136

- 2026-12-15 15:01:31 UTC · [078](../STATUS.md#pr-078) Windows Server 2022 WebView2 131。占用 `onboarding.json` 并在插件市场停用 Net，[截图](https://github.com/zemeng5208/winstrata/actions/runs/49569429012/job/152630594492)中 480 像素中文和 1340 像素英文提示均有图标遮住首字。只核对外边界和文本内容无法发现列内重叠。
- [修正](../ERRORS.md#err-136) · 复用外壳在工作区不可用时的纯文字 Alert 和 AlertDescription，移除装饰图标。逐行检查文字与提示框、图标边界并复看截图。
- [重测](https://github.com/zemeng5208/winstrata/actions/runs/49570465928/job/152634287518) · 中英文、三主题、14 种宽度逐行通过。复看窄窗和宽窗截图，首字清晰，解除占用后可直接重试，提示随成功消失。

<a id="err-142"></a>

## ERR-142

- 2026-12-16 06:42 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-142) · [WebView2 131](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216239899) / [Chrome 158](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216240422) · Windows Server 2022 / Ubuntu 24.04.
- 插件市场选择 Services，中文白色亚克力窗口宽 480 像素，向下滚到救援区。盾牌挡住标题首字，英文黑色 1340 像素也可见。原脚本只检查溢出。对照 [ERR-136](#err-136)，发现 `packages/ui/build.mjs` 拆分了 `has-[>svg]`，丢失上游 Alert 的图标列和间距。首用、关闭确认等共用该布局。
- 让方括号中的选择器保持完整，复用原布局。新增对发布 CSS 的断言，[重建](https://github.com/zemeng5208/winstrata/actions/runs/49737990432)后 10 项测试通过。复测标题文本、图标边界和截图，保持救援授权独立。

- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49738217997) · 两端各六组主题与语言，逐档核对救援标题在盾牌右侧、没有裁切。复看 480 和 1340 像素截图，原重叠消失。已修复。

<a id="err-143"></a>

## ERR-143

- 2026-12-16 06:42 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-143) · [WebView2 131](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216239899) / [Chrome 158](https://github.com/zemeng5208/winstrata/actions/runs/49736957726/job/153216240422) · Windows Server 2022 / Ubuntu 24.04.
- 同次复查中，窄窗的 Update 等方块出现缺字形方框，Tag 在两端大小与色彩不同。市场字符图标取决于系统字体覆盖。复用外壳已导入的 Lucide 矢量图标，保留文字和状态。选择插件后把焦点移到对应详情，避免窄窗下开关留在可视区外。复测全部 24 个方块、焦点、长名称和两端截图。

- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49738217997) · 24 个方块都有可见的矢量图标。点击后焦点进入对应详情，14 档宽度均未溢出。Windows 和 Linux 窄窗复看通过。已修复。

<a id="err-147"></a>

## ERR-147

- 2026-12-16 13:27:10 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [全局记录](../ERRORS.md#err-147) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49807052100/job/153453822058) · `20261213.394`.
- 提交 `27550362`，候选 `584e4f25`。执行 `cargo test --locked --workspace`。桌面 `official_gui` 23 项通过，窗口测试在第 1024 行失败。13:27:00.093 请求 WebView2 环境，00.929 请求控制器，10.106 仍未观察到挂载。未到首次认证读取状态和托盘断言。Windows 和汇总检查阻断合并。
- 首轮日志未见控制器回调、失败码或退出信息，原因未知。保留原 10 秒断言，用同一候选重跑失败任务，再用三台独立托管机逐台核对完整桌面集成与另外五轮实际窗口、缩放、托盘隐藏、恢复及退出。
- [三台托管机](https://github.com/zemeng5208/winstrata/actions/runs/49808139901)逐台核对两父提交与树。每台的 24 项桌面集成和另五轮窗口测试全过。从请求环境到挂载的日志间隔，三台首轮分别为 5.170、6.010、5.602 秒，随后 15 轮为 0.152–0.274 秒。首轮较慢的现象可重复，原失败尚未复现。不能据此判定宿主或系统组件的具体原因。
- 增加 Windows 调试构建的请求返回和回调进入记录，不记录路径、令牌、网址或用户数据。测试记录观测耗时，并在原期限失败时报告线程是否已结束。不延长等待、不重试挂载、不改发行版。
- [原候选复测](https://github.com/zemeng5208/winstrata/actions/runs/49807052100/job/153457216619) 409 项通过，请求环境至挂载 5.232 秒。原始失败永久保留，后续候选和主线重复核对。
- [第二次候选](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153461311875) `479896a4`（提交 `3e70881f`）在 13:37:54 UTC 复现。控制器请求已于 13:37:45.106 返回 0，窗口线程仍在，未观察到有效的回调进入。[独立复测](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153461835352)在另一台机器上前两轮也重现，第三轮另见 [ERR-148](#err-148)。两种镜像均有通过和失败。保留阻断。
- [三台完整工作区对照](https://github.com/zemeng5208/winstrata/actions/runs/49810106337)均通过，首次请求至挂载 5.421–6.988 秒。[磁盘对照](https://github.com/zemeng5208/winstrata/actions/runs/49810535059)的常规组均通过。关闭 Cargo 增量缓存的一组仍有一台在 10 秒未挂载。该机在环境请求至失败间的 C 盘平均读约 40 MB/s，构建目录所在 D 盘近乎空闲，整机 CPU 平均 10.15%。均为虚拟机计数，不能归为产品写入或物理磨损。保留原 Cargo 设置。
- 2026-12-17 · [五台 Windows 托管机](https://github.com/zemeng5208/winstrata/actions/runs/49936318779)均保留 10 秒限制。独立实验对 283,060,800 字节的 WebView2 动态库发出只读预取提示，耗时 1.80–4.21 秒。含提示的挂载时间 4.63–7.36 秒，常规组 4.98–6.25 秒。从运行库标记到启动记录，系统盘约读取 308–312 MB。没有证据表明预取有效。产品不引入预取，不改浏览器选项。
- [四台独立常规工作区](https://github.com/zemeng5208/winstrata/actions/runs/49937272002)均通过。主线 `41cdf998` 从环境请求到挂载分别为 7.589 和 6.304 秒，各 400 项。候选 `479896a4` 分别为 8.420 和 7.550 秒，各 409 项。到启动记录时，每台虚拟机系统盘约读取 311–312 MB。[原 Windows 任务复测](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153916493456)在 7.055 秒观察到挂载，后续另见 [ERR-149](core.md#err-149)。各台冷启动存在波动，未能证明未及时回调的具体原因。新候选、主线和 [Windows 客户端](../OPEN_ITEMS.md)继续核验两项原期限。

- 2026-12-18 02:53:23 UTC · [080](../STATUS.md#pr-080) [#88](https://github.com/zemeng5208/winstrata/pull/88) 首次候选 `582da4a6` 的[第二台 Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50212646038/job/154860677975)（`20261213.394.1`）复现。完整 `official_gui` 运行 24 项，第 1025 行未通过。02:53:13.454 请求环境，02:53:15.198 控制器请求返回 0，02:53:23.860 窗口线程仍在，未见回调进入。首轮看不到认证状态和托盘结果。另五次挂载为 5.797、0.303、0.302、0.303、0.303 秒。任务保留首轮失败。具体根因未知，保持两处原 10 秒断言并阻断合并，复测原任务，独立对照主线和候选。
- [同一任务复测](https://github.com/zemeng5208/winstrata/actions/runs/50212646038/job/154862432277)保持原候选、测试和截止时间。完整 24 项及另五轮均通过。首轮 4.736 秒，另两台原始首轮 9.873、6.247 秒。[正式 Windows 检查](https://github.com/zemeng5208/winstrata/actions/runs/50212545885/job/154860346372)在 6.248 秒观察到挂载。
- [四台独立完整工作区](https://github.com/zemeng5208/winstrata/actions/runs/50213263673)在 Windows Server 2022、WebView2 131.0.2903.86 上通过。主线 `7110095b` 两台各 410 项，首次挂载 7.561、6.097 秒。候选两台各 413 项，首次挂载 6.146、5.846 秒。两组各一台 Xeon 8573C 和 EPYC 7763，均为 4 逻辑核、17,174.36 MB。以环境请求至启动记录的相交采样区间估算，系统盘各读 315–317 MB、写 6–9 MB，含其他进程。无法据此推断产品写入、SSD 磨损或首次失败原因。未发现该变更导致的稳定退化。仍保留 U01 客户端复验，后续提交重新核对窗口和原期限。

- 2026-12-21 · [080 后续核验](../STATUS.md#post-080)的最终候选和合并主线各完成 18 次窗口挂载、认证、缩放、托盘和退出，均在原期限内通过。保留前次失败和 U01 客户端核验。

- 2026-12-21 06:52:39 UTC · [083 / #92](https://github.com/zemeng5208/winstrata/pull/92) 合并后的 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156592192224) 工作区测试。实际主线 `a10b3c06` 与候选 `23fe87af` 树和父提交一致。运行 `cargo test --locked --workspace`，桌面集成 23 项通过，窗口挂载在 `official_gui.rs:1025` 超时，汇总随之失败。保留 10 秒断言。
- 06:52:29.251 请求环境，29.879 请求控制器，29.974 返回 0。39.527 进入控制器回调并记录挂载，距请求环境约 10.275 秒，窗口线程仍在。日志写出与断言打印时点不能证明 10 秒内已挂载。该延迟出现在首次页面导航之前，根因未知。[候选的三台托管机](https://github.com/zemeng5208/winstrata/actions/runs/50744279171)各跑六轮，首轮为 5.290、5.696、4.735 秒。主线复跑原检查，并在 [三台独立主机](https://github.com/zemeng5208/winstrata/actions/runs/50747989441)核对真实窗口、认证、缩放、托盘与退出。复验完成前阻断后续合并。
- [同提交复跑](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156597581442)于 07:05:20 UTC 在原断言再次超时。07:05:09.893 请求环境，10.435 控制器返回 0，20.211 回调，20.224 记录挂载。[三台主线独立主机](https://github.com/zemeng5208/winstrata/actions/runs/50747989441)各六轮全部通过，首次 5.895、7.253、5.241 秒。保留原始失败，另用四台托管机分别在前序与合并版本运行相同工作区命令。
- [独立完整工作区](https://github.com/zemeng5208/winstrata/actions/runs/50749044711)保持 `cargo test --locked --workspace`。前序 `f95ee21c` 两台各 414 项，首次挂载 5.204、5.790 秒。主线 `a10b3c06` 两台各 416 项，首次 4.885、5.493 秒。相同提交和时限下的[正式检查](https://github.com/zemeng5208/winstrata/actions/runs/50746117603/job/156603614196)通过 416 项，首次 4.785 秒。未见 083 相对前序持续变慢，首次挂载波动原因未知。继续保留客户端验收和后续提交的原时限测试。
- 2026-12-24 12:08:56 UTC · [088](../STATUS.md#pr-088) 第二版 [Windows Server 2022 首轮](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159424713316)在 `official_gui.rs:1025` 复现。12:08:46.504 请求环境，47.934 请求控制器，50.903 返回 0。10 秒内未观察到控制器回调，线程仍在。尚未运行新增加的退出逻辑，原因未知。保留原期限，重跑该作业，并在四台新托管机核对。
- [原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345)在 `62c4c538` 上 12/12 通过，首次 5.442 秒，三台的最终作业合计 36/36。[四台托管机](https://github.com/zemeng5208/winstrata/actions/runs/51582242569)另跑 96 轮，首次分别为 5.844、5.506、5.287、7.006 秒。补充消息测试后的[最终验证](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) 36/36 通过，首次分别为 4.535、8.769、5.646 秒。未变更两个 10 秒期限。保留首次失败、未知原因和 [U01 客户端验收](../OPEN_ITEMS.md)。
- 2026-12-25 15:00:06 UTC · [090 主线](../STATUS.md#post-090)（`827a5b54`，[#100](https://github.com/zemeng5208/winstrata/pull/100)）在 [Windows Server 2022 机器 3](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160150617575) 首次冷启动复现（`official_gui.rs:1025`）。14:59:56.728 请求环境，57.249 请求控制器，57.343 返回 0；10 秒内未观察到回调且窗口线程仍在（`OFFICIAL_FAILED 1`，其余 23 项与同机第 2–6 轮在 1.613 秒及 201.8–402.8 毫秒通过）。原因未知。保持原 10 秒期限对同提交复跑（[job 160154183687](https://github.com/zemeng5208/winstrata/actions/runs/51803095724/job/160154183687)）6/6 通过，三机合计 18/18 退出释放（浏览器等待 253.5–355.3 毫秒，中位 283.9 毫秒）。保留首次失败记录，[U01 客户端验收](../OPEN_ITEMS.md)继续保持开放。
- 2026-12-26 UTC · [091 候选及合并主线](../STATUS.md#post-091)分别通过 89/89 项。首次启动 [160425999377](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160425999377) 未在 10 秒内收到控制器回调，后五轮通过，同提交 [160431619757](https://github.com/zemeng5208/winstrata/actions/runs/51889075601/job/160431619757) 复跑 6/6。候选及主线各 18 次均释放浏览器。保留首次失败，冷启动根因及客户端验收仍开放。

- 2026-12-27 14:29:34 UTC · [095 候选前置检查](https://github.com/zemeng5208/winstrata/actions/runs/52122688167/job/161170994869) `47f1057b` · Windows Server 2022。14:29:24.482 请求环境，约 9.058 秒后请求控制器，34.126 返回成功，34.407 仍未观察到挂接。真实窗口测试第 1029 行在原 10 秒内失败，未开始一小时计量。冷启动耗时原因未知。已原样重跑，不改变时限。
- [原候选重跑](https://github.com/zemeng5208/winstrata/actions/runs/52122688167/job/161172884946)及[合并主线](https://github.com/zemeng5208/winstrata/actions/runs/52194771276)均在原时限挂接，并完成一小时测量。保留 [OI-068](../OPEN_ITEMS.md#oi-068) 客户端验收。

<a id="err-148"></a>

## ERR-148

- 2026-12-16 13:38:33 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [全局记录](../ERRORS.md#err-148) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153461835352) · `20261207.389`.
- 候选 `479896a4` 实际窗口第三次启动。控制器 2.719 秒后挂载，`official_gui.rs` 第 1041 行等待认证后首个状态超过 10 秒。第四次启动读取首状态记录 8.847 秒，后两次 1.771、1.758 秒。该次没有覆盖后续托盘断言。原日志不能判断瓶颈在资源加载、页面执行或启动日志写入。根因未知。对照完整工作区、独立测试和托管机磁盘负载，保留两处 10 秒限制并重验。

- 2026-12-17 · [原候选复测](https://github.com/zemeng5208/winstrata/actions/runs/49809322023/job/153916613559)完整桌面组与另五轮通过。三台共 18 次真实窗口均完成认证取状态、缩放、隐藏、恢复与退出。首次从桌面桥启动到启动记录 7.098–8.696 秒，另 15 次为 1.309–2.105 秒。窗口测试没有重试或代发状态请求。保留原始失败，最终树继续复验。

- 2026-12-18 · ERR-142、143、147、148 的[主线界面复验](https://github.com/zemeng5208/winstrata/actions/runs/50208522133)通过。三台 Windows 各启动六次，首启挂载为 4.836、5.691、7.258 秒，原 10 秒限制内均可操作。客户端冷启动波动仍须按 U01 验收，未认定外部波动已消失。 [候选](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` 与[合并主线](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` 的树和父提交一致。两次均通过 Windows 410 项、Linux 381 项及汇总检查。详见[复验记录](../STATUS.md#post-079)。

<a id="err-154"></a>

## ERR-154

- 2026-12-18 02:40:50 UTC · [080](../STATUS.md#pr-080) · [错误索引](../ERRORS.md#err-154) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636907)。在英文界面选择单个程序并启动四个实例，1340 像素截图出现 “1 program files”。进程计数也使用固定复数。影响英文可读性，计数正确。
- `a8844f65` 按实际数量选择两个名称的单复数。增加两个平台从四个进程到一个、零个及重新启动的桌面测试，逐次检查行、文案与清除。

- 2026-12-18 · [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50211408258/job/154856593035)、[Linux](https://github.com/zemeng5208/winstrata/actions/runs/50211408258/job/154856593556) 均通过 4→1→0→1 的真实进程变化、单复数文案及撤权清屏。[080 最终候选与主线](../STATUS.md#post-080)均已通过。

<a id="err-157"></a>

## ERR-157

- 2026-12-21 01:11:23 UTC · [083](../STATUS.md#pr-083) · [全局记录](../ERRORS.md#err-157) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50705647993/job/156464428989) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50705647993/job/156464429265).
- 独立脚本 `205f597e` 在市场启用 Pulse、Health 和 Budget，进入实时监控再回总览，等待新序号失败。嵌套表达式经 JavaScript 字符串解析后，数字匹配变成了字母。两份日志都显示三个插件正在运行。
- 在 `2bf6a2db` 的诊断脚本中用 `[0-9]+`，保持断言、页面操作与超时。[两个目标](https://github.com/zemeng5208/winstrata/actions/runs/50705953611)均识别总览与遥测页序号，连续 24 次快速读取各只见一帧，同一帧的时间与读数逐项相等。后续布局失败见 [ERR-158](#err-158)。

<a id="err-158"></a>

## ERR-158

- 2026-12-21 01:13:56 UTC · [083](../STATUS.md#pr-083) · [全局记录](../ERRORS.md#err-158) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50705953611/job/156465373439) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50705953611/job/156465372987).
- 在英文黑色亚克力主题下走通总览、遥测、诊断和预算。展开侧栏，Ubuntu 780 px 视口的 546 px 表格超过 510 px 主区。Windows 761 px 视口的 482 px 表格在主区内边距后越界。共享表格默认不换行，来源列需横向滚动。
- 复用历史页的固定表格布局，在三张遥测表的标题、实测、来源和诊断字段使用现有换行工具类。保留所有列。复跑双语、三主题、侧栏、14 宽度、暂停与撤权。
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551477) 已通过。[Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742126736/job/156579551563) 于 06:22:04 UTC 通过表格检查后，在 561 px 发现页头按钮组固定不收缩，主区 467 px 内需要 487 px。“评估当前预算”超出边界。移除按钮组禁止收缩的限制，让原有弹性布局换行。[重建](https://github.com/zemeng5208/winstrata/actions/runs/50742656168) 通过 12 项测试，核对全部 8 个资源文件。
- [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878586) 和 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/50742858724/job/156581878968) 通过中英文、三套主题、两种侧栏状态、480 至 1590 px 共 14 个宽度的原越界断言，诊断、预算、暂停、恢复和停用均通过。抽查 480 和 1340 px 实际截图。修复复测通过。

<a id="err-159"></a>

## ERR-159

- 2026-12-21 06:25:48 UTC · [083](../STATUS.md#pr-083) · [全局记录](../ERRORS.md#err-159) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50742817960/job/156581747436) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50742817960/job/156581747825).
- 在独立验证提交 `688d470e` 单独运行两个界面任务，复制 `pulse-view.mjs` 时失败。筛选脚本名只匹配到 `view-seed.rs`。两端均未执行产品测试。
- 明确带上两份原始脚本，用 `ddcfcf9f` 复跑同一工作流和全部断言。[两项任务](https://github.com/zemeng5208/winstrata/actions/runs/50742858724)均完成真实界面、布局和退出检查。修复复测通过。

<a id="err-160"></a>

## ERR-160

- 2026-12-21 07:06:03 UTC · [083](../STATUS.md#pr-083) / [084](../STATUS.md#pr-084) · [全局记录](../ERRORS.md#err-160) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156597971648) · WebView2 131 · `a10b3c06`.
- 仪表盘仅手动刷新，启用 Pulse 后在性能页打开加密保存，核对提交，等待自动锁定。锁后读数及权限清理断言均通过。解锁并在服务页恢复后立即返回，未见新序号，失败时页面已再次显示解锁提示。同期总览及 Linux 双页通过。
- 影响为恢复后可能看不到实测。原始日志不足以区分首次读取为空、恢复失败或再次锁定。按原时限记录请求阶段和帧是否就绪，不记录凭据或路径，核对普通和快速返回。复测前阻断合并。
- [四台复现](https://github.com/zemeng5208/winstrata/actions/runs/50749270677)使用实际主线，控制器仅记录成功、锁定、进程状态、序号及行数。恢复后 109、123 和 180 ms 的三次首次查询均返回成功、空序号与零行，包括一次常规速度。新实例已运行，直到再次锁定前只有状态轮询。另一台 266 ms 后读到序号 1 和 8 行，通过。根因是采集线程首次实测晚于插件就绪。界面将成功空帧视为手动读取已完成，后续状态刷新不会读取 Pulse。
- 084 复用两个页面的查询和现有定时器。仅为空帧补读，最多四次，收到实测即结束。没有新采样、写回、保存权限或延长断言。
- [未修复主线复测](https://github.com/zemeng5208/winstrata/actions/runs/50747946279/job/156605659862)于 07:23:03 UTC 再次缺少恢复后的新帧。[084 预检](https://github.com/zemeng5208/winstrata/actions/runs/50750240647)中 Windows 和 Ubuntu 双页均通过原锁定场景。四台 Windows 主机按正常与快速路径分别返回两页。三台先见空帧，下一次取得序号 1 的 8 行实测，另一台首次即读取成功。随后观察 1.4 秒，无额外读取。保存保持关闭。待验证候选及合并后的主线。
- [084 候选](https://github.com/zemeng5208/winstrata/actions/runs/50752721968)和[主线](https://github.com/zemeng5208/winstrata/actions/runs/50989135083)各通过六条双页恢复路径，分别四次和两次先见空帧。全部至多两次即读到实测，随后 1.4 秒无多余读取。新实例、保存关闭及原锁定断言均通过。已修复并在主线复验。

<a id="err-161"></a>

## ERR-161

- 2026-12-21 07:22:54 UTC · [084](../STATUS.md#pr-084) · [全局记录](../ERRORS.md#err-161) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50750240647/job/156605279542) · `2b8f95f9`。
- 启动独立桌面，准备以常规速度返回性能页。创建测试历史成功，桌面未退出，隔离控制器每 500 ms 检查一次本机调试页，60 次均未发现符合条件的页面。未进入解锁流程，无法判断是调试服务、窗口启动还是导航问题。与 [ERR-147](#err-147) 分开记录，不能据此判定控制器挂载时间。
- 影响为当次无法核实常规返回。[同提交原样复跑](https://github.com/zemeng5208/winstrata/actions/runs/50750240647/job/156608213454)成功并走完恢复和停止轮询，另三条返回路径也通过。保留所有断言和时限。候选和主线继续验证页面与窗口，复现时仅保留分阶段状态和时间，不输出令牌、页面地址或个人信息。客户端冷启动仍待验。
- [候选](https://github.com/zemeng5208/winstrata/actions/runs/50752721968)和[主线](https://github.com/zemeng5208/winstrata/actions/runs/50989135083)各四台 Windows 恢复测试机均找到了页面，分别用时 7,090 至 9,487 和 6,215 至 11,825 ms。发现调试页包含导航和测试端轮询，与 [ERR-147](#err-147) 的挂载计时分开。原失败阶段未知。

<a id="err-162"></a>

## ERR-162

- 2026-12-22 06:40:21 UTC · [085](../STATUS.md#pr-085) · [全局记录](../ERRORS.md#err-162) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50992044928/job/157424671176) · `844cf19e`.
- 在独立临时工作区启用 Process 和 Dependency，选择包含运行中测试程序的目录，打开进程监测，调用 `shared-dependencies` 的程序列表，再将唯一返回路径交给 `trace`。列表成功，检查返回 HTTP 403，用户无法直接查看选定程序。同期 [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/50992044928/job/157424670864) 80 项通过。
- 列表复用了 Apps 的规范路径。宿主必须先验证选择位于原始根目录内，再核对展开后的根与文件。排查 Windows 短目录到长目录的往返，保留两次授权检查并断言选择可重新通过原始范围且指向同一文件。复测前阻断合并。
- 确认选择器给出了规范长路径，而用户授权的是短根目录。原路径通过范围校验，长名在原始范围内判定失败。现在保留已授权的原始路径，依赖检查仍核验原始和展开后的目标及文件身份。Apps 继续按规范路径去重。[Windows 76 项](https://github.com/zemeng5208/winstrata/actions/runs/50993768246/job/157430246220)和[Ubuntu 80 项](https://github.com/zemeng5208/winstrata/actions/runs/50993768246/job/157430245720)通过，含选择器、同一文件、原有依赖与活动、暂停和失效游标。待候选与主线。
- 2026-12-23 · 085 的[候选与合并主线](../STATUS.md#post-085)各 54 项通过。实际选择器返回原路径，两个同名程序均按路径识别，第三个被排除。

<a id="err-168"></a>

## ERR-168

- 2026-12-23 06:59:31 UTC · [086](../STATUS.md#pr-086) · [全局记录](../ERRORS.md#err-168) · `825aa580` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51271108276/job/158375886329) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51271108276/job/158375885976).
- 运行 `plugin_activation` 中的 `dependency_selection_is_scoped_and_pages_end_when_the_source_pauses`。给 `shared-dependencies` 的 `programs` 操作传入相同的两个实例 PID。两端均拒绝交付，但返回 HTTP 400 与 `permission_denied`，原有断言要求 403。
- 新登记步骤在宿主核验前就拒绝相同 PID，桥接将登记失败统一当作参数错误。按现有交付规则将权限、锁定和未运行的错误路由到拒绝响应。保留 403 断言，补查伪造读者号、未授权续页及重复清理。阻断 086 合并，等待复测。
- [Windows 118 项](https://github.com/zemeng5208/winstrata/actions/runs/51271703284/job/158377795726)、[Ubuntu 116 项](https://github.com/zemeng5208/winstrata/actions/runs/51271703284/job/158377796121)通过。`14a9f50d` 保留原始 403，拒绝伪造的续页和清除请求，正常翻页不受影响。待候选及主线。
- [086 候选和主线](../STATUS.md#post-086)各 55/55 全过。双端执行相应回归，主线 `25ab95a4` 与实测候选的文件树和双亲一致。

<a id="err-173"></a>

## ERR-173

- 2026-12-24 06:38:15 UTC · [087](../STATUS.md#pr-087) · [全局记录](../ERRORS.md#err-173) · `2be85a7a` · [Windows Server 2022 / WebView2](https://github.com/zemeng5208/winstrata/actions/runs/51527977135/job/159247199832).
- 用隔离的 `module-view.mjs` 在首次检查结果显示后马上发起四人检查。第 250 行 `undefined !== 200`，`group` 为 `null`。唯一返回 `null` 的分支是未找到可用的下一操作，此时还未提交这批请求。页面先显示检查结果，再完成宿主状态更新并恢复按钮。首次失败没有记录当时的按钮文字。[同版本 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51527977135/job/159247199225)通过。
- 验证脚本漏用常规按钮的就绪条件。记录首次按钮状态，沿用原有等待函数与期限，核对四人共享同一时刻、两个真实进程、不同目标独立取样与离页清理。产品与断言不变。待双端复测。
- 隔离脚本使用 [原版产品复测](https://github.com/zemeng5208/winstrata/actions/runs/51528471485)。Windows 日志捕获了禁用的 Checking…，WebView2 和 Ubuntu Chrome 均验证了先前的独立采样、四个请求共享一份新采样、离页后清空及全套原有界面断言。
- [087 候选与主线](../STATUS.md#post-087)的对应回归通过。保留各轮日志和客户端验收。

<a id="err-174"></a>

## ERR-174

- 2026-12-24 11:51:06 UTC · [087 主线](https://github.com/zemeng5208/winstrata/pull/97) `8b15ab5c` · [088](../STATUS.md#pr-088) · [全局登记](../ERRORS.md#err-174) · [E2E-11](../../roadmap/ACCEPTANCE.md#e2e-11)。
- GitHub 托管 Windows Server 2022。运行 `windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits`，挂载、调整窗口、收进托盘、恢复、选择退出，等待窗口线程结束并核对本次随机目录。
- [机器 2 第一次](https://github.com/zemeng5208/winstrata/actions/runs/51578761582/job/159415265957)和[机器 1 第三次](https://github.com/zemeng5208/winstrata/actions/runs/51578761582/job/159415265976)在 `official_gui.rs:1130` 失败。控制台记录 `WebView2 temporary profile retained (Uncategorized)`。两次失败后的进程清单仍有 WebView2 实例，原日志不能证明哪个句柄占用了该目录。其余成功轮次不能消除这两次失败。
- 正常退出可能残留临时浏览数据。复查 [ERR-085](#err-085) 和 [ERR-099](#err-099)。现有代码在 COM 释放后立即递归清理，未确认浏览器进程已退出。两次失败的具体系统错误码未知。保留原期限与目录身份校验，隔离记录错误码，核实浏览器退出顺序，复测延迟释放、目录替换和真实窗口，候选和主线通过前阻断后续合并。
- [隔离诊断](https://github.com/zemeng5208/winstrata/actions/runs/51580176409)保留原清理顺序，三台机器各六轮。18 次控制器关闭都返回成功，随后每次清理都遇到冲突。共 78 次系统码 32，1 次 145。最慢一轮约 2,372 毫秒才清理成功，含遍历时间。缺陷在于控制器关闭成功并不保证浏览器已释放目录，过早开始清理会与写缓存重叠。原两次的占用者和实际释放时刻仍未知。
- 依据[微软目录清理指引](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder#wait-for-browser-processes-to-exit-before-deleting-the-udf)，在有效的 WebView 上取得浏览器实例，用仅有同步权限的进程句柄等待退出。无权限时保留目录身份核验和限次重试。等待与重试共享原有 2,275 毫秒，超时保留仍在使用的文件。没有延长用例或修改退出断言。
- [首次修复](https://github.com/zemeng5208/winstrata/actions/runs/51580799534/job/159422072496)绑定浏览器句柄，在释放 STA 后单独等待。36 次中有 35 次成功。机器 1 第五轮在 12:03:52 UTC 返回 258，约 2,281 毫秒后仍未退出。用例原样失败。改为在外层消息循环结束后继续处理 STA 消息并等待同一句柄，沿用总预算。
- 第二版 36 轮中 35 轮完成挂载、托盘恢复、退出和清理。一次启动遇到 [ERR-147](#err-147)，未进入清理，保留失败。
- [原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/51581594955/job/159426808345)后 36/36 通过。[四台托管机](https://github.com/zemeng5208/winstrata/actions/runs/51582242569)各 24 轮，全 96 次真实控制器挂载、页面认证、缩放、托盘恢复、退出和目录清理通过。浏览器等待中位 282 毫秒、P95 385 毫秒、最长 437 毫秒。[最终验证](https://github.com/zemeng5208/winstrata/actions/runs/51582638318) `2533bc12` 仅追加测试标记，36/36 通过。验证持续占用时保留数据、仍分派消息、释放后清理、延迟 900 毫秒解锁和拒绝替换。候选和主线须保持原断言。异常结束、权限限制及持续占用仍可能留下本次目录，禁止扫描旧目录。
- 2026-12-25 UTC · [088 候选和主线](../STATUS.md#post-088) · 两个阶段共 36 次实际退出，原时限内确认浏览器释放与目录清理。保留异常退出和持续锁定的限制。

<a id="err-175"></a>

## ERR-175

- 2026-12-24 12:05:53 UTC · [087](../STATUS.md#pr-087) 主线 `8b15ab5c` · [088](../STATUS.md#pr-088) · [全局登记](../ERRORS.md#err-175)。GitHub Ubuntu 24.04，`pulse-lock-linux (telemetry)`。
- [原始日志](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159415000206)中以 `apt-get download fonts-noto-cjk` 准备中文界面。61.2 MB 包用时 13 分 37 秒，记录为 75.0 kB/s。14 分钟作业期限内只完成界面构建，尚未运行真实锁定场景。镜像下载慢的具体原因未知。此轮未提供遥测隐私证据。
- 保留原日志、中文字体、全部断言和期限，复跑同一提交的单个作业，并在后续隔离任务检查字体准备。首次取消仍计入报告。
- [同作业复跑](https://github.com/zemeng5208/winstrata/actions/runs/51578683386/job/159424757232)在原提交和期限内通过。相同包下载用时约 1 秒。仪表板手动刷新时的自动锁定和保存关闭的独立恢复均通过。

<a id="err-178"></a>

## ERR-178

- 2026-12-24 12:30:48 UTC · [088](../STATUS.md#pr-088) · [全局登记](../ERRORS.md#err-178) · [Windows 首个失败](https://github.com/zemeng5208/winstrata/actions/runs/51585126806/job/159436540517) · Windows Server 2022。
- 为 [ERR-176](core.md#err-176) 在 `8b15ab5c` 和 `987f0a71` 各跑两台，插入分段计时。[四台对照](https://github.com/zemeng5208/winstrata/actions/runs/51585126806)的初次四人图查询均成功。新增第二轮在独立脚本第 284 行返回空，未发出请求。
- 页面已有结果，按钮为“重新检查并对比”。诊断仍查找“检查依赖”。仅更正重复操作的选择器，核对每次进程序号前进、四份交付、逐人翻页、清理及重放拒绝。原始候选脚本未做此追加循环。保留原失败。
- [四台对照复测](https://github.com/zemeng5208/winstrata/actions/runs/51585805578)在原主线与候选各两台，每台验证首次及六次重复查询，合计 28 组，逐组核对四份登记、进程序号前进、逐人分页、清理及拒绝重放。脚本按实际结果状态选择按钮。

<a id="err-180"></a>

## ERR-180

- 2026-12-24 12:39:24 UTC · [全局登记](../ERRORS.md#err-180) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [原作业复跑](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159440900112) · Windows Server 2022 · `987f0a71`。
- [ERR-176](core.md#err-176) 原作业复跑在更早的列表阶段返回 5 份而非预期 4 份，独立脚本第 255、266 行。尚未到达第一次四人图查询。此前单人请求发出后仅延时 15 毫秒，不能证明宿主已固定该组。仍待采样时，同一操作可以合法合并五份请求。
- 保留四人及前后样本断言。先核实单人列表完成，再借另一项已授权的真实图查询让四人并发登记。另在最前面验证首次四人图查询，核对每人完整翻页、清理及拒绝重放。不得放宽期限或接受不确定人数。双端与合并候选待验。
- [修正脚本](https://github.com/zemeng5208/winstrata/actions/runs/51587410695)与[服务修复后](https://github.com/zemeng5208/winstrata/actions/runs/51587935871)分别在 Windows 三台和 Ubuntu 一台通过。每台分别验证首次四人查询，独立单人请求，再验证四人列表和四人图。八次均核对实测顺序、完整分页、释放和拒绝重放。只更改隔离脚本，不注入产品。
- 2026-12-25 UTC · [088 候选和主线](../STATUS.md#post-088) · 两端均通过首次四人图、独立列表、随后四人列表和四人图。核对分页、释放和拒绝重放。

<a id="err-181"></a>

## ERR-181

- 2026-12-25 13:21:04 UTC · [全局登记](../ERRORS.md#err-181) · 090 · `pr/090-shared-resource-view` · `e3cf6b59` · [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51791176870/job/160112660840)。
- 全工作区构建后运行桌面 `plugin_activation` 的 `resource_preview_is_read_only_and_bound_to_three_providers`。在 1382 行读取 PID 时遇到空值，尚未调用预览。Health 与 Budget 预览单元测试已通过。
- 测试用例只向 Core 保存选择，遗漏桌面 `opt-in` 对真实插件启用状态的更新。按原桌面流程从空选择开始，通过 `choose` 启用三项，启动后断言三项均在运行。保留所有权限、报告计数和进程身份断言。
- [Windows](https://github.com/zemeng5208/winstrata/actions/runs/51791176870/job/160112661171) 在 13:23:18 UTC 复现同一行。修正后 [cf7ccb56](https://github.com/zemeng5208/winstrata/actions/runs/51791774962) Windows 264、Ubuntu 249 项通过，包括三方实例绑定、无报告写入、缓存计数与预算决定隔离。测试环境为 Windows Server 2022 和 Ubuntu 24.04 托管机。待候选和主线复查。

<a id="err-182"></a>

## ERR-182

- 2026-12-25 13:35:35 UTC · [全局登记](../ERRORS.md#err-182) · 090 · `pr/090-shared-resource-view` · `9204dfbe` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51793100774/job/160118803133)。
- 工作区构建后运行桌面 `plugin_activation` 的 `pending_resource_previews_share_only_during_continuous_authorization`。第 1382 行拒绝在首条记录之后启用加密，并发测试尚未运行。
- `Fixture::select` 已生成基线。改用已有加密归档测试的初始化顺序，先选位置、插件和范围，启用加密后再建基线。加密时机保护、16 份上限、跨工作区、暂停恢复、撤权和锁定断言不变。
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51793100774/job/160118803694) 在 13:38:19 UTC 复现同一错误。[9114d0d2](https://github.com/zemeng5208/winstrata/actions/runs/51793510167) Windows 265、Ubuntu 250 项通过。核对登记上限、取消、共用结果、后到者、跨宿主、每个提供方的暂停恢复、范围变化、撤销选择、锁定及释放。待候选和主线复查。

<a id="err-184"></a>

## ERR-184

- 2026-12-25 15:23:39 UTC 至 2026-12-26 02:53:47 UTC · [全局登记](../ERRORS.md#err-184) · [091](../STATUS.md#pr-091) · `pr/091-shared-disk-view` · [#101](https://github.com/zemeng5208/winstrata/pull/101) · GitHub 托管 Ubuntu 24.04（Chrome 158）与 Windows Server 2022（WebView2 131）。
- 在 `b2ff5679`（[run 51806421743](https://github.com/zemeng5208/winstrata/actions/runs/51806421743)）、`be3acca5`（[run 51884283476](https://github.com/zemeng5208/winstrata/actions/runs/51884283476)）和 `d73a7ddb`（[run 51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380)）执行独立 Suite `i`（`/disks` 与 `/storage` 视图及 `disk`/`pulse` 隐私恢复）。
- 证据：(1) `module-view-linux (disks)` 在 480 px 溢出 4 px（`area=458`、`content=462`），根因是 `shell.css` `@media (max-width: 1060px)` 单列用了 `1fr` 而非 `minmax(0, 1fr)`；在 1024 px 溢出 5 px（`area=754`、`content=759`），根因是 `disks-page.tsx` 卷卡片标题缺少 `min-w-0 break-all` 导致 Ubuntu 长挂载路径 `/snap/snapd/28332` 撑宽卡片；(2) `module-view-* (storage)` 与 `module-privacy-* (disk)` 捕获 Recharts `console.warn`（`width/height should be greater than 0`），源于 `storage-page.tsx`、`disks-page.tsx` 与 `data-viz.tsx` 中 `<ResponsiveContainer height="100%">` 初始渲染；(3) 从 `/disks` 点击互链跳转 `/storage` 瞬间触发 4 个 `disk-query`，根因是 `shell.tsx` `<MotionEntrance key={pathname}>` 在 `<Outlet />` 切换前按目标路径重挂载了尚未卸载的 `DisksPage`；(4) `net_seed.rs` 8 秒自动锁配合固定 `wait(2350)` 在 Windows 强退恢复窗口过紧。
- 修复：将 `shell.css` `@media` 单列改为 `minmax(0, 1fr)`；为 `storage-page.tsx`、`disks-page.tsx`、`data-viz.tsx` 的 `ResponsiveContainer` 指定像素高度与 `minWidth={1}`；在 `shell.tsx` 改用 `resolvedPathname` 键控 `<MotionEntrance>`、在 `disks-page.tsx` 为 `loadAll` 补充卸载 `AbortController` 并给卷卡片标题加 `min-w-0 break-all`；隔离脚本 `net_seed.rs` 调整为 12 秒并在 `module-privacy.mjs` 用 DOM 引导等待强退生效，未放宽任何布局、零命令、零写盘或零控制台告警断言。
- 复测：`d73a7ddb` 通过 `WinStrata CI`（[run 51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)）及 [run 51886580380](https://github.com/zemeng5208/winstrata/actions/runs/51886580380) 中 7/8 个桌面/隐私作业；`disks-page.tsx` 长挂载名断行修复待托管重建 `dist` 后进入全量 89 项候选复验。
- 2026-12-26 UTC · [091 候选及合并主线](../STATUS.md#post-091)分别通过 89/89 项。重建后的双端界面均通过磁盘与存储各页、窄屏布局、三主题、双语、锁定和单独退出。

<a id="err-187"></a>

## ERR-187

- [全局登记](../ERRORS.md#err-187) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:09:53 UTC · `511896f2` · [GitHub Windows 和 Linux](https://github.com/zemeng5208/winstrata/actions/runs/51894693683)。
- 四项页面和六项隐私作业从活动页进入，均停在路由断言。安全状况标题已经出现，entry.tsx 使用 `createMemoryHistory`，浏览器 `location.pathname` 仍是 `/`。
- 保留点击、期限和功能断言，按两种语言检查目标页实际显示的标题。待复测。
- 开发提交 `85c44571` [51895147044](https://github.com/zemeng5208/winstrata/actions/runs/51895147044) 的 4 项真实界面与 6 项隐私恢复全部通过。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。内存路由按真实目标页标题复验通过。

<a id="err-190"></a>

## ERR-190

- [全局登记](../ERRORS.md#err-190) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:26:20 UTC · `a6dfec0e` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107376)。
- 关仪表盘刷新，解锁并选中 Services、Startup 和 Security，启动实时监测后在安全页核对服务与启动项。显示读取失败，没有采样序号，三个提供方均报告运行。作业在空闲锁断言前停止。与 [ERR-189](core.md#err-189) 的关系未知。跟踪原操作并在真实界面复测自动锁、单独退出和重连。
- 2026-12-26 · [第二次候选复验](../STATUS.md#review-092) · 自动锁定、三个提供方分别退出和解锁恢复均通过。原失败机的单次根因仍未知。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。Windows 安全页首次读取失败，两个阶段复测均通过，原单次根因未知。

<a id="err-195"></a>

## ERR-195

- [全局登记](../ERRORS.md#err-195) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 07:31:19 UTC · `34e3710b` / `efc3b0aa` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51915204930/job/160509378759) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51915204930/job/160509378995).
- 在加密工作区仅选择回环网卡，关闭仪表盘自动刷新。打开实时网络页，确认连接计数后让宿主暂停。两端状态都报告 Net 停止、无进程，页面却没有停用读取操作。首个断言失败时尚未核对暂停后的计数。
- 网络页未参加宿主权限状态轮询，本地缓存和选中节点独立于插件实例。复用活动页的只读状态检查，并将整个网络视图绑定用户、工作区、范围、保险库、运行状态和 Net 实例。每次失效卸载旧数据，不轮询采集命令。按原条件复验暂停、恢复、锁定和停止。
- 2026-12-26 07:39:10 UTC · [51916446640](https://github.com/zemeng5208/winstrata/actions/runs/51916446640) 双端 2/2 通过（`module-privacy-linux (net)` `160513348735` 与 `module-privacy-windows (net)` `160513348802`）。两端核验重建后的 8 份 `packages/ui/dist/*` SHA-256 逐字节一致（`shell.js` `8df286ab6de03994...`、`stamp.json` `22afbe965cb69fa3...`），并在关闭仪表盘自动刷新下确认自动锁清空实时网络快照且零额外采样，以及暂停、恢复、停止立即清除活动态。待 PR #102 新候选与主线全量复验。
- 2026-12-26 UTC · [候选和主线](../STATUS.md#post-092)复验均通过 102/102，包括两端网络页面的暂停、恢复、停止和自动锁定。

<a id="err-196"></a>

## ERR-196

- Error ID: ERR-196 · [全局登记](../ERRORS.md#err-196) · 计划 093（`pr/093-gui-write-storm-and-all-plugins`，基线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`）。
- 发现时间：2026-12-26（`session_092` Windows 11 本机实测分析）。
- 环境：本机 Windows 11 家庭版 Build 26200，i7-13650HX（20 逻辑核），15.6 GB 内存，WD PC SN560 1 TB，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472`（run `51931341454`），`156.27 s` / 150 个 1 Hz 采样。
- 复现方法：在 Windows 11 启动正式 Release 桌面 GUI 并保持 WebView2 轮询，约 156 秒内采集进程逻辑读写、物理磁盘写入与临时配置目录缓存变更。
- 证据：`msedgewebview2.exe`（6 个实例）产生 `650.449 MB` 逻辑写入（`151,263` 次操作，占总计 `654.887 MB` 的 `99.3%`）、`101.172 s` CPU（`73.9%`）、峰值 `630.95 MB` 组 RSS / `750.47 MB` Private，同期 C 盘系统写入 `481.22 MB`（整机 `502.746 MB`）。写入最频繁文件：`EBWebView\Default\Cache\Cache_Data\data_3`（`4.2 MB`，28/28 次扫描累计 `117.7 MB`）、`DawnGraphiteCache\cache.db-wal`（累计 `20.6 MB`，9 次更新）、`data_1`/`data_0`（28/28 次扫描）以及 `BrowserMetrics-spare.pma`（`1.31 MB`）。
- 根因：`apps/desktop/src/bridge.rs:2444-2472`（`write_page`/`write_header`）未输出 `Cache-Control: no-store` / `Pragma: no-cache`；`apps/desktop/src/host.rs:780` 向 `CreateCoreWebView2EnvironmentWithOptions` 传入 `options = null_mut()`，导致临时配置目录下仍开启磁盘 HTTP/媒体/GPU 着色器缓存与后台组件更新。
- 影响：约 2.6 分钟内产生约 481 MB C 盘物理写入放大、高 CPU 占用及过高 WebView2 内存开销。
- 修复计划：PR 093 在 `apps/desktop/src/bridge.rs` 补充 `Cache-Control: no-store, no-cache, max-age=0` + `Pragma: no-cache`，并在 `apps/desktop/src/host.rs` 实现仅 Windows COM `ICoreWebView2EnvironmentOptions` 传入 `--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache --disable-background-networking --disable-component-update`。
- 复测结果：[2026-12-26 14:49 UTC](https://github.com/zemeng5208/winstrata/actions/runs/51962987063)修改时间检查失败，使用 InPrivate 避免轮询更新磁盘缓存块。[093 开发验证](../STATUS.md#pr-093)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。
- 当前状态：客户端实测见 [OI-068](../OPEN_ITEMS.md#oi-068)。

<a id="err-199"></a>

## ERR-199

- Error ID: ERR-199 · [全局登记](../ERRORS.md#err-199) · 计划 093（`pr/093-gui-write-storm-and-all-plugins`，基线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`）。
- 发现时间：2026-12-26（`session_092` Windows 11 本机核查）。
- 环境：本机 Windows 11 家庭版 Build 26200，i7-13650HX（20 逻辑核），15.6 GB 内存，WD PC SN560 1 TB，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472`（run `51931341454`）。
- 复现方法：打开官方 GUI 插件页，尝试选择启用并热重载全部已完成的非救援官方插件。
- 证据：`apps/desktop/src/bridge.rs`（`MONITORS`）与 `core/src/plugins/mod.rs`（`monitor_candidate`）仅接入了 25 个官方插件中的 13 个，永久屏蔽了 11 个已完成的非救援插件（`trace`、`registry`、`env`、`tag`、`storage`、`trust`、`update`、`snapshot`、`rules`、`timeline`、`mcp`）；已接入的 13 个中有 6 个需额外范围配置，实际仅 7 个运行（`pulse`、`net`、`disk`、`script`、`health`、`budget`、`filter`）。同时缺少面向运行中插件的安全 GUI 热重载动作。
- 根因：后续官方插件合入后，`apps/desktop/src/bridge.rs`（`MONITORS`）与 `core/src/plugins/mod.rs`（`monitor_candidate` / `set_monitor_enabled`）中的静态列表未同步扩展，也未向 GUI 暴露 `reload-plugin` 命令或 `PluginHost::reload`。
- 影响：首次使用用户无法从官方 GUI 启用 11 个已完成官方插件（违反 [AG-64](../../AGENTS.md#ui-completion)），也无法在 GUI 内热重载运行中的插件。
- 修复计划：PR 093 将 `MONITORS`/`monitor_candidate`/`set_monitor_enabled` 扩展至全部 24 个非救援官方插件（含 3 个进程内采集器），新增受控 `"reload-plugin"` 命令 + `PluginHost::reload` + GUI 重载按钮，严格排除 `strata.rescue` 并保留既有全部 403 原始权限/启用拦截。
- 复测结果：[093 开发验证](../STATUS.md#pr-093)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。
- 当前状态：客户端实测见 [OI-068](../OPEN_ITEMS.md#oi-068)。

<a id="err-200"></a>

## ERR-200

- Error ID: ERR-200 · [全局登记](../ERRORS.md#err-200) · 计划 093（`pr/093-gui-write-storm-and-all-plugins`，基线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`）。
- 发现时间：2026-12-26（`session_092` Windows 11 本机审计）。
- 环境：本机 Windows 11 家庭版 Build 26200，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472`（run `51931341454`）及仓库基准/GUI 测试套件。
- 复现方法：对照 [UPGRADE.md §1](../../roadmap/UPGRADE.md)（计划 067）基准覆盖范围与 `official_gui.rs` 断言，检查 `session_092` 真实 WebView2 写入与插件可选行为。
- 证据：计划 067 的基准（`all_live.rs`）以无头方式运行且无 WebView2，导致 `650.449 MB` WebView2 写风暴（[ERR-196](#err-196)）在计划 068–092 期间未被发现。`official_gui.rs` 缺少对 `Cache-Control: no-store`、WebView2 缓存写入上限、禁止生成 `history.jsonl`（[ERR-197](core.md#err-197)）、桌面读取上限（[ERR-198](core.md#err-198)）及全 24 插件 GUI 启用与热重载（[ERR-199](#err-199)）的断言。
- 根因：仅依赖无头基准，且 GUI 自动化测试缺少 HTTP 缓存头、真实磁盘读写上限与全部非救援官方插件可达性的断言。
- 影响：严重的真实用户磁盘写入、CPU/内存开销与官方插件不可达问题绕过了自动化 CI 和基准门禁，直到人工 Windows 11 实测分析才暴露。
- 修复计划：PR 093 在 `official_gui.rs` 新增自动化断言并更新 [ACCEPTANCE.md](../../roadmap/ACCEPTANCE.md)，要求后续发布与基准候选执行完整 GUI（真实 WebView2 + 轮询）、C/D 盘读写上限及全 24 可选插件核验。后续将另开独立 AG-60 规范 PR 把强制要求写入 `AG-18`/`AG-37`（不在 PR 093 内修改 `docs/standards/TESTING.md`）。
- 复测结果：[093 开发验证](../STATUS.md#pr-093)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。
- 当前状态：客户端实测见 [OI-068](../OPEN_ITEMS.md#oi-068)。

<a id="err-202"></a>

## ERR-202

- [全局登记](../ERRORS.md#err-202) · 093 · 2026-12-26 13:52:23 UTC · [51956906373](https://github.com/zemeng5208/winstrata/actions/runs/51956906373) · GitHub Actions
- Linux 桌面暂停测试仍统计旧 history.jsonl 行数。重开 Hybrid 核对暂停、恢复和停止后的实测点，并验证两份旧文件未生成。
- [开发复测](https://github.com/zemeng5208/winstrata/actions/runs/51960403533)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-203"></a>

## ERR-203

- [全局登记](../ERRORS.md#err-203) · 093 · 2026-12-26 13:53:30 UTC · [51956906373](https://github.com/zemeng5208/winstrata/actions/runs/51956906373) · GitHub Actions
- Windows 创建环境时报 0x80070057。COM 返回有效的目标浏览器版本和语言字符串。缓存和窗口时序另行复核。
- [开发复测](https://github.com/zemeng5208/winstrata/actions/runs/51960403533)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-204"></a>

## ERR-204

- [全局登记](../ERRORS.md#err-204) · 093 · 2026-12-26 14:03:47 UTC · [51957977139](https://github.com/zemeng5208/winstrata/actions/runs/51957977139) · GitHub Actions
- Windows 并发测试未观察到窗口附加，首台机器具体实例未知。51959357991 在读到就绪标记后发现新增配置目录为零。现要求在原 10 秒内观察到专属目录、当前窗口句柄和附加状态。保留 512 KiB 限制并另验文件变化。
- [窗口复测](https://github.com/zemeng5208/winstrata/actions/runs/51965928457)显示缓存 0 B。[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-205"></a>

## ERR-205

- [全局登记](../ERRORS.md#err-205) · 093 · 2026-12-26 15:13:12 UTC · [51966295868](https://github.com/zemeng5208/winstrata/actions/runs/51966295868) · GitHub Actions
- 界面测试先在批量卡片中查找救援，51966597145 仍遗漏共享开关的影子 DOM。兼容两种共享开关，要求独立开关关闭、无救援卡片、重载返回 403 且授权不变。
- [开发复测](https://github.com/zemeng5208/winstrata/actions/runs/51966914528)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-206"></a>

## ERR-206

- [全局登记](../ERRORS.md#err-206) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · 2026-12-26 15:33:15 UTC · [51968578892](https://github.com/zemeng5208/winstrata/actions/runs/51968578892) · GitHub Actions
- Ubuntu 首次启用测试收到 sysfs.hwmon 上一帧的 49,850 毫摄氏度读数。旧断言只允许 measured 带数字，漏掉 075 [实时协议](../../architecture/PULSE.md)明确允许的两个缓存温度项。校验标识、来源、单位、整数值与更早的测量时间。其余行仍仅实测值可带数字，且不得带缓存时间。历史、导出及 10 秒时限不变。此项失败也阻断工作区汇总。
- 候选 `175a0a97` 未通过，[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-207"></a>

## ERR-207

- [全局登记](../ERRORS.md#err-207) · [#103](https://github.com/zemeng5208/winstrata/pull/103) · 2026-12-26 15:35:43 UTC · [51968834571](https://github.com/zemeng5208/winstrata/actions/runs/51968834571) · GitHub Actions
- Windows 和 Linux 已选目录但未设置进程范围时，从进程、软件或依赖进入插件详情。通用设置文案取代具体操作，正常导航在启用前中断（[其他场景](https://github.com/zemeng5208/winstrata/actions/runs/51968940046)）。进程范围缺失时链接复用双语进程监视开关文案，其他范围复用监测范围文案。保留缺失项列表、原路由、授权与原界面测试。
- 候选 `175a0a97` 未通过，[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-209"></a>

## ERR-209

- [全局登记](../ERRORS.md#err-209) · 094 · 2026-12-27 03:19:38 UTC · [52049663334](https://github.com/zemeng5208/winstrata/actions/runs/52049663334)
- GitHub Windows Server 2022 独立校准时，向同一 4,096 B 文件覆盖写入 18 次、69,755 B，按请求统计却有 19 次、73,851 B。仅看[请求标志](https://github.com/zemeng5208/winstrata/actions/runs/52049864494)不能区分重试。[完成状态](https://github.com/zemeng5208/winstrata/actions/runs/52050315770)显示一次 4,096 B 请求返回 [STATUS_FLT_DISALLOW_FAST_IO](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-erref/596a1078-e883-4972-9bbc-49e60bebca55)，实际完成 0 B。按请求相加会高估文件流量。
- 关联请求与完成事件，失败尝试单列，检查事件丢失。[校准复测](https://github.com/zemeng5208/winstrata/actions/runs/52050504639)两个会话均与 18 次、69,755 B 一致，无丢失和未匹配事件。此结果仅验证计量工具，应用文件归因另验。

<a id="err-210"></a>

## ERR-210

- [全局登记](../ERRORS.md#err-210) · 094 · 2026-12-27 03:28:30 UTC · [52050699260](https://github.com/zemeng5208/winstrata/actions/runs/52050699260)
- 独立验证分支 9cafe597 的替换字符串把 PowerShell 正则末尾的美元符号和引号解释为 JavaScript 替换指令，重复了后续步骤。GitHub 分配运行机前即拒绝该文件，没有应用测量数据。
- 用回调插入完整步骤。[52051063478](https://github.com/zemeng5208/winstrata/actions/runs/52051063478) 已在 Windows Server 2022 启动、检出并通过原文件校准。项目工作流未改。

<a id="err-211"></a>

## ERR-211

- [全局登记](../ERRORS.md#err-211) · 094 · 2026-12-27 03:37:26 UTC · [52051063478](https://github.com/zemeng5208/winstrata/actions/runs/52051063478)
- GitHub Windows Server 2022 上的 45 秒窗口测量用两个 Kernel-File 会话分别设置程序名筛选，但两路各报告相同的 5,650 次请求，按时间段、PID、类别汇总的 73 行逐项相同。[第二轮](https://github.com/zemeng5208/winstrata/actions/runs/52051201372)也逐项重复。这些筛选在本环境中未能分开事件，相加会把同一写入算两次。两路各自的覆盖写校准都能通过。
- 改用单会话，对完成写按测试目录分类。[校准](https://github.com/zemeng5208/winstrata/actions/runs/52052132165)及两次 25 插件实窗复验均通过（[52052203153](https://github.com/zemeng5208/winstrata/actions/runs/52052203153) / [52052208480](https://github.com/zemeng5208/winstrata/actions/runs/52052208480)）。各 120 秒观察均为单一事件流，校准为 18 次、69,755 B，无丢失、解析失败或未配对的请求。路径未知的写入仍单列。无产品改动。

<a id="err-212"></a>

## ERR-212

- [全局登记](../ERRORS.md#err-212) · 094 · 2026-12-27 03:44:08 UTC · [52051955411](https://github.com/zemeng5208/winstrata/actions/runs/52051955411/job/160944860300)
- GitHub Windows Server 2022 上用 #104 候选 `4f2f4a9b` 跑工作区检查。`dependency_details_require_three_current_instances_and_one_sample` 选择三个运行中实例，活动请求预期 200，实际返回 HTTP 400 和 `unavailable`。激活用例通过 24/25，汇总检查失败。产品代码与 093 主线相同。仅凭 HTTP 错误不能区分采样失败、读者两秒等待或活动视图三秒预算耗尽。根因暂未确认。
- [Windows 同提交复验](https://github.com/zemeng5208/winstrata/actions/runs/52051955411/job/160946912462)通过。[主线与候选](https://github.com/zemeng5208/winstrata/actions/runs/52052657954)各通过三轮完整激活组（每轮 25 项）和五轮单例。[独立计时分支](https://github.com/zemeng5208/winstrata/actions/runs/52053515266)仅加诊断输出，四轮整组通过，八次配对响应耗时 249～548 毫秒。#104 未改变产品逻辑、断言或时限。原故障未再现，具体根因仍未知。后续全量回归继续核对读者等待与活动预算。

<a id="err-213"></a>

## ERR-213

- [全局登记](../ERRORS.md#err-213) · 094 · 2026-12-27 03:50:43 UTC · [52052110463](https://github.com/zemeng5208/winstrata/actions/runs/52052110463/job/160945358611)
- #104 的 Windows Server 2022 托管任务 shared-release 在检出时报告 `Could not resolve host: github.com`，退出码 128。运行机无法解析仓库地址，具体上游 DNS 原因未知。测试程序未启动。
- [原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52052110463/job/161052419128)核对 `4f2f4a9b` 双亲与目录树，25 插件并行通过五个各 60 秒的阶段，验证 1,586 个真实内存点并重新打开设置。程序和时限均未改变。

<a id="err-214"></a>

## ERR-214

- [全局登记](../ERRORS.md#err-214) · 095 · 2026-12-27 03:56 UTC · [52053594020](https://github.com/zemeng5208/winstrata/actions/runs/52053594020)
- 093 和 094 停止监控，在总览没有卷读数时，`bento-widgets.tsx` 的抓包与日志条固定显示 12% 和 18%。`shell.tsx` 的中文实时标签在缺少丢包计数时显示零丢包，可能误导使用者。首次发现的具体分钟未知，上述时间取首次修正提交。
- 按实际用量和当前警戒值计算，分母不可用时不填充，移除无依据的零丢包文案。[Windows 与 Linux](https://github.com/zemeng5208/winstrata/actions/runs/52089907075) 共通过 72 组布局、真实导航及停止后与后端读数对照。客户端验收仍由 OI-068 跟踪。

<a id="err-215"></a>

## ERR-215

- [全局登记](../ERRORS.md#err-215) · 094 / #104 · 2026-12-27 09:23:03 UTC · [52087500828](https://github.com/zemeng5208/winstrata/actions/runs/52087500828)
- 候选 `8d9120ad` 的独立 Ubuntu 检查在中英文中都查找 SSD 字面量。英文用设备磨损和所需的设备证据完整表述，未用该缩写。检查在策略测试前中止。
- 按两种语言各自获批的完整句子核对。[原候选复测](https://github.com/zemeng5208/winstrata/actions/runs/52087660190)通过双语、142 个新增链接、18 条错误记录、95 个计划编号和九项策略测试。仓库内容与阈值不变。

<a id="err-216"></a>

## ERR-216

- [全局登记](../ERRORS.md#err-216) · U07-A · 2026-12-27 09:40:52 UTC · [52089244870](https://github.com/zemeng5208/winstrata/actions/runs/52089244870)
- Windows 试验在释放期间重开，新浏览器启动时旧进程尚未退出。旧目录清理超时，回收逻辑把失败计作成功，计量前的六秒清理断言失败。进程退出慢的具体原因仍未知。095 未引入该生命周期。
- [试验修正](https://github.com/zemeng5208/winstrata/actions/runs/52089859026)在回收后再挂接，单列失败，退出时最多复查一份持有所有权的目录。原时限下快速重开七次通过。继续核对两组负载和 U07-A 候选及主线，保持开放。

<a id="err-217"></a>

## ERR-217

- [全局登记](../ERRORS.md#err-217) · 095 · 2026-12-27 09:42:56 UTC · [52089623058](https://github.com/zemeng5208/winstrata/actions/runs/52089623058)
- GitHub Windows 与 Ubuntu 已显示存储页标题，试验却要求浏览器路径等于 `/storage`。官方界面使用内存路由，地址栏仍为 `/`，导致主题和宽度检查中止。
- 沿用原点击步骤，核对本地化标题和目标页内容。[两端复验](https://github.com/zemeng5208/winstrata/actions/runs/52089907075)均打开存储和性能页、核对两条回退读数，完成双语、三主题和全部宽度。产品与时限未改变。

<a id="err-218"></a>

## ERR-218

- [全局登记](../ERRORS.md#err-218) · 095 · 2026-12-27 10:31:55 UTC · [52087868109](https://github.com/zemeng5208/winstrata/actions/runs/52087868109)
- GitHub Windows Server 2022，25 插件、正式 WebView2 主动轮询，版本 `a950855dc8`。第 3370–3385 秒逻辑读取 19,657,338 字节，原上限 5,242,880 字节。其余项含退出清理均通过。本轮长测不能计入通过，重复读取来源待定位。
- 开放。按文件类别和时段查明来源，保留实测数据并消除重复读取，用同一门槛复测一小时、实际候选与合并后主线。
- [读取归因](https://github.com/zemeng5208/winstrata/actions/runs/52121092254)复现事务日志增长后全量回放，读 22,495,456 B。保持原校验，只核实新增提交，必要时全量恢复。[候选](https://github.com/zemeng5208/winstrata/actions/runs/52122688167)和[主线](https://github.com/zemeng5208/winstrata/actions/runs/52194771276)分别通过 25 插件一小时复验。任意 15 秒最大读量为 261,175 与 260,467 B，原限值 5,242,880 B。

<a id="err-221"></a>

## ERR-221

- [全局登记](../ERRORS.md#err-221) · PR #105 · 095 · 2026-12-27 14:42:41 UTC · [52122731454](https://github.com/zemeng5208/winstrata/actions/runs/52122731454)
- GitHub Windows Server 2022，候选 47f1057b，作业 161171135800。启用服务、启动项及安全，实时监视并打开自动锁定，在安全页请求服务与启动项。三个提供者仍在运行，界面提示未取得新读数，没有替换为旧采样。首次失败原因未知。
- 保留原配对读取期限。[计时诊断](https://github.com/zemeng5208/winstrata/actions/runs/52125014497)三台均通过。启动项首次扫描 1.944–2.301 秒，配对读取启动项部分 39–225 毫秒。在实际候选与主线复测，含锁定后自动清空。
- 095 原候选未改动重跑通过。[主线 c03f73e3](https://github.com/zemeng5208/winstrata/actions/runs/52194811744) 在 2026-12-28 00:37:08 UTC 的作业 161402671117 复现。`module-view.mjs:396` 在非法参数矩阵后首次有效请求 `shared-persistence` 返回 `unavailable`，应答 400，预期 200。096 跟进。整页 3 秒内单个采样线程最多等待 2 秒，补测首次任务枚举和两个实际入口。
- 同一主线作业原样重跑通过（161410841228）。[三台计时](https://github.com/zemeng5208/winstrata/actions/runs/52197363039)均通过，首次启动项扫描 2.051～2.625 秒。[提供者分段](https://github.com/zemeng5208/winstrata/actions/runs/52198043619)在 2026-12-28 00:55:31 UTC 作业 161413103283 复现首次有效打开失败。**服务提供者**读取 2,010,489 微秒超时，未进入启动项读取。另两台服务初扫耗时 1.388 和 1.765 秒。早期失败没有同等分段证据，未假定原因相同。
- [按阶段计时](https://github.com/zemeng5208/winstrata/actions/runs/52198632786)于 2026-12-28 00:59:44 UTC 作业 161415002079 另一次复现启动项等待 2.013 秒，服务已成功。三台机器首次服务采集主要耗在驱动枚举（1.34～2.08 秒），两类配置查询各用几十毫秒。保留每个提供者限制、整组 3 秒及完整首次实测。
- [提前启动和六个临时读取线程](https://github.com/zemeng5208/winstrata/actions/runs/52199192578)四台均通过。[只提前启动](https://github.com/zemeng5208/winstrata/actions/runs/52199775355)也在四台通过。保留原四线程，让已授权的两个来源先于使用者开始读取。后一组服务等待 832～1,423 毫秒，启动项等待 591～730 毫秒。保留原 2 秒与 3 秒限制，未复用旧采样。不同机器波动继续在完整回归中验证。

<a id="err-222"></a>

## ERR-222

- [全局登记](../ERRORS.md#err-222) · 095 · 2026-12-27 15:05 UTC · [52126751218](https://github.com/zemeng5208/winstrata/actions/runs/52126751218)
- GitHub Windows 探针 A 在预检时失败。对同一 4,096 B 区间直写 18 次共 69,755 B，开启写穿透后另有 18 次分页写共 73,728 B。混计导致原 18 次断言失败。仅靠打开实例关联磁盘完成事件时，已知文件命中 0 B，不能用来推算归属。
- 待复测。保留原对照，独立增加 16,384 B 写穿透文件并关联文件键。单列对照精确字节、丢失、关闭及未知项，验证后再解释。产品与验收阈值不变。
- [一小时复测](https://github.com/zemeng5208/winstrata/actions/runs/52195072568)通过 69,755 B 直接文件写与 16,384 B 磁盘对照，ETW 无丢事件。虚拟磁盘完成写 405.282304 MB，含 1.288192 MB 未映射。见[分项计量](../STATUS.md#pr-096)。

<a id="err-225"></a>

## ERR-225

- [全局登记](../ERRORS.md#err-225) · 095 · 2026-12-27 15:24 UTC · [52127682372](https://github.com/zemeng5208/winstrata/actions/runs/52127682372)
- GitHub Windows 2022 磁盘探针 B，601 次目录观测中，工作区有一次条目无法计量。探针没有保留错误类型。虽然起止体积能对平，逐秒推断的删除量仍不完整。
- 本次的逐秒目录数据不作为完整证据。单列通过两项对照且无丢事件的 ETW。目录变化用独立的零错误运行 52125629106，后续试验同时复核两套计数。
- [联合复测](https://github.com/zemeng5208/winstrata/actions/runs/52196304994)两项文件对照通过，661 次采样无目录错误。轮询间隙可能有短命文件，删除量仍只作下界。

<a id="err-226"></a>

## ERR-226

- [全局登记](../ERRORS.md#err-226) · 096 · 2026-12-27 15:26 UTC · [52129660727](https://github.com/zemeng5208/winstrata/actions/runs/52129660727)
- GitHub Windows WebView2 与 Ubuntu Chrome，英文黑色亚克力主题。启动所选监视器，从侧栏进入网络。834 像素宽时可用内容区为 564 像素，实际分别达到 655 和 708 像素，“发现状态”超出右边界。原操作组允许换行却禁止收缩。
- 复用原操作栏，允许按钮组按可用宽度收缩换行。保留原越界断言，复测两个语言、三主题、六宽度及保存、刷新、实际累计值。
- [真实导航复测](https://github.com/zemeng5208/winstrata/actions/runs/52194900308)在 Windows WebView2 和 Ubuntu Chrome 通过 72 种组合，含原 834 像素宽度。两种语言均核对立即保存、刷新和实际观测次数。

<a id="err-227"></a>

## ERR-227

- [全局登记](../ERRORS.md#err-227) · 096 · 2026-12-28 00:23 UTC · [52194327967](https://github.com/zemeng5208/winstrata/actions/runs/52194327967)
- 操作组修复后，390 像素窗口内，共用结构化视图的 JSON 面板可用宽度 306 像素，Chrome 和 WebView2 实际分别需要 326 和 321 像素。两平台均未通过原布局断言。
- 在共用预格式化视图内换行，不改载荷文本。复测展开后 JSON 可解析，双语、三主题下完整布局不越界。待复测。
- [展开原始结果复测](https://github.com/zemeng5208/winstrata/actions/runs/52194900308)在 390 像素、两平台、双语和三主题的 12 种组合中通过。共享面板无越界，原始文本可解析。

<a id="err-228"></a>

## ERR-228

- [全局登记](../ERRORS.md#err-228) · 096 · 2026-12-28 00:36 UTC · [52194021488](https://github.com/zemeng5208/winstrata/actions/runs/52194021488)
- Windows Server 2022、25 插件主动轮询 660 秒。第一次整窗尾批检查等待窗口线程结束后，以旧进程号请求 net-stats-status。host.rs 在 WM_CLOSE 选择退出时已调用 stop_session，桥接正确返回 403。此次未执行文件回读对比。
- 改在发出 WM_CLOSE 前立即读取内存值。关闭后验证旧实例被拒，再与私有文件逐数比对并检查 joined 及原有全部门槛。授权、计时和超时条件不变。待复测。
- [调整测量顺序后](https://github.com/zemeng5208/winstrata/actions/runs/52196304994)原门槛和新增检查均通过。关窗前后计数 332/332，上一会话的进程号被拒绝并返回 403。

<a id="err-232"></a>

## ERR-232

- [全局登记](../ERRORS.md#err-232) · 096 · #106 · 2026-12-28 05:39 UTC · [52233186495](https://github.com/zemeng5208/winstrata/actions/runs/52233186495)
- 候选 3908c254 的 GitHub Linux 作业 161525455151 和[双语及策略核对](https://github.com/zemeng5208/winstrata/actions/runs/52233335744/job/161525938899)在 merge-policy.test.mjs 第 41 行失败。中英文路线图与预期顺序均为 000 至 096，漏将固定总数从 96 更新到 97。
- 沿用 095 的处理，只把固定总数同步为 97。保留精确顺序、重复项拒绝、实际合并检查及策略实现。新候选和主线分别完整复验。

<a id="err-233"></a>

## ERR-233

- [全局登记](../ERRORS.md#err-233) · 096 · #106 · 2026-12-28 06:01 UTC · [52234115024](https://github.com/zemeng5208/winstrata/actions/runs/52234115024)
- [作业 161528384668](https://github.com/zemeng5208/winstrata/actions/runs/52234115024/job/161528384668) · GitHub Windows Server 2022，候选 `e1e21863` 的 Release 300 秒测量通过 13 项界面及资源检查，ETW 文件计量器以 5 退出。23,421 次写请求中，21,252 次完成、2,165 次快速路径被拒、2 次其他失败、2 次未匹配。事件丢失、缓冲丢失、损坏和溢出均为零。两次校准均为 18 次、69,755 字节。缺失完成事件的原因及相关文件尚不明确。
- 整次结果不参与外推。保持未匹配为零的条件，仅原提交失败任务复测并保留首次日志。 [原作业复测 161535170612](https://github.com/zemeng5208/winstrata/actions/runs/52234115024/job/161535170612)通过同样的 13 项检查和严格配对。新候选和主线继续保留门槛。
- 2026-12-29 09:16:20 UTC · 097 · PR #107（`5b75801` / 合并树 `82a940f4`） · [52478990493 attempt 1 / job 162348601990](https://github.com/zemeng5208/winstrata/actions/runs/52478990493/job/162348601990)（`codex/u04-096-gui-long` @ `7746c8c0`，`3,600.016 s` / `3,601` 样本）：全部 13/13 产品门禁为 `true`（`passed: true`、`failures: []`、优雅退出零残留），Debug `official_gui` `27/27` 与 24 插件热重载 `1/1` 均通过。ETW 文件计量器返回退出码 `5`（`WS_EVENTS opens=5,561,022 writes=39,782 lost=0 buffers=0 malformed=0 requested=350,369,858 completed_ops=39,270 fast_io_declined=507 other_unsuccessful=3 unpaired=2 overflow=0 rc=0 consumer=0`），`WS_DISKIO` 虚拟磁盘完成写缺失（标为 unknown）。整轮从 24 小时外推中排除，保留首次失败日志，已触发同提交 `--failed` 原样重跑。
- [097 原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52478990493/job/162385619957)通过原门禁。40,333 次请求中 39,672 次完成、658 次快速路径被拒、3 次其他失败，无缺配、事件丢失或溢出。该轮按文件统计直接写入，[另一次 660 秒测量](https://github.com/zemeng5208/winstrata/actions/runs/52479006321)另采集磁盘完成计数。

<a id="err-234"></a>

## ERR-234

- [全局登记](../ERRORS.md#err-234) · 096 · #106 · 2026-12-28 06:02 UTC · [52233547840](https://github.com/zemeng5208/winstrata/actions/runs/52233547840)
- [作业 161526596332](https://github.com/zemeng5208/winstrata/actions/runs/52233547840/job/161526596332) · 原候选 `3908c254` 在 Windows Server 2022 并行运行 26 项启用测试。`cross_consumer_persistence_and_dependency_share_one_sample` 第一次调用 `deliver_persistence` 在 plugin_activation.rs 第 2772 行返回 `unavailable`，依赖读者无法核对两个序号。首份日志没有标明失败来源。测试直接启动提供者，未经过 ERR-221 的桌面启动顺序。
- 保留首次失败。新机器分别测量两个来源的等待，保持并发、各 2 秒和整组 3 秒期限。复查两个投递顺序、实际界面、撤权与退出。 [原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/52233547840/job/161664407606) 26/26 通过。[三台新机器](https://github.com/zemeng5208/winstrata/actions/runs/52236778854)与[另三台进程优化实验机](https://github.com/zemeng5208/winstrata/actions/runs/52236825017)的服务等待 96～188 毫秒、启动项等待 1,072～1,659 毫秒。首次失败具体来源仍未知，在候选和主线继续观察。

<a id="err-235"></a>

## ERR-235

- [全局登记](../ERRORS.md#err-235) · 096 · #106 · 2026-12-28 06:11 UTC · [52234226913](https://github.com/zemeng5208/winstrata/actions/runs/52234226913)
- [作业 161528739193](https://github.com/zemeng5208/winstrata/actions/runs/52234226913/job/161528739193) · 候选 `e1e21863` 在 Windows Server 2022 匹配到活跃流后、暂停前读出空串。[原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52276553448) Windows 35 条、Ubuntu 44 条。[单独跟踪](https://github.com/zemeng5208/winstrata/actions/runs/52276796968/job/161666939415)发现 34 条流显示 135 毫秒后消失。[两平台浏览器](https://github.com/zemeng5208/winstrata/actions/runs/52277410173)在宿主、授权范围、保护状态和插件实例不变时，一次进入均发送两条 net-query。Windows 在 35 条和 37 条之间替换页面容器。Linux 两次请求相隔 44 毫秒。取消前请求可能已到达采样器，带来额外计数与写入。无法据此确定既往计数的实际影响。
- ERR-184 保护了离开页。但用稍后更新的已解析地址作为 MotionEntrance 键时，Outlet 切到新页后仍可能再次替换。改按当前生效的路由匹配设置入场键与首页容器。保留导航等待提示、实例核对与暂停、锁定、撤权时的清空。验证每次进入只观测一次，刷新和保存不再采样。
- [对照组](https://github.com/zemeng5208/winstrata/actions/runs/52277651976)进入 12 次发出 24 个请求。[修复后跟踪](https://github.com/zemeng5208/winstrata/actions/runs/52277743169)确认两平台均只挂载一次。[累计值检查](https://github.com/zemeng5208/winstrata/actions/runs/52278149865)的 12 次进入都只发送一个 net.observe、累计值加一。查状态、保存失败与重试未增加计数。实际候选和主线按同样条件复验。

<a id="err-236"></a>

## ERR-236

- [全局登记](../ERRORS.md#err-236) · 097 · GUI pilot · 2026-12-28 10:30 UTC · [52275964010](https://github.com/zemeng5208/winstrata/actions/runs/52275964010)
- [作业 161664196157](https://github.com/zemeng5208/winstrata/actions/runs/52275964010/job/161664196157) · Windows Server 2022 的 25 插件界面实验在计量前中止，official_gui.rs 第 1029 行失败。控制器请求在 UTC 10:30:37.805 返回，10:30:46.969 断言失败时窗口线程仍存活，10:30:46.984 收到控制器回调。同组另一个实时窗口附加与释放成功。回调延迟原因未知，页面动画在创建控制器后才运行。
- 保留首次失败，整轮不纳入比较。原作业按原期限复测，核对冷启动、隐藏、重开、退出与清理。 [原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/52275964010/job/161666736203)通过 27 项界面和 13 项性能检查。合并实现仍须复查冷启动与退出。
- [096 主线](https://github.com/zemeng5208/winstrata/actions/runs/52428817294/job/162182895004) · 2026-12-29 01:56 UTC。首次控制器请求在 01:55:58.471 成功返回。窗口线程存活，01:56:08.019 仍未收到回调，同一断言失败。第二个控制器成功挂载。该次排除，原期限复测全部 27 项，另用进程计时对照冷、热启动。后续合并等待复核。
- [未改动的作业](https://github.com/zemeng5208/winstrata/actions/runs/52428817294/job/162184328859)在 5.543 秒挂载，412 和 217 毫秒释放，27 项全过并完成 25 插件轮询。[另四台 Windows 机器](https://github.com/zemeng5208/winstrata/actions/runs/52429349468)全部 24 次成功挂载。首次用时 5.089 至 6.902 秒，后续 20 次为 252 至 555 毫秒。未再复现冷启动超时，其原因仍未知。同轮另有 [ERR-237](#err-237) 退出失败。
- 2026-12-29 · PR #107 精确候选 `fe160186` · [52440161563 Host 1 Iter 1](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220978948)：冷启动挂载耗时 `12.32 s`（超过 `official_gui.rs:1029` 的 `10 s` 上限；`03:22:16.467` 发起环境创建、`03:22:17.296` 控制器请求返回 `0x0`、`03:22:27.149` 断言 panic、`03:22:28.787` 迟到回调到达）。因 panic 测试线程缺少 `Drop` 守卫，泄漏的僵尸 `msedgewebview2` 进程树连带污染同进程后续测试（`official_gui.rs:1781`）。保留 `10 s` 断言不变，已补测试线程 RAII `Drop` 守卫防跨用例污染；首次挂载延迟原因仍未知。
- 2026-12-29 · `19e4ebf6` · [一小时首轮](https://github.com/zemeng5208/winstrata/actions/runs/52473872530/job/162331775601)在 07:36:27.195 UTC 未通过 10 秒断言。回调晚约 185 毫秒，守卫随后用 703 毫秒回收浏览器，下一项通过。[独立冷启动](https://github.com/zemeng5208/winstrata/actions/runs/52474536475/job/162333956697)再次超时，暴露 [ERR-246](#err-246)。没有预热、延长时限或将失败计入通过。
- 2026-12-29 12:44 UTC · [主线 6ebe8078](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162494213311) 首次挂载未通过 official_gui.rs 第 1030 行的 10 秒断言。守卫用 1.661 秒回收浏览器，下一项实时窗口用例通过。同机另一次挂载中关闭见 [ERR-237](#err-237)。保留原时限。
- [同一主线原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162506165900)通过。含该次复跑的四台首挂载为 4.329–6.854 秒。[另四台](https://github.com/zemeng5208/winstrata/actions/runs/52526903015)为 4.989–5.796 秒。保留首次失败、10 秒断言和 [OI-068](../OPEN_ITEMS.md#oi-068) 客户端验证。

<a id="err-237"></a>

## ERR-237

- [全局登记](../ERRORS.md#err-237) · 096 · #106 · 2026-12-28 10:49 UTC · [52278979054](https://github.com/zemeng5208/winstrata/actions/runs/52278979054)
- [作业 161674216452](https://github.com/zemeng5208/winstrata/actions/runs/52278979054/job/161674216452) · 候选 `ec42c0e9` 在 Windows Server 2022 运行 official_gui.rs 的 WebView2 轮询测试。缓存增长 0、宿主读取 5,024 字节。首个窗口 382 毫秒退出。第二个浏览器进程等待 2.280 秒未退出，保留该临时目录，第 1840 行退出清理断言在完整计量前失败。[ERR-174](#err-174) 再现。原日志无法确定进程退出迟缓的原因。
- 整轮排除。按相同版本、时限复测原作业，在新机器重复执行两项真实窗口测试。保留所有权校验，不删除仍在使用或不属于本次的目录。 [三台 Windows 机器](https://github.com/zemeng5208/winstrata/actions/runs/52279705490)共 18 轮托盘和 18 轮实时轮询。36 次均释放浏览器并清理各自的临时目录。中位 401 毫秒，P95 为 1,466 毫秒，最长 1,689 毫秒。 [原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52278979054/job/161676267993)的两次退出分别为 416、230 毫秒。全部 13 项门槛和事件配对通过，首次延迟原因仍未知。
- 2026-12-29 02:12 UTC · [096 主线诊断](https://github.com/zemeng5208/winstrata/actions/runs/52429349468/job/162184685198)第一轮实时轮询和第二轮托盘退出达到原上限。250 毫秒进程追踪在 02:12:38.142 和 02:12:45.515 仍分别看到浏览器，至 02:12:38.392 与 02:12:45.766 对应进程才消失。没有删除其他目录或仍在使用的目录。四台机器 48 次中有 46 次清理成功，另两次不合格。对照退出前先释放控制器和原有顺序，保留原时间上限与目录身份核验。
- 2026-12-29 02:28 UTC · [先关控制器再停止会话并销毁父窗口](https://github.com/zemeng5208/winstrata/actions/runs/52432956572/job/162196826577)后，成功退出中位降为 246 毫秒。四台机器 64 次中有 63 次释放。第 7 轮托盘测试在 2.286 秒仍看到浏览器运行，保留目录，断言失败。至 02:28:35.346 仍可见相关进程。保持原时限，对照显式停绘再关闭。
- 控制器先停绘再关闭在随后 [96](https://github.com/zemeng5208/winstrata/actions/runs/52433782995) 和 [128](https://github.com/zemeng5208/winstrata/actions/runs/52434471844) 次退出中均无释放报错或目录残留。[计时](../STATUS.md#pr-097)不含模拟句柄。保留首次失败，候选和主线仍需相同检查。
- 2026-12-29 · PR #107 精确候选 `fe160186` · [52440161563](https://github.com/zemeng5208/winstrata/actions/runs/52440161563)（4 台 Windows 宿主 × 16 轮；Host 2 与 Host 4 均 16/16 通过，4 宿主 `temporary_profile_*` 均 3/3 通过）复现 2 例超 `2.275 s` 退出：[Host 1 Iter 2](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220978948)（`browser released=false after 2.2716911s`，`msedgewebview2` PID `6012` 总耗时约 `4.6 s`）与 [Host 3 Iter 13](https://github.com/zemeng5208/winstrata/actions/runs/52440161563/job/162220979051)（`browser released=false after 2.2829464s`，PID `3600` 总耗时约 `6.2 s`）。两例均保留各自临时目录并在 `official_gui.rs:1135` 失败。
- 2026-12-29 · 8 宿主 256 次退出隔离诊断 [52442542138](https://github.com/zemeng5208/winstrata/actions/runs/52442542138)（`codex/pr097-err237-diag` `bf40cc26` Attempt 1 + Attempt 2，8/8 PASS，`temporary_profile_*` 3/3 与探针自检均通过）观测到 `0/256 > 2.275 s`，`min=187 ms`、`p50=316 ms`、`p90=556 ms`、`p95=667 ms`、`p99=1,602 ms`、`max=2,037 ms`。实锤排除 H2（255/256 全程 `bridge_workers=0`，含全部 4 例 `1.60–2.04 s` 长尾）与 STA 消息泵饥饿（`msg_count=1..3`，251/256 `dispatched_count=0`）。4 例长尾（`2,037 ms`、`1,912 ms`、`1,602 ms`、`1,597 ms`）在未执行 `CoUninitialize()` / `drop(bridge)` 下复现相同的两阶段 `WV_TIMES` 指纹（全 5 进程 0 ms CPU 静止 `>1 s` → 子进程齐退 → 主进程延迟 `0.1–1.23 s` 自退），强支持 Edge/WebView2 两阶段关闭长尾（H3）。因本轮 `0/256` 越过 `2.275 s`，诚实注明尚未在 `>2.275 s` 区间直接证伪 H1。
- 2026-12-29 · 所有者 AG-24 批准（[OWNER_CONFIRMATIONS.md](../OWNER_CONFIRMATIONS.md#section-4)）：将 `apps/desktop/src/host.rs` 中已验证浏览器 `PROCESS_SYNCHRONIZE` 句柄的退出等待上限独立设为严格有界 `10 s`，同时保留 `PROFILE_RETRIES_MS`（`2.275 s`）目录删除重试、`file_identity` 归属核验与 fail-closed 保留目录（绝不强杀）。待新候选 CI 与 4 宿主复验闭环。
- 2026-12-29 · [`0b0730cf` 四台 Windows 宿主](https://github.com/zemeng5208/winstrata/actions/runs/52447649720)的 128 次退出全部通过。中位数 271.066 毫秒，P95 为 663.493 毫秒，最大 1,388.807 毫秒。挂载前的退出单独跟踪 [ERR-246](#err-246)。
- 2026-12-29 12:47:54 UTC · [主线 6ebe8078](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162494213311) 运行 16 轮。挂载中分别在 0、55 毫秒请求关闭，耗时 2,129 和 4,175 毫秒。120 毫秒时请求关闭，已核实的浏览器未在 10 秒内退出，宿主保留所属目录。12:47:54.237 仍有五个进程，12:47:55.254 剩两个。系统层原因未知。保留时限、身份复核与在用目录保护，另机复测并调查延迟。
- [含原失败作业的复跑组](https://github.com/zemeng5208/winstrata/actions/runs/52522208021/job/162506165900)与[独立四台](https://github.com/zemeng5208/winstrata/actions/runs/52526903015)各通过 128 次常规和 12 次挂载中退出。两组挂载中最长关闭分别为 1,377、1,913 毫秒。保留 10 秒进程确认、所属目录复核和在用目录保护，首次浏览器退出延迟的原因仍未知。

<a id="err-239"></a>

## ERR-239

- [全局登记](../ERRORS.md#err-239) · 096 · #106 · 2026-12-28 11:08 UTC · [52279095956](https://github.com/zemeng5208/winstrata/actions/runs/52279095956)
- [作业 161674608765](https://github.com/zemeng5208/winstrata/actions/runs/52279095956/job/161674608765) · 候选 ec42c0e9 的 Ubuntu Chrome 158.0.8127.88 实验已启动桌面程序并准备数据。按原有 500 毫秒间隔探测 60 次未获得本次本机页面，u01-gui.mjs 第 29 行失败。桌面仍在运行，原脚本未收集浏览器输出。失败前尚未执行产品操作，原因未知。
- [原作业复测](https://github.com/zemeng5208/winstrata/actions/runs/52279095956/job/161685733068)通过完整流程。[三台新 Ubuntu 机器](https://github.com/zemeng5208/winstrata/actions/runs/52282536751)各经 10、7、12 次探测找到页面，完成市场流程，其余监视正常。保留首次失败，主线复验。

<a id="err-240"></a>

## ERR-240

- [全局登记](../ERRORS.md#err-240) · 098 · U05 · 2026-12-28 11:09 UTC · [52281997142](https://github.com/zemeng5208/winstrata/actions/runs/52281997142)
- [作业 161684299647](https://github.com/zemeng5208/winstrata/actions/runs/52281997142/job/161684299647) · 隔离实验 c3003c44 在 Ubuntu 与 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52281997142/job/161684300022) 的 plugin_activation.rs 第 1151 行未通过原有 live_network_can_join_five_monitors_after_saving_scope 断言。新试验在任意范围变动前停止未加密采集器，加入网卡使 Pulse 进程号分别从 4007 变为 4111、1140 变为 4560，破坏了仍获授权的采集连续性。
- 先交付旧授权范围内的待存数据，再恢复仍有权限的同一实例。交付失败时在撤权前停止。保留原进程号断言，补验待存尾批和两个平台。 [整合复测](https://github.com/zemeng5208/winstrata/actions/runs/52282899721)通过 Windows 75 项和 Linux 81 项。覆盖实际工作区构建、原有进程身份和旧范围尾批可读性。

<a id="err-241"></a>

## ERR-241

- [全局登记](../ERRORS.md#err-241) · 096 · #106 · 2026-12-28 11:09 UTC · [52278938969](https://github.com/zemeng5208/winstrata/actions/runs/52278938969)
- [作业 161674082694](https://github.com/zemeng5208/winstrata/actions/runs/52278938969/job/161674082694) · Windows Server 2022 对 ec42c0e9 的 Release 测量在约 988 秒中止。measure_fullgui.py 第 538 行的进程快照缺少预期的 22 个外部进程号中的至少一个。Rust 时间戳断言是后续错误。首次记录无法定位具体进程，也无法区分真实退出与枚举不完整。该轮没有有效的一小时外推。
- 整轮排除，按原门槛复测。另行保留 22 个测试进程的只读句柄，若失败记录具体插件和退出状态，结束时独立核对全部进程。仍要求 3,601 次观察、真实轮询与退出清理。 [同一作业](https://github.com/zemeng5208/winstrata/actions/runs/52278938969/job/161686148720)和[独立追踪](https://github.com/zemeng5208/winstrata/actions/runs/52282706013)各通过 3,600 秒、3,601 次观察和清理。独立追踪最后的全部 22 个不同进程均存活。未复现进程丢失，首次原因未知，保留原测试。

<a id="err-242"></a>

## ERR-242

- [全局登记](../ERRORS.md#err-242) · 098 · U05 · 2026-12-28 11:15 UTC · [52283106099](https://github.com/zemeng5208/winstrata/actions/runs/52283106099)
- [作业 161687938651](https://github.com/zemeng5208/winstrata/actions/runs/52283106099/job/161687938651) · 在 Linux 与 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52283106099/job/161687938987) 制造元数据写入故障，u01-gui.mjs 第 393 行在重试后的最近 50 条中找不到之前的首条。新测量改变了分页边界。
- [保持产品不变复测](https://github.com/zemeng5208/winstrata/actions/runs/52284009390)，12 组均复现滚动边界变化。按原首尾纳秒时间固定闭区间，重试前后的 50 对时间和值逐一相同，首尾再按单个时间查询各出现一次。本次确认为测试取样错误，未发现此故障下的漏点或重复。

<a id="err-243"></a>

## ERR-243

- [全局登记](../ERRORS.md#err-243) · 097 · controller lifetime · 2026-12-29 02:21 UTC · [52432054500](https://github.com/zemeng5208/winstrata/actions/runs/52432054500)
- [作业 162193786655](https://github.com/zemeng5208/winstrata/actions/runs/52432054500/job/162193786655) · Windows Server 2022 第 7 轮先执行轮询窗口并释放浏览器。下一个窗口启动后 3.2 微秒即在 02:21:58.391 报告已挂载，02:21:58.404 才首次请求环境。新目录数为零，official_gui.rs 第 1037 行失败。窗口销毁后，共用快照仍保留挂载标记，直到新线程重置。浏览器退出过慢另行处理。
- 在对应原生窗口关闭时清除挂载标志和托盘旧文本，保留原挂载期限和目录断言。等待两条路径的窗口线程结束后均断言状态已清空。重复核对两种窗口路径并复验适用的双语操作。
- [四台 Windows 机器](https://github.com/zemeng5208/winstrata/actions/runs/52432956572)各八轮，32 次挂载均有独立目录。首次耗时 5.044 至 6.400 秒，后续 202 至 604 毫秒。64 次退出均清除了挂载状态和托盘文字。另有一次浏览器等待失败，见 [ERR-237](#err-237)，整体尚未通过。
- 同一批 [224 次退出](../STATUS.md#pr-097)均通过清空状态、新目录和原有 10 秒挂载断言。

<a id="err-244"></a>

## ERR-244

- [全局登记](../ERRORS.md#err-244) · 096 · #106 · 2026-12-29 02:24 UTC · [52428850616](https://github.com/zemeng5208/winstrata/actions/runs/52428850616)
- [作业 162183005930](https://github.com/zemeng5208/winstrata/actions/runs/52428850616/job/162183005930) · Ubuntu 24.04 在 84555c12 上于 02:11:04 开始获取 61.2 MB 的 fonts-noto-cjk。02:24:51 作业取消，仍有 apt-get、镜像与 HTTP 进程。没有安装成功或构建结果。网络原因未知，尚未进入产品验证。
- 取消结果不计通过。保持原超时、同一棵树和完整中文字体核验及隐私检查复测，不拿其他平台的结果替代。
- [服务原样复验](https://github.com/zemeng5208/winstrata/actions/runs/52428850616/job/162196953492)已通过字体和隐私检查。[未提交历史界面](https://github.com/zemeng5208/winstrata/actions/runs/52431349417/job/162191358982)在 fec42b2f 上也因 Azure Ubuntu 镜像同一包自 02:13:48 起尚未传完，于 02:27:42 UTC 取消。该次排除，按同一作业复验。
- [待存界面原样复测](https://github.com/zemeng5208/winstrata/actions/runs/52431349417/job/162198824042)通过字体检查和 Linux 36 组语言、主题与宽度组合。后续独立诊断在原作业预算内使用 HTTPS 镜像，按机器的已签名 apt 索引核对同一 Ubuntu 字体包。

<a id="err-246"></a>

## ERR-246

- [全局登记](../ERRORS.md#err-246) · 097 · #107 · 2026-12-29 07:45 UTC · [52474536475](https://github.com/zemeng5208/winstrata/actions/runs/52474536475)
- [作业 162333956697](https://github.com/zemeng5208/winstrata/actions/runs/52474536475/job/162333956697) · Windows Server 2022，合并候选 `19e4ebf6`。在全新机器运行原生窗口套件，首个窗口 10 秒内没有挂载（ERR-236），清理守卫在创建控制器时请求退出。07:45:08.014 回调返回 `0x80004004`，07:45:10.370 目录清理报告共享错误 32。下一个实时轮询测试通过。原作业仍计为失败。
- 控制器尚未交回浏览器进程句柄，父窗口已销毁。仅靠目录重试无法确认进程退出。试验先隐藏待退出窗口，接回迟到控制器后直接关闭，不导航。回调与已确认进程退出共用 10 秒上限，原 2,275 毫秒目录重试与每次身份核对不变，无法确认时保留目录。待冷启动、中途退出、正常退出及主线复核。首次挂载延迟原因仍未知。
- 在 [两台原版宿主](https://github.com/zemeng5208/winstrata/actions/runs/52476922622)创建目录后 55 毫秒请求关闭，均复现退出后残留。[保留原启动顺序](https://github.com/zemeng5208/winstrata/actions/runs/52476389548)和[提前创建环境](https://github.com/zemeng5208/winstrata/actions/runs/52476870894)各用 8 台干净 Windows Server 2022 虚拟机。每组 48 次常规退出和 64 次定时关闭全部通过，后者均有 58 次在挂载前请求关闭，6 次在挂载后。两组各 6 次冷启动中位数为 4.862 和 5.416 秒，样本不足以证明提前创建有益，保留原顺序。
- 保留原启动顺序的实现已补回调未归还时拒删的单测。单独的 Windows 窗口测试复用清理守卫，在 0、55、120 毫秒请求退出并逐次检查目录集合。仍待实际合并候选与主线验证。
- [两台 Windows 宿主的独立回归](https://github.com/zemeng5208/winstrata/actions/runs/52477785528)分别先跑新窗口测试和在原有 27 项 GUI 测试后运行，均通过。两台机器的 4 项临时目录单测均通过。提交版测试另输出每次关闭的实测时间。

<a id="err-248"></a>

## ERR-248

- [全局登记](../ERRORS.md#err-248) · 098 · U05 · 2026-12-29 08:21 UTC · [52480170396](https://github.com/zemeng5208/winstrata/actions/runs/52480170396)
- [作业 162352493949](https://github.com/zemeng5208/winstrata/actions/runs/52480170396/job/162352493949) · Windows Server 2022 WebView2，098 试验版。从设置进入保存周期卡片，选 1 分钟后不应用，直接刷新。选中按钮回到 5 分钟，配置和生效值均保持 300 秒。状态处理函数每次都清除选择，窗口重新可见时也会调用。
- 选择仅保留在本页并绑定配置修订。应用成功或手动取消时清除。其他窗口已改周期时要求重新选择。双语、三主题复验刷新、立即保存和应用。099 再验证真实托盘恢复。 [双端](https://github.com/zemeng5208/winstrata/actions/runs/52481260901)通过 72 组布局、24 次刷新或手动保存后保留预选项检查和 12 次明确应用。

<a id="err-249"></a>

## ERR-249

- [全局登记](../ERRORS.md#err-249) · 099 · U07 · 2026-12-29 07:42 UTC · [52436321868](https://github.com/zemeng5208/winstrata/actions/runs/52436321868)
- [作业 162208184684](https://github.com/zemeng5208/winstrata/actions/runs/52436321868/job/162208184684) · 静态复核 Windows 试验 `52d7b20c`。在首次创建控制器时隐藏并立刻恢复，窗口变为可见时旧请求仍有效。旧回调可能在原目录回收中接管恢复后的窗口。原作业覆盖的是已挂载页面。
- 先作废旧请求再切换可见性。导航和移交前核对父窗口、代次及目录实例。等待旧回调与浏览器退出，避免提前删目录或启动重叠实例。验证创建途中隐藏、托盘停留与快速重开。 [托管试验](https://github.com/zemeng5208/winstrata/actions/runs/52483128891) 两端通过，保留 099 候选和主线复验。

<a id="err-250"></a>

## ERR-250

- [全局登记](../ERRORS.md#err-250) · 099 · U07 · 2026-12-29 07:43 UTC · [52436321868](https://github.com/zemeng5208/winstrata/actions/runs/52436321868)
- [作业 162208183926](https://github.com/zemeng5208/winstrata/actions/runs/52436321868/job/162208183926) · Ubuntu 24.04 试验 `52d7b20c` 的界面显示只读，认证命令仍能保存有效的延迟设置。原桥接测试在双端均要求写入成功。
- 保留参数校验，不支持托盘释放的平台拒绝写入，检查已保存的设置与运行周期均未改变。保留 Windows 全部选项及旧配置读取验证。 [托管试验](https://github.com/zemeng5208/winstrata/actions/runs/52483128891) 两端通过，保留 099 候选和主线复验。

<a id="err-253"></a>

## ERR-253

- [全局登记](../ERRORS.md#err-253) · 101 · U05 · 2026-12-29 12:45 UTC · [52522182158](https://github.com/zemeng5208/winstrata/actions/runs/52522182158)
- [作业 162494125306](https://github.com/zemeng5208/winstrata/actions/runs/52522182158/job/162494125306) · Ubuntu 24.04，7216de04。空工作区和锁库验证在 archive_gui.rs 第 65 行读取回复时遇到 ConnectionReset。静态与端到端两项通过。初次日志缺少具体步骤。
- 分开追踪超限与无授权请求，核对完整错误响应，保持 16 KiB 正文上限、原时限与全部授权检查。
- [Ubuntu 跟踪](https://github.com/zemeng5208/winstrata/actions/runs/52524958922/job/162503582808)确认 17,486 字节请求触发连接重置。[策略预览](https://github.com/zemeng5208/winstrata/actions/runs/52526250735)双端同样复现。共享桥先返回 413 并结束发送，再非阻塞丢弃最多 64 KiB 已到达的数据，保留 16 KiB 上限。[策略双端](https://github.com/zemeng5208/winstrata/actions/runs/52526935582)的八次套接字检查和真实请求均通过。[归档 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921329)通过。
- [归档双端](https://github.com/zemeng5208/winstrata/actions/runs/52527833741)通过已认证超限请求和完整 413 正文检查，后续正常命令与锁定切换通过。
- 计划 098 提交 `c38af7c`（与远端 `e8057450` 产品差异一致）已整合本修复；[双端预检 `52529813403`](https://github.com/zemeng5208/winstrata/actions/runs/52529813403)（`6701eb12`）与 [共享读取计时 `52530995143`](https://github.com/zemeng5208/winstrata/actions/runs/52530995143)（`c19a4a02`）通过。正式 PR 098 候选 CI 与合并后 `main` 复验仍待补。

<a id="err-254"></a>

## ERR-254

- [全局登记](../ERRORS.md#err-254) · 098 · 099 · 2026-12-29 12:49 UTC · [52523004714](https://github.com/zemeng5208/winstrata/actions/runs/52523004714)
- [作业 162496914987](https://github.com/zemeng5208/winstrata/actions/runs/52523004714/job/162496914987) · Ubuntu 24.04，Chrome，981f0841。启用测试插件后，从英文黑色亚克力界面进入设置，宽 1,024 像素时，路径输入框内宽 293 像素，内容宽 311 像素。
- 复用公共 Textarea 对单一路径自动折行，拒绝实际换行并显示处理提示。双语三主题复测至 390 像素并验证长路径。
- [098](https://github.com/zemeng5208/winstrata/actions/runs/52525984982) 和 [099](https://github.com/zemeng5208/winstrata/actions/runs/52525941016) 在 Windows WebView2 与 Ubuntu Chromium 各通过 72 组存储布局。长路径包含中文，软折行不改原值。输入换行显示本地化提示且禁止提交，恢复原值后提示消失。

<a id="err-257"></a>

## ERR-257

- [全局登记](../ERRORS.md#err-257) · 100 · U05 · 2026-12-29 13:22 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [作业 162519085972](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085972) · Ubuntu Chromium，954de8d9，英文黑色亚克力。标准验算通过。版本操作、来源编辑或命中结果在 390–1,024 像素出现越界，默认六列表和固定宽度控件超过可用空间。
- 沿用同一表格行，窄屏按现有网格折行并显示本地化字段名。全部操作保留，双端双语三主题复核所有标签页。

<a id="err-258"></a>

## ERR-258

- [全局登记](../ERRORS.md#err-258) · 101 · U05 · 2026-12-29 13:22 UTC · [52529567156](https://github.com/zemeng5208/winstrata/actions/runs/52529567156)
- [作业 162519226857](https://github.com/zemeng5208/winstrata/actions/runs/52529567156/job/162519226857) · Ubuntu Chromium，cf619e00，英文黑色亚克力。宽 1,024 像素时四列布局中起止日期可用 165 像素，内容需要 224 像素。档案、共享文件与固定保护空查询完成。
- 中等宽度下减少现有网格列数，保留两个日期输入框，三页均复测至 390 像素。

<a id="err-259"></a>

## ERR-259

- [全局登记](../ERRORS.md#err-259) · 100 / 101 · U05 · 2026-12-29 13:24 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [作业 162519085480](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085480) · Windows WebView2，954de8d9、cf619e00。两个新页面在脚本调用焦点和点击后均未读到第二个标签的选中状态，Chromium 能进入后续页面。首次脚本没有发送鼠标按下事件。
- 按实际标签边界发送指针按下与松开。保留选中状态、内容和全部布局断言。

<a id="err-260"></a>

## ERR-260

- [全局登记](../ERRORS.md#err-260) · 100 · U05 · 2026-12-29 13:23 UTC · [52529525950](https://github.com/zemeng5208/winstrata/actions/runs/52529525950)
- [作业 162519085972](https://github.com/zemeng5208/winstrata/actions/runs/52529525950/job/162519085972) · 复核 954de8d9 的 capture-policy-page.tsx 第 376–395 行。外壳保留编辑页时，usePrivateView 仍在隐藏时调用 clearPrivateState 并清空草稿。布局作业没有覆盖该操作。
- 只在内存中保护修改，取消私密请求并清理结果。恢复前复核解锁、工作区及修订。验证隐藏、恢复与撤权，不将草稿写盘。
