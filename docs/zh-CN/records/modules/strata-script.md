# StrataScript 错误登记

[English](../../../records/modules/strata-script.md) · [全局登记](../ERRORS.md) · [脚本插件](../../architecture/SCRIPT.md)

`plugins/strata-script` 的权威错误记录。

[ERR-022](#err-022) 已解决，并留在这份历史里。[ERR-024](#err-024) 对头 `a4f2edd6efd32a504723664f037677f294279592` 的 Windows 复测已解决，并留在这份历史里。[隔离](../../architecture/SCRIPT.md#containment)中的 Windows AppContainer 缺口是 [OI-045](../OPEN_ITEMS.md#oi-045)，不是本登记中的错误。Windows 脚本页是 [OI-044](../OPEN_ITEMS.md#oi-044)。计划 022 拥有 [ERR-020](strata-services.md#err-020)。

<a id="err-022"></a>

## ERR-022

- 错误编号: ERR-022
- 发现时间: 2026-11-27T21:13:42Z
- 关联 PR: GitHub PR #34，计划 027，头 `e08cf7ee2dfe42303276a0426d7cec46a6f02867`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022
- 复现方法: `cargo test --locked --workspace` 运行到 `editor_languages_debug_triggers_logs_permissions_and_empty_presets`
- 证据: 测试在 `plugins/strata-script/tests/workbench.rs:237` 恐慌，信息是 `isolation shim is not beside the script program`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46068679662/job/140740093587)。该头的 Linux 工作区检查通过。已发布的 `winstrata/merge-policy` 状态失败，描述是 “Plan 022 must merge before plan 027”。这个顺序结果是预期的，不是本缺陷。
- 根因: 测试要求 `winstrata_shim.dll` 位于脚本程序旁边。`cargo test` 不编译只有 cdylib 的垫片包。Windows 作业不会先做 Linux 那次会把 `libwinstrata_shim.so` 放到程序旁边的工作区构建。Windows 隔离不加载这个文件。
- 影响: Windows 工作区检查在脚本运行前失败。随后 Workspace 检查因 Windows 失败而失败。
- 修复计划: 只在 Unix 上要求垫片文件，因为 Landlock 使用它。保留 Windows 上的工作台断言。不把 [OI-045](../OPEN_ITEMS.md#oi-045) 标成已通过。
- 复测结果: 头 `a66da7b749ef5657d55f72cccd2d699783dd4a6f` 上，Windows Server 2022 的 `cargo test --locked --workspace` 通过。`editor_languages_debug_triggers_logs_permissions_and_empty_presets` 通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46069484949/job/140742722189)。这次运行不关闭 [OI-044](../OPEN_ITEMS.md#oi-044) 或 [OI-045](../OPEN_ITEMS.md#oi-045)。
- 当前状态: 已解决

<a id="err-024"></a>

## ERR-024

- 错误编号: ERR-024
- 发现时间: 2026-11-27T23:34:37Z
- 关联 PR: GitHub PR #38，计划 029，头 `e3dcdd2a89df501b885f3941f4d5312c035126d8`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786337911)
- 复现方法: `cargo test --locked --workspace` 运行到 `editor_languages_debug_triggers_logs_permissions_and_empty_presets`
- 证据: 测试在 `plugins/strata-script/tests/workbench.rs:379` 恐慌。`debug-start` 返回 `{"code":"faulted","ok":false,"presets":0}`。该作业随后终止了一个遗留的 `python` 进程。该头的 Linux 工作区检查通过。[Linux 作业](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786338253)。Workspace 检查因 Windows 失败而失败。[Workspace 作业](https://github.com/zemeng5208/winstrata/actions/runs/46083084398/job/140786937292)。已发布的 `winstrata/merge-policy` 状态失败，描述是 “PR is in draft”。这个草稿结果是预期的，不是本缺陷。
- 根因: `wait_pause` 在 `debug/pause.json` 一出现时就把它当成完整内容。调试器先创建这个文件，再写完行号。读到半截内容就变成 `faulted`，子进程被丢弃时没有被终止。
- 影响: Windows 上的脚本调试返回 `faulted`，而不是 `paused`。Windows 工作区检查失败。Workspace 检查随之失败。在 Windows 复测通过之前，这阻塞计划 029。
- 修复计划: 继续读取，直到文件里有行号，或调试等待结束。等待以 `faulted` 结束时终止子进程。Linux 单元测试 `a_partial_pause_file_is_read_after_it_is_complete` 覆盖了从空文件开始的情况。
- 复测结果: 只对头 `a4f2edd6efd32a504723664f037677f294279592` 的 Windows 复测解决。Windows Server 2022 作业 140790098053，运行 46084283846，于 2026-11-27T23:47:48Z 成功完成。日志显示 `editor_languages_debug_triggers_logs_permissions_and_empty_presets ... ok` 和 `a_partial_pause_file_is_read_after_it_is_complete ... ok`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46084283846/job/140790098053)。Linux 单元测试和 Linux 工作台复跑不关闭本记录。这次复测不关闭 [OI-044](../OPEN_ITEMS.md#oi-044)、[OI-045](../OPEN_ITEMS.md#oi-045)、[OI-054](../OPEN_ITEMS.md#oi-054)、[OI-056](../OPEN_ITEMS.md#oi-056)、[OI-052](../OPEN_ITEMS.md#oi-052) 或 [OI-053](../OPEN_ITEMS.md#oi-053)。它不关闭 [OI-055](../OPEN_ITEMS.md#oi-055)；那一行由同一作业里的两项标记测试另行关闭。更后的头不沿用这个作业。
- 当前状态: 已解决

<a id="err-073"></a>

## ERR-073

- Error ID: ERR-073
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061)
- 环境: Linux / Windows
- 复现方法: 读取超过 4 KiB 的脚本输出。
- 证据: 两个文件先读到末尾再截断。
- 根因: 在分配内存之后才限制长度。
- 影响: 大量输出导致额外内存占用。
- 修复计划: 分别在读取前调用 `Read::take(4096)`。
- 重测结果: 两平台编译检查通过。该上限约束读入内存的量，解释器写入磁盘的字节数另计。
- 当前状态: 已修复并本地验证

<a id="err-076"></a>

## ERR-076

- Error ID: ERR-076
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows Server 2022 · [150420726902](https://github.com/zemeng5208/winstrata/actions/runs/48909440572/job/150420726902)
- 复现方法: 运行隔离工作台的 JavaScript 脚本。
- 证据: 25964d7 中 Python 测试通过，Node 读取卷根目录元数据时受阻，工作台第 429 行断言失败。
- 根因: 此前只有语言 SDK 调用方传递 Node 路径选项。
- 影响: JavaScript、TypeScript 无法可靠进入受限运行时。
- 修复计划: 在 Windows 共用启动器中统一前置两个保留符号链接的选项，保持卷根目录禁止访问。
- 重测结果: Core 和工作台 MSVC 全目标检查通过，保留原生隔离工作台回归。
- 当前状态: 已修复，原生复测结果见 PR

<a id="err-077"></a>

## ERR-077

- Error ID: ERR-077
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Linux x64 · Node 24
- 复现方法: 使用实际 JavaScript 调试器命中断点，暂停 600 毫秒再继续。
- 证据: 暂停期间消耗 61 个 CPU 时钟节拍。
- 根因: 调试包装器用 Date.now() 忙等下次控制检查。
- 影响: 调试暂停期间持续占用一个核心。
- 修复计划: 改用 Atomics.wait 等待，保持原有 20 毫秒检查间隔。
- 重测结果: 同样暂停时段内新增 CPU 节拍为零。两组都可继续并打印预期结果。
- 当前状态: 已修复，原生复测结果见 PR
