# 计划 061 · Windows 11 客户端实测

[English](../../records/CLIENT_061.md) · [进度](STATUS.md#pr-061) · [错误](ERRORS.md#err-091) · [未验收项](OPEN_ITEMS.md)

## 范围与版本

2026-12-12。Windows 11 25H2 x64 26200.9457，普通用户令牌，WebView2，Rust 1.100.0、Node.js 24.22.3、pnpm 11.25.0。主分支 `ad4a14f` 已含 [#47](https://github.com/zemeng5208/winstrata/pull/47)。本轮以 [#50](https://github.com/zemeng5208/winstrata/pull/50) 的 `4a449f2` 为基线，与合并预演 `50c90af` 的文件树一致。下列本地修复与[原候选 CI](https://github.com/zemeng5208/winstrata/actions/runs/48917449602) 分开计量。按 AG-65，主动阅读 [平台隔离标准](../standards/PLATFORM_ISOLATION.md)，main 对应 `7ffd7d9370da83e6773dfa56b54712047d3cf564`，061 对应 `5914428fec9d75fcb06fff69bd6d509efd24c44a`，另行测量 034 时对应 `dee25f8482aaa5c72dd34c0f7f2a163326181e1b`。

所有者要求修复插件、简化初始化和授权、解决终端和右边框显示问题。沿用原有市场与第三方接口。用户在插件中心勾选即可切换已获授权的适配项。增加权限、读取越界数据、执行救援及删除数据仍受宿主约束。已确认的故障见 [ERR-091 至 ERR-100](ERRORS.md#err-091)，关闭权归所有者。

## 复测方法与结果

在确认没有活动客户端和用户服务后，经所有者同意将已有配置在原地临时改名保留。只使用新建的空工作区与测试数据。通过 Windows Shell 的默认“打开”动作启动开发构建的正式 `winstrata-desktop.exe`，用本机 WebView2 调试接口发送鼠标和键盘输入，用 Windows 原生控件操作文件夹选择框。没有在资源管理器中物理双击图标。托盘通过向该窗口发送原生通知复验。记录仅保留脱敏结果，原始界面、账户路径及凭据不进仓库。

| 场景 | 操作与证据 |
|---|---|
| 初次使用 | 分别走自定义加密设置和快速开始。取消文件夹选择时保持原值。选择存储目录和监测目录后，快速开始自动完成其余步骤并显示实时性能。默认仅选择 Pulse、Health 和 Budget。 |
| 脚本与扩展 | 清除进程中的两项解释器路径覆盖。工作台实际运行 TypeScript、Python 和 JavaScript，分别得到 44、42、43。普通目录及上级存在 `package.json` 的目录各通过 Windows 语言宿主 6 项，越界读取仍受阻。临时脚本会话退出后失效。 |
| 指标与卷 | 刷新页面可观察到 CPU 和 GPU 变化。一次采样为 GPU 7.6%、专用显存 1.38 / 7.89 GiB。普通热区 27.9 °C 不冒充 CPU 温度。本机没有专用 CPU 温度计数器。卷列表按当前用户配额读取，无法取得的 SMART 数据留空。 |
| 操作与删除 | 启用、停用和执行已授权的普通操作不重复弹窗。仅对自建样本 `qa.log` 提出清理，先取消，另一次确认后删除。非目标 `keep.log` 保留。检查浅色和深色对话框。 |
| 窗口 | 中英文各访问 12 页。三主题在 1280、480 像素宽时，根元素、页面背景和视口右边缘重合，主区没有横向溢出。移动指针经过托盘图标时窗口保持隐藏，左键和键盘选择均可恢复。 |
| 实时监控 | Pulse、Health、Budget、Net、Disk、Filter、Script 七项同时运行。勾选切换 Net 时进程数 7 → 6 → 7，其他六个 PID 不变。网络页显示 134 条连接流，主动扫描次数为零。原始抓包返回 Windows 10013。切换历史后七个进程全部退出。另在其他五项运行时独立完成四轮各 30 次 Net 启停。 |
| 加密工作区 | 错误密码被拒。锁定后暂停（7）、解锁后恢复（8）、再锁定后停止（9）、历史回放（11）均有记录。锁定时隐藏历史。安全退出后重新打开保持锁定，解锁后能查到同一组标记，开始实时监控后七个插件全部运行。 |
| 退出与恢复 | 10:04:09 和 10:05:01 UTC 两次安全退出，退出码均为 0，未观察到可见终端弹窗，两个实例各自的 WebView2 缓存均已清理。修复前的测试残留单独计量。中途复制的测试配置继承了错误的目录权限，程序拒绝读取。改由程序自行创建配置，通过自定义设置重新打开原加密测试目录，保留所有权限校验。恢复的三个原始配置文件 SHA-256 全部匹配，没有遗留 WinStrata 进程或用户服务。 |

## 检查与剩余范围

- 061 基线通过 17 组共 148 项非界面定向测试，覆盖存储、服务与内核边界、插件生命周期、文件和进程事件、健康与预算等。使用短阈值、临时端点和用户态样本。
- 修复后通过锁定依赖构建及 Windows 全工作区严格警告检查。整合回归通过桌面 35 项、运行时 11 项、过滤 5 项、强制 GPU 采样的 Pulse 9 项、磁盘 8 项、脚本 7 项、信任 9 项、界面 6 项，共 90 项。与早期测试有重叠。首轮整合暴露了共享冲突和替换时旧句柄未释放的问题，修复后重跑。
- Core 库通过 103/105。另两项注册表与环境测试需要写入系统级注册表，普通账户被拒。未提权或削弱断言。没有安装服务、驱动。服务缺失时如实显示。本次未完成全工作区验收、特权抓包、Windows 10、Linux 新构建、跨账户迁移、长期负载或发布打包。
- 单独测量 [#51](https://github.com/zemeng5208/winstrata/pull/51) 预演 `a04ff74`，依赖插件调试及优化构建各通过 8 项，另有 3 项客户端场景通过。12 个受测进程下共完成 96 次查询、576 页，无不完整响应。Spooler 的 PID 未能独立核对。061 合并后仍需对真实候选复验。034 插件不计入 061 交付。
- 官方目录含 25 个身份，观察到 16 项实现，其中 7 项接入这里的实时开关。其余保留各自入口或注明暂不可用。插件市场、完整 GUI 替换以及尚未接入的适配项按[未验收登记](OPEN_ITEMS.md)逐项验收。

## 最终本地构建

10:13–10:15 UTC 实测的调试版主程序 SHA-256 为 `B695CE581831E963A9AF8ABB93EBC643EADBB029C0D4D6FDAB6428019ACE02F9`。该值仅标识本机受测主程序。空配置下用原生选择框选定两个目录，点一次快速开始即有三项运行。依次勾选过滤、脚本、磁盘，保存环回网卡并勾选网络后共运行七项，前三个 PID 不变。发现状态显示扫描次数为零。历史回放写入第 2 条标记并释放所有七个进程。本轮捕获的 25 个命令响应均为 HTTP 200。安全退出码为 0，未观察到可见终端弹窗，未遗留该进程的缓存。恢复后原配置三份哈希均一致。

整理格式后再次通过严格警告工作区检查和 90 项整合回归。另有 9 项合并策略测试通过。双语文档本地链接检查包括各新增错误与模块记录之间的互链。`cargo fmt --all -- --check` 仍报告差异。隔离基线为 33 个文件 258 处，更新后为 32 个文件 253 处。基线快照另含本地测试启动器。两次计数仅说明检查范围，不能推断剩余差异全部来自旧版本。锁定工具链缺少 Clippy。

## 复现定向检查

在独立开发终端中选用[项目锁定工具](../architecture/DEVELOPMENT_TOOLCHAIN.md)。两项解释器覆盖仅供该测试终端使用。另行运行正式 GUI 时清除这两项覆盖，使用程序旁的工具目录。版本核对、初始化、生成资源和定向测试分别在排查各阶段执行。

```powershell
cargo dev doctor
cargo dev init
node packages/ui/build.mjs
cargo dev build
$env:RUSTFLAGS = '-Dwarnings'
cargo check --locked --offline --workspace --all-targets
$env:WINSTRATA_REQUIRE_PULSE_GPU = '1'
$env:WINSTRATA_PYTHON = (Get-Command python.exe).Source
$env:WINSTRATA_NODE = (Get-Command node.exe).Source
foreach ($name in 'desktop','runtime','strata-filter','strata-pulse','strata-disk','strata-script','strata-trust') {
    cargo test --locked --offline -p "winstrata-$name" -- --test-threads=1
    if ($LASTEXITCODE) { throw "winstrata-$name" }
}
node --test packages/ui/tests/first-use.test.mjs
node --test --test-isolation=none .github/scripts/merge-policy.test.mjs
```

桌面集成测试需要同一输出目录中的运行时和插件程序。人工复测使用独立测试数据和新配置，确认删除前核对界面展示的目标属于测试样本。上面的命令组不包含系统级注册表写入。含相关用例的 Core 单独运行结果已列在上文。
