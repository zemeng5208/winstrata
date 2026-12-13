# Development toolchain

[简体中文](../zh-CN/architecture/DEVELOPMENT_TOOLCHAIN.md) · [Documentation index](../INDEX.md)

PR 001 establishes a Rust workspace, a pnpm workspace, and a shared developer entry point for Linux and Windows.

## Approved toolchain

| Tool | Version | Declaration | Purpose |
|---|---|---|---|
| Rust and Cargo | 1.100.0 | [rust-toolchain.toml](../../rust-toolchain.toml) | Compile the Rust workspace and its developer tool. |
| Node.js | 24.22.3 LTS | [package.json](../../package.json) | Run the JavaScript workspace tooling. |
| pnpm | 11.25.0 | [package.json](../../package.json) | Resolve and lock JavaScript workspace packages. |

Use the official distributions and put the matching tools on PATH. Rustup reads the toolchain pin from the checkout. A host linker also needs to be available for Rust. Rust and Cargo are offered under Apache-2.0 or MIT, Node.js uses MIT with bundled-component notices, and pnpm uses MIT. The approved Node version is a security release and satisfies pnpm's minimum Node version of 22.13. Upstream sources are the [Rust release](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/), [Node.js release](https://nodejs.org/en/blog/release/v24.22.3), and [pnpm registry metadata](https://registry.npmjs.org/pnpm/11.25.0).

## First checkout

Install Git and rustup. From an ordinary user account, run `git clone https://github.com/zemeng5208/winstrata.git` and `cd winstrata`. Run `rustup show active-toolchain` inside the checkout. Install the Node release above, then use `npm install --global --ignore-scripts pnpm@11.25.0` in a user-managed Node installation if pnpm is missing. Check `node --version` and `pnpm --version` before building.

- On Windows 10/11 x64, install MSVC C++ build tools, the x64 Windows SDK and WebView2 Runtime. The host also needs the x64 `WebView2Loader.dll`. It can load a matching loader beside `winstrata-desktop.exe`.
- Linux x64 is a development host. Use a C linker, OpenSSL 3 (`libcrypto.so.3`) and a usable local loopback interface. A container may build successfully but lack the kernel facilities for runtime tests.
- Language tests use [Python](../../toolchains/runtimes.json) 3.11 or later in the 3.x series with `venv`, plus the exact Node version above. Tests support `WINSTRATA_PYTHON` and `WINSTRATA_NODE` to select executables.

```sh
cargo dev doctor
cargo dev init
cargo dev build
cargo run --locked -p winstrata-desktop
```

The first initialization fetches locked dependencies. Windows opens the desktop window. During Linux development keep the terminal open, visit the printed URL only on the same computer and press Enter to exit. Keep the session token private. For a trial, prepare an empty data directory and a separate folder containing a disposable text file.

- **Quick setup.** Choose both folders and select **Start monitoring**. The Windows picker only fills in the field. For a new workspace with no prior plugin selections, this enables Pulse, Health and Budget, starts live monitoring and opens the performance page. Retention is indefinite. Startup at boot, encryption, MCP, baseline creation, network monitoring and scripts stay off.
- **Custom setup.** Choose language and location, select or skip plugins, then enter the monitored folder and any file types such as `txt` in separate fields. Net also needs an interface. Set retention (blank means indefinite), boot startup, encryption and MCP. Enable encryption before the first record and keep the password safe. Create or skip the baseline, then start monitoring from the dashboard.

A reopened workspace starts stopped. Unlock an encrypted workspace before resuming. See the [061 client checks](../records/CLIENT_061.md) and [startup measurements](BUDGET.md#desktop-startup) under Pulse, Health & Budget.

## Commands

Run these commands from the repository or a nested project directory.

| Command | Effect |
|---|---|
| `cargo dev doctor` | Locate the workspace and verify the active Rust, Cargo, Node.js and pnpm versions against their project pins. |
| `cargo dev init` | Perform preflight, fetch locked Rust dependencies, and install the locked pnpm workspace. |
| `cargo dev build` | Build the Rust workspace with the checked-in lockfile. |
| `cargo dev verify` | Run Cargo workspace tests and verify frozen pnpm lockfile resolution. |
| `cargo dev cross-probe` | Build and inspect the [Windows x64 console and driver link probes](WINDOWS_CROSS_BUILD.md) on Linux. |

The Rust workspace uses [Cargo.toml](../../Cargo.toml) and [Cargo.lock](../../Cargo.lock). The pnpm workspace uses [pnpm-workspace.yaml](../../pnpm-workspace.yaml) and [pnpm-lock.yaml](../../pnpm-lock.yaml). Its package paths cover apps and shared frontend packages as those projects are added. Each ecosystem has one root lockfile. Tooling resolves subprocesses from the project root and uses the available host toolchain. Cargo uses its workspace target directory by default. pnpm's store and cache are under `.winstrata/`. Generated output, installs and local caches are ignored.

## Verification

Build before running `cargo dev verify` so runtime binaries and the isolation shim exist. Use an isolated test account with loopback, child processes and a working OS sandbox. The Linux live tests need Landlock, real device-backed volumes, procfs and service/module visibility. Keep isolation enabled. If verification stops early, collect the remaining results with `cargo test --locked --workspace --no-fail-fast` and `pnpm install --frozen-lockfile --lockfile-only`. Check `git diff --exit-code -- Cargo.lock pnpm-lock.yaml`. The [059 record](../records/STATUS.md#pr-059) distinguishes local limitations from hosted CI.

The official bundle is checked in. Rust builds do not regenerate it. For frontend changes run `node --test --test-isolation=none packages/ui/tests/first-use.test.mjs`, then `node packages/ui/build.mjs` on x64 with network access, `curl` and `tar`. The builder resolves pinned upstream sources and rewrites `packages/ui/dist`. Review the generated changes and rerun `cargo test --locked -p winstrata-desktop`. Windows target checks and the link probe leave native WebView2, tray, driver and OS acceptance open.

## Acceptance scope

PR 001 builds and exercises the developer tool on the available host. Its Rust crate uses the standard library, and the JavaScript workspace has a root package with zero dependencies. Linux evidence is recorded with the [project progress](../records/STATUS.md). Windows host verification and Windows x64 application and driver cross-compilation remain scheduled under the [roadmap](../roadmap/PLAN.md). See the [CI and merge gates](MERGE_GATES.md) for workspace checks introduced by PR 002.
