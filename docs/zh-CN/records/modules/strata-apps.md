# StrataApps 模块错误登记

[English](../../../records/modules/strata-apps.md) · [全局错误](../ERRORS.md) · [未验收事项](../OPEN_ITEMS.md) · [StrataApps](../../architecture/APPS.md)

本登记表依据 [AG-63](../../AGENTS.md#ag-63) 记录 `plugins/strata-apps` 与 `core/src/plugins/apps.rs` 相关缺陷。

计划 035（`strata.apps`）当前无未解决的已确认缺陷。本机 Windows 11 x64 集成测试（`plugins/strata-apps/tests/host.rs` `4/4` 通过）覆盖重建基线、真实可执行程序安装/运行/更新/卸载、只读残留证据、手动会话防时间重合误归因、硬链接与稀疏文件逻辑/物理占用分离、跨应用共享所有权及宿主加密锁定/范围/暂停/撤权边界。剩余 Windows 10、提权安装包矩阵及完整 E2E-03/E2E-09 流程继续在 [OPEN_ITEMS.md](../OPEN_ITEMS.md) 追踪。

<a id="err-151"></a>

## ERR-151

- 2026-12-17 00:12:28 UTC · [计划 080](../STATUS.md#pr-080) · [错误索引](../ERRORS.md#err-151) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/49938797377/job/153921109024)。
- 在当前账号主目录下选定程序目录，开启进程观察，授权 Process 和 Apps。运行目录内四个进程和另一目录下的同名程序。打开共享视图取样，预期四行，实际返回零行。[Windows 对照](https://github.com/zemeng5208/winstrata/actions/runs/49938797377/job/153921108482)通过。
- Linux 原生子进程清空环境，缺少 `HOME`，原私有目录检查无法识别本账号，因而排除了已授权路径。原有临时目录用例未覆盖主目录。保留清空环境，只在变量缺失且实际与有效用户号相同时用[标准库](https://doc.rust-lang.org/std/env/fn.home_dir.html)读取本账号主目录。仍要求目录为绝对路径，按分量区分大小写，未知账号和其他用户目录继续拒绝。
- 修复 `13064ea9` 增加空环境子进程、同名异大小写和其他用户用例。[原桌面流程](https://github.com/zemeng5208/winstrata/actions/runs/49940013398/job/153925301805)及[加密复测](https://github.com/zemeng5208/winstrata/actions/runs/50203060128)通过。状态为已修复复测，结果见[080 最终候选与主线](../STATUS.md#post-080)均已通过。

<a id="err-152"></a>

## ERR-152

- 2026-12-18 01:17:15 UTC · [计划 080](../STATUS.md#pr-080) · [错误索引](../ERRORS.md#err-152) · [Linux](https://github.com/zemeng5208/winstrata/actions/runs/50199606649/job/154817304948) 与 [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/50199606649/job/154817304464)。
- 提交 `ce3d6abd` 在加密工作区关闭仪表盘轮询，查看四个进程。8 秒自动锁定清屏与解锁恢复通过。仅结束已核对路径的测试 Apps 进程。2.35 秒后，宿主仍报告原 PID 正在运行，界面仍有四行。风险是用户误认已失效的结果仍可用。
- 宿主只检查登记表，不检查子进程是否退出。`8a03dabc` 在读取状态和共享投递边界复用子进程句柄做非阻塞检查。确认退出后移除本实例、断开关联、回收线程、记录故障与审计，保留用户选择。状态核验失败时不返回旧视图，不启动替代进程。
- [四项复测](https://github.com/zemeng5208/winstrata/actions/runs/50203060128)覆盖两端分别退出 Apps 和 Process。原时限内结果清空，另一实例 PID 不变。按界面指引在插件中心关闭并重新启用故障项，恢复四行，随后全局停止。状态为已修复复测，结果见[080 最终候选与主线](../STATUS.md#post-080)均已通过。

<a id="err-153"></a>

## ERR-153

- 2026-12-18 02:33 UTC · [080](../STATUS.md#pr-080) · [错误索引](../ERRORS.md#err-153) · Windows 自审。
- 在 `9a4e0719` 跟踪 `running_image` 到 Windows 的 `file_metrics`。旧清单在压缩长度查询失败时保留逻辑长度，普通文件的[压缩长度查询](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getcompressedfilesizew)也可能返回文件长度。共享界面把它显示成已分配空间，普通文件和查询失败时可能误导用户。
- `679fb9ee` 的共享视图通过同一只读文件句柄读取 [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info)，明确区分逻辑长度、分配量和未知。[原生测试](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854637046)和[Windows 窗口](https://github.com/zemeng5208/winstrata/actions/runs/50210830905/job/154854636885)通过。实际程序文件为 139 KiB，分配 140 KiB。未改旧清单或写入计数。查询失败分支经代码核对，缺少不支持该操作的真实卷，跟踪 [OI-067](../OPEN_ITEMS.md#oi-067)。

<a id="err-177"></a>

## ERR-177

- 2026-12-24 12:26:23 UTC · [全局登记](../ERRORS.md#err-177) · [088 / #98](https://github.com/zemeng5208/winstrata/pull/98) · [Ubuntu 24.04](https://github.com/zemeng5208/winstrata/actions/runs/51584003159/job/159432766672) · `987f0a71`。
- `cargo test --locked -p winstrata-strata-apps --test host shared_activity -- --nocapture` 并行执行三项。`shared_activity_projects_one_fresh_sample_and_discards_revoked_access` 在 `host.rs:129` 启动真实程序时触发系统码 26，其余两项通过。尚未进入该项的权限和采样断言。
- [execve(2)](https://man7.org/linux/man-pages/man2/execve.2.html) 的 ETXTBSY 表示可执行文件仍有写打开。原日志未区分目录内外，也没有记录持有者。检查测试程序的生成和复制，在托管机复现占用并核对独立文件、真实 PID、拒绝范围外同名进程和撤权。保留并行度、期限和全部断言，阻断合并。
- 复查同类复制后启动的测试。Apps 与 Security 使用同一份 `sample_app.rs`。将既有编译函数放到 `tests/support/program_pair.rs`。Linux 的同名程序分别交给独立 rustc 进程生成，等进程退出再运行。核对文件名相同和设备号、inode 组成的身份不同。Windows 保留复制。仅修改测试准备，不加等待、重试或外部依赖。原失败的具体持有者仍未知。
- [双端复验](https://github.com/zemeng5208/winstrata/actions/runs/51585670915) `baab09f3`。三台 Ubuntu 逐台验证副本写打开时启动得到 26，关闭后读到真实 PID。每台十轮，各轮并行执行原三项和另测 Security 过滤。定向 120/120 通过。随后三台 Ubuntu 和一台 Windows 各通过 7 项 Apps、4 项 Security，合计 44/44。保留首次失败，候选和主线继续复验。
- 2026-12-25 UTC · [088 候选和主线](../STATUS.md#post-088) · 两端真实同名文件、进程投影及安全范围过滤通过。

<a id="err-186"></a>

## ERR-186

- [全局登记](../ERRORS.md#err-186) · 091 / #101 · `main` · 2026-12-26 04:03:28 UTC · `a35be39a` · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160439475993)。
- `sharing_windows` 的三项 shared_activity 定向用例和 21 项桌面启用测试通过。接着运行软件包测试时，`shared_activity_joins_the_existing_process_worker_without_starting_another` 在 host.rs 第 728 行失败。启用 Process 后首次读取返回 `unavailable`，其余七项宿主测试通过。
- 原因未知。在托管 Windows 复跑原作业并排查 Process 至 Apps 传递过程。保留首次失败，问题解决前阻断下一项合并。
- 2026-12-26 04:13 UTC · [Windows baseline](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884341) · `7d89d00f` · 已复现同一行失败。严格读取等待 2012.481 ms 后 `RecvTimeoutError::Timeout`，并发工作线程首轮采集至保存耗时 1455.335 和 1466.251 ms。新一轮枚举约 285 ms。待核对唤醒提前量及投递顺序，保留原 2 秒预算。
- 原提交复跑 [160444565249](https://github.com/zemeng5208/winstrata/actions/runs/51893284652/job/160444565249) 通过，首次失败保留。严格请求未像模块请求一样唤醒原线程。首轮保存后仍从结束时再等 200 毫秒，第二轮保存比读者超时晚约 32 毫秒。将唤醒与加入在途采样分开。只有模块请求可加入在途采样，Apps 仍在枚举前领取。对照 [160444884076](https://github.com/zemeng5208/winstrata/actions/runs/51894968702/job/160444884076) 在另一台机器完成四轮软件包测试，129 次严格等待最长 1008.418 毫秒。不同机器耗时不作加速比。待正式修复的原流程复测。
- 2026-12-26 04:43:04 UTC · [160454396637](https://github.com/zemeng5208/winstrata/actions/runs/51897941208/job/160454396637) · 在第三台 Windows 机器上，提供方故障重开后首次读取（host.rs:752）再次不可用。另两台机器各四轮通过。保留唤醒，去除进程树二次装配，合并同批事件的物理写调用，发布前刷新。复验中，未认定原失败机的具体文件耗时。
- 2026-12-26 07:44:00 UTC · [views_windows 160514186264](https://github.com/zemeng5208/winstrata/actions/runs/51916702782/job/160514186264)（同次 [views_linux 160514186478](https://github.com/zemeng5208/winstrata/actions/runs/51916702782/job/160514186478) 通过）· 并行 Windows 包测试再次在 `host.rs:752` 严格读取处返回 `unavailable`。普通模式首轮中，`ProcessTracker::observe` 仍对全机进程与模块集合做了两次深拷贝、`append_events` 每行重复校验并分配临时字符串、`tree_json` 仍构建整份 `serde_json::Value` DOM，且实时读者投递排在 `checkpoint.save` 之后。在严格保留原 2 秒等待、3 秒总期限、事件刷新、暂停检查点与逐字节格式前提下，消除 `core/src/process.rs` 重复克隆，改用 64 KiB `BufWriter` 流式写出事件、直接写出逐字节等价的 `tree.json`，并在事件刷新与计数发布后先唤醒等待本轮的实时读者，补充全字段转义逐字节等价单测 `tree_json_matches_serde_json_with_escaped_fields_and_relations`。
- 2026-12-26 08:38:19 UTC · [51922376031](https://github.com/zemeng5208/winstrata/actions/runs/51922376031) 5/5 通过：`views_linux`（`160532455747`，297/297）、`views_windows`（`160532456149`，324/324）及三台 Windows 压测机（`160532456066`、`160532455983`、`160532456157`，各 4 轮并行 `shared_activity` + `strata-process`/`strata-apps` 与 24 项 `plugin_activation`，合计 324/324 通过）。待 PR #102 新候选与主线全量复验。
- 2026-12-26 UTC · [候选与主线](../STATUS.md#post-092)各通过 102/102。首次实测超时。唤醒与检查点修复后通过，保留原失败机文件耗时未知。

<a id="err-247"></a>

## ERR-247

- [全局登记](../ERRORS.md#err-247) · 097 · PR #107（`82a940f4`） · 2026-12-29 08:19:03 UTC · [52479035641 attempt 1 / job 162348747708](https://github.com/zemeng5208/winstrata/actions/runs/52479035641/job/162348747708)
- `codex/u04-program-view-candidate`（`e914627c`）的 `module-privacy-windows (apps)` 于 `08:18:49.701Z` 通过自动锁定清屏，于 `08:18:54.344Z` 通过设置与服务页解锁恢复。至 `08:19:03.411Z`（解锁后 `9.067 s`，超过该夹具 `8 s` 空闲自动锁定），`EXITED` 报告 `[ ['strata.process', 'stopped', false], ['strata.dependency', 'stopped', false], ['strata.apps', 'faulted', false] ] 0`，在 `u01-gui.mjs:240:33` 触发 `AssertionError: Expected values to be strictly equal: null !== 5344`。
- 首次失败虚拟机**未记录**第二次检查时刻的保险库锁定状态，故该机延迟原因仍标为**未知**。`9.067 s` 时刻的 `stopped,stopped,faulted` 指纹与下述 4 台宿主的 `8 s` 自动锁定行为一致。保持原有超时与隔离断言不变。
- 同提交重跑 [52479035641 attempt 2 / job 162356366423](https://github.com/zemeng5208/winstrata/actions/runs/52479035641/job/162356366423)（`08:26:32Z–08:29:25Z`）通过（`9/9` 作业全绿）。4 宿主二次锁定对照 [52480884121](https://github.com/zemeng5208/winstrata/actions/runs/52480884121)（`codex/u04-097-apps-lock-timing` @ `f15966a5`，4/4 PASS）分别测得未锁隔离 `2,732 / 2,751 / 2,793 / 2,775 ms`（`running,running,faulted`）、重锁 `9,043 / 9,051 / 9,101 / 9,082 ms`（`stopped,stopped,faulted`）及二次解锁后隔离 `2,709 / 2,714 / 2,760 / 2,738 ms`。保留首次失败记录。
