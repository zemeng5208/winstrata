# 服务插件错误登记

[English](../../../records/modules/strata-services.md) · [全局登记](../ERRORS.md)

`plugins/strata-services` 的权威错误记录。

<a id="err-020"></a>

## ERR-020

- Error ID: ERR-020
- 发现时间: 2026-11-27T20:37:52Z
- 关联 PR: GitHub PR #30，计划 022，头 `20b7bb1502fafde469dbec45d02294ecd1d21d0a`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022
- 复现方法: `cargo test --locked --workspace` 中的 `service_control_manager_observes_a_driver_and_denies_a_restricted_token`
- 证据: 受限令牌调用 `capture`，返回 `Os { code: 5, kind: PermissionDenied, message: "Access is denied." }`，而不是 `permission_denied` 的快照。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46064710156/job/140727118812)。同一作业中 `missing_image_probe_records_creation_start_type_and_deletion` 通过。Linux 工作区检查通过。Workspace 检查因 Windows 失败而失败。
- 根因: `capture` 在打开服务控制管理器之前读取 `MachineGuid`。受限令牌被拒绝读取该注册表值，因此管理器没有被打开，权限缺口没有被记录。
- 影响: Windows 工作区检查失败。拒绝访问的枚举没有被记成 `service.permission`。
- 修复计划: 身份读取被拒绝时仍然打开管理器。管理器拒绝访问仍是 `permission_denied`，清单为空。如果管理器能打开，服务行和驱动行保留，快照同时记录 `identity:5`。这个缺口不替换跟踪器已经知道的纪元。
- 重测结果: 在头 `1987f4826f92aaf5794d4678d3d4b43872932a97` 上，Windows Server 2022 通过了 `service_control_manager_observes_a_driver_and_denies_a_restricted_token`。受限采集设置了 `permission_denied` 并返回空清单。随后一次不受限采集仍然看到驱动。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687)。同一作业中 `missing_image_probe_records_creation_start_type_and_deletion` 失败。那次失败是 [ERR-021](#err-021)，不重新打开本缺陷。
- 当前状态: 已解决

<a id="err-021"></a>

## ERR-021

- Error ID: ERR-021
- 发现时间: 2026-11-27T21:07:32Z
- 关联 PR: GitHub PR #30，计划 022，头 `1987f4826f92aaf5794d4678d3d4b43872932a97`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022
- 复现方法: `cargo test --locked --workspace` 中的 `missing_image_probe_records_creation_start_type_and_deletion`
- 证据: `plugins/strata-services/tests/scm.rs:161` 的断言要求 `WinStrata022Probe` 有一条 `service.start-type` 事件，实际计数是 0。`ChangeServiceConfigW` 已经返回成功。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140737899687)。同一测试程序通过了 `service_control_manager_observes_a_driver_and_denies_a_restricted_token`。Linux 工作区检查通过。Workspace 检查因 Windows 失败而失败。[Workspace 作业](https://github.com/zemeng5208/winstrata/actions/runs/46068007014/job/140738578743)。已发布的 `winstrata/merge-policy` 状态成功。[策略状态](https://github.com/zemeng5208/winstrata/actions/runs/46068030319)。
- 根因: `OpenServiceW` 使用了 `wide` 编出的服务名，而 `wide` 没有写入结尾的 NUL。服务名本身不含 NUL。缓冲区后面的字节如果不是 0，打开就会失败，`start_type` 保持 `Unknown`，下一次采样与之相同，跟踪器就不发出 `service.start-type`。同一处缺失也解释了 `20b7bb1502fafde469dbec45d02294ecd1d21d0a` 上的那次通过：堆上碰巧是 0，打开成功了。配置缓冲区当时还是 `Vec<u8>`，而结构里有指针，那次读取是未定义行为。失败的作业没有记录 `config_error`；缺少 NUL 就是造成这个计数的缺陷。
- 影响: 该头上的 Windows 工作区检查和 Workspace 检查失败。在这次 Windows 探测再次通过之前，合并保持阻断。[OI-043](../OPEN_ITEMS.md#oi-043) 保持开放。E2E-03 和 E2E-14 保持开放。这不是 [ERR-019](../ERRORS.md#err-019)，也不重新打开 [ERR-020](#err-020)。编号 OI-043 时计划 025 占用 OI-040、OI-041 和 OI-042。仍开放的缺口现在是 OI-047 和 OI-048。OI-042 仍只对 Server 2022 的健康作业关闭。
- 修复计划: `wide` 在交给 `OpenServiceW` 之前补上 NUL。配置缓冲区按 `u64` 分配。探测测试在 `ChangeServiceConfigW` 之后仍然只采集一次，并且仍然要求 `WinStrata022Probe` 正好有一条 `service.start-type`。断言没有删掉。
- 重测结果: 已核对 `plugins/strata-services/src/windows.rs` 修复落盘（`wide` 追加 `[0]`、`query_config` 按 `vec![0u64; ...]` 对齐，并含单元测试 `a_service_name_passed_to_the_manager_is_null_terminated`）。在 `windows-2022` 上，`missing_image_probe_records_creation_start_type_and_deletion` 与 `service_control_manager_observes_a_driver_and_denies_a_restricted_token` 均已在合并后主分支 `96503e3a5b870c658f7fcbf04610a6a2efabb7c4`（[运行 46266963465 / 作业 141358973597](https://github.com/zemeng5208/winstrata/actions/runs/46266963465/job/141358973597)）与 PR #43 头 `5acae798b051abdf4119467f8a809b2cbc971d75`（[运行 46274462593 / 作业 141382471227](https://github.com/zemeng5208/winstrata/actions/runs/46274462593/job/141382471227)）全部通过。本结果解决 `ERR-021` 并在 Windows Server 2022 上关闭 [OI-043](../OPEN_ITEMS.md#oi-043)（客户端 Windows 10/11 仍属 `OI-001`，`E2E-03` 与 `E2E-14` 保持开放）。
- 当前状态: 已解决（已在 `windows-2022` `main` `96503e3a5b870c658f7fcbf04610a6a2efabb7c4` 及 PR #43 `5acae798b051abdf4119467f8a809b2cbc971d75` 实测通过）

<a id="err-103"></a>

## ERR-103

- 2026-12-13 20:42 UTC。[计划 071](../STATUS.md#pr-071)，Linux 开发虚拟机，Rust 1.100.0。见[全局登记](../ERRORS.md#err-103)。
- 执行 `cargo test --locked -p winstrata-strata-services` 在 `src/lib.rs:871` 的 `live_capture_keeps_a_stable_identity_and_does_not_invent_rows` 失败。沙箱外复现。虚拟机没有 `/proc/modules` 且没有活动服务条目，采集报告来源失败，跟踪器按约定输出缺口。
- 测试错误地要求所有空列表都产生零条记录，导致正确的失败提示被误判。此问题未修改产品行为。读取成功且列表为空时依然必须无记录，来源失败时严格要求一个 SourceFailure 缺口，拒绝访问时严格要求缺口及权限事件。三者均不得编造服务或驱动。
- 复测通过 13 个库测试、1 个快照测试与 1 个真实采集器集成测试，含暂停与禁用。本地测试缺陷已修正并复测。Windows 客户端覆盖保留在 U02。

<a id="err-139"></a>

## ERR-139

- 2026-12-16 00:40:02 UTC · [079](../STATUS.md#pr-079) · [全局记录](../ERRORS.md#err-139) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- [原主线复跑](https://github.com/zemeng5208/winstrata/actions/runs/49684125554/job/153044831392)于 00:42:25 UTC 在 `plugins/strata-services/tests/observe.rs:177` 的 `real_service_and_driver_observation_releases_on_disable` 失败。实际计数已增长，暂停后的文件未超过较早的实时计数，违反 `paused > settled`。原 CI 未记录分步时延。
- [真实采样对照](https://github.com/zemeng5208/winstrata/actions/runs/49685431623)只在测试分支于第二次实测计数递增后延迟 580 毫秒。Linux 和 Windows 旧实现分别在 290 和 200 纳秒 内答复，内存为 2，文件在答复及 450 毫秒后为 1，900 毫秒后为 2。原子标志只发出意图，采样线程尚未完成发布。
- 等采样线程完成当前工作和检查点后再确认，失败返回不可用。[双端定向复测](https://github.com/zemeng5208/winstrata/actions/runs/49715988046)各跑四轮原集成用例并加强即时核对。同一延迟下答复、450 和 900 毫秒均为 2。保留原超时、事件、恢复和释放断言。待真实候选和主线复验。

宿主整体关闭的另一项缺陷见 [ERR-144](core.md#err-144)。

- 2026-12-18 · ERR-139 [主线全插件](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447)复验通过。Services 用 21.030 毫秒确认，两个 450 毫秒窗口内文件与实时计数一致，另 24 项继续运行。 [候选](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` 与[合并主线](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` 的树和父提交一致。两次均通过 Windows 410 项、Linux 381 项及汇总检查。详见[复验记录](../STATUS.md#post-079)。

<a id="err-179"></a>

## ERR-179

- 2026-12-24 12:42:23 UTC · [全局登记](../ERRORS.md#err-179) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51587172189/job/159443348127)。排查 [ERR-176](core.md#err-176) 时检查共用配置路径。
- [初次对照](https://github.com/zemeng5208/winstrata/actions/runs/51586877316)中两台托管机的服务及驱动分别能放入默认 64 KiB，不能据此解释原图查询失败。保持实际 SCM 和原始重试公式，仅在独立诊断中改变起始容量，按完整名称集与 256 KiB 对照。[两台机器](https://github.com/zemeng5208/winstrata/actions/runs/51587172189)都在 16 KiB 起读服务时连续 12 次未读全。驱动在 20、24、28 KiB 均复现。旧容量从 16,384 变为 18,952、15,944、19,608 字节，不能保证前进。
- [EnumServicesStatusExW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-enumservicesstatusexw) 的剩余字节数不含本次已返回的行。原实现从头重读却直接改用剩余长度，较大清单可能持续重试，阻塞服务、暂停和依赖查询。复用内核已有的严格增长办法，至多 256 KiB。超限报告来源失败，不推断删除。对照取得两台各 239 项服务和 379、380 项驱动，名称集相符。
- 复用 [QueryServiceConfigW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-queryserviceconfigw) 文档的 8 KiB 上限，一次只读调用取配置，复用对齐内存。失败保留错误和部分状态，不读取上次内容。服务与驱动分别保留原 1,024 项上限，先截断再读取配置。复验真实服务、驱动、受限令牌、分页及 25 插件负载，先核对候选，合并后复验主线。
- [双端原生](https://github.com/zemeng5208/winstrata/actions/runs/51587707370) `5c08828b`，三台 Windows 各 54 项，Ubuntu 47 项。含服务与驱动重读、上限、受限令牌、缺失映像配置、依赖和实际暂停释放。[服务修复后](https://github.com/zemeng5208/winstrata/actions/runs/51587935871)三台 Windows 与一台 Ubuntu 的冷启动、同批四人图、逐页释放和重开通过。
- 2026-12-25 UTC · [088 候选和主线](../STATUS.md#post-088) · 小缓冲区与完整清单、上限、驱动和服务配置复验通过。
