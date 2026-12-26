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

<a id="live-security"></a>

## 087 · 安全状况

在插件中心启用 StrataSecurity，保存监测目录，启动实时监控。从插件详情或“进程与活动”打开“安全状况”。默认只读系统设置、进程权限和证书存储。可以勾选监测目录，或添加范围内的本机文件和目录，一次共选 0 至 4 项。只检查属性。Windows 的只读标志不能证明当前用户的有效写权限。该页不读取所选文件内容或目录下的 `security.json`，不读写 037 的基线和分页游标。

系统项只描述观测来源。Windows 显示 TPM 服务配置、BitLocker 的 BootStatus、防篡改注册表值及各项配置。配置不能证明硬件存在、卷已受保护或实时防护已生效。缺值、拒绝或无法完整枚举时显示不可读或部分结果，证书项显示计数与有限的指纹样本。见 [ERR-171](../records/modules/strata-security.md#err-171)。

用户另行启用 StrataProcess，授权进程范围并勾选加载文件后，宿主才请求一次[实际进程采样](PROCESS.md#module-projection)。进程、程序映像和加载路径都须满足当前范围，限 32 条。只读检查显示样本序号和原采样时间。勾选项默认关闭。停用 Process 不影响独立检查。撤回 Security 后两种检查都失效，见 [ERR-172](../records/modules/core.md#err-172)。

重新检查时比较当前页面的两次结果。属性用完整路径，加载文件用 PID、启动时间和路径，其余按类别与来源标识匹配。未再次观测到的项目保留上次证据，不推断删除。切换目标、清空、离开或隐藏页面、锁定、撤权或相关实例变化时丢弃旧数据。保留原有原生扫描、审计和事件接口。详见[内部协议](PROTOCOLS.md#security-view)、[授权与并发](PLUGINS.md#security-view)及 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)。

<a id="shared-persistence"></a>

## 092 · 共享持久化核对

[共享持久化视图](PLUGINS.md#shared-persistence)在 `security.observe` 上新增仅限宿主 `invoke_raw` 的内部指令：`persistence-v1/services/<chunk>`（`<= MAX_TRANSFER`）、`persistence-v1/startup/<chunk>`（`<= MAX_TRANSFER`）、`persistence-v1/build`、`persistence-v1/page/<json>`、`persistence-v1/next`、`persistence-v1/forget` 与 `persistence-v1/clear`。宿主 `invoke_payload` 拦截公开 `PluginHost::call` 的 `persistence-v1/` 前缀，公开入口同时通过严格 JSON 反序列化拒绝非 JSON 指令。

`persistence-v1/build` 在内存中构建单一不可变 `PersistenceCache`，并通过 `wire::Transfer` 返回第 0 页（每页 24 行，`<= 32` 帧）。后续 `page` 按 `kind`、`flaggedOnly` 与 `offset` 零重采翻页且不续期空闲锁。`pause`、`stop`、`disable`、`fault` 与末位读者 `persistence-v1/forget` 立即释放 `PersistenceCache`。该路径与 037 `SecurityEngine`（`security.json`、基线、游标）及 087 `security-view` 完全隔离。

条目仅使用 **9 项客观配置标记白名单**（`auto_start`、`non_system_path`、`unquoted_spaces`、`config_unavailable`、`exit_nonzero`、`binary_absent`、`disabled`、`partial_read`、`machine_scope`），绝不输出启发式或恶意软件定性。`/activity/security` 以独立卡片挂载 `<PersistenceReading />`，支持可选勾选运行中的 `StrataServices` 与 `StrataStartup`，每次重新 `open` 同步重置 `flaggedOnly = false`，并在离开、隐藏、锁定、范围变更或提供方 PID 变化时即时清除。详见[协议](PROTOCOLS.md#shared-persistence)与 [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14)。
