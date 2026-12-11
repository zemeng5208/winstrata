# StrataTrust 工程记录

[English](../../../records/modules/strata-trust.md) · [全局错误](../ERRORS.md) · [架构](../../architecture/TRUST.md) · [OI-065](../OPEN_ITEMS.md#oi-065)

033 开发者主动阅读平台规范版本 fc2ee948d8517b72675596541c1a6c54dcabdf52。Windows 11 26200 普通用户通过 Core 启动原生插件。cargo test --locked -p winstrata-strata-trust --test host 覆盖嵌入签名、仅目录签名、文件改动、未签名、本机来源区域、原始事件关联、哈希复用、宿主重启后的更新历史、范围变更与禁用后的句柄释放。测试夹具位于测试用户临时目录。客户端覆盖见 [OI-065](../OPEN_ITEMS.md#oi-065)。

<a id="err-038"></a>

## ERR-038

2026 年 12 月 11 日在 Windows 11 x64 的 033 提交前宿主实测中发现。首轮三项测试通过两项。检查独立进程创建的文件时，返回提供方 windows.read_directory_changes，新测试却预期为 strata.trace。Trace 协议中插件是来源设备，Windows 通知 API 是提供方。错误断言阻断了对真实来源的验收。修复后同时核对两项身份，并与原始 Trace 查询的事件序号、时间逐项匹配。修复后三项测试通过，加入范围收窄用例后四项全部通过。提交前已解决。

<a id="err-040"></a>

## ERR-040

2026 年 12 月 11 日在 Windows 11 x64 26200、PR #47 头提交 9de0926 发现。位于十二层中文目录内的文件通过用户范围检查，随后启动失败并提示“filter payload does not fit a plugin frame”。完整路径超过原生协议单字段的 1,024 字节上限，同轮的短授权路径测试通过。修复后宿主先授权，再按 UTF-8 字符边界分片传输，直到子进程打开目标文件才释放父目录。轮询绑定原调用者、路径和任务。继续沿用公开接口和协议上限。使用原用例实测首次得到完整报告，重复核验复用哈希，撤销范围后拒绝访问。已在 Windows 11 修复并复测。同轮六项测试还发现了并发历史问题 [ERR-039](core.md#err-039)。[全局错误台账](../ERRORS.md)。

<a id="err-043"></a>

## ERR-043

2026 年 12 月 11 日，测试合并提交 0875848 在 Windows 11 普通用户下的八项宿主测试全部失败。已授权文件完成核验，获取结果却返回 permission_denied。原生任务完成时，宿主会在解析结果前消费活动票据；新增的最终范围检查误把已消费票据当成撤权。已改为比较传输前后实际持久化范围，任务票据仍按原生命周期消费。范围真的发生变化时继续拒绝结果。宿主回归同时覆盖正常交付和实际撤权。[候选运行](https://github.com/zemeng5208/winstrata/pull/47/checks) · [全局台账](../ERRORS.md)。
