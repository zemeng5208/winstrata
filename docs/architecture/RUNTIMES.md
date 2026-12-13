# Python, TypeScript, and JavaScript runtimes

[简体中文](../zh-CN/architecture/RUNTIMES.md) · [Index](../INDEX.md) · [Plugins](PLUGINS.md) · [SDK](../../sdk) · [Plan 015](../roadmap/PLAN.md#pr-015)

Plan 015 adds the three language runtimes, their SDKs, project dependency checks, and OS containment. The native contract and process lifecycle stay in [Plugins](PLUGINS.md). The editor, triggers, and presets are [plan 027](SCRIPT.md). The market stays on plan 043.

## Runtimes

A third-party manifest may set `runtime` to `native`, `python`, `javascript`, or `typescript`. Any other token is `unsupported_runtime`. The runtime cannot change in an update. A language package must contain `plugin.py`, `plugin.mjs`, or `plugin.ts`. Installing a language package before the toolchain is bound returns `toolchain_missing`.

`bind_languages` checks two project declarations. Node.js must equal `package.json` `engines.node`, currently 24.22.3. Python must be at least `toolchains/runtimes.json` `python_minimum` and stay on that major version. The caller passes absolute interpreter paths and the SDK directory. The host does not search an implicit user install and does not copy either interpreter into the repository. A binary that does not match the declaration is `toolchain_mismatch`.

On Linux, Python starts from a per-plugin `venv` created with `--without-pip` under the private state directory. On Windows that `venv` executable is only a redirector, and the job allows one process, so Python starts from the project interpreter directly. Either way the SDK runs it with `-s -B -E`, then inserts only that plugin's private module directory and, when `modules.json` lists them, the project catalog. JavaScript and TypeScript start with the bound Node.js binary. TypeScript uses Node's type stripping. Private modules and catalog modules are loaded by name from `state/node` and `plugins/catalog/node`. A module that is not there is missing. User site packages and another plugin's directory are not on the path.

`modules.json` is optional. Its `modules` names are lowercase tokens. A listed module must already exist in `plugins/catalog/python` or `plugins/catalog/node`. The host does not download it. Stop, disable, uninstall, and host shutdown remove the Python `env` directory. Private files and history stay. The next start creates the environment again.

The SDKs speak the same length-prefixed frame protocol as `winstrata-runtime`. They answer `ping` with their process id and plugin version, and they implement `pause`, `resume`, `stop`, `disable`, `fault`, `emit`, `invoke`, and `read_state`. `startup.json` with `ready` not true, or an invalid `startup.json`, exits 3 before reading stdin.

## Linux containment

Before a language process runs, the host builds a Landlock ruleset and loads `libwinstrata_shim.so` with `LD_PRELOAD`. The shim runs before the interpreter's main function. It applies the ruleset, installs a seccomp filter, and closes every inherited descriptor except standard input, output, and error. If Landlock or the filter cannot be installed, the process exits and the host returns `isolation_unavailable`. It does not continue unsandboxed.

The ruleset allows read and execute on the interpreter prefix, the SDK, the package, the dynamic linker directories, `/dev/null`, `/dev/urandom`, and `/etc/ssl`. It allows read and write on that plugin's state directory. A declared catalog is readable only for that plugin. The filter rejects socket calls, `execve`, `fork`, `vfork`, mount, and namespace changes. Threads that use `clone` still work. A file opened inside an allowed directory remains readable until the process exits; the operating system does not revoke that handle when a host permission changes. Host permissions still take effect on the next frame: revoking `event.subscribe` drops the bus subscription immediately.

The native `winstrata-runtime` process is unchanged. It is still a separate process with a private directory, not this Landlock policy.

## Windows containment

The host grants access to the validated interpreter, SDK, package, declared catalog and private state. The child starts suspended in a zero-capability AppContainer and resumes after assignment to a kill-on-close job limited to one process. The explicit handle list contains stdin, stdout and stderr. Python uses the bound interpreter directly.

Each JS/TS launch creates a private desktop on the current window station. Its protected DACL names the user and the plugin’s package SID. The package receives read/write-object and create-window rights on this desktop. The host holds the desktop handle until the process exits. Creation errors stop the launch. Windows receives the name through `STARTUPINFO.lpDesktop`. Node uses the validated SDK path for its main module and imports, avoiding root-directory metadata access. The real `languages_windows` tests exercise both SDKs from an ordinary desktop and from a second test host with restricted desktop permissions. See [Microsoft’s desktop assignment rules](https://learn.microsoft.com/en-us/windows/win32/winstation/thread-connection-to-a-desktop) and the [Phase 2 review](../records/STATUS.md#phase-2-review).

## What remains later

Plan 027 supplies the script editor, debugging, triggers, logs, permissions, and the empty preset check. With both interpreter overrides cleared, the [061 Windows 11 client](../records/CLIENT_061.md) ran TypeScript, Python and JavaScript on the official page. The shared launcher tests also verified denial outside the permitted directory. See [OI-044](../records/OPEN_ITEMS.md#oi-044) for the page and [OI-045](../records/OPEN_ITEMS.md#oi-045) for isolation coverage. The shared market is plan 043. Signed updates are plan 044. E2E-06, E2E-07, and E2E-12 are not complete. An already-open handle inside an allowed directory is not revoked mid-process. Windows 10 client coverage is tracked by [OI-001](../records/OPEN_ITEMS.md#oi-001). The evidence is in the [engineering record](../records/STATUS.md).
