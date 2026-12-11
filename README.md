# WinStrata

[简体中文](README.zh-CN.md)

WinStrata is a modular, local-first Windows system observability platform. It is designed to trace system changes, analyze software lifecycles, and inspect network activity on Windows 10 and Windows 11 x64.

Core, the official desktop GUI and 16 official plugin implementations are in the workspace. The [engineering record](docs/records/STATUS.md#phase-2-review) tracks Phase 2 acceptance and remaining Windows validation. The development release follows the [acceptance plan](docs/roadmap/ACCEPTANCE.md).

## Run from source

Follow the [host setup guide](docs/architecture/DEVELOPMENT_TOOLCHAIN.md) for the pinned tools and OS prerequisites. From the repository root, run

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

Windows uses WebView2. On a Linux development host, keep the terminal open and visit the printed loopback URL on the same machine. It contains a private session token. Press Enter to stop the Linux host.

After the build, run `cargo dev verify` on a [suitable test host](docs/architecture/DEVELOPMENT_TOOLCHAIN.md#verification).

## Project references

- [Documentation index](docs/INDEX.md)
- [Product scope and official plugins](docs/architecture/PRODUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security reporting](SECURITY.md)
- [Apache License 2.0](LICENSE)
