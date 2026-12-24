use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::Record;

const PLUGIN: &str = "strata.apps";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-apps-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test workspace: {e}"),
            }
        };
        for dir in ["locator", "workspace", "chosen", "outside"] {
            fs::create_dir(path.join(dir)).unwrap();
        }
        Self(path)
    }

    fn chosen(&self) -> PathBuf {
        self.0.join("chosen")
    }

    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }

    fn host(&self, with_vault: bool) -> (Core, PluginHost, EventBus) {
        let mut core = Core::open_at(&self.0.join("locator"), None).unwrap();
        core.choose_location(&self.0.join("workspace"), None, true)
            .unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![self.chosen()],
            watch_processes: true,
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        assert!(core.onboarding().unwrap().complete);
        if with_vault {
            core.enable_encryption("apps-test-passphrase-035", 0)
                .unwrap();
        }
        let mut host = core.open_plugins(&runtime()).unwrap();
        let report = host.report(PLUGIN).unwrap();
        assert!(!report.enabled);
        assert_eq!(report.availability, "ready");
        let bus = EventBus::new(Limits::standard()).unwrap();
        host.attach_bus(bus.clone());
        assert_eq!(host.enable(PLUGIN).unwrap().phase, "running");
        (core, host, bus)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-apps"));
    let host = plugin.with_file_name(format!("winstrata-runtime{}", std::env::consts::EXE_SUFFIX));
    if host.is_file() {
        host
    } else {
        plugin.to_owned()
    }
}

fn call(host: &mut PluginHost, cap: &str, body: Value) -> Result<Value, PluginError> {
    let raw = host.call(PLUGIN, cap, &body.to_string())?;
    assert!(raw.len() <= 1024, "reply exceeded 1024 bytes: {}", raw.len());
    Ok(serde_json::from_str(&raw).unwrap())
}

struct RunningApp(Child);

impl Drop for RunningApp {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

fn compile_sample_app(dest_dir: &Path, stem: &str) -> PathBuf {
    fs::create_dir_all(dest_dir).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/sample_app.rs");
    let exe = dest_dir.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new("rustc")
        .args(["--edition=2024", "-C", "debuginfo=0"])
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(exe.is_file());
    exe
}

fn launch_app(exe: &Path) -> RunningApp {
    let mut child = RunningApp(
        Command::new(exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), child.0.id().to_string());
    child
}

fn create_sparse_file(path: &Path, logical_len: u64) {
    #[cfg(windows)]
    {
        use std::fs::OpenOptions;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::System::IO::DeviceIoControl;
        use windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE;

        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                file.as_raw_handle() as HANDLE,
                FSCTL_SET_SPARSE,
                std::ptr::null(),
                0,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(ok, 0, "FSCTL_SET_SPARSE failed on NTFS volume");
        file.set_len(logical_len).unwrap();
    }
    #[cfg(not(windows))]
    {
        let file = fs::File::create(path).unwrap();
        file.set_len(logical_len).unwrap();
    }
}

fn read_all_pages(host: &mut PluginHost, cap: &str, mut req: Value) -> Vec<Value> {
    let mut rows = Vec::new();
    loop {
        let page = call(host, cap, req.clone()).unwrap();
        if let Some(arr) = page["rows"].as_array() {
            rows.extend(arr.iter().cloned());
        }
        match page["next"].as_u64() {
            Some(next) => req["offset"] = json!(next),
            None => break,
        }
    }
    rows
}

#[test]
fn reconstructed_baseline_install_run_update_uninstall_and_remnants() {
    let dir = TestDir::new();

    // 1. 首次扫描前已存在的软件，必须被标记为 reconstructed 基线
    let legacy_dir = dir.chosen().join("LegacyTool");
    compile_sample_app(&legacy_dir, "legacy");
    fs::write(
        legacy_dir.join("app.json"),
        r#"{"name":"LegacyTool","version":"0.9.0","publisher":"Acme","installer_kind":"portable"}"#,
    )
    .unwrap();

    let (_core, mut host, bus) = dir.host(false);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let base = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();
    assert_eq!(base["apps"], 1);
    assert_eq!(base["installed_delta"], 0);
    let legacy = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"legacytool"}),
    )
    .unwrap();
    assert_eq!(legacy["prov"], "reconstructed");
    assert_eq!(legacy["ver"], "0.9.0");

    // 2. 安装真实软件 AlphaSuite 及同级数据目录
    let alpha_dir = dir.chosen().join("AlphaSuite");
    let alpha_exe = compile_sample_app(&alpha_dir, "alpha");
    fs::create_dir_all(alpha_dir.join("config")).unwrap();
    fs::write(alpha_dir.join("config").join("settings.ini"), "theme=glass\n").unwrap();
    fs::write(
        alpha_dir.join("app.json"),
        r#"{"name":"AlphaSuite","version":"1.0.0","publisher":"WinStrataTest","installer_kind":"exe"}"#,
    )
    .unwrap();
    let alpha_sibling = dir.chosen().join("alphasuite-data");
    fs::create_dir_all(&alpha_sibling).unwrap();
    fs::write(alpha_sibling.join("user.dat"), vec![7u8; 4096]).unwrap();

    let after_install = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();
    assert_eq!(after_install["installed_delta"], 1);
    let alpha = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"alphasuite"}),
    )
    .unwrap();
    assert_eq!(alpha["prov"], "observed");
    assert_eq!(alpha["status"], "installed");
    assert_eq!(alpha["ver"], "1.0.0");

    // 3. 运行真实 AlphaSuite 进程并校验实时进程归因
    let running = launch_app(&alpha_exe);
    let child_pid = running.0.id();
    let during_run = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();
    assert!(during_run["running"].as_u64().unwrap() >= 1);
    let running_profile = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"alphasuite"}),
    )
    .unwrap();
    assert_eq!(running_profile["running"], true);
    let pids = running_profile["pids"].as_array().unwrap();
    assert!(pids.iter().any(|p| p.as_u64() == Some(u64::from(child_pid))));
    drop(running);

    // 4. 更新 AlphaSuite 到 2.0.0 并校验自动更新识别
    fs::write(
        alpha_dir.join("app.json"),
        r#"{"name":"AlphaSuite","version":"2.0.0","publisher":"WinStrataTest","installer_kind":"exe"}"#,
    )
    .unwrap();
    let after_update = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();
    assert_eq!(after_update["updated_delta"], 1);
    let updated = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"alphasuite"}),
    )
    .unwrap();
    assert_eq!(updated["ver"], "2.0.0");

    // 5. 卸载 AlphaSuite（删除主程序与清单，保留配置与同级数据作为残留）
    fs::remove_file(&alpha_exe).unwrap();
    fs::remove_file(alpha_dir.join("app.json")).unwrap();
    let after_uninstall = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();
    assert_eq!(after_uninstall["uninstalled_delta"], 1);
    assert!(after_uninstall["new_remnants"].as_u64().unwrap() >= 2);

    let uninstalled = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"alphasuite"}),
    )
    .unwrap();
    assert_eq!(uninstalled["status"], "uninstalled");
    let remnants = read_all_pages(
        &mut host,
        "apps.profile",
        json!({"op":"remnants","app_id":"alphasuite","offset":0}),
    );
    assert!(remnants.len() >= 2);
    assert!(remnants.iter().any(|r| r["ev"] == "left_in_install_root"));
    assert!(remnants.iter().any(|r| r["ev"] == "matching_sibling_data"));
    // 只读承诺：残留文件必须依然原样保留在磁盘上
    assert!(alpha_dir.join("config").join("settings.ini").is_file());
    assert!(alpha_sibling.join("user.dat").is_file());

    // 6. 历史时间线与总线事件检查
    let sample = after_uninstall["sample"].as_str().unwrap().to_owned();
    let history = read_all_pages(
        &mut host,
        "apps.observe",
        json!({"op":"history","sample":sample,"offset":0}),
    );
    let actions: Vec<&str> = history
        .iter()
        .filter_map(|r| r["act"].as_str())
        .collect();
    for expected in ["baseline", "install", "run", "update", "uninstall", "remnant"] {
        assert!(
            actions.contains(&expected),
            "missing lifecycle action {expected} in {actions:?}"
        );
    }

    let mut bus_types = Vec::new();
    for ev in sub.recv_batch(64, Duration::from_millis(50)).unwrap() {
        if let Record::Observation { event_type, .. } = &ev.record {
            bus_types.push(event_type.as_str().to_owned());
        }
    }
    assert!(bus_types.iter().any(|t| t == "app.installed"));
    assert!(bus_types.iter().any(|t| t == "app.running"));
    assert!(bus_types.iter().any(|t| t == "app.updated"));
    assert!(bus_types.iter().any(|t| t == "app.uninstalled"));
    assert!(bus_types.iter().any(|t| t == "app.remnant.detected"));
}

#[test]
fn manual_session_attributes_target_and_marks_unrelated_timing_overlap_ambiguous() {
    let dir = TestDir::new();
    let beta_dir = dir.chosen().join("BetaApp");
    let unrelated_dir = dir.chosen().join("UnrelatedNotes");
    fs::create_dir_all(&beta_dir).unwrap();
    fs::create_dir_all(&unrelated_dir).unwrap();

    let (_core, mut host, _bus) = dir.host(false);

    // 1. 开始手动安装会话，目标限定为 BetaApp
    let started = call(
        &mut host,
        "apps.session",
        json!({
            "op": "begin",
            "name": "BetaApp",
            "action": "install",
            "target": beta_dir,
            "include_os": false
        }),
    )
    .unwrap();
    let sid = started["session"].as_str().unwrap().to_owned();
    assert_eq!(started["status"], "active");

    // 会话期间同时发生目标安装、关联配置目录写入，以及无关目录的并发文件写入
    let beta_exe = compile_sample_app(&beta_dir, "beta");
    fs::write(beta_dir.join("beta.ini"), "mode=1\n").unwrap();
    let sibling_cfg = dir.chosen().join("betaapp-config");
    fs::create_dir_all(&sibling_cfg).unwrap();
    fs::write(sibling_cfg.join("prefs.ini"), "lang=zh\n").unwrap();
    fs::write(unrelated_dir.join("random.txt"), vec![9u8; 8192]).unwrap();

    let ended = call(
        &mut host,
        "apps.session",
        json!({"op":"end","session":sid,"include_os":false}),
    )
    .unwrap();
    assert_eq!(ended["status"], "completed");
    assert_eq!(ended["app_id"], "betaapp");
    assert!(ended["attributed"].as_u64().unwrap() >= 3);
    assert_eq!(ended["ambiguous"], 1);

    let diffs = read_all_pages(
        &mut host,
        "apps.session",
        json!({"op":"diff","session":sid,"offset":0}),
    );
    let unrelated = diffs
        .iter()
        .find(|d| d["path"].as_str().unwrap_or("").contains("random.txt"))
        .expect("unrelated change should appear as ambiguous diff");
    assert_eq!(unrelated["attr"], "ambiguous");
    assert_eq!(unrelated["rsn"], "timing_overlap_only");

    // 2. 手动卸载会话：移除主程序但保留 prefs.ini，应报告残留且不删除文件
    let un_start = call(
        &mut host,
        "apps.session",
        json!({
            "op": "begin",
            "name": "BetaApp",
            "action": "uninstall",
            "target": beta_dir,
            "include_os": false
        }),
    )
    .unwrap();
    let un_sid = un_start["session"].as_str().unwrap().to_owned();
    fs::remove_file(&beta_exe).unwrap();
    let un_end = call(
        &mut host,
        "apps.session",
        json!({"op":"end","session":un_sid,"include_os":false}),
    )
    .unwrap();
    assert!(un_end["remnants"].as_u64().unwrap() >= 2);
    assert!(sibling_cfg.join("prefs.ini").is_file());
}

#[test]
fn disk_usage_separates_logical_actual_hardlinks_sparse_and_shared_ownership() {
    let dir = TestDir::new();
    let app_dir = dir.chosen().join("StorageApp");
    compile_sample_app(&app_dir, "storageapp");

    // 多类目录覆盖：config, cache, logs, user_data, updates, downloads, shared
    for sub in [
        "config",
        "cache",
        "logs",
        "user_data",
        "updates",
        "downloads",
        "shared",
    ] {
        fs::create_dir_all(app_dir.join(sub)).unwrap();
    }
    fs::write(app_dir.join("config").join("app.toml"), vec![1u8; 4096]).unwrap();
    fs::write(app_dir.join("logs").join("trace.log"), vec![2u8; 4096]).unwrap();
    fs::write(app_dir.join("user_data").join("doc.bin"), vec![3u8; 4096]).unwrap();
    fs::write(app_dir.join("updates").join("v2.patch"), vec![4u8; 4096]).unwrap();
    fs::write(app_dir.join("downloads").join("bundle.bin"), vec![5u8; 4096]).unwrap();

    // 真实硬链接：逻辑大小计两次，物理大小只计一次
    let primary = app_dir.join("shared").join("libcore.dat");
    let linked = app_dir.join("shared").join("libcore_link.dat");
    fs::write(&primary, vec![42u8; 65_536]).unwrap();
    fs::hard_link(&primary, &linked).unwrap();

    // 真实稀疏文件：1 MiB 逻辑长度，0 字节物理数据块
    let sparse = app_dir.join("cache").join("sparse.bin");
    create_sparse_file(&sparse, 1_048_576);

    // 另一个应用 PeerApp 与 StorageApp 共享同一硬链接文件，触发跨应用 shared 归属标记
    let peer_dir = dir.chosen().join("PeerApp");
    compile_sample_app(&peer_dir, "peerapp");
    fs::hard_link(&primary, peer_dir.join("shared_ref.dat")).unwrap();

    let (_core, mut host, _bus) = dir.host(false);
    let _scan = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":false}),
    )
    .unwrap();

    let usage = call(
        &mut host,
        "apps.profile",
        json!({"op":"usage","app_id":"storageapp"}),
    )
    .unwrap();
    let logical = usage["logical"].as_u64().unwrap();
    let actual = usage["actual"].as_u64().unwrap();
    assert!(
        logical > actual,
        "expected logical ({logical}) > actual ({actual}) due to sparse + hardlink"
    );
    assert!(
        usage["hardlink_saved"].as_u64().unwrap() > 0,
        "expected hardlink_saved > 0 in {usage}"
    );
    assert!(
        usage["sparse_saved"].as_u64().unwrap() >= 512 * 1024,
        "expected sparse_saved >= 512 KiB in {usage}"
    );
    assert!(usage["cats"]["config"][0].as_u64().unwrap() >= 4096);
    assert!(usage["cats"]["logs"][0].as_u64().unwrap() >= 4096);
    assert!(usage["cats"]["user_data"][0].as_u64().unwrap() >= 4096);
    assert!(usage["cats"]["updates"][0].as_u64().unwrap() >= 4096);
    assert!(usage["cats"]["downloads"][0].as_u64().unwrap() >= 4096);
    assert!(usage["cats"]["shared"][0].as_u64().unwrap() >= 131_072);
    assert!(usage["cats"]["shared"][1].as_u64().unwrap() < usage["cats"]["shared"][0].as_u64().unwrap());

    // 跨应用共享所有权必须保留
    let summary = call(
        &mut host,
        "apps.profile",
        json!({"op":"summary","app_id":"storageapp"}),
    )
    .unwrap();
    assert_eq!(summary["own"], "shared");
}

#[test]
fn host_security_boundaries_scope_vault_pause_revocation_and_os_inventory() {
    let dir = TestDir::new();
    let (core, mut host, _bus) = dir.host(true);

    // 内置插件不可卸载
    assert_eq!(
        host.uninstall(PLUGIN).unwrap_err().code(),
        "builtin_retained"
    );

    // 越界目标目录必须拒绝
    let outside_target = dir.outside().join("rogue");
    fs::create_dir_all(&outside_target).unwrap();
    assert_eq!(
        call(
            &mut host,
            "apps.session",
            json!({
                "op": "begin",
                "name": "Rogue",
                "action": "install",
                "target": outside_target,
                "include_os": false
            })
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );

    // 真实只读 OS 清单扫描（Windows 卸载注册表/MSIX 或 Linux XDG），每页 <= 1024 字节
    let os_scan = call(
        &mut host,
        "apps.observe",
        json!({"op":"scan","include_os":true}),
    )
    .unwrap();
    let sample = os_scan["sample"].as_str().unwrap().to_owned();
    let _listed = read_all_pages(
        &mut host,
        "apps.observe",
        json!({"op":"list","sample":sample,"offset":0,"status":"all"}),
    );

    // 暂停后拒绝调用，恢复后可用
    host.pause(PLUGIN).unwrap();
    assert_eq!(
        call(
            &mut host,
            "apps.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "paused"
    );
    host.resume(PLUGIN).unwrap();

    // 锁定加密保险库后必须拒绝并清空采样游标
    let (mut core, mut host, _bus) = (core, host, _bus);
    core.lock().unwrap();
    assert_eq!(
        call(
            &mut host,
            "apps.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "locked"
    );
    core.unlock("apps-test-passphrase-035").unwrap();

    // 撤销 history.read 权限后拒绝调用
    host.revoke(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(
            &mut host,
            "apps.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );
    host.grant(PLUGIN, "history.read").unwrap();
    assert!(
        call(
            &mut host,
            "apps.observe",
            json!({"op":"scan","include_os":false})
        )
        .is_ok()
    );

    // 禁用后释放进程
    let disabled = host.disable(PLUGIN).unwrap();
    assert!(!disabled.enabled);
    assert_eq!(disabled.phase, "disabled");
}

#[test]
fn shared_activity_projects_one_fresh_sample_and_discards_revoked_access() {
    const PROCESS: &str = "strata.process";
    let dir = TestDir::new();
    let (mut core, mut host, _) = dir.host(true);
    let exe = compile_sample_app(&dir.chosen(), "SharedApp");
    let outside = dir.outside().join(exe.file_name().unwrap());
    fs::copy(&exe, &outside).unwrap();
    let _foreign = launch_app(&outside);
    let mut children: Vec<_> = (0..8).map(|_| launch_app(&exe)).collect();
    let mut scope = core.onboarding().unwrap().scope;
    scope.processes = vec![exe.file_name().unwrap().to_str().unwrap().to_owned()];
    scope.software = vec!["SharedApp".into()];
    // 真实 UTF-8 范围和进程结果都跨越一个 1 KiB 帧。
    for n in 0..30 {
        scope.processes.push(format!("未授权目录之外的占位名称-{n:02}"));
    }
    core.set_collection_scope(scope.clone()).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    host.set_collection_scope(scope.clone()).unwrap();
    host.stop(PLUGIN).unwrap();
    let provision = host.monitor_candidate(PROCESS).unwrap();
    host.set_monitor_enabled(&provision, true).unwrap();
    let source = host.start_activity_view(PROCESS).unwrap().pid.unwrap();
    let apps = host.start_activity_view(PLUGIN).unwrap().pid.unwrap();
    assert_eq!(host.start(PROCESS).unwrap_err().code(), "busy");
    assert_eq!(
        host.call(PROCESS, "process.observe", "activity-v1/take").unwrap_err().code(),
        "permission_denied"
    );
    assert!(host.call(PLUGIN, "apps.observe", "activity-v1/image/invalid").is_err());
    let count = |host: &mut PluginHost| {
        let status = host.call(PROCESS, "process.observe", "status").unwrap();
        assert!(status.contains(" quality="));
        status.strip_prefix("samples=").unwrap().split_once(' ').unwrap().0.parse::<u64>().unwrap()
    };
    let before = count(&mut host);
    let first = host.shared_activity().unwrap();
    assert_eq!((first.source_pid, first.apps_pid), (source, apps));
    let seq1 = first.sequence.parse::<u64>().unwrap();
    assert!(seq1 > before);
    assert!(!first.partial);
    assert_eq!(first.programs.len(), 1);
    let app = &first.programs[0];
    assert_eq!(app.name, "SharedApp");
    assert_eq!(app.logical_bytes, fs::metadata(&exe).unwrap().len().to_string());
    assert!(app.allocated_bytes.as_deref().is_some_and(|n| n.parse::<u64>().is_ok_and(|b| b > 0)));
    assert_eq!(app.processes.len(), children.len());
    for child in &children {
        assert!(app.processes.iter().any(|row| row.pid == child.0.id()));
    }
    assert!(count(&mut host) >= seq1);
    let ended = children.pop().unwrap();
    let pid = ended.0.id();
    drop(ended);
    let second = host.shared_activity().unwrap();
    let seq2 = second.sequence.parse::<u64>().unwrap();
    assert!(seq2 > seq1);
    assert!(second.sampled_ns.parse::<i64>().unwrap() > first.sampled_ns.parse::<i64>().unwrap());
    assert_eq!(second.programs[0].processes.len(), children.len());
    assert!(!second.programs[0].processes.iter().any(|row| row.pid == pid));
    core.lock().unwrap();
    assert_eq!(host.shared_activity().unwrap_err().code(), "locked");
    core.unlock("apps-test-passphrase-035").unwrap();
    host.pause(PLUGIN).unwrap();
    assert_eq!(host.shared_activity().unwrap_err().code(), "paused");
    host.resume(PLUGIN).unwrap();
    let mut restricted = scope.clone();
    restricted.software = vec!["Different".into()];
    core.set_collection_scope(restricted.clone()).unwrap();
    assert!(host.shared_activity().is_err());
    host.set_collection_scope(restricted).unwrap();
    let empty = host.shared_activity().unwrap();
    assert!(empty.programs.is_empty());
    let seq3 = empty.sequence.parse::<u64>().unwrap();
    assert!(seq3 > seq2);
    let mut types = scope.clone();
    types.file_types = vec!["txt".into()];
    core.set_collection_scope(types.clone()).unwrap();
    host.set_collection_scope(types).unwrap();
    let filtered = host.shared_activity().unwrap();
    assert!(filtered.programs.is_empty());
    assert!(filtered.sequence.parse::<u64>().unwrap() > seq3);
    core.set_collection_scope(scope.clone()).unwrap();
    host.set_collection_scope(scope).unwrap();
    core.opt_in(&[PROCESS.into()]).unwrap();
    assert_eq!(host.shared_activity().unwrap_err().code(), "permission_denied");
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    host.revoke(PLUGIN, "plugin.call").unwrap();
    assert_eq!(host.shared_activity().unwrap_err().code(), "permission_denied");
    assert!(count(&mut host) >= seq3);
    host.pause(PROCESS).unwrap();
    let paused = count(&mut host);
    assert!(host.shared_activity().is_err());
    std::thread::sleep(std::time::Duration::from_millis(450));
    assert_eq!(count(&mut host), paused);
    for id in [PROCESS, PLUGIN] {
        assert!(host.disable(id).unwrap().pid.is_none());
    }
    let state = dir.0.join("workspace").join(core.current_user()).join("plugins/state");
    for file in ["strata.process/tree.json", "strata.process/events.jsonl", "strata.apps/state.json"] {
        assert!(!state.join(file).exists());
    }
}

#[test]
fn shared_activity_joins_the_existing_process_worker_without_starting_another() {
    const PROCESS: &str = "strata.process";
    let dir = TestDir::new();
    let (mut core, mut host, _) = dir.host(false);
    let exe = compile_sample_app(&dir.chosen(), "ActiveApp");
    let child = launch_app(&exe);
    let scope = core.onboarding().unwrap().scope;
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    host.set_collection_scope(scope).unwrap();
    let source = host.enable(PROCESS).unwrap().pid.unwrap();
    let a = host.shared_activity().unwrap();
    let b = host.shared_activity().unwrap();
    assert_eq!((a.source_pid, b.source_pid), (source, source));
    assert!(a.sequence.parse::<u64>().unwrap() < b.sequence.parse::<u64>().unwrap());
    assert_eq!(a.programs[0].processes[0].pid, child.0.id());
    assert_eq!(b.programs[0].processes[0].pid, child.0.id());
    host.pause(PROCESS).unwrap();
    assert_eq!(host.shared_activity().unwrap_err().code(), "paused");
    host.resume(PROCESS).unwrap();
    host.reap_activity_providers().unwrap();
    assert_eq!(host.report(PROCESS).unwrap().pid, Some(source));
    assert_eq!(host.report(PLUGIN).unwrap().pid, Some(b.apps_pid));

    // 通过已有宿主故障协议验证重开边界。独立桌面回归另测无应答的意外退出。
    for (id, peer) in [(PLUGIN, PROCESS), (PROCESS, PLUGIN)] {
        let other = host.report(peer).unwrap().pid.unwrap();
        let stopped = host.fault(id).unwrap();
        assert!(stopped.enabled && stopped.pid.is_none());
        assert_eq!(stopped.phase, "faulted");
        host.reap_activity_providers().unwrap();
        assert_eq!(host.shared_activity().unwrap_err().code(), "not_running");
        assert_eq!(host.report(peer).unwrap().pid, Some(other));
        host.disable(id).unwrap();
        let restored = host.enable(id).unwrap().pid.unwrap();
        let current = host.shared_activity().unwrap();
        assert_eq!(current.programs[0].processes[0].pid, child.0.id());
        let pair = if id == PLUGIN { (other, restored) } else { (restored, other) };
        assert_eq!((current.source_pid, current.apps_pid), pair);
    }
    let unchanged = host.report(PLUGIN).unwrap().pid.unwrap();
    host.disable(PROCESS).unwrap();
    assert!(host.shared_activity().is_err());
    assert_eq!(host.report(PLUGIN).unwrap().pid, Some(unchanged));
}

#[test]
fn apps_and_dependency_share_only_the_pending_authorized_process_frame() {
    use std::sync::Arc;
    const PROCESS: &str = "strata.process";
    const DEPENDENCY: &str = "strata.dependency";
    let dir = TestDir::new();
    let (mut core, mut host, _) = dir.host(true);
    let exe = compile_sample_app(&dir.chosen(), "SharedChoice");
    let outside = dir.outside().join(exe.file_name().unwrap());
    fs::copy(&exe, &outside).unwrap();
    let hidden = launch_app(&outside);
    let (first, second) = (launch_app(&exe), launch_app(&exe));
    let all = [PROCESS.into(), PLUGIN.into(), DEPENDENCY.into()];
    core.opt_in(&all).unwrap();
    host.set_collection_scope(core.onboarding().unwrap().scope).unwrap();
    let source = host.enable(PROCESS).unwrap().pid.unwrap();
    let apps = host.report(PLUGIN).unwrap().pid.unwrap();
    let dep = host.enable(DEPENDENCY).unwrap().pid.unwrap();
    let inbox = host.activity_requests();
    let activity = || inbox.register(source, apps).unwrap();
    let programs = || inbox.register_programs(source, dep).unwrap();
    let mut sequence = 0u64;

    for start_with_apps in [true, false] {
        let (a, b, c, d) = (activity(), programs(), activity(), programs());
        drop(activity());
        drop(programs());
        let wrong = inbox.register_programs(source, apps).unwrap();
        let (view, list) = if start_with_apps {
            (host.deliver_activity(a).unwrap(), host.deliver_programs(b).unwrap())
        } else {
            let list = host.deliver_programs(b).unwrap();
            (host.deliver_activity(a).unwrap(), list)
        };
        assert_eq!((view.requests, list.requests), (4, 4));
        assert_eq!(view.sequence, list.sequence);
        assert_eq!(view.sampled_ns, list.sampled_ns);
        assert!(view.sequence.parse::<u64>().unwrap() > sequence);
        sequence = view.sequence.parse().unwrap();
        assert_eq!(list.paths.len(), 1);
        assert_eq!(Path::new(&list.paths[0]).canonicalize().unwrap(), exe.canonicalize().unwrap());
        assert_eq!(view.programs.len(), 1);
        let rows = &view.programs[0].processes;
        assert_eq!(rows.len(), 2);
        for child in [&first, &second] { assert!(rows.iter().any(|r| r.pid == child.0.id())); }
        assert!(!rows.iter().any(|r| r.pid == hidden.0.id()));
        let restricted = serde_json::to_value(&*list).unwrap();
        for key in ["programs", "processes", "appsPid", "logicalBytes"] {
            assert!(restricted.get(key).is_none());
        }
        assert!(host.deliver_programs(wrong).is_err());
        let later = programs();
        assert!(Arc::ptr_eq(&view, &host.deliver_activity(c).unwrap()));
        assert!(Arc::ptr_eq(&list, &host.deliver_programs(d).unwrap()));
        let later = host.deliver_programs(later).unwrap();
        assert_eq!(later.requests, 1);
        assert!(later.sequence.parse::<u64>().unwrap() > sequence);
        sequence = later.sequence.parse().unwrap();
    }

    // 双份登记不能占用最后一个空位，失败不能遗留半份登记。
    let details = || inbox.register_program_details(source, dep, apps);
    let mut waiting: Vec<_> = (0..15).map(|_| programs()).collect();
    assert!(matches!(details(), Err(e) if e.code() == "resource_limit"));
    waiting.pop();
    let pair = details().unwrap();
    assert!(matches!(inbox.register(source, apps), Err(e) if e.code() == "resource_limit"));
    let (same, view) = host.deliver_program_details(pair).unwrap();
    assert_eq!((same.requests, view.requests), (16, 16));
    assert!(Arc::ptr_eq(&same, &host.deliver_programs(waiting.pop().unwrap()).unwrap()));
    drop(waiting);
    let pair = details().unwrap();
    host.pause(PLUGIN).unwrap();
    host.resume(PLUGIN).unwrap();
    assert!(host.deliver_program_details(pair).is_err());
    assert_eq!(host.deliver_programs(programs()).unwrap().requests, 1);

    // 撤销后重选不能恢复另一视图的未领取帧，原视图同批读者不受影响。
    let (a, b, c) = (activity(), programs(), activity());
    let sample = host.deliver_activity(a).unwrap();
    core.opt_in(&all[..2]).unwrap();
    core.opt_in(&all).unwrap();
    assert!(host.deliver_programs(b).is_err());
    assert!(Arc::ptr_eq(&sample, &host.deliver_activity(c).unwrap()));

    let (a, b, c) = (activity(), programs(), programs());
    let list = host.deliver_programs(b).unwrap();
    host.revoke(PLUGIN, "plugin.call").unwrap();
    host.grant(PLUGIN, "plugin.call").unwrap();
    assert!(host.deliver_activity(a).is_err());
    assert!(Arc::ptr_eq(&list, &host.deliver_programs(c).unwrap()));

    let (a, b) = (activity(), programs());
    host.deliver_activity(a).unwrap();
    host.pause(PROCESS).unwrap();
    host.resume(PROCESS).unwrap();
    assert!(host.deliver_programs(b).is_err());
    let (a, b) = (activity(), programs());
    host.deliver_programs(b).unwrap();
    core.lock().unwrap();
    core.unlock("apps-test-passphrase-035").unwrap();
    assert!(host.deliver_activity(a).is_err());

    // 未启用的消费者不能增加有效请求数。
    core.opt_in(&all[..2]).unwrap();
    let (a, b) = (activity(), programs());
    assert_eq!(host.deliver_activity(a).unwrap().requests, 1);
    assert!(host.deliver_programs(b).is_err());
}

#[test]
fn shared_activity_only_combines_pending_requests_in_the_same_authorized_host() {
    use std::sync::Arc;

    const PROCESS: &str = "strata.process";
    let dir = TestDir::new();
    let (mut core, mut host, _) = dir.host(true);
    let exe = compile_sample_app(&dir.chosen(), "SharedReaders");
    let child = launch_app(&exe);
    let scope = core.onboarding().unwrap().scope;
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    host.set_collection_scope(scope.clone()).unwrap();
    let source = host.enable(PROCESS).unwrap().pid.unwrap();
    let apps = host.report(PLUGIN).unwrap().pid.unwrap();
    let inbox = host.activity_requests();
    let request = || inbox.register(source, apps).unwrap();

    // 第二个工作区不能领取本工作区的请求，错误实例也不能加入有效分组。
    let foreign = TestDir::new();
    let (_core, mut other, _) = foreign.host(false);
    assert_eq!(other.deliver_activity(request()).unwrap_err().code(), "permission_denied");
    let first = request();
    let second = request();
    let cancelled = request();
    let stale = inbox.register(apps, source).unwrap();
    drop(cancelled);
    assert_eq!(host.deliver_activity(stale).unwrap_err().code(), "permission_denied");
    let a = host.deliver_activity(first).unwrap();
    let weak = Arc::downgrade(&a);
    assert_eq!(a.requests, 2);
    assert_eq!(a.programs[0].processes[0].pid, child.0.id());
    let late = request();
    let b = host.deliver_activity(second).unwrap();
    assert!(Arc::ptr_eq(&a, &b));
    let sequence = a.sequence.parse::<u64>().unwrap();
    drop((a, b));
    assert!(weak.upgrade().is_none());
    let c = host.deliver_activity(late).unwrap();
    assert_eq!(c.requests, 1);
    assert!(c.sequence.parse::<u64>().unwrap() > sequence);

    let full: Vec<_> = (0..16).map(|_| request()).collect();
    assert!(matches!(inbox.register(source, apps), Err(e) if e.code() == "resource_limit"));
    drop(full);
    let pair = |host: &mut PluginHost| {
        let a = request();
        let b = request();
        let result = host.deliver_activity(a).unwrap();
        assert_eq!(result.requests, 2);
        (Arc::downgrade(&result), b)
    };
    let (sample, pending) = pair(&mut host);
    drop(pending);
    assert!(sample.upgrade().is_none());
    let (sample, pending) = pair(&mut host);
    host.pause(PROCESS).unwrap();
    let while_paused = request();
    host.resume(PROCESS).unwrap();
    assert!(host.deliver_activity(while_paused).is_err());
    assert!(sample.upgrade().is_none());
    assert!(host.deliver_activity(pending).is_err());
    let (sample, pending) = pair(&mut host);
    core.lock().unwrap();
    assert!(sample.upgrade().is_none());
    core.unlock("apps-test-passphrase-035").unwrap();
    assert!(host.deliver_activity(pending).is_err());
    let (sample, pending) = pair(&mut host);
    core.opt_in(&[PROCESS.into()]).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    assert!(sample.upgrade().is_none());
    assert!(host.deliver_activity(pending).is_err());
    let (sample, pending) = pair(&mut host);
    let mut narrower = scope.clone();
    narrower.software = vec!["Unselected".into()];
    host.set_collection_scope(narrower).unwrap();
    host.set_collection_scope(scope).unwrap();
    assert!(sample.upgrade().is_none());
    assert!(host.deliver_activity(pending).is_err());
    let (sample, pending) = pair(&mut host);
    host.revoke(PLUGIN, "plugin.call").unwrap();
    assert!(sample.upgrade().is_none());
    assert!(host.deliver_activity(pending).is_err());
    let while_revoked = request();
    host.grant(PLUGIN, "plugin.call").unwrap();
    assert!(host.deliver_activity(while_revoked).is_err());
    let (sample, pending) = pair(&mut host);
    drop(core);
    assert!(sample.upgrade().is_none());
    assert!(host.deliver_activity(pending).is_err());
    assert!(inbox.register(source, apps).is_err());
    drop(host);
    assert!(inbox.register(source, apps).is_err());
}
