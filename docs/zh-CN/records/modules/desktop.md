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
