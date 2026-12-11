# StrataTrust 工程记录

[English](../../../records/modules/strata-trust.md) · [全局错误](../ERRORS.md) · [架构](../../architecture/TRUST.md) · [OI-065](../OPEN_ITEMS.md#oi-065)

033 开发者主动阅读平台规范版本 fc2ee948d8517b72675596541c1a6c54dcabdf52。Windows 11 26200 普通用户通过 Core 启动原生插件。cargo test --locked -p winstrata-strata-trust --test host 覆盖嵌入签名、仅目录签名、文件改动、未签名、本机来源区域、原始事件关联、哈希复用、宿主重启后的更新历史、范围变更与禁用后的句柄释放。测试夹具位于测试用户临时目录。客户端覆盖见 [OI-065](../OPEN_ITEMS.md#oi-065)。

<a id="err-038"></a>

## ERR-038

2026 年 12 月 11 日在 Windows 11 x64 的 033 提交前宿主实测中发现。首轮三项测试通过两项。检查独立进程创建的文件时，返回提供方 windows.read_directory_changes，新测试却预期为 strata.trace。Trace 协议中插件是来源设备，Windows 通知 API 是提供方。错误断言阻断了对真实来源的验收。修复后同时核对两项身份，并与原始 Trace 查询的事件序号、时间逐项匹配。修复后三项测试通过，加入范围收窄用例后四项全部通过。提交前已解决。
