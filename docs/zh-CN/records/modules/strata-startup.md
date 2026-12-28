# 启动插件错误登记

[English](../../../records/modules/strata-startup.md) · [全局登记](../ERRORS.md)

`plugins/strata-startup` 的权威错误记录。

这台 Linux 编写主机没有观察到 Windows 的 Run 键、启动文件夹、StartupApproved、快捷方式本地路径和任务计划程序。该限制是 [OI-049](../OPEN_ITEMS.md#oi-049)。它不是错误。[ERR-021](strata-services.md#err-021) 属于 `plugins/strata-services`，以服务登记的最新状态为准。

<a id="err-140"></a>

## ERR-140

- 2026-12-16 00:40:04 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-140) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- 复查与 [ERR-139](strata-services.md#err-139) 共用的暂停模式时确认。运行 `session::held_checkpoint`，Startup 的暂停应答不能保证读取到最新计数。主线常规用例未报告 Startup 失败。
- [真实采样对照](https://github.com/zemeng5208/winstrata/actions/runs/49685431623)只在测试分支于第二次实测计数递增后延迟 580 毫秒。Linux 和 Windows 旧实现分别在 331 和 400 纳秒 内答复，内存为 2，文件在答复及 450 毫秒后为 1，900 毫秒后为 2。原子标志只发出意图，采样线程尚未完成发布。
- 等采样线程完成当前工作和检查点后再确认，失败返回不可用。[双端定向复测](https://github.com/zemeng5208/winstrata/actions/runs/49715988046)各跑四轮原集成用例并加强即时核对。同一延迟下答复、450 和 900 毫秒均为 2。保留原超时、事件、恢复和释放断言。待真实候选和主线复验。

宿主整体关闭的另一项缺陷见 [ERR-144](core.md#err-144)。

<a id="err-150"></a>

## ERR-150

- 2026-12-17 00:16:43 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [全局记录](../ERRORS.md#err-150) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49939252886/job/153922681922).
- 提交 `16b34536`，候选 `3391ef75`，执行 `cargo test --locked --workspace`。真实窗口 6.802 秒挂载。`dropping_the_regular_host_finishes_all_sampler_checkpoints` 中 Process 和 Services 均已达三次，Startup 在第 8 秒仍未达三次，失败于 `apps/desktop/tests/plugin_activation.rs:684`。该用例未继续检查退出、重开与最终文件。另 12 项桌面激活用例通过。Windows 与汇总门禁阻断。
- 与 [ERR-140](#err-140) 对照，本次发生在暂停和退出之前。原日志没有各轮计数和线程错误。对完整并发负载另测读取、发布与计数进度，保留三采集器、原有断言、频率和期限。

- [三台 Windows 托管机](https://github.com/zemeng5208/winstrata/actions/runs/49940184754)各执行四轮完整并发桌面激活测试，156 项通过。首轮计划任务读取用了 2,432–3,671 毫秒，首次发布 20–46 毫秒。注册表和启动文件夹合计最多 3 毫秒。未见发布失败。
- [另四台分项对照](https://github.com/zemeng5208/winstrata/actions/runs/49940903713)每台读取 165 个任务文件。逐路径取元数据用了 721 和 867 毫秒。另两台复用[目录条目](https://doc.rust-lang.org/std/fs/struct.DirEntry.html#method.metadata)分别用了 0.129 和 0.114 毫秒。实际读取文件仍耗时 1.46–6.18 秒。最慢一台的计划任务阶段耗时 7.431 秒，至首次发布共 7.484 秒。确认冷启动串行读取影响前三次采样。原失败机停在哪次调用仍无法还原。
- [启动项采集器](../../architecture/STARTUP.md#task-scan)在首次扫描时并发读取独立文件，限制每个打开文件的读取量。保留 XML 解析、顺序、缺口与后续单线程采样。测试不预热，不复用旧样本。
- 2026-12-18 · [三台 Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50199408753)各跑四轮完整桌面激活和一轮启动项测试，195 项通过。首次读取计划任务分别为 3,277、1,820、1,811 毫秒，首次发布分别为 3,314、1,861、1,855 毫秒，均保留 168 条事实与 168 个事件。进入 Startup 计数检查后分别在 3,243、2,282、2,422 毫秒观察到三次采样。不同虚拟机的结果不能折算成同机加速比。保留原断言，仅在失败时增加计数和错误标记是否存在。待真实候选和主线。

- 2026-12-18 · ERR-140、150 通过宿主正常关闭、冷启动顺序对照与[主线全插件](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447)复验。Startup 用 1.151 毫秒确认，900 毫秒后同 PID 恢复。保留初次失败证据与原期限。 [候选](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` 与[合并主线](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` 的树和父提交一致。两次均通过 Windows 410 项、Linux 381 项及汇总检查。详见[复验记录](../STATUS.md#post-079)。

<a id="err-230"></a>

## ERR-230

- [全局登记](../ERRORS.md#err-230) · 096 · 2026-12-28 00:52 UTC · [52197999763](https://github.com/zemeng5208/winstrata/actions/runs/52197999763)
- 检查 Windows 独立计时分支 53d1bc49 时发现，`windows_cache.rs` 的临时计时语句引用 `super::windows`，而启动项库把 `windows.rs` 声明为 `host`。只停止这个已被替换的诊断，不采信其计时。未改产品，未取消任何门禁。
- 独立诊断改用声明的 `super::host`，保留原时限，[在三台 Windows 机器复测](https://github.com/zemeng5208/winstrata/actions/runs/52198043619)。
- 替代诊断在三台机器编译并运行，两台完整通过，一台复现[ERR-221](desktop.md#err-221) 的服务请求超时。计时模块改动不进产品。
