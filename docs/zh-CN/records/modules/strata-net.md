# StrataNet 错误台账

[English](../../../records/modules/strata-net.md) · [全局错误索引](../ERRORS.md) · [未验收与限制](../OPEN_ITEMS.md) · [网络插件](../../architecture/NET.md)

`plugins/strata-net`（`strata.net`）相关的设计待决与环境限制见 [OI-017](../OPEN_ITEMS.md#oi-017)、[OI-025](../OPEN_ITEMS.md#oi-025)、[OI-034](../OPEN_ITEMS.md#oi-034)、[OI-051](../OPEN_ITEMS.md#oi-051) 与 [E2E-04](../OPEN_ITEMS.md#e2e-04)，已签名内核驱动前置条件见 [OI-007](../OPEN_ITEMS.md#oi-007)。

<a id="err-030"></a>

## ERR-030

- Error ID: ERR-030
- 发现时间: 2026-11-29T12:59:12Z
- 关联 PR: GitHub PR #42，计划 031，分支 `pr/031-strata-net`，头 `1ec5ac1eebe692133224a3a4f6cc405c182a3012`
- 环境: GitHub Actions 运行 `46264995800` 中的 `ubuntu-latest`（`Linux workspace checks`，[作业 141352900229](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900229)）与 `windows-2022`（`Windows workspace checks`，[作业 141352900147](https://github.com/zemeng5208/winstrata/actions/runs/46264995800/job/141352900147)）
- 复现方法: `cargo test --locked --workspace` 将 `winstrata-strata-net` 构建到 `winstrata-runtime` 同目录后执行 `winstrata-runtime --test lifecycle`（`runtimes/tests/lifecycle.rs:167` 的 `official_plugins_stay_absent_until_their_own_plans`）
- 证据: 双端 CI 作业均通过了 `winstrata-core`、`winstrata-desktop`、`winstrata-kernel`、`winstrata-protocols` 与 `languages_windows.rs`，但在 `runtimes/tests/lifecycle.rs:167:5` panic：该测试要求尚未列入其 `collector_present(...)` 清单的官方内置插件保持 `phase == "implementation_absent"`，而 `winstrata-strata-net` 已随工作区编译在运行时同目录，使 `strata.net` 正常报告 `phase = "disabled"` 且 `availability = "ready"`。
- 根因: `runtimes/tests/lifecycle.rs` 中的进程外官方采集器白名单仅列出了 `winstrata-strata-process` 至 `winstrata-strata-storage`，遗漏了计划 031 新增的 `winstrata-strata-net`（`strata.net`）。
- 影响: 提交 `1ec5ac1eebe692133224a3a4f6cc405c182a3012` 上 `Linux workspace checks`、`Windows workspace checks` 与 `Workspace checks` 失败。
- 修复计划: 在 `runtimes/tests/lifecycle.rs` 中增加 `net_seeded = collector_present("winstrata-strata-net")`，在 `builtins.iter().all(...)` 中加入 `!report.enabled && report.phase == "disabled" && report.availability == "ready"` 判断，并检查 seeded 时的 `builtin_retained` 与缺失时的 `implementation_absent`。
- 重测结果: Windows 11（`10.0.26200`）本机构建 `winstrata-strata-net` 至运行时旁后，`cargo test --locked -p winstrata-runtime --test lifecycle` 通过 `5/5`（含 `official_plugins_stay_absent_until_their_own_plans ... ok`），且全部 11 个无特权下游 crate 通过；等待托管 Linux 与 Windows CI 复测修复提交。
- 当前状态: 未解决（待托管 CI 在修复提交上通过）
