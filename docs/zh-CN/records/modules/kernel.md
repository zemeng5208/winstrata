# 内核错误登记

[English](../../../records/modules/kernel.md) · [全局登记](../ERRORS.md)

`kernel` 的权威错误记录。

<a id="err-003"></a>

## ERR-003

- Error ID: ERR-003
- 发现时间: 2026-11-27，计划 003 期间。没有记录时钟时间。
- 关联 PR: GitHub PR #4，计划 003
- 环境: Linux x86_64，用固定的 WDK 导入库链接内核 PE32+ 探针
- 复现方法: `cargo dev cross-probe` 链接内核映像
- 证据: 第一次链接失败，因为所选 x64 WDK 导入归档没有导出 `KeQueryInterruptTime`。检查归档后，探针改用文档所列的真实导出 `KeQueryTimeIncrement`。两项探针和 PE 检查重新运行。没有执行 Windows 驱动。
- 根因: 所选导入不是该归档的导出
- 影响: 第一次 Linux 驱动链接失败
- 修复计划: 计划 003 合并前已实现
- 重测结果: 记录中的计划 003 探针完成链接，两次产物逐字节一致
- 当前状态: 已解决

<a id="err-007"></a>

## ERR-007

- Error ID: ERR-007
- 发现时间: 2026-11-27，计划 011 期间 `fcb7e3d61881a87e05d92f76846df86d6fdd7778` 的 Windows 工作区作业
- 关联 PR: GitHub PR #14，计划 011，后来的绿色头之前
- 环境: GitHub Actions `windows-2022`
- 复现方法: `cargo test --locked --workspace`。Core 进入现场交换后，`Observer::collect` 返回 Winsock 错误 10022（`WSAEINVAL`）。
- 证据: [Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46007292420/job/140533560835)。未绑定的 `SOCK_RAW` 在 `recv` 时返回该错误，于是连接表在测试读取之前被丢弃。同一提交的 Linux 通过。
- 根因: 原始套接字没有绑定，`recv` 返回 `WSAEINVAL`，采集器丢弃了连接表
- 影响: Windows 工作区检查失败，因此 Workspace 检查失败
- 修复计划: 把原始套接字绑定到一个非环回 IPv4 地址，并把采样错误留在缺口列表中。计划 011 合并前已实现。
- 重测结果: `ab01883653187bbebd5e9197a80a92b784d89e36` 在 Windows Server 2022 上通过两项现场网络测试
- 当前状态: 已解决

<a id="err-008"></a>

## ERR-008

- Error ID: ERR-008
- 发现时间: 2026-11-27。第一次记录的 Windows 失败在计划 011 的 `34385e9ad0c097d236dc2fce3a2bb675bd4042cb`。同一断言在合并 main `9f70e62` 之后的计划 012 头 `3a4136ece12b511b225812cad51b42d64ffd4649` 上再次失败。
- 关联 PR: 计划 011 和 012，各自审查头之前
- 环境: GitHub Actions `windows-2022`
- 复现方法: `service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed` 创建 `WinStrata008MissingImage`，`StartService` 失败，`DeleteService` 成功，下一次 `OpenServiceW` 仍能打开该探测服务
- 证据: 计划 011 恐慌信息为 “probe service still exists”。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46015372432/job/140561018902)。计划 012 在 `kernel/src/scm.rs:234` 以同一信息失败。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46004612235/job/140524531045)。`kernel/src/scm.rs` 与该测试曾经通过的 main 提交相同。
- 根因: `DeleteService` 已返回成功且句柄已关闭，但 `OpenServiceW` 立刻仍能找到探测服务。超出这次已记录竞态的服务控制管理器延迟未知。
- 影响: 两个头的 Windows 工作区检查都失败
- 修复计划: 最多等待两秒直到出现 `ERROR_SERVICE_DOES_NOT_EXIST`，关闭检查打开的句柄，探测服务仍在时测试仍然失败。测试没有跳过。计划 011 和 012 合并前已实现。
- 重测结果: `e0abe645789b1f32173612d22ce4459d42191dee` 通过该测试。`804576c7e64fe13685982a59f59e1ad8cb8257cf` 以 9 项内核测试、0 项失败通过该测试。
- 当前状态: 已解决

## 计划 060 复核

以下七项均关联[计划 060](../STATUS.md#pr-060)。2026-12-11 UTC，在 Debian 13 x64、Rust 1.100.0、基线 `c40e1bf` 复核。时间记录到确认测试或审查的分钟，更早的发现时间未知。用 `cargo test --locked --offline -p winstrata-kernel -p winstrata-service` 复现或核对基线中的对应 Windows 路径。修复前七个新增断言失败。修复后 Linux 调试和发布各通过 42 项，两个 x64 目标均通过严格 Clippy 检查。Windows 实际执行在 PR 单独跟踪。[全局登记](../ERRORS.md)。

<a id="err-061"></a>

## ERR-061

**驻留模块退出清理** · 23:24 UTC · 已修复并本地复测

Net 订阅两次，正常释放 Proc，让 Reg 卸载失败，退出时让 Fs 抛出 panic。旧宿主只收到两次显式调用。管理器缺少驻留模块的析构清理，服务会话释放最后一个引用时可能没有请求卸载。

退出时对 Ready 和 UnloadFailed 各处理一次，隔离故障，跳过已经释放的 Proc。回归按顺序观测到 Proc、Reg、Fs、Reg、Net。服务分派测试也确认每个驻留模块只清理一次。系统实际卸载仍属 OI-007。

<a id="err-062"></a>

## ERR-062

**采集通道清理** · 23:24 UTC · 已修复并本地复测

启动两个通道，让文件通道停止操作发生栈展开。原析构函数未请求停止注册表通道即退出，一个宿主故障可能让独立通道继续运行。

析构时按通道隔离栈展开。新测试记录到两次停止调用，已有失败、重试、订阅及显式停止断言均通过。进程直接中止时无法执行析构。

<a id="err-063"></a>

## ERR-063

**载荷边界** · 23:24 UTC · 已修复并本地复测

输入带链路填充的 40 字节空载荷 IPv4/TCP 报文、IPv4 分片及尾部有多余字节的 IPv6 UDP 数据报。原实现将剩余切片当成载荷，忽略声明长度。填充可能产生虚假采样或补足 TLS 记录。

先校验 IP 与 UDP 边界再分类，拒绝不完整报文及分片。已测选项、DF、逐字节截断、单字节载荷和完整 TLS 记录。另测 2,049 字节只保留 2,048 字节和两个请求上限。

<a id="err-064"></a>

## ERR-064

**方向与端点存储** · 23:24 UTC · 已修复并本地复测

IPv4 通配监听 443 时，原匹配会将 IPv6 本地端点判成入站，也可能把无关 IPv4 对端当成本机监听。旧实现对每条连接扫描全部监听，投影结束后才截断行数。

按地址族、地址和端口索引，通配匹配限于本机或回环侧。两个不确定场景均返回未知。输入 8,196 行时保留 8,192 行，记录缺失四行，最后一个监听仍能参与归因。真实回环测试通过。

<a id="err-065"></a>

## ERR-065

**进程内存与不完整采样** · 23:24 UTC · 已修复并本地复测

四行重复 PID 测试发现分配地址变化，原因是先分配第二个等长向量再搬移。Linux 还完整读取映射文件，并把映射不可读当成完整采样。Windows 将枚举错误一律视为正常结束，可能据残缺表判断进程消失。

原地去重，流式读取映射，标明受限状态并区分 Windows 枚举错误。测试保留首个已知启动时间，线程排序去重，复用存储，超过 4,096 行时标记截断。未对实际 Toolhelp 注入失败。

<a id="err-066"></a>

## ERR-066

**原生表边界** · 23:23 UTC · 已修正并交叉检查，原生证据见 PR

检查 `net/windows.rs` 与 `system/windows.rs` 发现，从字节对齐的分配中读取结构体，名称和指针未完整校验范围，奇数注册表字节数向下取整，SCM 从头重试时又把剩余字节数当成总容量。存在无效视图、截断或反复扩缩风险。未观察到系统崩溃或实际损坏的 Windows 返回值。

改用对齐存储，校验完整范围、计数、结束符、循环与增长，拒绝奇数长度。可移植缓冲区测试已拒绝越界、错位、溢出及缺少结束符的输入。Windows 专属用例检查过短的归属表和扩容上限。原生执行结果见 PR 候选。

<a id="err-067"></a>

## ERR-067

**SCM 负向测试所有权** · 23:23 UTC · 已修正并交叉检查，原生证据见 PR

审查 `kernel/src/scm.rs` 的同名分支发现，只要配置的映像路径匹配，测试就会删除先前已有的条目。路径相同无法证明所有权。未在真实主机触发碰撞，未为验证删除已有服务。

改用唯一名称与不存在的路径，拒绝重名，只清理本次创建句柄。复核确认已移除旧的配置查询和接管分支。保留缺失映像、显式删除、两秒内消失和受限令牌断言。原生执行结果记录在 PR 候选。
