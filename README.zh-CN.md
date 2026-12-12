# WinStrata

[English](README.md)

WinStrata 是面向 Windows 10 和 Windows 11 x64 的本地优先系统观测平台，可用于追踪系统变更、查看网络活动和回放监控历史。

当前开发版包含 Core、官方桌面应用及 17 个官方插件实现。[官方目录](docs/zh-CN/architecture/PRODUCT.md)列出 25 个插件，其中 7 个可在**插件中心**实时启停。[工程记录](docs/zh-CN/records/STATUS.md#phase-2-review)列出第二阶段验收及剩余 Windows 验证，开发版按[验收方案](docs/zh-CN/roadmap/ACCEPTANCE.md)交付。

## 从源码启动

先按[开发环境指南](docs/zh-CN/architecture/DEVELOPMENT_TOOLCHAIN.md)准备指定版本的工具、Windows SDK、WebView2 运行时和 x64 加载器。在仓库根目录构建整个工作区，确保桌面应用能找到运行时及插件程序。

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

Windows 会打开独立窗口。Linux 开发环境下请保持终端开启，在同一台机器上访问终端打印的本地地址。地址含会话令牌，请勿分享。按回车可停止 Linux 宿主。

## 开始监控

**快速设置默认在本机无限期保存数据，不启用加密。** 如需加密、指定保留期限或调整其他选项，请在首次记录前选择**自定义设置**，进入八步流程。

1. 在**快速设置**中点击**选择文件夹**，选一个空目录作为存储根目录。再为**要监测的文件夹**选择另一个放有测试文件的目录。也可手动填写绝对路径。
2. 点击**快速开始监控**。应用进入**性能、自检与预算**页面并启动这三项监测。开机自启、网络发现和脚本默认关闭。
3. 打开**插件中心**调整选择。另有网络、磁盘、过滤、脚本四项可实时启停。在已解锁的实时会话中，已有相应授权的开关立即生效。停止时改变选择，下次进入**实时监控**时生效。

网络页读取统计时不会发起扫描。即使能看到连接数，当前账户也可能没有抓包权限。磁盘页读取卷空间时不会触发 SMART 探测。切换到**历史回放**会停止实时插件。加密工作区需先解锁才能读取历史。

## 试运行脚本

[脚本工作台](docs/zh-CN/architecture/SCRIPT.md)需要同时具备 Python 3.11 或更高的 3.x 版本和 Node.js 24.22.3。可在启动前将 `WINSTRATA_PYTHON` 和 `WINSTRATA_NODE` 设为相应可执行文件的绝对路径。在 Windows 上，未设置的路径会按宿主的[本地工具目录约定](apps/desktop/src/bridge.rs)查找。解释器不可用时仍可编辑脚本。

实时监控时，在**插件中心**启用脚本，再打开**脚本工作台**。选 Python 并输入 `print(6 * 7)`，或选 JavaScript 或 TypeScript 并输入 `console.log(6 * 7)`。依次点击**保存源码**、**启用脚本**和**运行**，检查输出是否为 `42`。关闭脚本插件或结束实时会话后，本次脚本 ID 失效，源码仍保留在私有存储中。

## 验证情况

[Windows 11 客户端实测](docs/zh-CN/records/CLIENT_061.md)覆盖快速设置、加密历史、七项监测并行和三种语言脚本。整合回归通过 90 项。另测 Core 库，105 项中通过 103 项，其余两项需要写入系统级注册表，普通账户权限不足。Windows 10 和完整发布验收仍待验证。

构建完成后，在[满足测试条件的环境](docs/zh-CN/architecture/DEVELOPMENT_TOOLCHAIN.md#verification)运行 `cargo dev verify`。其余检查见[第二阶段复核](docs/zh-CN/records/STATUS.md#phase-2-review)及[验收方案](docs/zh-CN/roadmap/ACCEPTANCE.md)。

## 项目资料

- [文档索引](docs/zh-CN/INDEX.md)
- [产品范围与官方插件](docs/zh-CN/architecture/PRODUCT.md)
- [贡献流程](docs/zh-CN/CONTRIBUTING.md)
- [安全报告](docs/zh-CN/SECURITY.md)
- [Apache License 2.0](LICENSE)
