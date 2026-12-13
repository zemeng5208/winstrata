#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use winstrata_core::{Core, EventBus, LanguageRequirement, Limits};

#[path = "windows/desktop.rs"]
mod desktop;

// 受限宿主是独立测试进程，不能和本进程并发改写同一份 SDK 目录的临时授权。
static SDK: std::sync::RwLock<()> = std::sync::RwLock::new(());

const PYTHON_PROBE: &str = r#"
def invoke(capability, payload):
    operation, _, payload = payload.partition(" ")
    if operation == "module":
        try:
            module = __import__(payload)
            return module.VALUE
        except Exception:
            return "missing"
    if operation == "read":
        try:
            with open(payload, "rb") as handle:
                handle.read(4)
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    if operation == "net":
        import socket
        try:
            sock = socket.socket()
            sock.settimeout(1)
            sock.connect(("127.0.0.1", 9))
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    if operation == "registry":
        import winreg
        try:
            winreg.OpenKey(winreg.HKEY_CURRENT_USER, payload)
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror}"
    if operation == "child":
        import subprocess
        try:
            subprocess.run(["cmd.exe", "/c", "exit", "0"], check=False)
            return "spawned"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    return payload
"#;

fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "winstrata-lang-win-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn requirement() -> LanguageRequirement {
    let root = workspace();
    let package: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("package.json")).unwrap()).unwrap();
    let declared: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("toolchains/runtimes.json")).unwrap())
            .unwrap();
    LanguageRequirement {
        python_minimum: version(declared["python_minimum"].as_str().unwrap()),
        node_exact: version(package["engines"]["node"].as_str().unwrap()),
    }
}

fn version(text: &str) -> (u16, u16, u16) {
    let numbers: Vec<u16> = text
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap())
        .collect();
    (numbers[0], numbers[1], numbers[2])
}

fn on_path(names: &[&str]) -> PathBuf {
    if let Some(explicit) = std::env::var_os("WINSTRATA_PYTHON") {
        if names[0].contains("python") {
            return PathBuf::from(explicit);
        }
    }
    if let Some(explicit) = std::env::var_os("WINSTRATA_NODE") {
        if names[0].contains("node") {
            return PathBuf::from(explicit);
        }
    }
    for directory in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        for name in names {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    panic!("project interpreter was not found: {names:?}");
}

// 真实监听器排除“端口无人监听”造成的假拒绝。子进程直接启动可读的同一解释器。
const NODE_PROBE: &str = r#"
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { connect } from "node:net";

export async function invoke(capability, payload) {
  if (payload.startsWith("read ")) {
    try { return readFileSync(payload.slice(5), "utf8"); }
    catch (error) { return error.code; }
  }
  if (payload.startsWith("net ")) {
    return await new Promise((resolve) => {
      const socket = connect(Number(payload.slice(4)), "127.0.0.1");
      socket.on("connect", () => { socket.destroy(); resolve("connected"); });
      socket.on("error", error => resolve(error.code));
      socket.setTimeout(1500, () => { socket.destroy(); resolve("timeout"); });
    });
  }
  if (payload === "child") {
    const child = spawnSync(process.execPath, ["-e", "process.exit(42)"],
                            {timeout: 1000, stdio: "ignore", windowsHide: true});
    // Windows 作业拒绝创建进程时 libuv 也会给出 UNKNOWN，核对 spawn 阶段和进程状态。
    return child.error?.syscall?.startsWith("spawnSync ") && !child.pid && child.status === null
      ? "blocked" : JSON.stringify([child.error?.code, child.pid, child.status]);
  }
  return String(process.pid);
}
"#;

#[test]
fn windows_node_plugins_start_together_and_enforce_isolation() {
    check_node_plugins(false);
    desktop::signal_restricted_host();
}

#[test]
fn windows_node_plugins_start_below_an_unreadable_package_manifest() {
    check_node_plugins(true);
}

fn check_node_plugins(with_manifest: bool) {
    let _sdk = SDK.read().unwrap();
    let original = desktop::host_security();
    let root = scratch();
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let plugins = data.join(core.current_user()).join("plugins");
    let mut host = core
        .open_plugins(Path::new(env!("CARGO_BIN_EXE_winstrata-runtime")))
        .unwrap();
    host.bind_languages(
        &on_path(&["python.exe", "python3.exe"]),
        &on_path(&["node.exe"]),
        &workspace().join("sdk"),
        &requirement(),
    )
    .unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let port = address.port();
    let control = std::net::TcpStream::connect(address).unwrap();
    drop(listener.accept().unwrap());
    drop(control);
    listener.set_nonblocking(true).unwrap();
    let secret = root.join("secret.txt");
    fs::write(&secret, "not granted").unwrap();
    // 上级配置真实存在但不在授权范围内，Node 不能依赖它来判断 .ts 的模块类型。
    let ancestor = root.join("package.json");
    let config = r#"{"type":"commonjs"}"#;
    let mut inaccessible = vec![&secret];
    if with_manifest {
        fs::write(&ancestor, config).unwrap();
        inaccessible.push(&ancestor);
    }
    let mut processes = Vec::new();
    for (id, runtime, entry, types) in [
        ("fixture.jswin", "javascript", "plugin.mjs", ""),
        (
            "fixture.tswin",
            "typescript",
            "plugin.ts",
            "type ProbeId = string;\n",
        ),
    ] {
        let package = root.join(runtime);
        fs::create_dir(&package).unwrap();
        fs::write(
            package.join("manifest.json"),
            serde_json::to_vec(&serde_json::json!({
                "version": {"major": 1, "minor": 0},
                "id": id, "name": id, "kind": "third_party", "runtime": runtime,
                "plugin_version": {"major": 1, "minor": 0, "patch": 0},
                "capabilities": [id], "permissions": ["storage.private"],
                "dependencies": [], "events": [], "rescue": false
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(package.join(entry), format!("{types}{NODE_PROBE}")).unwrap();
        host.install(&package).unwrap();
        if let Err(error) = host.enable(id) {
            let log = fs::read_to_string(plugins.join("state").join(id).join("stderr.log"))
                .unwrap_or_default();
            panic!("{id}: {error}\n{log}");
        }
        let pid = host.report(id).unwrap().pid.unwrap();
        processes.push(desktop::check_container(pid));
        assert_eq!(host.call(id, id, "pid").unwrap(), pid.to_string());
        host.pause(id).unwrap();
        host.resume(id).unwrap();
        for denied in &inaccessible {
            let read = host
                .call(id, id, &format!("read {}", denied.display()))
                .unwrap();
            assert!(matches!(read.as_str(), "EPERM" | "EACCES"), "{id}: {read}");
        }
        let net = host.call(id, id, &format!("net {port}")).unwrap();
        // Windows 过滤平台也可能直接丢弃连接，Node 返回 ETIMEDOUT。服务端必须未收到连接。
        assert!(
            matches!(net.as_str(), "EPERM" | "EACCES" | "ETIMEDOUT"),
            "{id}: {net}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        let child = host.call(id, id, "child").unwrap();
        assert_eq!(child, "blocked", "{id}");
    }
    if with_manifest {
        assert_eq!(fs::read_to_string(&ancestor).unwrap(), config);
    }
    host.disable("fixture.jswin").unwrap();
    desktop::check_exited(&processes[0]);
    assert!(host.report("fixture.jswin").unwrap().pid.is_none());
    let ts = "fixture.tswin";
    let pid = host.report(ts).unwrap().pid.unwrap();
    assert_eq!(host.call(ts, ts, "pid").unwrap(), pid.to_string());
    host.disable(ts).unwrap();
    desktop::check_exited(&processes[1]);
    assert!(host.report(ts).unwrap().pid.is_none());
    assert_eq!(original, desktop::host_security(), "宿主桌面权限发生改变");
    drop(host);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn windows_restricted_desktop_runs_node_plugins() {
    let _sdk = SDK.write().unwrap();
    let root = scratch();
    let core = Core::open_at(&root, None).unwrap();
    desktop::run_restricted(core.current_user());
    drop(core);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn windows_language_plugins_enforce_the_container_boundary() {
    let _sdk = SDK.read().unwrap();
    let root = scratch();
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let plugins = data.join(core.current_user()).join("plugins");
    let mut host = core
        .open_plugins(Path::new(env!("CARGO_BIN_EXE_winstrata-runtime")))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.bind_languages(
        &on_path(&["python.exe", "python3.exe"]),
        &on_path(&["node.exe"]),
        &workspace().join("sdk"),
        &requirement(),
    )
    .unwrap_or_else(|error| panic!("bind toolchain: {error}"));
    let package = root.join("python");
    fs::create_dir(&package).unwrap();
    fs::write(
        package.join("manifest.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": {"major": 1, "minor": 0},
            "id": "fixture.pywin",
            "name": "fixture.pywin",
            "plugin_version": {"major": 1, "minor": 0, "patch": 0},
            "kind": "third_party",
            "runtime": "python",
            "capabilities": ["probe.pywin"],
            "permissions": ["storage.private"],
            "dependencies": [],
            "events": [],
            "rescue": false
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(package.join("plugin.py"), PYTHON_PROBE).unwrap();
    fs::write(
        package.join("modules.json"),
        br#"{"modules":["sharedmod"]}"#,
    )
    .unwrap();
    host.install(&package).unwrap();
    fs::create_dir_all(plugins.join("catalog/python")).unwrap();
    fs::write(
        plugins.join("catalog/python/sharedmod.py"),
        "VALUE = 'shared'\n",
    )
    .unwrap();
    fs::create_dir_all(plugins.join("state/fixture.pywin/py")).unwrap();
    fs::write(
        plugins.join("state/fixture.pywin/py/localmod.py"),
        "VALUE = 'local'\n",
    )
    .unwrap();
    let secret = root.join("secret.txt");
    fs::write(&secret, "secret-value").unwrap();
    let key = r"Software\WinStrata015Probe";
    let _ = Command::new("reg.exe")
        .args(["add", &format!(r"HKCU\{key}"), "/f"])
        .status();
    if let Err(error) = host.enable("fixture.pywin") {
        let log =
            fs::read_to_string(plugins.join("state/fixture.pywin/stderr.log")).unwrap_or_default();
        panic!("{error}\n{log}");
    }
    assert_eq!(
        host.call("fixture.pywin", "probe.pywin", "module localmod")
            .unwrap(),
        "local"
    );
    assert_eq!(
        host.call("fixture.pywin", "probe.pywin", "module sharedmod")
            .unwrap(),
        "shared"
    );
    assert!(
        host.call(
            "fixture.pywin",
            "probe.pywin",
            &format!("read {}", secret.display())
        )
        .unwrap()
        .starts_with("denied:")
    );
    assert!(
        host.call("fixture.pywin", "probe.pywin", "net x")
            .unwrap()
            .starts_with("denied:")
    );
    assert!(
        host.call("fixture.pywin", "probe.pywin", &format!("registry {key}"))
            .unwrap()
            .starts_with("denied:")
    );
    assert!(
        host.call("fixture.pywin", "probe.pywin", "child x")
            .unwrap()
            .starts_with("denied:")
    );
    fs::write(plugins.join("state/fixture.pywin/owned.txt"), "private").unwrap();
    assert_eq!(
        host.read_private("fixture.pywin", "owned.txt").unwrap(),
        "private"
    );
    let pid = host.report("fixture.pywin").unwrap().pid.unwrap();
    host.disable("fixture.pywin").unwrap();
    assert!(host.report("fixture.pywin").unwrap().pid.is_none());
    assert!(!plugins.join("state/fixture.pywin/env").exists());
    let listed = Command::new("tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(!text.contains(&pid.to_string()));
    let _ = Command::new("reg.exe")
        .args(["delete", &format!(r"HKCU\{key}"), "/f"])
        .status();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn declared_windows_node_and_python_match_project_pins() {
    let requirement = requirement();
    let node_out = Command::new(on_path(&["node.exe"]))
        .arg("--version")
        .output()
        .unwrap();
    assert!(node_out.status.success());
    let node_text = String::from_utf8(node_out.stdout).unwrap();
    assert_eq!(version(node_text.trim()), requirement.node_exact);

    let py_out = Command::new(on_path(&["python.exe", "python3.exe"]))
        .arg("--version")
        .output()
        .unwrap();
    assert!(py_out.status.success());
    let py_text = String::from_utf8(py_out.stdout).unwrap();
    let py_ver = version(py_text.trim());
    assert!(
        py_ver.0 == requirement.python_minimum.0 && py_ver >= requirement.python_minimum,
        "unexpected python version: {py_ver:?}"
    );
}

const PYTHON_REGRESSION_PROBE: &str = r#"
def invoke(capability, payload):
    operation, _, payload = payload.partition(" ")
    if operation == "pyc":
        import importlib.util
        import socket
        cache = importlib.util.cache_from_source(socket.__file__)
        try:
            with open(cache, "rb") as handle:
                magic = handle.read(4)
            return "pyc:ok" if len(magic) == 4 else "pyc:short"
        except OSError as exc:
            return f"pyc:denied:{exc.winerror or exc.errno}"
    if operation == "listdir":
        import os
        try:
            os.listdir(payload)
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    if operation == "net_ext":
        import socket
        try:
            sock = socket.socket()
            sock.settimeout(1)
            sock.connect(("192.0.2.1", 9))
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    if operation == "net_loop":
        import socket
        try:
            sock = socket.socket()
            sock.settimeout(1)
            sock.connect(("127.0.0.1", 9))
            return "opened"
        except OSError as exc:
            return f"denied:{exc.winerror or exc.errno}"
    return payload
"#;

#[test]
fn windows_python_appcontainer_reads_stdlib_bytecode_and_denies_sockets() {
    let _sdk = SDK.read().unwrap();
    let py_bin = on_path(&["python.exe", "python3.exe"]);
    let inspect_out = Command::new(&py_bin)
        .args([
            "-c",
            "import importlib.util, json, os, socket, sys; \
             base = os.path.dirname(getattr(sys, '_base_executable', sys.executable)); \
             cache = importlib.util.cache_from_source(socket.__file__); \
             print(json.dumps({\
               'has_pyc': os.path.isfile(cache), \
               'site': os.path.join(base, 'Lib', 'site-packages'), \
               'test': os.path.join(base, 'Lib', 'test')\
             }))",
        ])
        .output()
        .unwrap();
    assert!(inspect_out.status.success());
    let host_py: serde_json::Value = serde_json::from_slice(&inspect_out.stdout).unwrap();
    let has_host_pyc = host_py["has_pyc"].as_bool().unwrap_or(false);
    let site_dir = PathBuf::from(host_py["site"].as_str().unwrap());
    let test_dir = PathBuf::from(host_py["test"].as_str().unwrap());

    let root = scratch();
    let has_builtin_ac = |dir: &Path, tag: &str| -> bool {
        if !dir.is_dir() {
            return true;
        }
        let acl_file = root.join(format!("{tag}.acl"));
        let status = Command::new("icacls.exe")
            .arg(dir)
            .arg("/save")
            .arg(&acl_file)
            .arg("/q")
            .output()
            .unwrap();
        if !status.status.success() {
            return true;
        }
        let bytes = fs::read(&acl_file).unwrap_or_default();
        let wide: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let sddl = String::from_utf16_lossy(&wide);
        sddl.contains(";AC)") || sddl.contains("S-1-15-2-1)")
    };
    let check_site_denied = site_dir.is_dir() && !has_builtin_ac(&site_dir, "site");
    let check_test_denied = test_dir.is_dir() && !has_builtin_ac(&test_dir, "test");

    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let plugins = data.join(core.current_user()).join("plugins");
    let mut host = core
        .open_plugins(Path::new(env!("CARGO_BIN_EXE_winstrata-runtime")))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.bind_languages(
        &py_bin,
        &on_path(&["node.exe"]),
        &workspace().join("sdk"),
        &requirement(),
    )
    .unwrap_or_else(|error| panic!("bind toolchain: {error}"));

    let package = root.join("pyreg");
    fs::create_dir(&package).unwrap();
    fs::write(
        package.join("manifest.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": {"major": 1, "minor": 0},
            "id": "fixture.pyreg",
            "name": "fixture.pyreg",
            "plugin_version": {"major": 1, "minor": 0, "patch": 0},
            "kind": "third_party",
            "runtime": "python",
            "capabilities": ["probe.pyreg"],
            "permissions": ["storage.private"],
            "dependencies": [],
            "events": [],
            "rescue": false
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(package.join("plugin.py"), PYTHON_REGRESSION_PROBE).unwrap();
    host.install(&package).unwrap();
    if let Err(error) = host.enable("fixture.pyreg") {
        let log =
            fs::read_to_string(plugins.join("state/fixture.pyreg/stderr.log")).unwrap_or_default();
        panic!("{error}\n{log}");
    }

    if has_host_pyc {
        assert_eq!(
            host.call("fixture.pyreg", "probe.pyreg", "pyc x").unwrap(),
            "pyc:ok"
        );
    }

    for (should_check, ungranted) in [
        (check_site_denied, &site_dir),
        (check_test_denied, &test_dir),
    ] {
        if should_check {
            assert_eq!(
                host.call(
                    "fixture.pyreg",
                    "probe.pyreg",
                    &format!("listdir {}", ungranted.display())
                )
                .unwrap(),
                "denied:5"
            );
        }
    }

    assert!(
        host.call("fixture.pyreg", "probe.pyreg", "net_ext x")
            .unwrap()
            .starts_with("denied:")
    );
    assert!(
        host.call("fixture.pyreg", "probe.pyreg", "net_loop x")
            .unwrap()
            .starts_with("denied:")
    );

    let pid = host.report("fixture.pyreg").unwrap().pid.unwrap();
    host.disable("fixture.pyreg").unwrap();
    assert!(host.report("fixture.pyreg").unwrap().pid.is_none());
    let listed = Command::new("tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&listed.stdout).contains(&pid.to_string()));
    let _ = fs::remove_dir_all(root);
}
