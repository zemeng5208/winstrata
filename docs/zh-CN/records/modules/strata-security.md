# StrataSecurity 模块错误登记

[English](../../../records/modules/strata-security.md) · [全局错误](../ERRORS.md) · [未验收事项](../OPEN_ITEMS.md) · [StrataSecurity](../../architecture/SECURITY_PLUGIN.md)

本登记表依据 [AG-63](../../AGENTS.md#ag-63) 记录 `plugins/strata-security` 与 `core/src/plugins/security.rs` 相关缺陷。

<a id="err-171"></a>

## ERR-171

- 2026-12-24 05:50 UTC · [087](../STATUS.md#pr-087)，既有 037，Windows，基线 `25ab95a4`。源码走查确认，未修改操作系统配置。检查 `src/windows.rs` 中读取 Defender 配置值失败的分支。`read_dword` 在键值缺失、类型不符和读取失败时均返回 `None`，原分支与零值一起显示启用。证书枚举错误与正常结束走同一路径，首次失败可显示为空。TPM 服务读取失败也误作不存在。
- [RegQueryValueExW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regqueryvalueexw) 与 [RegEnumKeyExW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regenumkeyexw) 都区分成功和失败。缺值或拒绝访问不能证明功能已启用。证书枚举遇到正常结束码才表示读完。保留有证据的配置值，其他状态标明不可读或部分读取。核对系统检查与共享页对相同结果的解释，使用受控分支测试和托管 Windows 只读实测。修复与复测前阻断 087。
- [TPM 设备](https://learn.microsoft.com/en-us/powershell/module/trustedplatformmodule/get-tpm?view=windowsserver2025-ps)、[卷保护](https://learn.microsoft.com/en-us/windows/win32/secprov/getprotectionstatus-win32-encryptablevolume)与 [Defender 运行状态](https://learn.microsoft.com/en-us/defender-endpoint/manage-tamper-protection-individual-device)各有独立的状态来源。现有只读查询只标明 TPM 服务配置、BootStatus 和 TamperProtection 注册表值、实时保护设置。保留数值，不据此断言防护生效。
- `5559a2bb` 在 [Windows 225 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188)和 [Ubuntu 207 项](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672)中通过。Windows 已验证真实缺值、零值、非标准开关值、未完成枚举、只读配置值和不可读状态，未提权。
- 仍须在 Windows 10/11 和授权的提权环境完成 [E2E-14](../OPEN_ITEMS.md#e2e-14)。
- [087 候选与主线](../STATUS.md#post-087)的对应回归通过。保留各轮日志和客户端验收。
