# StrataApps 软件生命周期插件

[English](../../architecture/APPS.md) · [插件宿主](PLUGINS.md) · [035 记录](../records/STATUS.md#pr-035) · [模块错误登记](../records/modules/strata-apps.md)

## 范围与结果语义

`strata.apps`（`winstrata-strata-apps`）为默认禁用的只读原生内置插件，在宿主已授权目录与操作系统只读软件清单内观测软件生命周期，不执行被观测程序、不修改系统或用户文件、不提供通用清理或强力卸载。

| 领域 | 行为说明 |
|---|---|
| 基线与重建历史 | 首次扫描建立基线并将既有软件显式标注为 `provenance: "reconstructed"` 及置信度；后续扫描通过增量对比识别真实观测到的 `install`、`run`、`update` 与 `uninstall`。 |
| 自动与手动会话 | `apps.observe` 自动对比连续扫描识别生命周期变化；`apps.session`（`begin` / `end` / `cancel` / `status` / `diff`）针对单个已授权安装包、脚本、可执行文件或目录记录前后文件、卸载注册表与 `PATH` 差异，且与 `StrataSnapshot` 手动快照完全独立。仅有时间重合而无路径、目标目录、注册表或标识因果依据的变更显式标记为 `ambiguous`（`timing_overlap_only`），不计入目标软件增量。 |
| 软件档案与残留 | `apps.profile`（`summary`、`usage`、`remnants`、`artifacts`）呈现确认路径、版本/发布者、安装方式（`msi`/`msix`/`exe`/`portable`/`scripted`/`unknown`）、活动 PID（复用 `winstrata-kernel::capture`）、注册表/环境变量/Shell 关联提示、共享/系统所有权及卸载后只读残留证据与置信度。 |
| 分布式磁盘占用 | 覆盖 `program`、`config`、`cache`、`logs`、`user_data`、`updates`、`downloads`、`remnants`、`shared` 全部 9 类占用，明确区分逻辑大小（`logical`）与物理实际占用（`actual`），通过卷/文件标识对硬链接去重（`hardlink_saved`）并计量稀疏/压缩节省（`sparse_saved`），跨应用共享文件保持 `shared` 归属。 |

## 宿主边界与平台覆盖

- Core 宿主（`core/src/plugins/apps.rs`）在每次调用前后核验运行/未暂停状态、`history.read`（跨插件需 `plugin.call`）、`storage.private`、加密保险库已解锁及已授权规范根目录，拒绝符号链接、重解析点及越界目标。
- 所有帧回复通过游标分页（`offset` / `next`）严格控制在 1,024 UTF-8 字节内；未处于预算暂停时将生命周期变化投影为版本 1 协议事件（`app.installed`、`app.updated`、`app.running`、`app.uninstalled`、`app.session.started`、`app.session.finished`、`app.remnant.detected`）发布到 `EventBus`。
- **Windows 10/11 x64**：复用已锁定 `windows-sys = "=0.61.2"` 只读读取 `HKCU`/`HKLM` 卸载键、`WOW6432Node`、MSIX `Packages` 与 `HKCU\Software\Classes` Shell 关联提示，使用 `GetFileInformationByHandle` 硬链接去重与 `GetCompressedFileSizeW` 计量稀疏/压缩实际占用。
- **Linux 技术储备**：只读扫描已授权目录与 XDG `.desktop`，使用 `MetadataExt::blocks() * 512` 与 `(dev, ino)` 支撑双平台 CI 验证（`AG-65`）。

<a id="shared-activity"></a>

## 080 · 监测范围内的运行软件

[共享视图](PLUGINS.md#shared-activity) 按规范化后的可执行文件路径合并本次进程。只处理宿主核验过的程序文件，不再枚举进程或扫描目录。查看模式不载入原安装清单，不更新软件会话。相同文件名的不同路径分开显示。仅凭运行不能判定安装归属。硬链接别名仍可能分组显示。 同批查看沿用这一份文件核对结果。

Windows 复用只读属性句柄，拒绝重解析点。用 [FILE_STANDARD_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info) 区分文件长度与分配空间，无法取得分配量时显示未知。Linux 技术储备沿用现有文件块统计。两者均为当前文件的占用信息，无法推算进程写入或 SSD 磨损。

[089](DEPENDENCY.md#program-details) 允许待处理的软件活动与依赖程序列表共用下一份进程实测。仍由 Apps 核对文件占用和分组进程号。额外字段只交给获准的软件活动读者和主动查看详情的读者。取不到分配量时保留未知，不推断安装、读写或文件归属。

<a id="app-archive"></a>

## Plan 101 (U05-C) · 按应用归档档案、多会话折叠与严格身份边界

按应用归档档案（`core/src/app_archive.rs`）直接复用既有 `Hybrid` 的 `ObjectRecord`（JSON body `<= 256 KiB`）、`Relation(from, kind, to)` 与 `Event` 编码，**零变更 `Hybrid` 二进制格式**（`WSJ1`/`WSS1`/`WSR1`/`WSD1`/`WSZ1`/`WSE1` 逐字节不变），不重建用户库，也不修改 `core/src/platform/*`；既有索引查询（`core/src/index.rs`）复用了同一 `ArchiveScope` 规范锚点与撤权校验边界。

### 严格身份边界与防误合并规则

每条 `app-archive` 受当前 `(device, user, workspace)` 与 `CollectionScope` 双重门禁隔离。身份主键（`kind = "app-archive"`，`id = "app:<archive_id>"`）按以下优先级确定：

1. 明确安装包 ID（`package_id`，如 MSIX Family、MSI ProductCode 或卸载注册表键）→ `identity_confidence = "observed"`；
2. 安装实例 ID（`install_instance_id` = 规范 `install_root` + 主可执行文件 `(volume_serial, file_id_128)`，仅在通过 `SearchScope` 校验的授权路径上以只读句柄调用既有 `core::file_identity` 读取，绝不越权探测未授权路径）→ `identity_confidence = "observed"`；
3. 仅有路径或进程名、缺少明确安装或文件身份证据 → 显式分立并标注 `identity_confidence = "inferred"` 或 `"unknown"`。

下列边界严禁自动合并：

- **同名不同安装根或不同安装包**：生成不同 `archive_id`，绝不合并。
- **卸载重装或路径复用**：当 `install_instance_id` 或主程序 `(volume_serial, file_id_128)` 变化且无明确升级证据（同一 `package_id`）时，新建独立 `archive_id`；软件版本仅作为历史属性数组 `versions: [{version, first_seen_ns, last_seen_ns, evidence}]` 保存。
- **进程会话与 PID 复用**：每条 `app-session`（`kind = "app-session"`，`id = "appsess:<session_id>"`）强制以 `(boot_id, pid, started_unix_ns)` 作为唯一进程实例键；PID 复用因 `started_unix_ns` 或 `boot_id` 不同必开新会话。
- **子进程归属**：仅当 `(parent_boot_id, parent_pid, parent_started_unix_ns)` 实证匹配父会话时建立 `Relation(parent_sess, "spawned_child", child_sess)` 计入父应用，否则独立分立并标为 `inferred` 或 `unknown`。

### 界面一条、底层分段追加与迟到修正

- **短任务与长任务分段**：短任务退出时一次性封口（`sealed = true`）；长任务按 UTC 左闭右开窗口 `[window_start_ns, window_end_ns)` 与单调运行耗时 `monotonic_duration_ms: u64` 追加紧凑 `app-segment`（`kind = "app-segment"`，`id = "appseg:<session_id>:<window_start_ns>:<seq>"`），通过 `Relation(app_id, "has_segment", seg_id)` 与 `Relation(session_id, "has_segment", seg_id)` 关联，避免反复重写膨胀单体 JSON。
- **结构化段字段**：记录 `app_id`、`session_id`、`window_start_ns`、`window_end_ns`、`monotonic_duration_ms`、`action_category`、`count`、`read_bytes`、`write_bytes`、`outcome`（`normal` | `error`，异常与正常分列）、`peak_or_delta`、有界 `key_fact_refs`（最多 32 项指向独立重要 `Event`/`ObjectRecord`，超限记入 `overflow_ref_count`）、`policy_version`、`precision_ns` 与 `gap_reason`，省略无意义空值，禁止无限增长 `"other"` 明细。
- **乱序与迟到修正**：封口后迟到事实禁止覆写旧段，须追加带来源与证据的修正段（`is_amendment = true`、`amendment_of = Some(prior_seg_id)`），查询折叠时叠加并输出 `amendment_count`。
- **同代未提交尾部合并**：`ArchiveTailView` 沿用与 U05-B `RecordStatus` 同名同线缆值的状态枚举（`saved` | `pending` | `gap`），合并 `Hybrid` 已提交段与同代未提交 U05-B `PendingTailSnapshot` 对象/关系/事件（按 `id` 与 `(device, provider, epoch, sequence)` 严格去重，跨提交翻页不重算），输出结构化 `summary_facts` 供前端渲染中英文 1–2 行折叠摘要。

### 5 类 ObjectRecord 的 `path` 授权锚点（旧读端 fail-closed 兼容）

全部 5 类新增 `ObjectRecord.body` 均固化 `"path"` 授权锚点，且 `SearchScope::allows`（`core/src/index.rs`）复用 `ArchiveScope`（按当前规范根目录重验存储锚点与关联双端），确保既有 `index-search`、`object-profile`、`relation-graph` 与 `history-v1` 天然 fail-closed，绝不向旧读者越界或撤权后泄露：

| ObjectRecord 类型 | 必需授权字段 | 授权复核规则 |
|---|---|---|
| `shared-file` | `path`（规范绝对路径）、`volume_serial`、`file_id_128`、`lifecycle_gen`、`source`、`confidence`、`evidence` | `app_archive` 与旧 `SearchScope::allows` 统一执行同源 `admits_file` 与父目录规范化防穿越（已删除文件追溯最近存在父目录）。 |
| `app-archive` | `name`、`install_root`、可选 `exe_path`，并固定写入 `path = exe_path`（缺省取 `install_root`） | `app_archive` 强制核验 `admits_directory(install_root)`、`admits_software(name)` 及 `(user, workspace)` 归属；旧读端通过 `path` 自动受门禁约束。 |
| `app-session` / `app-segment` | `app_id` 与继承自所属 `app-archive` 的 `path` | `app_archive` 额外复核所属 `app-archive` 仍在当前 `SearchScope` 内；旧读端通过 `path` 同步受门禁约束。 |
| `relation-fact` | `from_id`、`to_id`、`path`（锚定目标共享文件路径） | `app_archive` 查询与 `pin_preview` 强制执行双端授权复核 `allows(from_obj) && allows(to_obj)`，任一端撤权或缺失即过滤并计入 `unauthorized_excluded`。 |

另见[共享 DLL 双向关系](DEPENDENCY.md#app-archive)、[归档数据边界](DATA.md#app-archive)、[固定保护预览](STORAGE.md#pin-protection)、[`archive-v1` 协议](PROTOCOLS.md#archive-v1)与 [`/history/apps` 界面](FRONTEND.md#app-archive)。
