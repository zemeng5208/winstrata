# WinStrata

[简体中文](README.zh-CN.md)

WinStrata is a local-first system observability platform for Windows 10 and Windows 11 x64. It helps you trace system changes, inspect network activity and review monitoring history.

This development build includes Core and the official desktop app. The [official catalog](docs/architecture/PRODUCT.md) lists 25 plugins. The workspace has 17 implementations, seven of which you can switch on and off in **Plugins** during live monitoring.

## Run from source

Follow the [host setup guide](docs/architecture/DEVELOPMENT_TOOLCHAIN.md) for the pinned tools, Windows SDK, WebView2 Runtime and x64 loader. In the repository root, build the workspace so the desktop app can find the runtime and plugin executables.

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

Windows opens its own window. On a Linux development host, keep the terminal open and visit the printed loopback URL on the same machine. Keep the session token private. Press Enter to stop the Linux host.

## Start monitoring

**Quick setup keeps data locally, indefinitely and without encryption.** For encryption, a retention period or other options, choose **Custom setup** before recording. It opens the eight-step setup.

1. In **Quick setup**, choose **Browse…** to select an empty storage directory. For **Folder to monitor**, choose a separate folder with test files. You can also enter absolute paths.
2. Select **Start monitoring**. The app opens **Pulse, Health & Budget** and starts those three monitors. Automatic startup, network discovery and scripts stay off.
3. Open **Plugins** to change the selection. The other four live controls are Net, Disk, Filter and Script. Changes take effect immediately during an unlocked live session with the required permissions. When stopped, your choices apply the next time you select **Live**.

The network page reads statistics without scanning. Packet capture can be unavailable even when connection counts are visible. The disk page reads volume space without starting a SMART probe. Switching to **History** stops the live plugins. Unlock an encrypted workspace to read its history.

## Try a script

The [workbench](docs/architecture/SCRIPT.md) needs both Python 3.11 or newer in the 3.x series and Node.js 24.22.3. Before launch, set `WINSTRATA_PYTHON` and `WINSTRATA_NODE` to absolute paths to the executables if needed. On Windows the host also checks its [local tool layout](apps/desktop/src/bridge.rs) for unset paths. You can edit scripts if an interpreter is unavailable.

During live monitoring, turn on Script in **Plugins**, then open **Scripts**. Choose Python and enter `print(6 * 7)`, or choose JavaScript or TypeScript and enter `console.log(6 * 7)`. Select **Save Source**, **Enable script** and **Run**. Check for `42` in the output. Turning off Script or ending the live session clears the active script IDs. The source files remain in private storage.

## Verification

The [Windows 11 client report](docs/records/CLIENT_061.md) covers quick setup, encrypted history, all seven monitors running together and scripts in all three languages. The integrated run passed 90 checks. Separately, 103 of 105 Core library tests passed. The ordinary account lacked permission for the two tests that write to the machine registry. Windows 10 and full release acceptance remain open.

After building, run `cargo dev verify` on a [suitable test host](docs/architecture/DEVELOPMENT_TOOLCHAIN.md#verification). See the [Phase 2 review](docs/records/STATUS.md#phase-2-review) and [acceptance plan](docs/roadmap/ACCEPTANCE.md) for remaining checks.

## Project references

- [Documentation index](docs/INDEX.md)
- [Product scope and official plugins](docs/architecture/PRODUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security reporting](SECURITY.md)

## License

[MIT + NO CLAUDE (MITNC-1.0)](LICENSE) applies to WinStrata’s own material that its rights holders have authorized under this license. It does not apply to vendored code or upstream material, including items in the [GUI source register](docs/records/GUI_SOURCES.md); their upstream licenses and notices remain in effect. Previously distributed releases retain the terms under which they were distributed. The [prior Apache-2.0 text](LICENSES/Apache-2.0-prior-releases.txt) is kept for reference, not as an alternative license for newly licensed material.
