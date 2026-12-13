# StrataSecurity 安全状态观测插件

[English](../../architecture/SECURITY_PLUGIN.md) · [插件宿主](PLUGINS.md) · [037 记录](../records/STATUS.md#pr-037) · [模块错误登记](../records/modules/strata-security.md)

## 范围与客观状态语义

`strata.security`（`winstrata-strata-security`）为默认禁用的只读原生内置插件，客观观测 Windows 安全配置、权限、证书及非系统加载模块，不修改策略、注册表或 ACL。

| 领域 | 行为说明 |
|---|---|
| 安全姿态 | 只读读取 Windows Defender 实时保护/防篡改、防火墙三配置档、UAC（`EnableLUA`）、进程提权（`TokenElevation`）、UEFI Secure Boot、TPM、BitLocker 与 LSA 保护（`RunAsPPL`、`LmCompatibilityLevel`）；权限不足或平台不支持项诚实标为 `inaccessible` 或 `unsupported`。 |
| 证书与根库 | 只读枚举 `HKLM\...\SystemCertificates\{ROOT,CA}` 与 `HKCU\...\ROOT` 证书指纹计数（Linux 储备读取 `/etc/ssl/certs`）并追踪跨次扫描变更。 |
| 授权权限与模块观测 | 对宿主已授权的 `audit_paths` 执行只读属性/权限观测，并可复用 `winstrata_kernel::capture()` 客观记录非系统路径加载模块。 |

## 宿主边界与平台覆盖

- Core 宿主（`core/src/plugins/security.rs`）在每次 `security.observe`、`security.items` 与 `security.audit` 调用前后核验运行/未暂停、权限、保险库解锁与已授权规范路径（拒绝符号链接/重解析点）。
- 所有响应通过分页严格控制在 1,024 UTF-8 字节内，并将变化投影为 `security.posture.changed`、`security.cert.changed`、`security.policy.changed`、`security.acl.changed` 与 `security.module.observed` 总线事件。
- **Windows 10/11 x64**：复用已锁定 `windows-sys = "=0.61.2"`。
- **Linux 技术储备**：零新增 crate（`src/linux.rs`），诚实标注 Windows 专用安全项 `unsupported`，支撑双平台 CI 验证（`AG-65`）。
