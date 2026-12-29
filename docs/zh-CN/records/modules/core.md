# Core 错误登记

[English](../../../records/modules/core.md) · [全局登记](../ERRORS.md) · [未验收事项](../OPEN_ITEMS.md)

`core` 的权威错误记录。[AG-63](../../AGENTS.md#ag-63) 要求这些字段。STATUS.md 不能代替本文件。

<a id="err-016"></a>

## ERR-016

- Error ID: ERR-016
- 发现时间: 2026-11-27，计划 007 期间 `58452bd` 的 Linux 工作区作业
- 关联 PR: 计划 007，合并前
- 环境: GitHub Actions Linux 工作区
- 复现方法: `cargo test` 进入 `unsubscribe_and_shutdown_release_queues_without_keeping_threads`
- 证据: [Linux 失败](https://github.com/zemeng5208/winstrata/actions/runs/45982561210/job/140450010980)。`live_threads` 已经是 0，汇合后立刻仍有一个线程号带有该调度器的名称。同一提交的 Windows 工作区检查通过。
- 根因: 检查把汇合后立刻仍带调度器名称的线程号当成存活线程。后来的修复记录每个线程的启动时间，并最多等待两秒让内核删除任务项。没有证据表明存在更深的调度器泄漏。
- 影响: Linux 工作区检查失败。该提交的合并策略评估通过。
- 修复计划: 计划 007 合并前已实现。本记录不改那段代码。
- 重测结果: 本机连续八次 `cargo test --locked -p winstrata-core --lib -- --test-threads=16` 通过，其中包括该测试。`0dceae00c8693cd84c6c061538206233622a27da` 上 GitHub 的 Workspace、Linux 和 Windows 检查成功。计划 007 合并提交 `3e0097a44f54d552662b39ab3621002ebce59505` 的主分支 CI 成功。
- 当前状态: 已解决

<a id="err-009"></a>

## ERR-009

- Error ID: ERR-009
- 发现时间: 2026-11-27，计划 012 期间 `53408d7e2ba450b5cacc15923c513f9fc9e1881b` 的 Windows 工作区作业
- 关联 PR: 计划 012，合并前
- 环境: GitHub Actions `windows-2022`
- 复现方法: `cargo test --locked --workspace` 进入 `writes_query_segments_index_and_capacity` 和 `Hybrid::create`
- 证据: Windows 错误 1305，“The revision level is unknown.”。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/45998553679/job/140504032301)。同一份 Rust 代码在 `dfe59001d1647d8093fe8a90881efdc9a397f045` 上通过。失败进程里其余混合存储创建都通过了。
- 根因: 记录到的原因是安全描述符修订无法读取。它不是 DACL 比较失败。那次读取为何失败一次，除此之外未知。
- 影响: Windows 工作区检查失败，因此 Workspace 检查失败
- 修复计划: 创建私有目录和重新读取描述符时，对错误 1305 最多重试四次。所有者和 ACE 拒绝检查保持不变。计划 012 合并前已实现。
- 重测结果: `5243b91d50948f89d92635adb7a02f169f89c54f` 通过全部 33 项 Windows Core 测试，包括原先失败的那一项
- 当前状态: 已解决

<a id="err-010"></a>

## ERR-010

- Error ID: ERR-010
- 发现时间: 2026-11-27，计划 012 期间 `b6481384b0796c1dccd526202613036cba346c69` 的 Windows 工作区作业
- 关联 PR: 计划 012，合并前
- 环境: GitHub Actions `windows-2022`
- 复现方法: `cargo test --locked --workspace` 进入 `hybrid::tests::measured_event_batch_round_trips` 和 `Hybrid::create`
- 证据: Windows 错误 1336，“The access control list (ACL) structure is invalid.”。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46021115653/job/140580685441)。同一进程里其余混合存储创建都通过了。Core 在这次失败处停止，内核和服务测试没有运行。
- 根因: 安全描述符读取在所有者和 ACE 比较之前返回 1336。所有者和 ACE 不符仍返回拒绝访问，并且不会重试。那次读取为何失败一次，除此之外未知。
- 影响: Windows 工作区检查失败。该头不是审查头。
- 修复计划: 同一次读取对 1305 和 1336 最多重试四次；错误如果持续存在，仍然返回。计划 012 合并前已实现。
- 重测结果: `31f15a72cc2ff4d63136caa8517dd64a448a0001` 通过，包括 `measured_event_batch_round_trips`
- 当前状态: 已解决

<a id="err-011"></a>

## ERR-011

- Error ID: ERR-011
- 发现时间: 2026-11-27，计划 009 期间 `83cd44377fd4588c7706a6f227ca6e819a7e177e` 和 `798b91ff5a394d6fec2820fe0142ecac873fcb35` 的 Windows 作业
- 关联 PR: 计划 009，合并前
- 环境: GitHub Actions `windows-2022`
- 复现方法: `cargo test --locked --workspace` 运行文件和注册表监视测试
- 证据: `83cd443` 上 Core 为 34 项通过、4 项失败。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46007410073/job/140533972873)。`798b91f` 上两项文件测试只看到 `gap:SourceFailure`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46008317408/job/140537032504)。
- 根因: 第一次失败把 `ReadDirectoryChangesW` 的字节数放在栈地址上，并用无法匹配转义反斜杠的 JSON 主体检查。第二次失败把内核完成状态写进随后被移动的 `OVERLAPPED`。记录的修复把重叠结构、字节数和缓冲区留在第一次调用使用的地址上。
- 影响: 两个头的 Windows 工作区检查都失败
- 修复计划: 计划 009 合并前已实现
- 重测结果: `565599ed4f6125fdfa737d4e83087027211879c2` 通过三项 Windows 文件和注册表测试
- 当前状态: 已解决

<a id="err-012"></a>

## ERR-012

- Error ID: ERR-012
- 发现时间: 2026-11-27，计划 013 期间 `62b7bc1dde69cd793373e48abcdd8891e2a5c022` 的 Windows 作业
- 关联 PR: GitHub PR #16，计划 013，审查头之前
- 环境: GitHub Actions `windows-2022`，版本 10.0.20348
- 复现方法: `cargo test --locked --workspace` 运行 `backup_and_restore_keep_ciphertext_integrity`
- 证据: 58 项 Core 测试通过，该测试失败。篡改包用默认 ACL 写出，私有文件检查返回 `PermissionDenied`，校验值还没有机会返回 `InvalidData`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46026990013/job/140600824049)。
- 根因: 篡改包没有使用真实备份所用的私有文件 ACL
- 影响: Windows 工作区检查失败，因此 Workspace 检查失败
- 修复计划: 用与真实备份相同的私有文件调用创建篡改包，测试仍然要求 `InvalidData`。合并前已实现。
- 重测结果: 审查头 `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd` 通过 59 项 Core 测试，包括该测试。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474)。
- 当前状态: 已解决

<a id="err-005"></a>
<a id="err-013"></a>

## ERR-005

- Error ID: ERR-005。ERR-013 是同一次缺陷，不是第二个错误。
- 发现时间: 2026-11-27T15:49:51Z
- 关联 PR: GitHub PR #16 的合并，计划 013，main `a2471d5fc13f0a307ee39d2629c454aea4537809`
- 环境: GitHub Actions `windows-2022`。运行器标签是 Windows Server 2022。它不是 Windows 10 或 Windows 11 客户端。
- 复现方法: 该 main 提交上的 WinStrata CI 在步骤 “Test the workspace on Windows” 中运行 `cargo test --locked --workspace`。测试套件在 `process::tests::real_process_tree_pid_lifecycle_and_dedup` 的 `core/src/process.rs:905` 恐慌，断言是 `has_event(&third, PROCESS_EXITED, pid, start)`。
- 证据: [Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605027762) 于 2026-11-27T15:49:51Z 完成，结论为失败。[Linux 作业](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605027316) 于 2026-11-27T15:49:30Z 成功。[Workspace 作业](https://github.com/zemeng5208/winstrata/actions/runs/46028223956/job/140605466118) 因 Windows 失败而失败。合并父提交为 `be5eb0d699ad0a7e6aab46df6f6bbbf3d912f8af` 与 `31f22d3f0f9d5ef0e9120f9ba6b75af868ce32a7`。第二父提交与 main 的文件树相同。它与审查头 `36b5cd688afa2f9690f4a634d0a4c57ec6eba7cd` 的唯一差别是 STATUS 记录，因此 Rust 测试代码与审查头相同。审查头的 Windows 作业通过了 59 项 Core 测试，所以该断言在那里没有失败。[审查头 Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46027463216/job/140602443474)。同一文件树在 `31f22d3` 上也通过了。[稍后的审查头 Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46027962309/job/140604132924)。失败日志没有包含那次采样。
- 根因: 未知。断言失败了。同一测试代码在几分钟前的审查头上通过，因此失败可能是间歇性的。这种可能不是根因，也不关闭本错误。采样被截断，或 PID 仍然被列出但没有正的启动时间，都会抑制 `process.exited`。这次运行属于哪一种，没有被记录下来。
- 影响: main `a2471d5` 上已确认的 CI 失败。Workspace 检查失败。那次运行不能把 [REQ-06.02](../../roadmap/REQUIREMENTS.md) 标成已验收。计划 052 是指定的产品修复。计划 051 不修改该测试。计划 007 的线程释放失败是 [ERR-016](#err-016)。
- 修复计划: 计划 052 保留退出断言，并等到完整采样不再包含该实例，或该实例被另一个启动时间替换。它不把缺失事件当成成功。所有者将该计划合并为 `004974215e239f96160b47d3eef40a84c316e802`。计划 051 不修改 `core/src/process.rs`，也不修改该测试。
- 重测结果: 合并提交 `004974215e239f96160b47d3eef40a84c316e802` 的 Windows 工作区检查通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46036724064/job/140633882007)。该提交的 Linux 和 Workspace 检查也通过。先前失败的根因仍然未知。
- 当前状态: 已解决

<a id="err-014"></a>

## ERR-014

- Error ID: ERR-014
- 发现时间: 2026-11-27，计划 006 期间，候选 `b3f56ab` 之前。失败提交的 SHA 未知。
- 关联 PR: GitHub PR #7，计划 006
- 环境: Windows，替换配置期间。作业 URL 未知。
- 复现方法: 在共享祖先上持有长期锁时替换配置。失败候选的精确命令未知。
- 证据: 计划 006 的记录说，较早候选在替换配置时遇到 Windows 共享冲突，共享祖先上的长期锁还影响同级目录更名。没有保存失败 SHA 或作业 URL。
- 根因: 会话持有的锁挡住了替换和同级更名。会话现在只在操作之间持有定位锁文件。
- 影响: 那些较早的 Windows 候选失败。后来记录的候选通过。
- 修复计划: 计划 006 合并前已实现
- 重测结果: 候选 `b3f56ab` 在 Windows Server 2022 上通过 20 项 Core 测试。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/45976058358/job/140427947209)。本机 NTFS 回归确认私有目录保持固定，普通同级目录仍可改名。
- 当前状态: 已解决

<a id="err-018"></a>

## ERR-018

- Error ID: ERR-018
- 发现时间: 2026-11-27，计划 017 期间 `df34c741e80d02e711dc97b8b8eeec34eae05f24` 的 Windows 工作区作业
- 关联 PR: GitHub PR #28，计划 017，合并前
- 环境: GitHub Actions `windows-2022`。运行器标签是 Windows Server 2022。它不是 Windows 10 或 Windows 11 客户端。
- 复现方法: `cargo test --locked --workspace` 进入 `scope::tests::foreign_profiles_and_unselected_types_stay_out`、`scope::tests::registry_process_and_interface_choices_are_explicit` 和 `onboarding::tests::baseline_scope_pause_history_and_loss_stay_distinct`
- 证据: [Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706127654)。`admits_file` 和 `admits_process` 拒绝了 `std::env::temp_dir()` 下的路径。`build_baseline` 随后返回 `a full snapshot needs at least one entry`。同一提交的 Linux 工作区检查通过。[Linux 作业](https://github.com/zemeng5208/winstrata/actions/runs/46058310468/job/140706126963)。
- 根因: 运行器的临时目录位于当前用户的配置目录内，Windows 用与 `USERPROFILE` 解析出的所有者不一致的 8.3 短路径写出该目录。范围过滤把当前用户自己的目录当成了其他用户的私有配置目录。
- 影响: Windows 工作区检查失败，因此 Workspace 检查失败。该配置目录下的选定基线无法保存。
- 修复计划: 比较当前配置目录的长路径和 8.3 短路径，并展开候选路径上已经存在的祖先。其他用户的私有配置目录仍然排除。所选范围没有匹配文件时保存基线对象，不写空快照。测试没有改弱。
- 重测结果: `f4c95f2d0e0077d765ede17278348a679c75e165` 的 Windows 工作区检查通过。拉取请求作业检出合并提交 `5d8e81711740c84fab7d32bdc5270a5cdd5e89aa`。父提交是 `ad10523d81870d106eeef553a426beeb250e94ff` 和 `f4c95f2d0e0077d765ede17278348a679c75e165`，文件树 `89b473da381c91a748bfa01e025b394650d87326` 与该头相同。Windows Server 2022 运行 `cargo test --locked --workspace`，通过 66 个 Core 测试，包括上面三项，以及 24 个内核测试、14 个协议库测试、2 个协议集成测试、1 个实时系统事件测试、1 个 Windows 语言测试、5 个运行时生命周期测试、7 个服务测试和 5 个桌面测试。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/46059119581/job/140708786928)。该头的 Linux 工作区检查和 Workspace 检查也通过。这次作业是 Windows Server 2022，不是 Windows 10/11 客户端，也不是 WebView2 会话。
- 当前状态: 已解决

<a id="err-023"></a>

## ERR-023

- Error ID: ERR-023
- 编号: 计划 022 占用 ERR-020 和 ERR-021。开放的计划 027 分支占用 ERR-022。这项脉冲缺陷是 ERR-023。
- 发现时间: 2026-11-27T21:04:07Z
- 关联 PR: GitHub PR #33，计划 024，头 `a2606194d44534b1e9f0791711e5fc93c6c1704f`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022
- 复现方法: `cargo test --locked --workspace` 进入 `counters_history_and_unsupported_readings_survive_pause_and_disable`
- 证据: CPU 和内存已经测得之后，采样文档的 `store` 是 `failed`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46067628416/job/140736681773)。该头的 Linux 工作区检查通过。已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 022 must merge before plan 024”。该顺序结果是预期的，不是这项缺陷。
- 根因: `commit_plugin_metrics` 把规范化后的状态路径传给 `Anchor::open`。Windows 上这条路径以 `\\?\` 开头，而锚点只接受盘符路径，因此每次指标提交都失败。
- 影响: Windows 上的历史仍留在私有文件里，计划 012 的序列没有写入。Windows 工作区检查失败，因此 Workspace 检查失败。
- 修复计划: 打开锚点前去掉规范化路径上的 `\\?\` 盘符前缀。目录形状检查保留。脉冲观测测试保留。
- 重测结果: 在 `c827132aa9d072a0239594d12729e53c2ec81eff` 上，Windows Server 2022 的 `cargo test --locked --workspace` 通过，包括 `counters_history_and_unsupported_readings_survive_pause_and_disable`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171555)。该头的 Linux 工作区检查和 Workspace 检查也通过。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738171180) · [Workspace](https://github.com/zemeng5208/winstrata/actions/runs/46068088739/job/140738791133)。该头已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 022 must merge before plan 024”。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46068086984)。该顺序结果是预期的，不是这项缺陷。这份较晚的记录只是写下该重测，所以它自己的四项门禁不是那些结果。
- 当前状态: 已解决

<a id="err-026"></a>

## ERR-026

- Error ID: ERR-026
- 发现时间: 2026-11-28，在 main `4f257ae` 之后的 Windows 11 本机实测期间
- 关联 PR: 计划 054，分支 `pr/054-windows11-remediation`（来源行为源自计划 015）
- 环境: Windows 11 家庭中文版 x64（10.0.26200，内部版本 26200，普通未提权用户），`PATH` 上带项目 venv 启动器的 Python 3.12，Node.js 24.22.3
- 复现方法: `. .\.winstrata\env.ps1; cargo test --locked -p winstrata-runtime --test languages_windows`
- 证据: `windows_language_plugins_enforce_the_container_boundary` 在 Windows AppContainer 启动阶段先因递归遍历宿主运行时目录（宿主 `site-packages` 超过 20,000 项）报 `isolation_unavailable: sandbox grant exceeded the file limit`；收窄运行时授权后，Python 启动时在 `stderr.log` 报 `No pyvenv.cfg file`。此外，对象析构时未撤回已授出的 AppContainer SID ACE，会在共享运行时目录残留权限项。
- 根因: (1) `grant_tree` 对 Python/Node 安装前缀做全量递归遍历，触发 20,000 文件上限并暴露宿主 `site-packages`；(2) `cfg!(windows)` 下直接启动 `.winstrata/venv/Scripts/python.exe` 会运行 venv 重定向启动器，在仅允许 1 个活动进程的作业对象及无法访问外层 `.winstrata/venv/pyvenv.cfg` 的 AppContainer 内失败；(3) `Profile`/`Guard` 析构时未调用撤权，且 `walk_grant` 未仅针对 `SE_DACL_PROTECTED` 后代节点补授。
- 影响: 在存在完整宿主扩展树或项目 venv 在 `PATH` 靠前位置的 Windows 11 主机上，Python 语言插件无法在 AppContainer 中启动，且失败测试会在运行时目录残留 AppContainer SID ACE。
- 修复计划: 在 `core/src/plugins/sandbox.rs` 和 `core/src/plugins/language.rs` 中，于 `Toolchain::bind` 在 `cfg!(windows)` 下解析 `sys._base_executable`；用非继承的顶层/标准库前缀授权替代全量目录树遍历（`grant_python_prefix` 跳过 `site-packages` 和 `__pycache__`，`grant_node_prefix` 跳过 `node_modules` 等子目录）；`walk_grant` 仅对 `SE_DACL_PROTECTED` 节点单独补授；并在析构时调用 `revoke_all` 撤回全部已授出 ACE。已在分支 `pr/054-windows11-remediation`（`78126971cc4b18ef08f9285dc10d04842becd598`）实现；其中跳过 `Lib\__pycache__`、遍历非运行时标准库目录以及对非继承前缀/标准库目录调用会触发子树重传播的 `SetNamedSecurityInfoW` 所引入的 Windows Server 2022 CI 超时回归已另行登记并在 [ERR-029](#err-029) 修复。
- 重测结果: 在 Windows 11（`78126971cc4b18ef08f9285dc10d04842becd598`）及 `RUSTFLAGS="-Dwarnings"` 下 `cargo test --locked -p winstrata-runtime --test languages_windows` 通过 2/2 项测试（`windows_language_plugins_enforce_the_container_boundary` 与 `declared_windows_node_and_python_match_project_pins`），验证了本地与目录模块加载、宿主文件读取拒绝、TCP 拒绝、HKCU 注册表访问拒绝、`cmd.exe` 子进程拒绝、私有文件保留、`tasklist` 确认退出以及 `icacls` 确认无 `S-1-15-2-*` 残留。在 Windows Server 2022 CI（`78126971cc4b18ef08f9285dc10d04842becd598`）上 `languages_windows.rs:208` 发生超时，后续修复与 Server 2022 复测见 [ERR-029](#err-029)。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 解决（Server 2022 回归跟踪见 [ERR-029](#err-029)）

<a id="err-028"></a>

## ERR-028

- Error ID: ERR-028
- 发现时间: 2026-11-28，计划 054 扩展 `languages_windows.rs` 期间
- 关联 PR: 计划 054，分支 `pr/054-windows11-remediation`（来源行为源自计划 015）
- 环境: Windows 11 家庭中文版 x64（10.0.26200，内部版本 26200，普通未提权用户），线程位于 `WinSta0\exebox-*` 桌面（`(A;;CCDTCRRC;;;AC)`），零能力 AppContainer，Node.js 24.22.3（`win-x64`）
- 复现方法: 通过 `spawn_windows` 在零能力 AppContainer（`S-1-15-2-*`）内启动 JavaScript/TypeScript 插件（`node.exe` 24.22.3），或在同一容器内执行独立 `node.exe -e "process.exit(42)"` 探针
- 证据: `host.enable("fixture.jswin")` 在首次 IPC 帧读取失败，报错 `unavailable: failed to fill whole buffer`，`stderr.log` 为 0 字节。独立 PowerShell/C AppContainer 探针显示 `node.exe`、`user32`、`ole32`、`shell32` 均返回退出码 `0xC0000142`（`STATUS_DLL_INIT_FAILED`），而 `kernel32`、`crypt32`、`winmm`、`dbghelp` 正常返回 `42`。`dumpbin /dependents` 确认 `node.exe` 静态导入 `USER32.dll`、`SHELL32.dll` 与 `ole32.dll`，而 `python.exe` / `python312.dll` 仅导入 `KERNEL32.dll`、`ADVAPI32.dll`、`WS2_32.dll`、`bcrypt.dll` 与 `VERSION.dll`。线程桌面 SDDL 显示 `ALL APPLICATION PACKAGES`（`AC`）仅获 `CCDTCRRC`。
- 根因: `node.exe` 静态链接了 `USER32.dll` / `SHELL32.dll` / `ole32.dll`，当继承的 Window Station / Desktop DACL 未授予 `AC` 所需的桌面创建/写入权限时（在受限执行桌面及非交互式 Session 0 服务桌面均适用），这些 DLL 的初始化会在零能力 AppContainer 内以 `STATUS_DLL_INIT_FAILED`（`0xC0000142`）失败。
- 影响: 在继承桌面 DACL 未授予 `AC` 完整 `USER32.dll` 初始化权限的 Windows 主机或会话下，JavaScript 和 TypeScript 语言插件无法完成进程初始化。Python 语言插件不受影响并正常通过。
- 修复计划: 058 为每个 Node 进程分配独立桌面并保留宿主校验的模块路径。创建子进程期间持有桌面、标准流句柄列表及零能力令牌，进程加入单进程作业后再恢复。
- 重测结果: Windows 11 26200 的五项 `languages_windows` 测试均通过。两种 SDK 在普通与受限宿主桌面并发运行，实际通过 IPC、权限拒绝和退出检查。见[第二阶段核对](../STATUS.md#phase-2-review)。
- 当前状态: 已在 Windows 11 和 PR #46 合并候选 0386115 验证修复。[Windows Server 2022 回归](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174)。

<a id="err-029"></a>

## ERR-029

- Error ID: ERR-029
- 发现时间: 2026-11-28T14:26:37Z
- 关联 PR: GitHub PR #41，计划 054，分支 `pr/054-windows11-remediation`，头 `78126971cc4b18ef08f9285dc10d04842becd598`（与 `main` `27585604b198e663ee8fd542dac3db0cf7036e26` 的合并提交 `eed0a6d36633d8ba540e163fb912ba350e488e20`）
- 环境: GitHub Actions `windows-2022`（`Windows Server 2022 Datacenter 10.0.20348`，运行器镜像 `20261123.376.1`，双核虚拟机，Python 3.12 位于 `C:\hostedtoolcache\windows\Python\3.12.x\x64`）
- 复现方法: `cargo test --locked --workspace` 执行至 `runtimes/tests/languages_windows.rs:208` 的 `windows_language_plugins_enforce_the_container_boundary`（`host.call("fixture.pywin", "probe.pywin", "net x").unwrap()`）
- 证据: [Windows 作业 141008171830](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171830) 在同一测试已完成 `declared_windows_node_and_python_match_project_pins`、`host.enable("fixture.pywin")`（`ping`）、`module localmod`、`module sharedmod` 与 `read <secret>` 后，在 `runtimes\tests\languages_windows.rs:208:14` 因 `PluginError { code: "unhealthy", detail: "plugin timed out" }`（`core/src/plugins/process.rs:29` 的 `EXCHANGE_WAIT = 3s`）panic。[Linux 作业 141008171643](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008171643) 通过；[Workspace 作业 141008609927](https://github.com/zemeng5208/winstrata/actions/runs/46154540382/job/141008609927) 因 Windows 失败而失败；`winstrata/merge-policy`（[运行 46154540324](https://github.com/zemeng5208/winstrata/actions/runs/46154540324)）报告预期的所有者策略确认要求。48 分钟前在同一运行器镜像 `20261123.376.1` 的 `main` `27585604b198e663ee8fd542dac3db0cf7036e26`（[Windows 作业 140995841213](https://github.com/zemeng5208/winstrata/actions/runs/46150489623/job/140995841213)）及此前连续 25 次以上的 `windows-2022` 运行中，`languages_windows.rs` 均在 `9.8s–13.3s` 内通过。
- 根因: 由 [ERR-026](#err-026) 在 `core/src/plugins/sandbox.rs` 中的沙箱权限修改引入确认回归，并在 `windows-2022` 双核虚拟机的 `C:\hostedtoolcache` ACL、WFP 环回过滤及 I/O/Defender 争用下暴露：(1) `grant_python_prefix` 跳过了 `Lib\__pycache__`；不同于 `C:\Program Files`，`C:\hostedtoolcache\windows\Python\3.12.x\x64` 默认不带 `ALL APPLICATION PACKAGES`（`S-1-15-2-1`）访问控制项，导致零能力 AppContainer 内的 Python 对顶层标准库预编译 `.pyc`（`socket.cpython-312.pyc`、`selectors.cpython-312.pyc`、`enum.cpython-312.pyc` 等）全部遭遇 `ERROR_ACCESS_DENIED` 并退回运行时读取与实时编译 `.py` 源码；(2) `grant_one` 与 `revoke_all` 对 `prefix` 和 `Lib` 的非继承目录授权（`grfInheritance = 0`）仍调用 `SetNamedSecurityInfoW`，触发 Win32 `ntmarta` 遍历整棵目录树并向全部后代（含 `Lib\site-packages`）重传播既有 `(OI)(CI)` ACE，同时 `grant_python_prefix` 还对 `Lib\test`、`idlelib`、`tkinter`、`turtledemo`、`ensurepip`、`venv` 约 5,600 个非运行时文件执行 `grant_tree`，在 `CreateProcessW` 前夕批量改写数万条 NTFS 安全描述符并使 `WdFilter.sys`（`MsMpEng.exe`）扫描缓存失效；(3) 零能力 AppContainer 下 Windows WFP（`FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4` 的 `AppContainerLoopback`）对环回 `connect(("127.0.0.1", 9))` 静默丢包而不发 TCP RST，必然耗满 `sock.settimeout(1)` 的整 `1.0s`，叠加惰性 `import socket`（首次加载 `_socket.pyd`、`select.pyd`、`mswsock.dll` 的同步 Defender `SEC_IMAGE` 扫描及无 `.pyc` 源码编译）在双核 `windows-2022` 虚拟机上突破 `EXCHANGE_WAIT = 3.0s` 上限；而 Windows 11 家庭版（`10.0.26200`）本机凭借物理 NVMe 磁盘、热扫描缓存与充足算力将额外开销掩盖在数十毫秒内。
- 影响: `windows_language_plugins_enforce_the_container_boundary` 在 Windows Server 2022 CI 的 `runtimes/tests/languages_windows.rs:208` 超时失败，导致 `Windows workspace checks` 与 `Workspace checks` 失败并阻断 PR #41（`PR 054`）。
- 修复计划: 保持 `EXCHANGE_WAIT = 3s`、`sock.settimeout(1)`、零 AppContainer 能力、单活动进程作业对象、宿主 `site-packages` 隔离、私有 DACL 校验及既有测试断言全部不变。在 `core/src/plugins/sandbox.rs` 中：(1) 当 `inheritable && path.is_dir()` 为假时，改用 `CreateFileW`（`FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`）+ `GetSecurityInfo` + `SetEntriesInAclW` + `SetKernelObjectSecurity`（保留 `SE_DACL_PROTECTED` 与 `SE_DACL_AUTO_INHERITED`）仅更新单对象 DACL，杜绝 `prefix` 与 `Lib` 触发 `ntmarta` 递归子树重传播；(2) 恢复对 `Lib\__pycache__` 的只读执行授权使预编译标准库 `.pyc` 在 `python -s -B -E` 下直接加载，同时继续排除 `site-packages` 并跳过非运行时标准库目录（`test`、`tests`、`idlelib`、`tkinter`、`turtledemo`、`ensurepip`、`venv`）；(3) 当 `ALL APPLICATION PACKAGES`（`S-1-15-2-1`）已覆盖 `FILE_GENERIC_READ | FILE_GENERIC_EXECUTE`（含 `Program Files` 拆分 ACE 布局）时跳过冗余只读 DACL 写入；(4) 通过 `ACL_LOCK` 串行化前缀 DACL 读改写，并在 `core/src/plugins/sandbox.rs` 增加 Windows SDDL 单元测试，在 `runtimes/tests/languages_windows.rs` 增加真实 AppContainer 回归测试 `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets`。
- 重测结果: 在头 `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec`（运行 `46178533505`）上，`windows-2022` 的 `Windows workspace checks` 于 `2026-11-28T18:58:21Z` 成功（[Windows 作业 141082630472](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630472)）：`winstrata-core` 中的 `plugins::sandbox::windows::tests::python_prefix_grants_bytecode_skips_site_packages_and_preserves_auto_inheritance` 与 `plugins::sandbox::windows::tests::existing_all_application_packages_acl_skips_redundant_dacl_writes` 通过，`runtimes/tests/languages_windows.rs` 全部 3/3 项测试（`declared_windows_node_and_python_match_project_pins`、`windows_language_plugins_enforce_the_container_boundary` 与 `windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets`）在 `3.55s` 内通过。同一头的 `Linux workspace checks`（[作业 141082630282](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141082630282)）与 `Workspace checks`（[作业 141083102888](https://github.com/zemeng5208/winstrata/actions/runs/46178533505/job/141083102888)）同样成功；`winstrata/merge-policy`（[运行 46178531135](https://github.com/zemeng5208/winstrata/actions/runs/46178531135)）仅报告预期的所有者策略确认要求。
- 当前状态: 已在分支 `pr/054-windows11-remediation` 解决（已在 `windows-2022` 头 `7263b0f99d4a63b6490d03c7c3c3e0ce2bef5fec` 实测通过）

<a id="err-031"></a>

## ERR-031

- Error ID: ERR-031
- 发现时间: 2026-11-29T13:45Z，PR 032 本地 Windows 11 实测期间
- 关联 PR: PR 032（`pr/032-strata-disk`），修复 `core/src/platform/windows.rs` 既有实现
- 环境: Windows 11 家庭中文版 x64（`10.0.26200`，普通未提权用户）
- 复现方法: `cargo test --locked -p winstrata-strata-disk` 执行 `budget_warnings_pause_gap_hybrid_persist_and_locked_vault` 并调用 `Core::plugin_workspace_footprint` -> `Anchor::open` / `Anchor::open_child`
- 证据: `disk.observe`（`{"persist":true}`）超出 4 次 `retry_unknown_revision` 重试后仍报 `os error 1305`（`修订级别未知。`）。
- 根因: `core/src/platform/windows.rs` 中 `Anchor::open_child` 先将 `access.as_ref().map_or(null(), |sd| sd.descriptor().cast())` 存入 `OBJECT_ATTRIBUTES`，随后在 `if let Some(access) = access { access.verify(...)?; }` 中按值移动并提前析构 `PrivateAccess`（调用 `LocalFree` 释放 `SecurityDescriptor`），紧接着后续 `open(FILE_OPEN, FILE_SHARE_READ | FILE_SHARE_WRITE)` 调用 `NtCreateFile` 时读取已释放的描述符内存。
- 影响: 在 Windows 上打开私有子目录锚点时，堆重用可能间歇导致 `ERROR_UNKNOWN_REVISION`（`1305`）或 `ERROR_INVALID_ACL`（`1336`）失败。
- 修复计划: 在 `core/src/platform/windows.rs` 将其改为借用 `if let Some(access) = &access` 以确保 `PrivateAccess` 生命周期覆盖整段 `Anchor::open_child`，并在 `Core::write_plugin_private` 中使用 `drive_path` 去除 `\\?\` 规范化前缀。
- 重测结果: Windows 11 本机在 `RUSTFLAGS="-Dwarnings"` 下复测 `cargo test --locked -p winstrata-strata-disk -- --nocapture`（3/3 单元 + 3/3 集成）与 `cargo test --locked -p winstrata-runtime --test lifecycle`（5/5）全部通过；随后 PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75` 的 GitHub Actions `windows-2022`（[运行 46274462593 / 作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)）亦通过全部 81/81 `winstrata-core`、3/3 `winstrata-strata-disk` 与 5/5 `lifecycle` 测试。
- 当前状态: 已在分支 `pr/032-strata-disk` 解决（已完成 Windows 11 本机与 `windows-2022` PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75` 双重实测）。

<a id="err-034"></a>

## ERR-034

- Error ID: ERR-034
- 发现时间: 2026-12-11 14:24 +08:00
- 关联 PR: 计划 058，基于 `8bdba92`。见[全局登记](../ERRORS.md)。
- 环境: Windows 11 x64 内部版本 26200，Node 24.22.3，零能力 AppContainer，项目 SDK 位于 D 盘。
- 复现方法: 在 USER32 能初始化的桌面上，以原有 Windows 启动路径运行 `windows_node_plugins_start_together_and_enforce_isolation`。
- 证据: `fixture.jswin` 在首帧回复前退出，Node 标准错误报告 `realpathSync` 对卷根目录执行 `lstat` 时返回 `EPERM`。
- 根因: Node 对入口求真实路径时逐级读取授权范围之外的父目录。故障发生在 DLL 初始化后，独立于 [ERR-028](#err-028)。
- 影响: 即使桌面可用，JS/TS 插件仍可能启动失败。
- 修复计划: 058 为每个 Node 进程分配独立桌面并保留宿主校验的模块路径。创建子进程期间持有桌面、标准流句柄列表及零能力令牌，进程加入单进程作业后再恢复。
- 重测结果: Windows 11 26200 的五项 `languages_windows` 测试均通过。两种 SDK 在普通与受限宿主桌面并发运行，实际通过 IPC、权限拒绝和退出检查。见[第二阶段核对](../STATUS.md#phase-2-review)。
- 当前状态: 已在 Windows 11 和 PR #46 合并候选 0386115 验证修复。[Windows Server 2022 回归](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174)。

<a id="err-035"></a>

## ERR-035

- Error ID: ERR-035
- 发现时间: 2026-12-11 14:41 +08:00，计划 058 自查期间
- 关联 PR: 058，Windows 语言进程启动。见[全局登记](../ERRORS.md)。
- 环境: Windows 11 x64 26200，普通用户。
- 复现方法: 创建由测试持有的 AppContainer 配置文件，再用相同名称请求两次。
- 证据: 基线代码在创建失败后一律按请求名称调用 `DeleteAppContainerProfile` 并重试。修复后，两次重名请求均返回 `0x800700b7`。
- 根因: 失败路径错误地假定自己拥有已有配置。使用 PID 与秒内时间生成名称也可能重名。
- 影响: 名称冲突时，后续启动可能删除其他启动实例的配置。
- 修复计划: 每次启动生成独立 GUID，创建错误直接返回，仅清理由本次调用成功创建的配置。
- 重测结果: `existing_appcontainer_profile_remains_owned_by_its_creator` 已在 Windows 11 通过。
- 当前状态: 已在 Windows 11 和 PR #46 合并候选 0386115 验证修复。[Windows Server 2022 回归](https://github.com/zemeng5208/winstrata/actions/runs/48731159098/job/149800562174)。

<a id="err-048"></a>

## ERR-048

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 013, 017，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

有限保留期会阻断加密，非法输入可能变成永久保留。输入 30 天、跳过启动设置并启用加密，策略已成为第一笔提交。输入“30天”时数值转换失败，序列化成 JSON null。

提交前校验整天数。先在引导记录中保存选择，在加密或明确跳过后应用。保留首笔记录检查。

已在 [059](../STATUS.md#pr-059) 修复并复测。界面拒绝“30天”、零、小数和越界值。启用及跳过加密均能在重启后保留 30 天，五类策略一致。中断后必须使用原口令。

<a id="err-049"></a>

## ERR-049

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 017，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

启动被拒绝后会话仍进入实时状态。重启加密工作区，未解锁时点击实时监控。宿主报错却显示 live，原因是写入模式标记前就切换了状态。该现象不足以证明采集了数据。

先检查引导与锁定状态。启动或恢复标记保存失败时释放刚启动的采集器。

已在 [059](../STATUS.md#pr-059) 修复并复测。重启后直接请求得到 HTTP 400，状态停在 stopped，标记为空。锁定时恢复仍保持暂停。正确解锁后实时、暂停、恢复、历史、停止均通过。

<a id="err-050"></a>

## ERR-050

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 013, 017，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

仪表盘自动刷新推迟保险库锁定。将自动锁定设为 6 秒，启动并停止后不再操作。7.8 秒后仍能看到两条标记。日志回放和标记读取都被当成了用户操作。

从回放开始就对轮询执行相同锁定检查，并禁止轮询续期。

已在 [059](../STATUS.md#pr-059) 修复并复测。每两秒刷新、六秒超时的会话在 7.8 秒时已锁定，两条标记均隐藏。Core 测试验证解锁后可重新读取。

<a id="err-051"></a>

## ERR-051

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 012, 013，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

回放被拒绝时可能截短加密历史。在一次性工作区内，打开工作区后、回放首条记录前锁定共享密钥。恢复逻辑将所有读取错误当作损坏的尾部，244 字节日志只剩 12 字节文件头。

复用尚未合并的 [PR #47](https://github.com/zemeng5208/winstrata/pull/47) 在 1911c18 的错误分类。截断前返回访问错误，解锁后核对原始字节和对象。

已在 [059](../STATUS.md#pr-059) 修复并复测。Core 回归逐字节核对拒绝回放后的日志，并在解锁后成功读取原加密对象。

<a id="err-055"></a>

## ERR-055

2026-12-11 UTC，计划 [059](../../roadmap/PLAN.md#pr-059) 复核 017，基线 `7652bdf`，Debian 13 x86_64 普通用户。[全局登记](../ERRORS.md)

保存批量插件意向会清掉单独选择的救援意向。先单独选择救援，再保存普通插件清单。Core::opt_in 无条件把单独的选项改为 false，导致意向丢失，不涉及授予权限。

救援意向仅由 set_rescue_opt_in 单独修改。批量请求仍拒绝救援插件，引导过程不启动插件。

已在 [059](../STATUS.md#pr-059) 修复并复测。单独选择后批量保存仍保留意向，救援未进入批量列表，零插件启用。Core 验证单独关闭和拒绝批量救援。

<a id="err-056"></a>

## ERR-056

2026-12-11 UTC 在 [059](../../roadmap/PLAN.md#pr-059) 复核 030 时发现，Debian 13 x64 普通用户。[全局登记](../ERRORS.md)

在已选工作区连续查询 20 次相同状态，告警文件被重写 20 次。`notice` 每次都序列化、同步并替换文件，无待处理告警时写入计数中位数仍达 80 KiB。改为每次测量实际用量，仅在阈值或告警状态变化时持久化。

已在 [059](../STATUS.md#pr-059) 修复并复测。连续 20 次读取未产生数据写入。回归测试核对修改时间不变，另验证真正越过阈值时告警持久化并能跨重启保留。

<a id="err-036"></a>

## ERR-036

- Error ID: ERR-036
- 发现时间: 2026-12-11，PR #46 Windows 进程生命周期复核期间。
- 关联 PR: 计划 058，Windows 语言进程启动和退出。见[全局登记](../ERRORS.md)。
- 环境: Windows 11 x64 26200，普通用户。
- 复现方法: 启动一个通过管道报告已就绪的本机进程，请求终止后立即读取退出码并轮询内核进程句柄，再等待同一句柄。
- 证据: 24 次均在已能读到退出码时观察到句柄仍未发出退出信号，随后 24 次等待均成功。[Win32 终止进程语义](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-terminateprocess)。
- 根因: 分配作业或恢复主线程失败时，新进程尚未交由守卫管理。失败路径请求终止后直接返回，清理调用还可能覆盖原始 Windows 错误。强制终止的等待路径也曾直接读取退出码。
- 影响: 启动失败可能提前返回并释放隔离资源，此时系统仍在完成进程退出。
- 修复计划: 创建进程后立即由同一守卫持有挂起的进程、作业、桌面及 AppContainer 配置。先保存失败调用的错误，强制终止后等待进程句柄发出信号。
- 重测结果: Windows 11 上分别使分配作业和恢复主线程失败。两次都保留了原操作的 Windows 错误 6，测试拿回控制权时，通过独立句柄均观察到退出信号和退出码 1。
- 当前状态: 已在 Win11 修复，并在候选 2e8d20b 的全部 247 项 Windows 测试中验证。[Server 2022 作业](https://github.com/zemeng5208/winstrata/actions/runs/48733594670/job/149808504203)。

<a id="err-039"></a>

## ERR-039

- 2026 年 12 月 11 日在 [PR #47](https://github.com/zemeng5208/winstrata/pull/47) 首轮双平台候选检查通过后发现，分支头为 9de0926。所有者批准在 033 内修复共享提交和恢复逻辑。
- Windows 11 x64 26200 普通用户先打开 Core 存储，再让已启用的核验插件检查本地文件，最后通过原 Core 句柄提交指标。提交报告成功，重开后查询返回空数组，应当读到时间 1、值 7 的样本。同轮另四项宿主测试通过。复现使用独立临时工作区。
- 不同句柄沿用各自打开时的日志序号和分段末尾，后写入的提交可能重复使用序号，恢复时便丢弃重复尾部。创建文件或长度校验失败时，旧回滚逻辑还可能修改本次根本没有写入的文件。
- Core 以用户工作区的私有系统文件锁串行化提交和恢复。日志文件标识或长度变化时刷新索引，追加前检查保险库密钥代次。回滚只撤销当前写入。备份和恢复共用此锁。StrataTrust 在同一写事务内读取并更新基线。
- Windows 11 复测重开后同时读回原指标与核验记录。四个独立打开的写入端提交了 20 个不同对象，重开后逐个读回。延迟返回的旧核验保留了自己的哈希，最新基线仍正确。沿用现有日志与保险库存储格式。[存储设计](../../architecture/CORE-STORAGE.md) · [全局错误台账](../ERRORS.md) · [宿主测试](../../architecture/TRUST.md)。

<a id="err-041"></a>

## ERR-041

2026 年 12 月 11 日，PR #47 的 Windows 11 保护回归用例尝试从同一定位目录同时打开两个 Core 会话，session.lock 返回 WouldBlock，测试未进入换钥步骤。同轮其余五项保护测试通过。已改为保留存储句柄、真正关闭并重启 Core，然后轮换密钥，分别验证空库和已有记录的加密库拒绝陈旧写入。沿用原有单会话约束。更正后六项保护测试全部通过，且重开能读回新提交。已在 033 解决。[全局错误台账](../ERRORS.md)。

<a id="err-042"></a>

## ERR-042

12 月 11 日 08:24 UTC，PR #47 测试合并提交 0875848 的 Windows Server 2022 和 Ubuntu 24.04 作业均发现此问题。failed_segment_preconditions_preserve_the_existing_file 使用普通文件写入创建分段，继承了运行器的默认权限。私有分段打开逻辑先返回 PermissionDenied，未进入本应返回 InvalidData 的长度检查。测试现通过生产代码的 create_private 创建样本，继续断言相同的错误以及原始字节完整保留。生产权限检查保持原样。[Windows 首次失败](https://github.com/zemeng5208/winstrata/actions/runs/48744397339/job/149844284062) · [Linux 首次失败](https://github.com/zemeng5208/winstrata/actions/runs/48744397339/job/149844284570) · [候选复测](https://github.com/zemeng5208/winstrata/pull/47/checks) · [全局台账](../ERRORS.md)。

a638a21 的 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846372294) 和 [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/48745020834/job/149846371864) 均通过原有两项回滚断言。

<a id="err-045"></a>

## ERR-045

2026 年 12 月 11 日在 Windows 11 x64 验证 PR #47 共享日志重放时发现。在临时加密工作区提交多类记录，确认清理包含一个对象的分段，然后轮换密钥，系统返回错误 2（NotFound）。日志保留了已确认删除分段的历史引用，换钥时却尝试逐一重新打开。现根据已恢复的提交长度跳过明确标记为已清理的分段，并核对每个保留分段。回归成功换钥，重开后确认对象仍已删除，并读回保留指标（时间 10、值 5）。七项保护测试全部通过。[全局台账](../ERRORS.md) · [既有崩溃恢复限制](../OPEN_ITEMS.md#oi-008)。

<a id="err-058"></a>

## ERR-058

2026-12-11 23:13 UTC，Debian 13 x64，草稿 #47，`1911c18` 与 `c40e1bf` 集成。[全局登记](../ERRORS.md) · [复测](../STATUS.md#pr-033-sync)

033 的写入器刷新逻辑把用户新打开存储也视为内部维护。提交并锁定保险库后，`a_lock_during_replay_preserves_the_encrypted_history` 仍能打开加密存储。现区分打开和维护，在打开前、回放过程中和修复前检查共享锁，并保留代次校验。复测确认日志逐字节不变，解锁后可恢复。旧后台写入器锁定时能提交，不能读出任一对象。

<a id="err-060"></a>

## ERR-060

2026-12-11，#47 的 `7284ac7` 在 [Ubuntu CI](https://github.com/zemeng5208/winstrata/actions/runs/48896436135) 运行 `independently_opened_writers_preserve_every_acknowledged_commit`，四个独立句柄同步后各写五个对象，其中一次提交返回 `WouldBlock`。没有证据显示已确认的数据丢失。两秒轮询期间，刚释放锁的写入方可以越过排队者。日志未能确定当时的 I/O 或调度延迟来源。

按已打开的私有锁文件身份排队，每个等待者使用独立条件变量。仅队首轮询系统锁。先关文件再通知下一位，取消时移除排队项。保留两秒总预算、私有文件检查与跨进程互斥。Debian 13 x64 上 `cargo test --locked --offline -p winstrata-core` 通过 93 项，覆盖排队顺序、超时移除和独立键。原四写入方回归额外通过 30 轮，重新打开后读回共 600 个已确认对象。两个 x64 目标的工作区检查均通过。[全局索引](../ERRORS.md)。

<a id="err-074"></a>

## ERR-074

- Error ID: ERR-074
- 发现时间: 2026-12-12 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50)
- 环境: Windows Server 2022 · [150417637694](https://github.com/zemeng5208/winstrata/actions/runs/48908535308/job/150417637694)
- 复现方法: 轮换密钥后迁移存储目录。
- 证据: c502e93 的 `password_rotation_and_migration_preserve_plaintext` 报错 33。新增 Linux 测试也复现了复制锁文件。
- 根因: 持有写锁期间迁移用第二个句柄读取源锁文件。
- 影响: 加密工作区可能无法迁移。
- 修复计划: 持有源锁直到发布新位置。传输和核验只排除通过校验的根目录空锁，保留嵌套同名文件，拒绝意外内容。
- 重测结果: 本地迁移 9 项通过，包含新增的先失败后通过回归。Windows MSVC 全目标检查通过。
- 当前状态: 已修复，原生复测结果见 PR

<a id="err-096"></a>

## ERR-096

- Error ID: ERR-096
- 发现时间: 2026-12-12 09:23:26 UTC
- 关联 PR: [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [OI-005](../OPEN_ITEMS.md#oi-005) · [全局记录](../ERRORS.md#err-096)
- 环境: Windows 11 25H2 x64 26200.9457，非管理员运行正式 GUI 和 Core。已主动阅读 AG-65 版本 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。
- 复现方法: 选择加密存储目录，进入实时监控，立即锁定后暂停，解锁查看历史。
- 证据: 首次及 09:24:10 UTC 再次操作均显示已暂停，却返回 HTTP 400 `storage is locked`，历史缺少暂停标记。新增 Core 回归在暂停处复现同一错误。
- 根因: 写缺口时重新打开存储，触发锁定后的读取门禁。此时暂停已停止采集，停止流程还会在写最后一条缺口前结束实时会话。
- 影响: 锁定期间可能丢失暂停、停止标记及对应的缺口事件。
- 修复计划: 仅为模式记录保留进入实时监控时打开的加密写入者，提交前核对目录、用户、工作区、会话密钥和代次。结束会话前写入最后一条缺口，即使失败也释放写入者。历史读取、新开会话和重启均保留原有解锁检查。
- 重测结果: Windows 定向调试版 50 项和新增发布版 2 项均通过，覆盖手动与空闲锁定、并发写入、拒绝读取与恢复采集、重启、错误口令、缺口读回及写入者释放。
- 当前状态: Core 已修复并复测，端到端验证见[全局记录](../ERRORS.md#err-096)。

<a id="err-098"></a>

## ERR-098

- **Error ID** · ERR-098
- **发现时间** · 2026-12-12 09:43:29 UTC
- **关联 PR** · [061](../STATUS.md#pr-061) · [#50](https://github.com/zemeng5208/winstrata/pull/50) · [全局记录](../ERRORS.md#err-098)
- **环境** · Windows 11 25H2 x64 26200.9457，非管理员桌面和独立本地工作区。已主动阅读 AG-65 版本 `5914428fec9d75fcb06fff69bd6d509efd24c44a`。
- **复现方法** · 保持 Pulse、Health、Budget、Filter 和 Script 运行，执行三种语言的脚本，确认删除一份测试日志，添加环回接口后开启 Net。暂停并恢复后切换历史模式。
- **证据** · 客户端开启 Net 及 09:44:53 UTC 切换历史时均返回 HTTP 400 和 Windows 错误 32。独立测试第 19 次开关失败，诊断复跑定位到 `MoveFileExW` 发布 `onboarding.json` 的步骤。保存存储设置也复现错误 32。
- **根因** · Core 只尝试一次替换控制文件。即使预检成功，替换时仍可能发生短暂共享冲突。持有冲突句柄的进程未知。
- **影响** · 插件选择可能未保存，模式可能在历史更新失败前已切换。存储错误可能导致 HTTP 连接断开且无响应。
- **修复计划** · 仅对 Windows 错误 32 和 33 有界重试，每次操作最多等待 504 毫秒。重试同一原子替换前核对固定目录、临时文件和原目标的身份。提交模式记录前检查引导文件，替换前释放旧句柄。记录成功后再暂停或进入历史模式，保留加密写入者机制，并向调用方返回存储错误。
- **重测结果** · 独立运行四轮，每轮启停 Net 30 次，其余五个进程号不变。读者持有 100 毫秒后释放，启用 Net 和切换历史均成功。持续占用返回错误 32，保留实时状态、进程号和原历史。释放后重试只产生一条历史标记。桌面插件 8/8、Core 引导 11/11、Trust 宿主 9/9 通过。
- **当前状态** · 本地已修复并复测。客户端实测及所有者确认关闭见[全局记录](../ERRORS.md#err-098)。

<a id="err-106"></a>

## ERR-106

- 2026-12-14 02:38 UTC 在计划 073、版本 `65afeb9` 的 [#79 Linux 检查](https://github.com/zemeng5208/winstrata/actions/runs/49199648230/job/151353935195) 发现。
- 真实 Pulse 集成测试首批后暂停，响应后文件计数从 6 变成 7。控制线程设置标志后立即确认，采集线程可能仍在采样或写入。界面会先于最终检查点显示暂停。
- 改为采集线程处理尾批并释放写入端后确认。等待超过 2.6 秒在宿主期限前返回失败。恢复和停止直接唤醒线程。保留原稳定性断言，新增收到确认时和稳定后的计数核验，本地连续四轮通过。
- [当前状态](../ERRORS.md#err-106) · 已修正，[#79 合并后的 Linux 和 Windows 检查](https://github.com/zemeng5208/winstrata/actions/runs/49200710343)通过。

<a id="err-105"></a>

## ERR-105

- 2026-12-14 02:30 UTC 在计划 074、版本 `097d2f6`、Linux x86_64 发现。首次提交前开启加密，启动 Pulse，等待至少 9 次采样。禁用后 `protected_workspace_keeps_pulse_live_without_plaintext_history` 报 `unexpected private file history.jsonl`。
- 原因和影响。Hybrid 拒绝写入后，Pulse 仍把读数写到独立的私有明文 JSON。原有私有文件可能已含历史。本次不自动删除或转换。
- 修复与复测。仅在未加密工作区验证通过并持有同一写锁期间写入历史。拒绝时保留实时读数，释放待写数据。同一集成测试连续两次启停均未生成历史、峰值、最新值、计数和临时文件，Hybrid 提交数为零。普通工作区的暂停、退出和历史回读也通过。加密归档仍另行跟进。
- [当前状态](../ERRORS.md#err-105) · Linux 已通过保险库回归测试
- [Windows Server 2022 WebView2](https://github.com/zemeng5208/winstrata/actions/runs/49200226752) 显示提示和真实读数，停止后没有历史、峰值、最新值、计数及临时副本。

<a id="err-108"></a>

## ERR-108

- 2026-12-14 02:50 UTC 在 [#80 Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49200782481/job/151357598292) 版本 `6aa2abb` 发现。并行运行三项 Pulse 集成测试，受保护工作区测试在打开存储前的 Scratch::new 创建目录时出现错误 183。
- 原因与影响。测试用进程号和系统时间命名，并行线程可能取得相同时间，导致一个测试无法启动。产品路径不受影响。
- 改用原子序号及独占创建。跳过已有名称，不打开或清除已有目录。保留原断言，Linux 三项并发复测通过。复读 [AG-65](../../standards/PLATFORM_ISOLATION.md) 修订 `8c08301ca230e5a842c88aac44078f6b1c10e62e`。
- [当前状态](../ERRORS.md#err-108) · 已修正测试目录分配。Linux 和 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151360600902) 均通过。

<a id="err-110"></a>

## ERR-110

- 2026-12-14 09:13 UTC，计划 074 合并后 `0170380` 的 [Ubuntu 24.04 检查](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/job/151522660999)。Pulse 集成测试阻止历史文件追加，首次报告失败时，`observe.rs:418` 的 `lost >= 8` 未成立，阻塞后续合并。
- 测试假定一定先达到八帧。实际还会在两秒到期时提交较小批次。在主线隔离副本中，每次采样后额外等 180 毫秒可复现该断言。此延迟只用于复现。
- 计划 075 保持原十秒上限。历史仍受阻时，等待 Core 已存的内存总量指标至少八个，再恢复写入。检查实时计数继续增长、缺口状态保留、恢复首行晚于受阻范围，此后逐行连续，末行、文件计数和指标总数一致。
- [当前状态](../ERRORS.md#err-110) · 已修正测试。相同延迟下三项并发测试通过，正常速度四轮均通过。[#81](https://github.com/zemeng5208/winstrata/pull/81) 在等待八个已提交点期间另遇超时，已在 [ERR-112](#err-112) 单独复现采样延迟。两项检查均保留。

<a id="err-111"></a>

## ERR-111

- 2026-12-14 09:13 UTC，计划 074 合并后 `0170380` 的[同一次 Linux 检查](https://github.com/zemeng5208/winstrata/actions/runs/49251562506/job/151522660999)。在受保护工作区启动两次，每次等待九个实时样本，其中一次超过八秒，阻塞检查。日志未指明第几轮或当时计数，原因未明。该超时未提供明文写入证据。
- 计划 075 增加调用位置、启动轮次和实际样本计数诊断。保留八秒、九个样本、两次启动、实时模式、无新增明文和无提交的所有断言。若重现，依据轮次和计数区分启动阻塞或采样停滞。
- Linux 本地四轮及额外延迟试验均通过。2026-12-14 09:20 UTC，[#81](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526960446) 在首次启动只达到六个实时样本。[ERR-112](#err-112) 的两台慢机器均复现该计数。074 原始记录缺少分段计时。
- [当前状态](../ERRORS.md#err-111) · [修正后](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) 三台 Linux 主机各四轮，每轮两次启动都在原八秒内达到九帧。无新明文、无新提交。

<a id="err-112"></a>

## ERR-112

- 2026-12-14 09:20 UTC 在 [#81 Ubuntu 24.04 检查](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526960446) 的 `129a5f16` 发现。并发执行 `cargo test --locked -p winstrata-strata-pulse --test observe -- --test-threads=3`，恢复、保护启动及阻止历史写入后等待提交分别在第 297、372、428 行超时。[Windows 通过](https://github.com/zemeng5208/winstrata/actions/runs/49252833255/job/151526961125)。
- 09:22 UTC [独立诊断分支](https://github.com/zemeng5208/winstrata/commit/11cfb7e49059686962a72cdcc641d73fb230c049) 确认 200 毫秒循环逐帧同步调用 `thermal_readings` 和 `hwmon_millic`，耗时集中在 NVMe 的 sysfs 读取。两台 AWS 机器上单采样器、三个并发采样器的温度读取中位数分别为 [293.27 和 1293.46 毫秒](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703672)、[293.65 和 1293.65 毫秒](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703696)，各取 10 和 30 次观察。两台均三项全败，[另一台](https://github.com/zemeng5208/winstrata/actions/runs/49253348021/job/151528703202) 通过。分段计时仅用于定位原因，不能代表整机产品性能。
- 计划 075 沿用[低频传感器方案](../../roadmap/UPGRADE.md)。Linux 每次最多一轮在途扫描，单独保存带时间的实时缓存。按原期限验证实际点数、峰值、缺口、保护重启和释放。已复读 [AG-65](../../standards/PLATFORM_ISOLATION.md) 修订 `129a5f163f035379dbd1350e3153a7357cb47e1c`。
- [当前状态](../ERRORS.md#err-112) · [原三项并发检查](https://github.com/zemeng5208/winstrata/actions/runs/49259316433) 共 36 次全通过，包括[两项 NVMe 来源的 AWS 宿主](https://github.com/zemeng5208/winstrata/actions/runs/49259316433/job/151548966083)。[新增跨两轮扫描的测试](https://github.com/zemeng5208/winstrata/actions/runs/49260321875/job/151552370279) 比对实时摘要、私有历史和重开后的四条序列。三台机器各两轮四项均通过。同次运行中独立的界面失败见 [ERR-113](desktop.md#err-113) 和 [ERR-115](desktop.md#err-115)。

<a id="err-117"></a>

## ERR-117

- 2026-12-14 10:29 UTC，[075](../STATUS.md#pr-075) 补充 Linux 性能实验在 074 基线上要求 25 个插件同时运行。[三台 Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49265129164) 均在采样前收到 `strata.trace` 的 `unsupported`。探针误以为 Windows 进程内监视器可在 Linux 启用。[平台记录](../../standards/PLATFORM_ISOLATION.md)和 `plugins/strata-trace/src/lib.rs` 明确要求拒绝。[合并候选的两个拒绝用例](https://github.com/zemeng5208/winstrata/actions/runs/49262904443/job/151561159048)均通过。
- [处理](../ERRORS.md#err-117) · Windows 性能对照仍要求 25 个插件同时运行。Linux 无有效性能数据，未替代监视器或减少插件。传感器、保护工作区与写入恢复在 Linux 单独验证功能。 [发行版复测](https://github.com/zemeng5208/winstrata/actions/runs/49265767696)在三台 NVMe 主机上通过，含两项平台断言和 48 次 Pulse 用例。[Windows 25 插件对照](https://github.com/zemeng5208/winstrata/actions/runs/49263059905)通过。

<a id="err-118"></a>

## ERR-118

- 2026-12-14 10:37 UTC · [076](../STATUS.md#pr-076) 审查 `26ec7314` 的 `core/src/index.rs`。保存 4,113 个对象和 4,106 条同刻、乱序观测，搜索最后一条事件并查看画像。将范围缩为文本文件、清空范围或损坏 `onboarding.json`，再查关系与来源。
- 原检索只检查前 4,096 项，范围读取失败时使用默认值，空根目录集合放行全部路径，规范化路径的回退逻辑还可能绕过扩展名筛选。关系计数和来源列表包含授权范围外的证据。可能漏掉匹配记录或暴露被排除的元数据，未发现实际外泄证据。
- [修复和复测](../ERRORS.md#err-118) · 按块读有序索引，在全部来源中选取最新事件。拒绝无效范围，同时核对原路径与解析后的路径，限制关系计数和来源依据。[Windows Server 2022 和 Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49269131877) 各通过三项共享索引和一项范围回归，含撤权、保险库锁定、刷新和重开。
- [补充复测](https://github.com/zemeng5208/winstrata/actions/runs/49312663712)通过显式进程名及映像、软件名、注册表子键和网络接口筛选。更换选择后旧检索失效。桌面事件页去掉未使用的用户和进程标识。原生检查通过，合并候选须复查。

<a id="err-122"></a>

## ERR-122

- 2026-12-14 14:30 UTC · [076](../STATUS.md#pr-076) 将 `26ec7314` 的事件关联与[协议](../../architecture/PROTOCOLS.md)对照。让文件与进程事件使用同一主体标识，再由另一台设备在检索时段外记录同标识文件事件。旧索引只保留主体标识，可能把不相关的证据归入同一对象。默认置信度也会将重建基线标成实测。
- [修正](../ERRORS.md#err-122) · 在内存索引保留已解码的对象引用，按类型及标识匹配。即使区间外的设备被时间条件过滤，也仍报告设备归属不明，不把有歧义的事件归入该对象。保留存储中的证据。明确标记重建基线和缺少的置信度。
- [原生复测](https://github.com/zemeng5208/winstrata/actions/runs/49311319579)覆盖同标识的不同类型与设备、区间过滤和置信度。[加密工作区界面复测](https://github.com/zemeng5208/winstrata/actions/runs/49311620621)在 Windows Server 2022 WebView2 和 Ubuntu 24.04 Chrome 的中英文与三套主题下均显示歧义提示，未出现两条归属不明的事件。

<a id="err-125"></a>

## ERR-125

- 2026-12-15 04:39 UTC · [077](../STATUS.md#pr-077)。复查 f7b140ed 两端共用的 `accept_frame`。在开始组帧后、入队前开启保存。原生产端只检查入队时的开关，可能带入授权前开始组装的帧。
- [修正](../ERRORS.md#err-125) · 比较帧开始和用户授权的单调时间。用墙钟时间相同且延迟交付的样本验证边界。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · [ERR-128](../ERRORS.md#err-128) 修正后，两端均排除旧帧。Linux 保留新 CPU 读数，在途传感器结果未进入本次归档。

<a id="err-126"></a>

## ERR-126

- 2026-12-15 04:40 UTC · [077](../STATUS.md#pr-077)。复查 f7b140ed 两端共用的 `Sink::tick`。让保险库连续多个周期不可用。原调度每个周期仍会安排下一次，违反[存储故障要求](../../roadmap/UPGRADE.md)。
- [修正](../ERRORS.md#err-126) · 连续三批失败后停止自动保存。保留实时展示，明确中断并允许用户重新开启。同一进程、用户、保险库代次和范围保留最早未写入的缺口。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · 两端持续故障期间保持实时采样，仅恢复文件时历史为空。手动重开后保存成功，原时间仅有一条缺口。短暂故障仍可自动恢复。

<a id="err-128"></a>

## ERR-128

- 2026-12-15 04:46 UTC · [077](../STATUS.md#pr-077)。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272799070) 开启后停机的原断言失败，保存的内存总量读数不足两条。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/49465496757/job/152272798566) 通过。加入 [ERR-125](../ERRORS.md#err-125) 的时间判断后，控制线程仍可能在先前的实时帧完成前就确认保存。实时计数随后包含这条按授权边界排除的帧。
- [修正](../ERRORS.md#err-128) · 由采样线程在帧间确认，保留原定的下次采样时间。已在途的 Linux 传感器扫描不进入新归档。保留原断言和超时。
- [复测](https://github.com/zemeng5208/winstrata/actions/runs/49465976491) · Linux 通过 13 个单元测试和 8 个观察测试，Windows 分别通过 10 个和 7 个。两端原停机测试额外各跑四轮，每轮三路并发，全部通过。

<a id="err-129"></a>

## ERR-129

- 2026-12-15 05:04 UTC · [077](../STATUS.md#pr-077) 的 4d727add。[Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49467236824/job/152278569611) Release，4 个逻辑核、17,174.36 MB 内存、25 插件全开。预置 10 万个加密对象和 10,043 个点。先单独归档 60 秒，再在另一个 60 秒窗口内由第二个已打开的写者每 2.6 秒发起一次提交，共 20 次。两组各检查全开状态 66 次。第二写者耗时中位数 1,207,982.5 微秒（脚本记录上中位数 1,208,731），最慢 5,389,749 微秒。Pulse 首次未确认时间为 1797311030972803400 纳秒，无丢点断言失败。
- [诊断](../ERRORS.md#err-129) · 两个写者每次遇到另一方的追加都在工作区写锁内重放所有历史提交。进程逻辑读从 150.634 增至 712.113 MB，可能耗尽有限转交队列。锁等待和队满各自影响尚未单独量化。保留原超时、队列、恢复、撤权和无丢点检查。
- [修复与复测](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484896871) · 同一保险库会话核对至多 16 个已同步的纯指标日志帧，复用回放与水位检查，验证成功后再更新索引。未知写入仍从头恢复。a85590b4 使用原脚本，第二写者中位数 43,180 微秒，重开核对 6,820 个实测点和 20 笔交替提交，无丢点。该运行中的测试目录错误另见 [ERR-130](#err-130)。[两端强退复测](https://github.com/zemeng5208/winstrata/actions/runs/49528848404)通过。已修复，实际候选须再测。

<a id="err-130"></a>

## ERR-130

- 2026-12-15 11:20 UTC · [077](../STATUS.md#pr-077) 的 a85590b4 回归测试。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484897589) 与 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/49528105985/job/152484897546) 在 hybrid/tests.rs:1092 返回 `WouldBlock`，独立写者未能启动。两个 Core 使用同一启动目录，会话锁按设计拒绝第二次打开。
- [修正](../ERRORS.md#err-130) · 复用 Core 现有的替换测试方案，为第二个实例建立独立启动目录，指向同一工作区。保留会话锁、保险库解锁和所有数据断言。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49528424051)已通过，Linux 40 项，Windows 38 项，另核对同长度日志内容被替换时拒绝增量回放。

<a id="err-131"></a>

## ERR-131

- 2026-12-15 12:06:54 UTC · [077](../STATUS.md#pr-077) [#83](https://github.com/zemeng5208/winstrata/pull/83) 合并后主线 `4f144e30`，Windows Server 2022 x64。[首次检查](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152511084541)在 `plugin_activation.rs:139` 失败。[全局记录](../ERRORS.md#err-131) · [#84](https://github.com/zemeng5208/winstrata/issues/84)。
- 保持 Pulse、Health、Budget、Filter、Script 运行，执行脚本、确认清理、保存环回接口范围后，运行 `live_network_can_join_five_monitors_after_saving_scope` 的 30 轮开关。第 18 轮停用 Net 返回 HTTP 400、系统错误 32，无法确认选择已保存。与 [ERR-098](#err-098) 症状相同，首次日志未标明失败操作与句柄。
- [同提交复跑](https://github.com/zemeng5208/winstrata/actions/runs/49535640348/job/152610882127)通过 397 项，Linux 371 项。仍阻断合并。按 AG-65 复读 `04717871d5fd2eaeecccb63d8488884d6d23cdeb`。对照目录固定、文件占用和真实插件提交，复验冲突恢复与持续占用时原状态保留。保留全部断言和等待上限。
- [修复前对照](https://github.com/zemeng5208/winstrata/actions/runs/49565495916/job/152616449177) · 保持 `PluginMetricWriter::commit_with_history` 在持锁保存回调中，`MoveFileExW` 发布 `onboarding.json` 连续失败并在 515.890 毫秒返回错误 32。插件把用户工作区当作普通叶目录打开，固定期间拒绝同目录替换。严格叶目录同样失败，私有用户目录或其后代固定成功。原主线日志没有记录当时的句柄归属。
- [078](../STATUS.md#pr-078) · Windows 复用 `storage::data_dir`，核对私有目录权限和身份，允许共享写入并继续拒绝删除。沿用原来的预检、目标和临时文件身份复核，以及 504 毫秒重试上限。[相同探测](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509048)在写者释放前 13.855 毫秒内完成，严格叶目录和直接文件占用仍返回错误 32。新测试覆盖重开后的选择、指标及继承权限拒绝。Windows 混合存储 21 项，[四轮各 30 次开关及共享冲突](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509708)均通过，其他五个实例 PID 保持不变。[Linux](https://github.com/zemeng5208/winstrata/actions/runs/49566345987/job/152619509502)通过混合存储 20 项和桌面激活 11 项。保留候选与主线复测。

- 078 的[实际候选](https://github.com/zemeng5208/winstrata/actions/runs/49682459343)与[主线](https://github.com/zemeng5208/winstrata/actions/runs/49684192960)均通过 Net 切换、占用与解除、原权限测试及全插件重开，ERR-131 在上述环境已修复。[#84](https://github.com/zemeng5208/winstrata/issues/84) 已关闭。

<a id="err-137"></a>

## ERR-137

- 2026-12-16 00:10:06 UTC · [078](../STATUS.md#pr-078) [#85](https://github.com/zemeng5208/winstrata/pull/85)，分支 `914247bb`，候选 `3e6f2133`。[Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49680608209/job/153028572306) 的 `auto_lock_blocks_reads_without_blocking_the_next_commit` 在 protect_tests.rs:566 首次读对象即返回 `PermissionDenied`、`storage is locked`。Core 109 项通过、1 项失败，阻断合并。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/49680608209/job/153028572783) 399 项通过。[全局记录](../ERRORS.md#err-137)。
- 原用例启用 2 秒自动锁定，打开混合存储并提交含对象、事件、指标、抓包和快照的批次，假定完成后仍在读取窗口内。[提交不续期](../../architecture/CORE-STORAGE.md)。原机没有分步计时，无法区分调度和存储等待。[托管机对照](https://github.com/zemeng5208/winstrata/actions/runs/49681692131)从启用成功计时。Linux 和 Windows 正常首次读取分别在 5.301 和 81.496 毫秒。准备阶段等待 1.25 秒，提交再等真实写锁释放，首次读取分别在 2.207 和 2.264 秒。两端写入成功且均拒绝读取，口令解锁后读回原值，空闲 2.1 秒后再次拒绝。
- 通过真实口令解锁独立确定读取起点，先验证锁定时确实拒绝访问。维持原来的 2 秒期限和 2.1 秒等待。加强两次提交的序号、锁定后新对象拒读和解锁后内容检查。新增单独用例，空闲到期后在首次检查锁定状态前提交，确认后台写入不能恢复读权限。生产代码、超时和权限不变。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49681975599)通过 Linux 111 项和 Windows 119 项 Core 测试。另在两端用真实写锁让首笔提交跨过期限，重复检查均通过。待新候选复验。

- [修正后的实际候选](https://github.com/zemeng5208/winstrata/actions/runs/49682388352) 两端通过，主线[锁定用例](https://github.com/zemeng5208/winstrata/actions/runs/49684125554)未复现。ERR-137 在上述环境已修复。

<a id="err-138"></a>

## ERR-138

- 2026-12-16 00:35:00 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-138) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- [#85 合并后的首次检查](https://github.com/zemeng5208/winstrata/actions/runs/49684125554/job/153040885402)，主线 `41cdf998`。运行 `real_process_thread_module_tree_and_release_on_disable`，在 `plugins/strata-process/tests/observe.rs:284` 先稳定 450 毫秒再观察 450 毫秒，暂停后的文件计数从 2 变为 4。原日志不能单独判定写入何时开始。同提交复跑通过 Process，继而触发 [ERR-139](strata-services.md#err-139)。
- [真实采样对照](https://github.com/zemeng5208/winstrata/actions/runs/49685217427)只在测试分支于第二次实测计数递增后延迟 580 毫秒。Linux 和 Windows 旧实现分别在 311 和 500 纳秒 内答复，内存为 2，文件在答复及 450 毫秒后为 1，900 毫秒后为 2。原子标志只发出意图，采样线程尚未完成发布。
- 等采样线程完成当前工作和检查点后再确认，失败返回不可用。[双端定向复测](https://github.com/zemeng5208/winstrata/actions/runs/49715988046)各跑四轮原集成用例并加强即时核对。同一延迟下答复、450 和 900 毫秒均为 2。保留原超时、事件、恢复和释放断言。待真实候选和主线复验。

<a id="err-141"></a>

## ERR-141

- 2026-12-16 04:11:20 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-141) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- [原版故障对照](https://github.com/zemeng5208/winstrata/actions/runs/49716093041)在真实 Process 工作区创建同名 `samples.tmp` 目录。首笔发布失败，采样线程退出，命令管道仍能应答。两端均返回 `phase=paused file_published=false`。旧插件只改标志，宿主对暂停和恢复仅检查帧交换是否成功，忽略插件的拒绝，可能改变订阅及对外状态。
- 工作线程失联、超时和检查点失败不得确认。宿主先核验子进程身份和肯定应答，再变更阶段或订阅。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49715988046)两端均拒绝暂停及恢复，阶段不变，禁用成功，未生成计数文件。保留阻断至实际候选通过，合并后再次验证。

<a id="err-144"></a>

## ERR-144

- 2026-12-16 06:54 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-144) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49738766074/job/153222144977) / [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49738766074/job/153222144517).
- 在原主线 `41cdf998` 分别启用 Process、Services 和 Startup。真实采样次数到 3 后正常释放 PluginHost。两端全部六次均为关闭前后文件计数 1、没有 `released`。原 Drop 只向 Pulse 发送有界停止，其他子进程直接终止，当前会话尚未发布的计数可能丢失。未观察到先前已提交记录丢失。
- 给这三个内置采样器复用同一限时停止逻辑，保留原超时后的回收。用一台宿主同时启动三个后台采样器，释放、重开并逐项核对 `joined` 和最后确认的计数下限。另对照原来的单插件关闭场景。
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450131697) 和 [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49805994899/job/153450132271)同时运行三项后关闭重开均通过。另各四轮单项关闭，24 次均写出释放标记，最终计数均不低于关闭前读数。Windows 用时 11.394–92.791 毫秒，Linux 用时 10.320–10.681 毫秒。候选及主线仍需复核。

<a id="err-145"></a>

## ERR-145

- 2026-12-16 06:57 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-145) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49739208497/job/153223590892) / [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49739208497/job/153223590475).
- 在独立分支执行 `cargo build --locked --workspace`，两端均报 E0308，后面测试未运行。ERR-144 的首版修改在 `core/src/plugins/mod.rs` 第 484 行将拥有所有权的 `String` 直接与四个 `&str` 常量做模式匹配。改用 `id.as_str()` 借用原标识，不额外分配。
- [双端重测](https://github.com/zemeng5208/winstrata/actions/runs/49739970732)编译和 13 项桌面集成均通过，含正常退出和重开。Windows 随后的独立采集器测试另见 [ERR-146](#err-146)。

<a id="err-146"></a>

## ERR-146

- 2026-12-16 07:03 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-146) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49739970732/job/153226050607).
- 在三个采集器的 `observe` 集成测试加入独立关闭对照，默认并发执行。Process 的 `failed_process_checkpoint_never_confirms_pause` 在第 63 行创建临时目录时报 183，未到注入拒绝写入的步骤。Ubuntu 通过。
- 同进程的测试仅用 PID 和时钟读数区分目录，同一时钟刻度会得到相同路径。三个测试文件均沿用桌面集成测试的原子序号，保留进程号、时钟、独占创建和原断言。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49805994899)两端分别并行运行每组用例，四轮均通过，包含写入失败拒绝暂停的原断言。

<a id="err-149"></a>

## ERR-149

- 2026-12-17 00:05:56 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [全局记录](../ERRORS.md#err-149) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49809170403/job/153916493456).
- 候选 `479896a4` 执行 `cargo test --locked --workspace`，窗口测试通过。`budget_stays_absent_until_the_binary_is_beside_the_runtime` 在 `plugins/strata-budget/tests/regulate.rs:25` 报 183（`AlreadyExists`），未进入插件断言。另两项 Budget 用例通过。Windows 与汇总检查阻断。
- 三个并发用例仅以进程号和时钟读数区分目录，同一时钟刻度会重名，见 [ERR-146](#err-146)。复查集成测试的临时目录、调用点和命名前缀。Script 工作台的两个用例有同类风险。两处复用已有进程内原子序号，保留独占创建、并发、断言和时限。重跑两组真实流程，另在诊断构建中以同一时钟值并发分配目录。
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49938459912/job/153919959388) 与 [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49938459912/job/153919959598) 分别默认并发运行四轮 `regulate` 和 `workbench`，每端 20 项通过。另在独立诊断中固定时间戳，各组用 8 个线程分别创建 32 个目录，两端共 1,024 个目录均独占创建，组内无重名。已修复并复测，最终树再跑常规工作区。

- 2026-12-18 · ERR-138、141、144–146、149 复验完成。[主线 25 插件](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447)中 Process 用 87.501 毫秒确认，900 毫秒计数未变，同 PID 恢复。正常关闭重开保留计数，Budget 与 Script 并发通过。 [候选](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` 与[合并主线](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` 的树和父提交一致。两次均通过 Windows 410 项、Linux 381 项及汇总检查。详见[复验记录](../STATUS.md#post-079)。

<a id="err-155"></a>

## ERR-155

- 2026-12-21 01:00:15 UTC · [083](../STATUS.md#pr-083) · [全局记录](../ERRORS.md#err-155) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/50704409831/job/156460530599) · `d3c50bac`.
- 用 `cargo test --locked -p winstrata-strata-pulse --test observe` 启用真实 Pulse，等待可见实测、暂停并确认，再调用 `pulse.observe` 的 `live-v1`。第 293 行的拒绝断言失败。宿主只检查子进程存活，暂停并不结束进程。采样线程已经清空实时行，插件仍将空帧作为成功答复。桌面原先只查询运行中的插件。
- 在原生入口按运行阶段拒绝暂停时的新实时请求。保留原来的计数查询、尾批确认、时限和失败断言。同一断言在 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50704409831/job/156460530925) 复现。修复 `cdc26c88` 后[双端复验](https://github.com/zemeng5208/winstrata/actions/runs/50704696047)通过，Windows 49 项、Linux 55 项，包含原断言、桌面解码、权限、暂停和恢复。实际候选与主线另行验证。

<a id="err-163"></a>
## ERR-163

- 2026-12-22 07:22 UTC · [085](../STATUS.md#pr-085) · [全局记录](../ERRORS.md#err-163) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50996325927/job/157438581982) · `c4f20dec`.
- 同时启用 25 个官方插件，交替执行独立、共享、共享、独立四轮，每轮完整读取同一组四个进程的依赖图 48 次。进程与库一致。独立查询中位数 414 / 454 毫秒，共享 678 / 684 毫秒，P95 从 461 / 505 增至 931 / 957 毫秒。共享减少 CPU 占用，但交互变慢。
- Process 只在枚举前取请求，中途到达的请求需等本轮结束、200 毫秒间隔和下轮采样。让模块查询接收请求后才完成的同一次实测。保留原始测量时间、原有严格读取、范围、采样间隔和超时，无快照缓存。按原负载复测前保持阻塞。
- [加入进行中采样](https://github.com/zemeng5208/winstrata/actions/runs/51001623214)后仍有空闲等待，独立中位数 178 / 192 毫秒，共享 272 / 256 毫秒，P95 分别为 206 / 232 和 381 / 360 毫秒。[两端定向回归](https://github.com/zemeng5208/winstrata/actions/runs/51003373340)通过。接续验证[按需提前下一轮](../../architecture/PROCESS.md#module-projection)和控制命令优先级。
- [首次提前采样](https://github.com/zemeng5208/winstrata/actions/runs/51004350889/job/157464800921)的同机对照中，共享中位数 256 / 236 毫秒，独立 272 / 288 毫秒，P95 分别为 273 / 256 和 312 / 335 毫秒。Process 四段计数为 176、193、197、172。提前下一轮会增加部分实测，未复用旧结果。没有第二个采集器。
- [第二台机器](https://github.com/zemeng5208/winstrata/actions/runs/51005376830/job/157468212997)的 P95 又升至 582 / 578 毫秒，独立 518 / 471 毫秒。[分段验证](https://github.com/zemeng5208/winstrata/actions/runs/51008585802)显示采样完成到第一页中位仍有 80 / 85 毫秒。原来依赖插件在 Process 完成后再顺序读 SCM。[交错比较](https://github.com/zemeng5208/winstrata/actions/runs/51009916921)增加两段，每段 24 次独立和 24 次共享请求，轮换先后。
- [并行只读配置](https://github.com/zemeng5208/winstrata/actions/runs/51011206478/job/157487709293)让采样完成至第一页中位降至 3 毫秒。交错完整查询中位 242 → 161 毫秒，P95 为 274 → 217 毫秒。[双平台](https://github.com/zemeng5208/winstrata/actions/runs/51011553574)核对真实服务、驱动名、配置时刻、取消和选择不符。仍需最终工作树、候选和主线。
- 2026-12-23 UTC · [失败清理后复验](https://github.com/zemeng5208/winstrata/actions/runs/51263722696/job/158351669678)。全开 25 个插件，288 份完整图，四个目标 PID 和一个排除项均符合预期。交替请求的中位数从 364 降至 204 ms，P95 从 410 降至 286 ms，采样完成到首页中位从 97 降至 4 ms。见[两台机器的分项结果](../STATUS.md#pr-085)。候选与主线待复核。
- 2026-12-23 · 085 的[候选与合并主线](../STATUS.md#post-085)各 54 项通过。主线交替试验完整查询中位数 508 → 301 ms，P95 为 546 → 440 ms。

<a id="err-169"></a>

## ERR-169

- 2026-12-23 07:22:51 UTC · [086](../STATUS.md#pr-086) · [全局记录](../ERRORS.md#err-169) · `b4ab9d90` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389115986) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389116439) (07:23:52 UTC).
- 保持同一原生宿主和两个提供方实例。检查程序依赖后，取消所选的 Dependency，再选择它。中间不翻页，随后读取原图第 0 页。两个系统都返回了原来已授权的结果。保持同一用户和工作区。已核实的问题是原查询未失效，跨用户访问并未经此测试证明。
- [085 / #95](../STATUS.md#pr-085) 合并后追加断言。在主线 `2a6d7db4` 仅增加验证工作流和上面的原生测试，产品文件一致。[Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51275541311/job/158390385668) 07:25:14 和 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/51275541311/job/158390385218) 07:26:02 UTC 复现。原界面测试涉及退出实例，未覆盖保留实例期间撤销再恢复。
- 原有撤销操作清空等待读取的票。已发出的图只比较当下的权限、实例和文件身份。将图绑定到所属宿主的授权代次，变更后清除。无关插件不影响该图。复验直接和同批操作，确认旧页不能恢复。阻断下一次合并，待修正、候选及主线核对。
- `97952054` 已在 [Windows 118 项](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438624) 和 [Ubuntu 116 项](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438998) 中通过。图绑定到授权代次。撤销再选择后，即使原进程仍在运行也拒绝旧页。无关选择不影响有效图。仍须在 [086 候选与主线](../STATUS.md#pr-086)核对。
- [086 候选和主线](../STATUS.md#post-086)各 55/55 全过。双端执行相应回归，主线 `25ab95a4` 与实测候选的文件树和双亲一致。

<a id="err-170"></a>

## ERR-170

- 2026-12-23 07:22:51 UTC · [086](../STATUS.md#pr-086) · [全局记录](../ERRORS.md#err-170) · `b4ab9d90` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389115986) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51275157020/job/158389116439) (07:23:50 UTC).
- 用两个有效登记读取同一张图。第一人请求偏移 512，按预期收到 `invalid_input`，第二人重读第 0 页却收到 `missing`。双端复现。宿主在插件拒绝无效偏移后错误地释放整张已发布的图。
- 保留已经发布且授权有效的图。参数错误仅拒绝当次读取。准备失败、身份变化、授权失效和撤权仍清理。核对其他读者的首页、完整分页及逐人退出。阻断 086，待双端复测、候选和主线。
- `97952054` 已在 [Windows 118 项](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438624) 和 [Ubuntu 116 项](https://github.com/zemeng5208/winstrata/actions/runs/51275860642/job/158391438998) 中通过。越界请求只返回参数错误。另一个读者仍可取首页、续读和清理。仍须在 [086 候选与主线](../STATUS.md#pr-086)核对。
- [086 候选和主线](../STATUS.md#post-086)各 55/55 全过。双端执行相应回归，主线 `25ab95a4` 与实测候选的文件树和双亲一致。

<a id="err-172"></a>

## ERR-172

- 2026-12-24 06:12 UTC · [087](../STATUS.md#pr-087) · [全局记录](../ERRORS.md#err-172) · `d9beb495` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51524557167/job/159236017963).
- 复查发现队列把所有消费者都视为依赖 Process。运行 `security_shares_one_process_sample_and_filters_image_and_module_paths`，三人同批只查系统配置，首人领取后仅撤销并重选 Process。保持 Security、宿主、范围和权限不变，第二人却收到 `permission_denied`。06:13:59 UTC 在 Ubuntu 复现。
- Process 实例失效、选择变化和停止后的模块请求失败均可能清除无关请求。按实际使用的提供方取消，保留独立检查的每次授权复核，继续使旧的模块和依赖图失效。同步撤销 Security 时必须拒绝两类请求。等待双端复测、候选和主线核对。
- [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51524557167/job/159236018311) 于 06:14:51 UTC 同处复现。`5559a2bb` 在 [Windows 225 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188)和 [Ubuntu 207 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672)中通过。重选后和停止后独立读者分别领到同一份检查，已登记和新发起的模块读取都不能绕过停止。撤销两方时独立读取也会失效。
- [087 候选与主线](../STATUS.md#post-087)的对应回归通过。保留各轮日志和客户端验收。

<a id="err-176"></a>

## ERR-176

- 2026-12-24 12:24:31 UTC · [全局登记](../ERRORS.md#err-176) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51583962262/job/159432630298) · `987f0a71`。
- 在真实 WebView2 的依赖页，启用 Process 和 Dependency，启动范围内两个和范围外一个同名进程。四个待决读者共用列表后，选择两项并发起四份 `trace`。至少一份返回 400 / `unavailable`。见独立脚本 `module-view.mjs` 第 227、251、271 行。尚未验证该轮的分页、逐人释放及重放拒绝。
- 原因未知。原日志缺少分段耗时，不能把错误归因于退出或自动判为环境问题。保持 3 秒总期限、2 秒进程等待及全部图断言。在主线与候选分别核对准备、模块传送、首读及后续读者，复测原作业，阻断合并。
- [四台对照](https://github.com/zemeng5208/winstrata/actions/runs/51585126806)首轮模块传送 1,290–1,685 ms。第四人读完首页的用时为 1,609–2,272 ms。新增第二轮遇到 [ERR-178](desktop.md#err-178)，未取得持续对照。
- [四台对照复测](https://github.com/zemeng5208/winstrata/actions/runs/51585805578)的 28 组四人请求通过。首次 Process 返回用时 186–309 毫秒，进程帧就绪至依赖接收额外约 0.96–1.31 秒，与并行读取配置重叠，不能确定首个失败的具体阶段。[服务枚举缺陷](strata-services.md#err-179)在原默认容量下未复现。原作业复跑先遇到 [ERR-180](desktop.md#err-180)。
- [服务修复后](https://github.com/zemeng5208/winstrata/actions/runs/51587935871)复验首个四人查询和随后操作。另在三台 Windows 上[追加重复查询](https://github.com/zemeng5208/winstrata/actions/runs/51588317448)，每台首查和六次复查，共 21 组。首组传送 1283–2007 ms，第四人首页 1479–2469 ms。各组都通过。原来失败的请求没有分段数据，保留未知原因。继续跟踪 [OI-067](../OPEN_ITEMS.md#oi-067) 的客户端、工作区与权限组合。保留原时限、原断言及完整候选和主线门禁。
- 2026-12-25 UTC · [088 候选和主线](../STATUS.md#post-088) · 两端冷启动与四人查询通过。首次失败没有阶段数据，原因仍未知。保留客户端复验。
- 2026-12-29 12:45:59 UTC · [097 主线](https://github.com/zemeng5208/winstrata/actions/runs/52522136970/job/162493969319) 6ebe8078，Windows Server 2022。授权和空结果通过，首次四读者依赖图在 module-view.mjs 第 269、288 行返回 400 unavailable。该次无分段时长。保留 3 秒总预算与 2 秒进程等待，下一次合并前原样复测并另取冷启动分段数据。
- [原作业复跑](https://github.com/zemeng5208/winstrata/actions/runs/52522136970/job/162513215458)同一主线通过。[四台分段计时](https://github.com/zemeng5208/winstrata/actions/runs/52524244087)各跑八组四读者请求，首轮 trace 用时 1,664–2,148 毫秒，后续 496–860 毫秒，32 组通过。首个失败的具体环节仍未知，保留 3 秒与 2 秒时限。

<a id="err-183"></a>

## ERR-183

- 2026-12-25 15:05:49 UTC · [全局登记](../ERRORS.md#err-183) · [091](../STATUS.md#pr-091) · `pr/091-shared-disk-view` · [#101](https://github.com/zemeng5208/winstrata/pull/101) · `5495f8a1` · [Ubuntu 24.04 与 Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51804225740)。
- PR #101 首轮托管 `WinStrata CI` 中，`winstrata-core` 在双端均编译失败，报错 `E0255`（`core/src/plugins/activity.rs:20` 中 `disk` 重复定义）及连带 `E0425`/`E0531`（`activity/disk.rs` 与 `activity/readers.rs` 在 `disk` 模块找不到 `PLUGIN`）。
- 根因：`core/src/plugins/activity.rs` 同时声明子模块 `mod disk;` 并导入 `super::disk`，触发类型命名空间冲突。
- 修复：在 `core/src/plugins/activity.rs` 将 `super::disk` 改别名为 `disk_plugin`，并在 `activity.rs`、`activity/disk.rs` 与 `activity/readers.rs` 统一改用 `disk_plugin::PLUGIN` 与 `disk_plugin::inject_host_context`。
- 复测：`b2ff5679` 通过 `WinStrata CI`（[run 51805364770](https://github.com/zemeng5208/winstrata/actions/runs/51805364770)，其中 Windows 偶发 `dependency_selection_is_scoped_and_pages_end_when_the_source_pauses` 3 秒预算超时，同提交复跑全过）；后续提交 `be3acca5`（[51884087979](https://github.com/zemeng5208/winstrata/actions/runs/51884087979)）与 `d73a7ddb`（[51886403969](https://github.com/zemeng5208/winstrata/actions/runs/51886403969)）在双端三项 CI 作业均一次全绿。
- 2026-12-26 UTC · [091 候选及合并主线](../STATUS.md#post-091)分别通过 89/89 项。Windows 451 项和 Ubuntu 418 项通过，包含磁盘预览和宿主隔离。

<a id="err-185"></a>

## ERR-185

- [全局登记](../ERRORS.md#err-185) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:01:02 UTC · `49f16e6f` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51893599496/job/160440500545)。
- 对锁定依赖的工作区执行警告视为错误的构建。Core 在测试前停止。activity 模块重复导出两个未使用类型。persistence.rs 读取服务与启动项序号时消费了两个可选帧，取时间戳时报 E0382。
- 移除多余导出，按引用从同一帧取序号和时间。
- [Linux](https://github.com/zemeng5208/winstrata/actions/runs/51893599496/job/160440501108) 04:03:23 UTC 也报告相同的三项编译错误。`01d42da4` [复测](https://github.com/zemeng5208/winstrata/actions/runs/51894071994)在 Linux 通过 290 项，在 Windows 通过 317 项。待候选与主线复验。
- 2026-12-26 · [第二次候选复验](../STATUS.md#review-092) · 共享帧构建和两端工作区均通过。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。共享帧所有权及导入修正后双端工作区均通过。

<a id="err-188"></a>

## ERR-188

- [全局登记](../ERRORS.md#err-188) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:14:29 UTC · `511896f2` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51894693683/job/160444004728)。
- 同时开启 25 个插件运行共享持久化视图对照。单读者阶段后，sample.py 第 79 行用 CPU 时间除以零时长，观察进程退出，all_live 判定失败。按固定时刻追赶进度可能在延迟后于同一时钟刻度连续取样，具体延迟来源未知。
- 改为从上次观测计起，以高分辨率单调时钟实测 60 个完整间隔，保留全部阶段、断言和超时。失败批次不作为有效测量。
- [160449107416](https://github.com/zemeng5208/winstrata/actions/runs/51896286794/job/160449107416) · 60 个完整间隔 × 9 段，25 插件每段 66～69 次运行核验，576 次请求和另 48 组配对通过。界面失败单列为 ERR-190。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。高分辨率时钟核对了九段各 60 个完整间隔。

<a id="err-189"></a>

## ERR-189

- [全局登记](../ERRORS.md#err-189) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:25:15 UTC · `c539c3d0` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51896224379/job/160448905641)。
- 在 `shared_activity` 后运行 `plugin_activation`，`cross_consumer_persistence_and_dependency_share_one_sample` 第 2488 行 `deliver_persistence` 在首张配对依赖图前返回 `unavailable`，其余 23 项通过。原因未知。在托管 Windows 分段测量两个既有采样器、传输和分组用时，按原有期限复验双向配对。
- [冷启动分段复现](https://github.com/zemeng5208/winstrata/actions/runs/51896687687/job/160450387592) · Windows Startup 首次采集耗时 5974.343 毫秒，配对读取在 2013.390 毫秒超时。Services 同次请求等待 50.180 毫秒。其他两台机器 Startup 首次采集 1879.066 和 1643.332 毫秒。后续轮次通过。复核 [ERR-150](strata-startup.md#err-150) 的计划任务冷读及目录枚举。
- Windows 分段诊断 [51897183730](https://github.com/zemeng5208/winstrata/actions/runs/51897183730) · 165 个任务，原 4 读者枚举 841.568 毫秒，再读 XML，总计 1775.700 毫秒。改为枚举和读取重叠，[51897955626](https://github.com/zemeng5208/winstrata/actions/runs/51897955626) 四台机器在原期限内各跑两轮 24 项激活测试，192/192 通过。正式方案最多同时读 4 个文件，两台对应机器任务阶段分别为 995.840、2281.931 毫秒。不同机器不推算加速比。
- 2026-12-26 07:28:55 UTC · [#102 首个合并候选](https://github.com/zemeng5208/winstrata/pull/102) `e94b80de2bbc2f8bb7597f0e795e6b175587ea09`（头提交 `efc3b0aa`）的 [Windows Server 2022 共享读取](https://github.com/zemeng5208/winstrata/actions/runs/51914620280/job/160507519714)再次在 `plugin_activation.rs:2488` 返回 `unavailable`。先执行 `shared_activity`，再并行运行 `plugin_activation`，其余 23 项通过。原日志没有两个采样器的分项耗时。这次的具体阻塞位置尚未确定。保留草稿，在同一执行顺序测量首次枚举、XML 读取、采样等待与分块传输，按原期限复验。
- [四台原方案](https://github.com/zemeng5208/winstrata/actions/runs/51915837344)同顺序 192/192 通过，冷枚举 1647～2436 毫秒，任务总耗时 1846～2672 毫秒。[六台预取对照](https://github.com/zemeng5208/winstrata/actions/runs/51916185161)均保持原时限，288/288 通过。四线程组任务耗时 1222、1378、2294 毫秒，八线程组 1023、1886、2227 毫秒。保留四线程，改为共用工作队列预读相邻目录的首批条目，按原顺序消费并保留深度上限。不同机器不折算加速比。
- 2026-12-26 07:43:10 UTC · [51916681635](https://github.com/zemeng5208/winstrata/actions/runs/51916681635)（四台 Windows Server 2022 `trace_windows (4, 1..4)`：`160514118057`、`160514117982`、`160514117762`、`160514118004`）在原时限下 4/4 通过（含新增 `cold_directory_batches_preserve_order_and_depth_limit` 单测）。合入 [ERR-186](strata-apps.md#err-186) 进程会话修复后，[51922376031](https://github.com/zemeng5208/winstrata/actions/runs/51922376031) 双端及四台 Windows 5/5 通过。待 PR #102 新候选与主线全量复验。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。Windows 冷启动配对读取超时已修复，保留原期限。

<a id="err-192"></a>

## ERR-192

- [全局登记](../ERRORS.md#err-192) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:36:51 UTC · `1a058acb` · [Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51897585753/job/160453244860)。
- 先登记只读 Services 的安全视图和双来源依赖图。读取安全视图后再登记一个双来源视图。依赖图在共享新 Startup 帧时也将继承的 Services 帧转交给后到读者，新增回归第 2555 行报 `late reader reused servicesSequence`。影响实时新鲜度，没有写入历史。
- 配对时只登记尚未采集的提供方 PID，后到视图为另一来源重新取得实测。双端分别以 Services 和 Startup 先到复验。
- Windows 同样复现 [160453244447](https://github.com/zemeng5208/winstrata/actions/runs/51897585753/job/160453244447)。修复后 [51897745521](https://github.com/zemeng5208/winstrata/actions/runs/51897745521) 双端通过，两种继承次序均核对序号严格递增和新鲜来源相同。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。两种登记顺序均未向后来读者转交已完成实测。

<a id="err-193"></a>

## ERR-193

- [全局登记](../ERRORS.md#err-193) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:40 UTC · 双端代码审查 `e5bfa6a0`。
- 核对已传部分分块或已构造首页、尚未绑定宿主读者时的失败路径。传输、解析、授权复核或期限错误可能在 Security 留下部分输入或未绑定缓存。此时仅按组号清理找不到新样本。未观察到未授权投递。
- 首页安装失败均清空宿主游标并发送 `forget`。补部分输入、未取完的响应和随后空构建回归。待验。
- 2026-12-26 · [第二次候选复验](../STATUS.md#review-092) · 两端均通过部分分块和待发响应的清理测试。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。首次分页失败后分块、响应和宿主游标清理回归通过。

<a id="err-194"></a>

## ERR-194

- [全局登记](../ERRORS.md#err-194) · 092 · `pr/092-shared-persistence-view` · 2026-12-26 04:40:31 UTC · `e5bfa6a0` · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51897941208/job/160454396729)。
- 使用锁定依赖运行 Core 库测试。`live_child_is_counted_without_logging_process_identity` 中服务两项计数断言通过，树报告零缺口却在 startup_tree.rs 第 284 行取 `tree_rss_kib` 时失败。其余 118 项通过。子进程可能在失去 RSS 后仍可确认身份。原机涉及的 PID 未知。以已退出未回收的真实子进程独立验证，保留活子进程全部断言。
- [160455512155](https://github.com/zemeng5208/winstrata/actions/runs/51898292964/job/160455512155) 同轮复现新旧两个测试失败。已退出未回收子进程身份可核对，VmRSS 已缺失。原算法仅对身份遗漏计缺口，求和时空项却直接传播。现按成员统计一次计数缺口，其他完整项继续汇总。[160456249558](https://github.com/zemeng5208/winstrata/actions/runs/51898519825/job/160456249558) 原活子进程、未回收子进程和宿主缺项 3/3 通过。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。Linux 进程树统计缺失已计入缺口，存活和退出回归均通过。

<a id="err-197"></a>

## ERR-197

- Error ID: ERR-197 · [全局登记](../ERRORS.md#err-197) · 计划 093（`pr/093-gui-write-storm-and-all-plugins`，基线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`）。
- 发现时间：2026-12-26（`session_092` Windows 11 本机实测分析）。
- 环境：本机 Windows 11 家庭版 Build 26200，i7-13650HX（20 逻辑核），15.6 GB 内存，WD PC SN560 1 TB，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472`（run `51931341454`），`156.27 s` / 150 个 1 Hz 采样。
- 复现方法：在 D 盘工作区启用 `strata.pulse` 运行正式 Release 桌面 GUI，观察 `plugins\state\strata.pulse\` 与 `data\metrics\` 文件增长。
- 证据：`plugins\state\strata.pulse\history.jsonl` 增长 `+2.49 MB`（`13.22 MB -> 15.71 MB`，27/27 次刷新，约占 D 盘净增的 95%，折合约 `1.46 GB/day`），`latest.json` 重写 27/27 次；同期压缩 `Hybrid`（`data\metrics\s00000003.wsg`）仅增长 `+101 KB`（小 25 倍）。生产代码零读取者（仅遗留测试读取）。
- 根因：压缩 `Hybrid` 成为权威存储后，`strata.pulse` 仍在每次刷新时继续追加冗余明文 `history.jsonl` 并重写 `latest.json`。
- 影响：每天约 `1.46 GB` 无效明文 D 盘写入（约为压缩 `Hybrid` 存储增量的 25 倍），并在磁盘留存重复明文遥测。
- 修复计划：PR 093 停止追加 `history.jsonl` 与重写 `latest.json`，`peaks.json` 仅变更时写入，保持压缩 `Hybrid` 为唯一真值。
- 复测结果：[093 开发验证](../STATUS.md#pr-093)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。
- 当前状态：客户端实测见 [OI-068](../OPEN_ITEMS.md#oi-068)。

<a id="err-198"></a>

## ERR-198

- Error ID: ERR-198 · [全局登记](../ERRORS.md#err-198) · 计划 093（`pr/093-gui-write-storm-and-all-plugins`，基线 `2aa74d3bc2c7d54abfa12b49b0783bedb7582fed`）。
- 发现时间：2026-12-26（`session_092` Windows 11 本机实测分析）。
- 环境：本机 Windows 11 家庭版 Build 26200，i7-13650HX（20 逻辑核），15.6 GB 内存，WD PC SN560 1 TB，Release `4e9fb7748b21cc52bebda25fec01fc9b768f7472`（run `51931341454`），`156.27 s` / 150 个 1 Hz 采样。
- 复现方法：在 `marker_count > 0` 且未打开历史快照的情况下运行正式 Release 桌面 GUI，每 2 秒轮询 `/state`，统计 `winstrata-desktop.exe` 逻辑读取与 CPU 耗时。
- 证据：`156.27 s` 采集窗口内，`winstrata-desktop.exe` 产生 `258.713 MB` 逻辑读取与 `14.578 s` CPU 耗时，期间每次轮询均重新重放 `journal.wsj`（`1.07 MB`+）。
- 根因：`marker_count > 0` 且未打开历史快照时，`Core::markers()` 在每次 2 秒 `/state` 轮询均重新打开 `Hybrid` 并重放 `journal.wsj`（`1.07 MB`+）。
- 影响：稳态轮询期间产生不必要的重复磁盘/缓存读取与桌面进程 CPU 占用。
- 修复计划：PR 093 在 `Core` 新增按元数据键控的 `markers_cache`（锁定/写入/目录/日志变更时失效，且始终先核对保险库锁定态）。
- 复测结果：[093 开发验证](../STATUS.md#pr-093)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。
- 当前状态：客户端实测见 [OI-068](../OPEN_ITEMS.md#oi-068)。

<a id="err-201"></a>

## ERR-201

- [全局登记](../ERRORS.md#err-201) · 093 · 2026-12-26 13:44:57 UTC · [51956154060](https://github.com/zemeng5208/winstrata/actions/runs/51956154060) · GitHub Actions
- 两端 Core 标记测试向 drop_segments 重复传入同一段。按段去重，保留删除、重放和保险库锁定断言。
- [开发复测](https://github.com/zemeng5208/winstrata/actions/runs/51960403533)通过。[093 候选与主线复测](../STATUS.md#post-093)均通过。

<a id="err-208"></a>

## ERR-208

- [全局登记](../ERRORS.md#err-208) · 094 · 2026-12-27 03:18:41 UTC · [093 / #103](https://github.com/zemeng5208/winstrata/blob/eb20cb3f6012b4932006031027b058b12d5cf52f/docs/records/modules/core.md#err-201)
- 主线 eb20cb3f 的中英文核心登记各在 ERR-198 前后出现两份相同的 ERR-201。重复插入导致链接目标不唯一。保留 ERR-198 后的完整条目、失败证据和复测链接。
- 仅移除重复副本，候选和主线分别核对两种语言的锚点唯一性。

<a id="err-229"></a>

## ERR-229

- [全局登记](../ERRORS.md#err-229) · 097 · 2026-12-28 00:37 UTC · [52196094099](https://github.com/zemeng5208/winstrata/actions/runs/52196094099)
- GitHub 隔离分支 Windows 和 Linux 作业 161406789263、161406789732 各回读全部 10,043 个点。用例数值由 102 回绕至 0 时，十对同刻点的二十个位置有差异。新增断言按插入顺序比对，Hybrid 实际按时间和值排序。
- 仅按查询键对预期数据排序。保留返回次序逐点比较，并核对总数和 201 个稀疏温度点。双平台复测中，读取器、既有断言和时限均未更改。
- [隔离分支复测](https://github.com/zemeng5208/winstrata/actions/runs/52196792818)通过 Windows 20 项和 Linux 24 项，逐点核对 10,043 个读数、201 个温度点及两次提交。长时实测和候选验收单独进行。

<a id="err-238"></a>

## ERR-238

- [全局登记](../ERRORS.md#err-238) · 098 · U05 · 2026-12-28 11:06 UTC · [52281285885](https://github.com/zemeng5208/winstrata/actions/runs/52281285885)
- [作业 161681945043](https://github.com/zemeng5208/winstrata/actions/runs/52281285885/job/161681945043) · Ubuntu 对 0af362e0 做完整工作区构建时，-Dwarnings 在 plugins/strata-pulse/src/session.rs 第 14 行报错。提取历史写入逻辑后仅测试引用 ErrorKind。先前单包检查中已出现警告。启用流程未能运行。
- 测试改用 io::ErrorKind，只删除未使用的导入。维持原警告门槛，复验两个平台。 [整合复测](https://github.com/zemeng5208/winstrata/actions/runs/52282899721)通过 Windows 75 项和 Linux 81 项。覆盖实际工作区构建、原有进程身份和旧范围尾批可读性。

<a id="err-245"></a>

## ERR-245

- [全局登记](../ERRORS.md#err-245) · 098 · U05 · 2026-12-29 02:33 UTC · [52432280328](https://github.com/zemeng5208/winstrata/actions/runs/52432280328)
- [作业 162194552791](https://github.com/zemeng5208/winstrata/actions/runs/52432280328/job/162194552791) · 复查 7e8f08e1 在 Windows 上的故障测试及源码。前两次提交后阻挡 samples.tmp，第三个实测点已写入且确认帧数达到三。Pending::submit 在兼容文件返回错误时没拿到提交号，界面可能仍显示第二批，修复兼容文件后也不更新。原测试仅核对帧数和重开后的实测点。
- 在原写锁内将实际提交号传入现有回调。确认帧数与非空实测提交号同时更新。空批修复不覆盖原编号，不重发实测点。两端及内置界面检查失败与重试的实际编号。
- [8dae3fea](https://github.com/zemeng5208/winstrata/actions/runs/52434217287) 通过 Windows 111 项、Linux 115 项。独立工作区兼容文件受阻时编号从第二批升至第三批，修复后编号保持不变。四个原始点重开后齐全。两端拒绝互相矛盾的计数，核对捕获期间写入受阻状态变化。[WebView2 和 Chrome](https://github.com/zemeng5208/winstrata/actions/runs/52434407433) 12 组语言、主题组合逐一核对页面实际提交号、故障与修复、已存端点只出现一次和待存历史导航。72 组布局通过。保留候选和主线复验任务。

<a id="err-251"></a>

## ERR-251

- [全局登记](../ERRORS.md#err-251) · 100 · U05 · 2026-12-29 12:41 UTC · [52522141928](https://github.com/zemeng5208/winstrata/actions/runs/52522141928)
- [作业 162493985447](https://github.com/zemeng5208/winstrata/actions/runs/52522141928/job/162493985447) · 准备版 068c4255 在 Ubuntu 24.04 和 [Windows](https://github.com/zemeng5208/winstrata/actions/runs/52522141928/job/162493985710) 用严格工作区检查构建时，pipeline.rs 有四处 E0499。字符串闭包长期借用同一可变写入函数。原指纹还遗漏可选字段，可能误将冲突当作重投。
- 保留既有有界事件键，用派生相等比较直接核对输入引用，报告不写原文。Pulse 预览与桌面共用 300 秒默认值。[Windows](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132087) 已编译并通过完整字段冲突与 10,043 条输入检查，整组继续复验。
- [双端复验](https://github.com/zemeng5208/winstrata/actions/runs/52526935582)在 5d8cbd37 通过，警告按错误处理。精确比较包含可选字段，原值只在输入批次内使用，无新增持久化指纹。

<a id="err-252"></a>

## ERR-252

- [全局登记](../ERRORS.md#err-252) · 101 · U05 · 2026-12-29 12:43 UTC · [52522182158](https://github.com/zemeng5208/winstrata/actions/runs/52522182158)
- [作业 162494124754](https://github.com/zemeng5208/winstrata/actions/runs/52522182158/job/162494124754) · Windows Server 2022，7216de04。在所选范围内创建两个程序目录和共享文件硬链接。记录后查询关系、详情和固定设置，在 u05_app_archive_pins.rs 第 213、517、977 行返回 permission_denied。Ubuntu 已运行至桌面集成。
- 选中路径与规范路径的表示可能不同。定位拒绝环节，保留用户、设备、工作区、关系两端校验，复验真实硬链接、越界与撤权。
- [Windows 定位](https://github.com/zemeng5208/winstrata/actions/runs/52524958922/job/162503582372)三例均在第 5 处校验出现所选短路径与规范路径不符。e6f4c6ee 对输入先核所选根，对已存档案锚点按当前规范根复核。硬链接、身份、固定和越界断言通过。[旧搜索入口](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921763)另见 [ERR-256](#err-256)。
- [Windows、Linux](https://github.com/zemeng5208/winstrata/actions/runs/52527833741) 在 b98d5377 通过范围内读取、硬链接、相似路径、Linux 链接跳转、撤权和重开。真实共享库加载由 [OI-069](../OPEN_ITEMS.md#oi-069) 继续跟踪。

<a id="err-255"></a>

## ERR-255

- [全局登记](../ERRORS.md#err-255) · 100 · U05 · 2026-12-29 12:50 UTC · [52523658706](https://github.com/zemeng5208/winstrata/actions/runs/52523658706)
- [作业 162499132087](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132087) · Windows Server 2022，d08ac5dd。重复缓存事件用例在 u05_pipeline_policy.rs 第 253 行触发 12 KiB 限制。JSON 重复编码完整临时路径和空字段 25 次。标准 10,043 条验算通过。
- 保留 25 条事件、条数和字节上限。按实际传输正文复核预算，保留超限明确拒绝，双端复测。
- Ubuntu [162499132363](https://github.com/zemeng5208/winstrata/actions/runs/52523658706/job/162499132363) 同样复现。[双端](https://github.com/zemeng5208/winstrata/actions/runs/52526935582)保留 25 条完整路径的有界求值，另用固定路径走 25 条自定义预览。含中文和转义的 12,288 字节通过、12,289 字节拒绝。改为向内存计数器序列化，替代长度估算，存储格式与压缩不变。

<a id="err-256"></a>

## ERR-256

- [全局登记](../ERRORS.md#err-256) · 101 · U05 · 2026-12-29 13:06 UTC · [52526531578](https://github.com/zemeng5208/winstrata/actions/runs/52526531578)
- [作业 162508921763](https://github.com/zemeng5208/winstrata/actions/runs/52526531578/job/162508921763) · Windows Server 2022，e6f4c6ee。应用列表和待存合并通过，旧检索按 PackagedTool 查不到结果，见 u05_app_archive_pins.rs 第 890 行。SearchScope 仍用选定短路径校验已存规范路径，缺少档案特有的对象授权复核。
- 搜索、画像、关系图和档案复用同一范围和归属检查。补测撤权前后和关系对象，并在双端复验。
- [双端预检](https://github.com/zemeng5208/winstrata/actions/runs/52527833741)在 b98d5377 通过。共用档案范围检查，按需查询直接关系端点及所属应用。授权时搜索、画像和图均可用，移除原根目录后两个详情入口拒绝访问，搜索结果消失。
