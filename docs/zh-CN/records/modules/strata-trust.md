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

在测试合并提交 a638a21，托管 Linux 和 Windows 宿主均能交付正常结果并拒绝已撤销范围。Windows 11 另发现下列时序问题。[CI 运行](https://github.com/zemeng5208/winstrata/actions/runs/48745020834)。

<a id="err-044"></a>

## ERR-044

2026 年 12 月 11 日，PR #47 在 Windows 11 实际检出候选 a638a21，撤销活动范围并取消原核验后，立即检查另一个已授权文件偶发返回 busy，同轮八项宿主用例通过七项。原采集器设置停止标志后便答复取消完成，而旧线程可能仍持有文件并占用任务位置。显式取消和暂停现等待线程退出后才确认；禁用和停止继续由宿主监督进程退出。回归在取消后立即独占打开原文件写入，再启动新核验。Windows 11 普通用户连续八轮通过全部八项宿主用例。[全局台账](../ERRORS.md)。

<a id="err-046"></a>

## ERR-046

2026 年 12 月 11 日在 Windows 11 实测 PR #47 候选 8886caa，八项并行宿主测试中有一项尚未启动 Core 就在 TestDir::new 收到 Windows 错误 183（AlreadyExists）。原样本目录名使用进程号与系统时间，同进程内并行测试可能读到相同的时钟刻度。现在以原子序号分配名称，通过 create_dir 独占创建，遇到已有名称便重试，只清理成功创建的目录。按八线程连续跑十二轮，96 次宿主场景全部通过。[全局台账](../ERRORS.md)。

<a id="err-059"></a>

## ERR-059

2026-12-11 23:13 UTC，Debian 13 x64，草稿 #47，`1911c18` 与 `c40e1bf` 集成。[全局登记](../ERRORS.md) · [复测](../STATUS.md#pr-033-sync)

撤销范围用例直接配置目录，尚未完成引导就清空监测范围。059 正确返回 InvalidInput，导致在途结果断言未执行。宿主测试现通过引导选择目录、设置首次范围、明确跳过可选步骤。仍要求拒绝在途结果与后续访问。Linux 宿主 6 项全部通过。

<a id="after-060"></a>

## 与 060 集成

2026-12-11 23:51 UTC，Rust 1.100 Clippy 在 `--all-targets --no-deps -- -D warnings` 下指出 Windows `Zone.Identifier` 解码器用 `chunks_exact(2)` 处理固定长度分块。现直接读取完整的双字节单元，保留未配对代理项的替换字符，奇数字节流仍报告不可用，去掉中间向量。双平台 x64 严格复验通过。宿主测试 `windows_zone_requires_complete_utf16_code_units` 验证真实 UTF-16LE 流以及末尾多半个代码单元的情况。[结果](../STATUS.md#pr-033-after-060)。
