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
- 重测结果: 在头 `fc75e7e80abd5602e222fc4a7738536ccd759b3b`（运行 `46265775559`）上，`Linux workspace checks` 于 `2026-11-29T13:08:28Z` 成功（[作业 141355286531](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286531)），`windows-2022` 上的 `Windows workspace checks` 于 `2026-11-29T13:09:38Z` 成功（[作业 141355286845](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355286845)），`Workspace checks` 于 `2026-11-29T13:09:44Z` 成功（[作业 141355913792](https://github.com/zemeng5208/winstrata/actions/runs/46265775559/job/141355913792)）；Windows 11（`10.0.26200`）本机 `winstrata-runtime --test lifecycle` 通过 `5/5` 且全部 11 个无特权下游 crate 通过。
- 当前状态: 已在分支 `pr/031-strata-net` 解决（已在头 `fc75e7e80abd5602e222fc4a7738536ccd759b3b` 的双端 CI 验证通过）

<a id="err-109"></a>

## ERR-109

- 2026-12-14 02:54 UTC，计划 074、[#80 首次检查](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151359174031)，Windows Server 2022，提交 `2a50999`。
- 运行 `cargo test --locked --workspace`，网络插件集成测试在 `plugins/strata-net/tests/net.rs:535` 预期错误却收到成功响应。Windows 检查失败，暂时阻塞合并。
- 原因未明。此次变更未修改该插件及其用例。保留原断言，在同一提交上[复测](https://github.com/zemeng5208/winstrata/actions/runs/49201271639/job/151360600902)通过。若再现，保存当次环境和时序，单独复现并核查预期，再决定修复方式。
- [当前状态](../ERRORS.md#err-109) · 同一提交复测未复现，继续跟踪。

<a id="err-219"></a>

## ERR-219

- [全局登记](../ERRORS.md#err-219) · U04 · PL-02 · 2026-12-27 14:33 UTC · [L191-L218](https://github.com/zemeng5208/winstrata/blob/abeee47503477988401cbea805eae9d610def9e4/plugins/strata-net/src/lib.rs#L191-L218)
- 095 代码复核，Windows 与 Linux 共有。用包含残缺 JSON 或不可读统计文件的 Net 状态目录启动，NetEngine::open 将两者视为新建并立即写默认值。原写端在替换成功前截断目标，可能重置累计值或留下残件。未发现用户设备上发生损失的证据。
- 区分不存在和读失败，限量并验证读取，在原目录用私有文件提交。用托管机核对发布失败时旧字节保持、重启回读和恢复。
- [托管复测](https://github.com/zemeng5208/winstrata/actions/runs/52129282588)通过 Windows 50 项、Linux 47 项，覆盖损坏文件、链接和替换冲突。冲突后不自动重试或覆盖，候选及主线单独验证。

<a id="err-220"></a>

## ERR-220

- [全局登记](../ERRORS.md#err-220) · U04 · PL-02 · OI-025 · 2026-12-27 14:38 UTC · [L435-L459](https://github.com/zemeng5208/winstrata/blob/abeee47503477988401cbea805eae9d610def9e4/plugins/strata-net/src/lib.rs#L435-L459)
- 095 代码复核。Net 尚无快照时，首个拓扑请求的文本可传入 run_observation，任意策略字符串或越界容量可进入聚合统计文件，违反字段限制。未标记流量及连接信息仍仅限内存。
- 首次观测使用宿主策略，隔离拓扑参数并限制策略模式和容量。用隔离测试标识、原策略和工作区文件检查复验。
- [拓扑及计数复测](https://github.com/zemeng5208/winstrata/actions/runs/52129282588)双平台通过，覆盖首次拓扑调用、原策略及停止提交。文件仅保留带版本的累计值和已校验设置。

<a id="err-223"></a>

## ERR-223

- [全局登记](../ERRORS.md#err-223) · 096 · 2026-12-27 15:11 UTC · [52128648914](https://github.com/zemeng5208/winstrata/actions/runs/52128648914)
- 复核 abeee475 的 core/src/plugins/net.rs 和 plugins/strata-net/src/lib.rs。仅授权不存在的网卡时，直接请求仍可传空 interfaces 数组或自行指定范围。拓扑取自未裁剪的适配器快照，切换范围后的分页也可能沿用旧快照。桌面查询已拦截任意载荷。无用户数据外传证据。
- 宿主管理接口范围。拒绝越界选项，范围变化后使旧视图失效，构图前筛选网卡、路由、邻居和 DNS。两平台用不存在的网卡和运行中的数据源复测，未标记连接明细继续只在内存处理。复测中。
- [实时范围复测](https://github.com/zemeng5208/winstrata/actions/runs/52129282588)在 Windows 与 Linux 通过，含不可用网卡、宿主限定范围和未标记流量。候选、主线全量复核真实路由和锁定撤权。

<a id="err-224"></a>

## ERR-224

- [全局登记](../ERRORS.md#err-224) · 096 · 2026-12-27 15:19 UTC · [52126708200](https://github.com/zemeng5208/winstrata/actions/runs/52126708200)
- GitHub Windows 2022 真实界面和 25 插件运行 660 秒。Net 定时提交两次共 618 B，关窗后没有观察到尾批和 joined 标记。PluginHost::drop 只通知四个采样器停止，其余由 Live::finish 直接终止。攒批试验将累计值暂存在内存，正常退出也可能丢失末批。试验未进入产品基线。
- 将 Net 纳入已有的限时正常停止流程。精确核对暂停、停止、热重载、关窗前后计数，包括 25 插件实测。保留原退出时限。待复测。
- [双端生命周期复测](https://github.com/zemeng5208/winstrata/actions/runs/52129282588)通过。[整窗复验](https://github.com/zemeng5208/winstrata/actions/runs/52196304994)同时运行 25 插件，主动轮询 660.047 秒。关窗前文件 302 次、内存 332 次，退出后重新读取 332 次和 `joined`，旧进程号被拒。候选、主线各自复核。

<a id="err-231"></a>

## ERR-231

- [全局登记](../ERRORS.md#err-231) · 096 · 2026-12-28 01:07 UTC · [52200209609](https://github.com/zemeng5208/winstrata/actions/runs/52200209609)
- 合并前审查 096 分支发现，比对旧内容到发布新文件之间仍有窗口。若两个合法网络实例同时使用同一状态目录，两者可能都比对成功，随后覆盖彼此计数。没有用户设备发生损失的证据。
- 每个工作区的网络运行进程持有同一把独占文件锁，校验文件隐私。复用零字节锁文件，不记录观测。Windows 51 项和 Linux 48 项通过，覆盖另一工作区并行、争用和真实热重载。候选和主线另行复验。
