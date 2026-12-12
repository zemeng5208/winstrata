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
