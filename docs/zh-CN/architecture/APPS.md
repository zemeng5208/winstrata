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
