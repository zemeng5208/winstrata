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
