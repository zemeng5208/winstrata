# WinStrata

[English](README.md)

WinStrata 是一款模块化、本地优先的 Windows 系统可观测性平台，面向 Windows 10 和 Windows 11 x64，计划提供系统变更追踪、软件生命周期分析与网络观测。

当前工作区已包含 Core、官方桌面 GUI 及 17 个官方插件实现。[工程记录](docs/zh-CN/records/STATUS.md#phase-2-review)列出第二阶段验收及剩余 Windows 验证，开发版按[验收方案](docs/zh-CN/roadmap/ACCEPTANCE.md)交付。

## 从源码启动

先按[开发环境指南](docs/zh-CN/architecture/DEVELOPMENT_TOOLCHAIN.md)准备指定版本的工具和系统依赖，再从仓库根目录依次运行以下命令。

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

Windows 使用 WebView2 打开窗口。Linux 开发环境下请保持终端开启，在同一台机器上访问终端打印的本地地址。地址含会话令牌，请勿分享。按回车可停止 Linux 宿主。

构建完成后，在[满足测试条件的环境](docs/zh-CN/architecture/DEVELOPMENT_TOOLCHAIN.md#verification)运行 `cargo dev verify`。

## 项目资料

- [文档索引](docs/zh-CN/INDEX.md)
- [产品范围与官方插件](docs/zh-CN/architecture/PRODUCT.md)
- [贡献流程](docs/zh-CN/CONTRIBUTING.md)
- [安全报告](docs/zh-CN/SECURITY.md)
- [Apache License 2.0](LICENSE)
