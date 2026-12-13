# 开发工具链

[English](../../architecture/DEVELOPMENT_TOOLCHAIN.md) · [文档索引](../INDEX.md)

PR 001 建立 Rust 与 pnpm 工作区，以及 Linux 与 Windows 共用的开发入口。

## 已批准的工具链

| 工具 | 版本 | 声明 | 用途 |
|---|---|---|---|
| Rust 与 Cargo | 1.100.0 | [rust-toolchain.toml](../../../rust-toolchain.toml) | 编译 Rust 工作区与开发工具。 |
| Node.js | 24.22.3 LTS | [package.json](../../../package.json) | 运行 JavaScript 工作区工具。 |
| pnpm | 11.25.0 | [package.json](../../../package.json) | 解析并锁定 JavaScript 工作区依赖。 |

使用官方发行版，将匹配的工具加入 PATH。Rustup 从当前项目读取工具链版本，Rust 编译还需可用的宿主链接器。Rust 和 Cargo 可采用 Apache-2.0 或 MIT，Node.js 为 MIT 并附带组件许可，pnpm 为 MIT。已批准的 Node 版本为安全发行版，满足 pnpm 最低 Node 22.13 的要求。来源见 [Rust 发布公告](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/)、[Node.js 发布公告](https://nodejs.org/en/blog/release/v24.22.3)、[pnpm 注册表元数据](https://registry.npmjs.org/pnpm/11.25.0)。

## 首次获取和运行

安装 Git 和 rustup。用普通用户运行 `git clone https://github.com/zemeng5208/winstrata.git` 和 `cd winstrata`，在项目中运行 `rustup show active-toolchain`。按上表安装 Node。若缺少 pnpm，可在用户管理的 Node 环境中执行 `npm install --global --ignore-scripts pnpm@11.25.0`。先用 `node --version` 和 `pnpm --version` 核对版本。

- Windows 10/11 x64 需要 MSVC C++ 生成工具、x64 Windows SDK 和 WebView2 运行时。宿主还需要 x64 `WebView2Loader.dll`，可将匹配的加载器放在 `winstrata-desktop.exe` 旁。
- Linux x64 仅用于开发，需要 C 链接器、OpenSSL 3 的 `libcrypto.so.3` 和本机回环接口。容器能编译成功，仍可能缺少运行测试所需的内核能力。
- 语言测试需要带 `venv` 的 [Python](../../../toolchains/runtimes.json) 3.11 或更高的 3.x 版本，以及上表指定的 Node 版本。可用 `WINSTRATA_PYTHON` 和 `WINSTRATA_NODE` 指定测试使用的可执行文件。

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

首次初始化会获取锁定的依赖。Windows 会打开桌面窗口。Linux 开发时保持终端开启，只在本机访问打印的地址，按回车退出。地址中含有私密会话令牌，请勿转发。首次试用可准备一个空目录保存数据，在另一个目录放一份临时文本文件。

- **快速设置。** 选择这两个目录，点击“快速开始监控”。Windows 目录选择器仅回填路径。对尚未选择插件的新工作区，快速设置会启用性能、健康和预算，启动实时监控并打开性能页。数据默认无限期保留，跳过开机启动、加密、MCP 和基线创建，不开启网络监测或脚本。
- **自定义设置。** 选择语言和位置，选择或跳过插件，再分别填写监测目录和可选的文件类型，例如 `txt`。网络监测还需选择网卡。设置保留天数（留空表示无限期）、开机启动、加密和 MCP。如需加密，在首次记录前启用并妥善保管口令。建立或跳过基线后，从仪表盘手动启动监控。

重新打开工作区时监控处于停止状态。加密工作区需先解锁。参见 [061 客户端实测](../records/CLIENT_061.md)。“性能、自检与预算”显示[启动用量](BUDGET.md#desktop-startup)。

## 统一命令

在仓库根目录或项目子目录运行以下命令。

| 命令 | 行为 |
|---|---|
| `cargo dev doctor` | 定位项目根目录，核验当前 Rust、Cargo、Node.js 和 pnpm 的版本。 |
| `cargo dev init` | 执行环境预检，获取 Rust 锁定依赖并安装按锁文件解析的 pnpm 工作区。 |
| `cargo dev build` | 使用已提交的锁文件构建 Rust 工作区。 |
| `cargo dev verify` | 运行 Cargo 工作区测试并验证 pnpm 锁文件的冻结解析。 |
| `cargo dev cross-probe` | 在 Linux 上构建并检查 [Windows x64 控制台与驱动链接探针](WINDOWS_CROSS_BUILD.md)。 |

Rust 使用工作区根目录的 [Cargo.toml](../../../Cargo.toml) 与 [Cargo.lock](../../../Cargo.lock)。pnpm 使用 [pnpm-workspace.yaml](../../../pnpm-workspace.yaml) 与 [pnpm-lock.yaml](../../../pnpm-lock.yaml)，将随交付纳入应用包和共享前端包。两个生态各维护一个根锁文件。工具从项目根目录启动子命令并使用当前宿主的工具链。Cargo 默认使用工作区的构建目录，pnpm 的依赖仓库与缓存在 `.winstrata/` 下。生成产物、安装目录和本地缓存均被 Git 忽略。

<a id="verification"></a>

## 验证

先构建，再执行 `cargo dev verify`，确保运行时程序和隔离垫片已生成。在隔离的测试账户下允许回环、子进程及操作系统沙箱。Linux 实机测试需要 Landlock、实际设备挂载卷、procfs 和可观测的服务及模块。请保留隔离机制。验证提前停止时，运行 `cargo test --locked --workspace --no-fail-fast` 和 `pnpm install --frozen-lockfile --lockfile-only` 收集其余结果，用 `git diff --exit-code -- Cargo.lock pnpm-lock.yaml` 核对锁文件。[059 记录](../records/STATUS.md#pr-059)区分了本地环境限制和托管 CI 结果。

仓库已包含官方界面构建产物。Rust 构建不会重新生成它们。修改前端时，先运行 `node --test --test-isolation=none packages/ui/tests/first-use.test.mjs`，再在能联网且有 `curl` 和 `tar` 的 x64 开发机运行 `node packages/ui/build.mjs`。构建器按锁定版本获取上游源文件并改写 `packages/ui/dist`。检查生成差异后重新运行 `cargo test --locked -p winstrata-desktop`。Windows 目标检查和链接探针完成后，仍需原生 WebView2、托盘、驱动及系统验收。

## 验收范围

PR 001 在当前可用环境构建并执行开发工具。Rust crate 使用标准库，JavaScript 工作区根包没有依赖。Linux 的验证记录见[项目进度](../records/STATUS.md)。Windows 环境验证及 Windows x64 应用和驱动交叉构建按[路线图](../roadmap/PLAN.md)推进，PR 002 引入的工作区质量检查见 [CI 与合并门禁](MERGE_GATES.md)。
