use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process, thread,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use winstrata_core::{CollectionScope, Core, PluginError, PluginHost};
const PLUGIN: &str = "strata.trust";

struct TestDir(PathBuf);
impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-trust-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test workspace: {e}"),
            }
        };
        for dir in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(dir)).unwrap();
        }
        Self(path)
    }
    fn chosen(&self) -> PathBuf {
        self.0.join("chosen")
    }
    fn host(&self) -> (Core, PluginHost) {
        let mut core = Core::open_at(&self.0.join("locator"), None).unwrap();
        core.choose_location(&self.0.join("workspace"), None, true).unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![self.chosen()],
            ..Default::default()
        })
        .unwrap();
        // 通过真实引导完成首次选择，之后才允许清空范围来撤销授权。
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        assert!(core.onboarding().unwrap().complete);
        let mut host = core.open_plugins(&runtime()).unwrap();
        let report = host.report(PLUGIN).unwrap();
        assert!(!report.enabled);
        assert_eq!(report.availability, "ready");
        assert_eq!(host.enable(PLUGIN).unwrap().phase, "running");
        (core, host)
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-trust"));
    let host = plugin.with_file_name(format!("winstrata-runtime{}", std::env::consts::EXE_SUFFIX));
    // 单独构建本 crate 时以真实采集器定位安装目录；宿主仍通过标准 native 启动流程。
    if host.is_file() {
        host
    } else {
        plugin.to_owned()
    }
}

fn call(host: &mut PluginHost, v: Value) -> Result<Value, PluginError> {
    host.call(PLUGIN, "trust.inspect", &v.to_string())
        .map(|s| serde_json::from_str(&s).unwrap())
}
fn begin(host: &mut PluginHost, path: &Path) -> Result<u64, PluginError> {
    let result = call(host, json!({"op":"inspect","path":path}))?;
    assert_eq!(result["state"], "pending");
    Ok(result["job"].as_u64().unwrap())
}
fn inspect(host: &mut PluginHost, path: &Path) -> Result<Value, PluginError> {
    let job = begin(host, path)?;
    finish(host, path, job)
}
fn finish(host: &mut PluginHost, path: &Path, job: u64) -> Result<Value, PluginError> {
    let limit = Instant::now() + Duration::from_secs(45);
    loop {
        let report = call(host, json!({"op":"poll","path":path,"job":job}))?;
        if report["state"] == "complete" {
            return Ok(report);
        }
        assert_eq!(report["state"], "pending");
        assert!(Instant::now() < limit, "inspection did not complete");
        thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn scoped_updates_survive_a_host_restart_and_disable_releases_active_work() {
    let temp = TestDir::new();
    let path = temp.chosen().join("specimen.bin");
    fs::write(&path, b"abc").unwrap();
    let (mut core, mut host) = temp.host();
    let first = inspect(&mut host, &path).unwrap();
    assert_eq!(
        first["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(first["difference"]["kind"], "baseline_missing");
    assert!(first["source_observation"].is_null());
    let again = inspect(&mut host, &path).unwrap();
    assert_eq!(again["hash_reused"], true);
    assert_eq!(again["difference"]["kind"], "unchanged");
    #[cfg(target_os = "linux")]
    assert_eq!(again["signature"]["status"], "unsupported");
    assert_eq!(host.pause(PLUGIN).unwrap().phase, "paused");
    assert_eq!(begin(&mut host, &path).unwrap_err().code(), "paused");
    assert_eq!(host.resume(PLUGIN).unwrap().phase, "running");
    let old = temp.chosen().join("previous.bin");
    fs::rename(&path, &old).unwrap();
    fs::write(&path, b"updated contents").unwrap();
    drop(host);
    let mut host = core.open_plugins(&runtime()).unwrap();
    host.start(PLUGIN).unwrap();
    let updated = inspect(&mut host, &path).unwrap();
    assert_eq!(updated["difference"]["kind"], "replaced");
    assert_eq!(updated["difference"]["before"]["sha256"], first["sha256"]);
    assert_ne!(updated["sha256"], first["sha256"]);
    fs::write(&path, b"changed again").unwrap();
    assert_eq!(
        inspect(&mut host, &path).unwrap()["difference"]["kind"],
        "content_changed"
    );
    let outside = temp.0.join("private.txt");
    fs::write(&outside, b"outside").unwrap();
    assert_eq!(
        begin(&mut host, &outside).unwrap_err().code(),
        "permission_denied"
    );
    assert_eq!(
        begin(&mut host, &temp.chosen().join("missing"))
            .unwrap_err()
            .code(),
        "missing"
    );
    assert!(
        call(
            &mut host,
            json!({"op":"inspect","path":path,"source_observation":"invented"})
        )
        .is_err()
    );
    let big = temp.chosen().join("large.bin");
    fs::File::create(&big)
        .unwrap()
        .set_len(256 * 1024 * 1024)
        .unwrap();
    let job = begin(&mut host, &big).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // begin 应答前已固定文件。占用期间写入被系统拒绝，禁用后独占打开必须成功。
        assert_eq!(
            fs::OpenOptions::new()
                .write(true)
                .share_mode(0)
                .open(&big)
                .unwrap_err()
                .raw_os_error(),
            Some(32)
        );
    }
    assert_eq!(
        call(&mut host, json!({"op":"cancel","path":big,"job":job})).unwrap()["state"],
        "cancelled"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        drop(
            fs::OpenOptions::new()
                .write(true)
                .share_mode(0)
                .open(&big)
                .unwrap(),
        );
    }
    let job = begin(&mut host, &big).unwrap();
    assert_eq!(host.disable(PLUGIN).unwrap().phase, "disabled");
    assert_eq!(
        call(&mut host, json!({"op":"poll","path":big,"job":job}))
            .unwrap_err()
            .code(),
        "not_running"
    );
    fs::remove_file(big).unwrap();
    assert_eq!(
        host.uninstall(PLUGIN).unwrap_err().code(),
        "builtin_retained"
    );
}

#[test]
fn long_unicode_paths_use_the_same_permission_checks_and_history() {
    let temp = TestDir::new();
    let (_core, mut host) = temp.host();
    let mut directory = temp.chosen();
    for n in 0..12 {
        directory.push(format!("{}-{n}", "本地签名核验".repeat(6)));
    }
    fs::create_dir_all(&directory).unwrap();
    let file = directory.join("sample.bin");
    fs::write(&file, b"local").unwrap();
    let report = inspect(&mut host, &file).unwrap();
    assert_eq!(report["state"], "complete");
    assert_eq!(inspect(&mut host, &file).unwrap()["hash_reused"], true);
    host.set_collection_scope(CollectionScope::default())
        .unwrap();
    assert_eq!(
        begin(&mut host, &file).unwrap_err().code(),
        "permission_denied"
    );
}

#[cfg(windows)]
#[test]
fn a_late_report_does_not_overwrite_a_newer_observation() {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    let temp = TestDir::new();
    let (mut core, mut first_host) = temp.host();
    let mut second_host = core.open_plugins(&runtime()).unwrap();
    second_host.start(PLUGIN).unwrap();
    let path = temp.chosen().join("updated.bin");
    fs::write(&path, b"first").unwrap();
    let first = begin(&mut first_host, &path).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match fs::OpenOptions::new().write(true).share_mode(0).open(&path) {
            Ok(mut writer) => {
                writer.write_all(b"second").unwrap();
                break;
            }
            Err(error) if error.raw_os_error() == Some(32) && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(error) => panic!("cannot update completed inspection fixture: {error}"),
        }
    }
    let newest = inspect(&mut second_host, &path).unwrap();
    assert_eq!(newest["difference"]["kind"], "baseline_missing");
    let late = finish(&mut first_host, &path, first).unwrap();
    assert_ne!(newest["sha256"], late["sha256"]);
    assert_eq!(late["difference"]["kind"], "superseded");
    let again = inspect(&mut first_host, &path).unwrap();
    assert_eq!(again["difference"]["kind"], "unchanged");
    assert_eq!(again["difference"]["before"]["sha256"], newest["sha256"]);
}

#[test]
fn encrypted_history_respects_locking_and_resumes_after_unlock() {
    let temp = TestDir::new();
    let (mut core, mut plain_host) = temp.host();
    let password = "trust-test-workspace-key";
    let path = temp.chosen().join("sealed.bin");
    fs::write(&path, b"local encrypted history").unwrap();
    core.enable_encryption(password, 0).unwrap();
    assert_eq!(begin(&mut plain_host, &path).unwrap_err().code(), "locked");
    drop(plain_host);
    let mut host = core.open_plugins(&runtime()).unwrap();
    host.start(PLUGIN).unwrap();
    assert_eq!(
        inspect(&mut host, &path).unwrap()["difference"]["kind"],
        "baseline_missing"
    );
    core.lock().unwrap();
    assert_eq!(begin(&mut host, &path).unwrap_err().code(), "locked");
    core.unlock(password).unwrap();
    assert_eq!(
        inspect(&mut host, &path).unwrap()["difference"]["kind"],
        "unchanged"
    );
}

#[test]
fn core_activity_and_plugin_history_share_the_current_commit_sequence() {
    use winstrata_core::{Batch, Point};
    use winstrata_protocols::Id;
    let temp = TestDir::new();
    let (mut core, mut host) = temp.host();
    let mut store = core.open_hybrid().unwrap();
    let file = temp.chosen().join("activity.txt");
    fs::write(&file, b"observed").unwrap();
    let report = inspect(&mut host, &file).unwrap();
    assert_eq!(report["difference"]["kind"], "baseline_missing");
    let mut activity = Batch::new();
    activity
        .append_metrics(
            Id::new("test.activity").unwrap(),
            vec![Point {
                unix_ns: 1,
                value: 7,
            }],
        )
        .unwrap();
    core.commit_hybrid(&mut store, activity).unwrap();
    drop(store);
    let store = core.open_hybrid().unwrap();
    let series = store
        .metrics(&Id::new("test.activity").unwrap(), 0, 2)
        .unwrap();
    assert_eq!(
        series,
        vec![Point {
            unix_ns: 1,
            value: 7
        }]
    );
    assert_eq!(
        inspect(&mut host, &file).unwrap()["difference"]["kind"],
        "unchanged"
    );
    assert_eq!(core.open_hybrid().unwrap().commits(), store.commits());
}

#[cfg(windows)]
#[test]
fn windows_zone_requires_complete_utf16_code_units() {
    let temp = TestDir::new();
    let (_core, mut host) = temp.host();
    let path = temp.chosen().join("origin.bin");
    fs::write(&path, b"sample").unwrap();
    let stream = format!("{}:Zone.Identifier", path.display());
    let mut bytes: Vec<u8> = "\u{feff}[ZoneTransfer]\r\nZoneId=3\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(&stream, &bytes).unwrap();
    let valid = inspect(&mut host, &path).unwrap();
    assert_eq!(valid["zone"]["zone_id"], 3);
    // 即使前面的 ZoneId 完整，也不能忽略末尾的半个代码单元。
    bytes.push(0);
    fs::write(&stream, &bytes).unwrap();
    let truncated = inspect(&mut host, &path).unwrap();
    assert_eq!(truncated["zone"]["status"], "unavailable");
    assert!(truncated["zone"].get("zone_id").is_none());
}

#[cfg(windows)]
#[test]
fn windows_authenticode_and_origin_through_the_enabled_plugin() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = TestDir::new();
    let (_core, mut host) = temp.host();
    let dir = temp.chosen();
    let signed = dir.join("signed.exe");
    let paths = std::env::var_os("PATH").unwrap();
    let python = std::env::split_paths(&paths)
        .map(|p| p.join("python.exe"))
        .find(|p| p.is_file() && !p.to_string_lossy().contains("WindowsApps"));
    let node = std::env::split_paths(&paths)
        .map(|p| p.join("node.exe"))
        .find(|p| p.is_file());
    fs::copy(
        python
            .or(node)
            .expect("installed Authenticode-signed Python or Node fixture"),
        &signed,
    )
    .unwrap();
    fs::write(
        format!("{}:Zone.Identifier", signed.display()),
        b"[ZoneTransfer]\r\nZoneId=3\r\n",
    )
    .unwrap();
    let valid = inspect(&mut host, &signed).unwrap();
    assert_eq!(valid["signature"]["source"], "embedded");
    assert_eq!(
        valid["signature"]["status"], "verified",
        "{:?}",
        valid["signature"]
    );
    assert_eq!(valid["signature"]["os_code"], 0);
    assert!(
        valid["signature"]["publisher"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(valid["signature"]["chain"].as_array().unwrap().len() >= 2);
    assert!(valid["signature"]["revocation"]["os_code"].is_number());
    assert_eq!(valid["zone"]["zone_id"], 3);
    let mut changed = fs::read(&signed).unwrap();
    let marker = b"This program";
    let offset = changed
        .windows(marker.len())
        .position(|s| s == marker)
        .expect("PE DOS stub");
    changed[offset] = b'X';
    fs::write(&signed, &changed).unwrap();
    let modified = inspect(&mut host, &signed).unwrap();
    assert_eq!(modified["signature"]["status"], "bad_digest");
    assert_eq!(modified["signature"]["os_code"], 0x80096010u32);
    assert!(valid["sha256"] != modified["sha256"]);
    assert_eq!(
        modified["difference"]["before"]["signature"]["status"],
        "verified"
    );
    let unsigned = dir.join("local.exe");
    fs::copy(env!("CARGO_BIN_EXE_winstrata-strata-trust"), &unsigned).unwrap();
    let verdict = inspect(&mut host, &unsigned).unwrap();
    assert_eq!(verdict["signature"]["source"], "none");
    assert_eq!(verdict["signature"]["status"], "unsigned");
    let catalog = dir.join("catalog.exe");
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    fs::copy(system.join("cmd.exe"), &catalog).unwrap();
    let member = inspect(&mut host, &catalog).unwrap();
    assert_eq!(
        member["signature"]["source"], "catalog",
        "{:?}",
        member["signature"]
    );
    assert_eq!(member["signature"]["status"], "verified");
    assert!(
        member["signature"]["publisher"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    let _exclusive = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&unsigned)
        .unwrap();
    let error = inspect(&mut host, &unsigned).unwrap_err();
    assert!(matches!(error.code(), "permission_denied" | "unavailable"));
}

#[test]
fn scope_revocation_cancels_a_pending_result_and_self_storage_stays_private() {
    let temp = TestDir::new();
    let (mut core, mut host) = temp.host();
    let path = temp.chosen().join("in-scope.txt");
    fs::write(&path, b"in scope").unwrap();
    let job = begin(&mut host, &path).unwrap();
    core.set_collection_scope(CollectionScope::default())
        .unwrap();
    assert_eq!(
        call(&mut host, json!({"op":"poll","path":path,"job":job}))
            .unwrap_err()
            .code(),
        "permission_denied"
    );
    assert_eq!(
        begin(&mut host, &path).unwrap_err().code(),
        "permission_denied"
    );
    core.set_collection_scope(CollectionScope {
        roots: vec![temp.0.clone()],
        ..Default::default()
    })
    .unwrap();
    let private = temp
        .0
        .join("workspace")
        .join(core.current_user())
        .join("core.json");
    assert!(private.is_file());
    assert_eq!(
        begin(&mut host, &private).unwrap_err().code(),
        "permission_denied"
    );
    let locator_file = temp
        .0
        .join("locator")
        .join("WinStrata")
        .join("location.json");
    assert!(locator_file.is_file());
    assert_eq!(
        begin(&mut host, &locator_file).unwrap_err().code(),
        "permission_denied"
    );
    let sibling = temp.0.join("workspace").join("sibling.bin");
    fs::write(&sibling, b"sibling").unwrap();
    assert_eq!(inspect(&mut host, &sibling).unwrap()["state"], "complete");
    host.set_collection_scope(CollectionScope::default())
        .unwrap();
    assert_eq!(
        begin(&mut host, &path).unwrap_err().code(),
        "permission_denied"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_replaced_while_hashing_cannot_supply_mixed_evidence() {
    let temp = TestDir::new();
    let (_core, mut host) = temp.host();
    let path = temp.chosen().join("changing.bin");
    fs::File::create(&path)
        .unwrap()
        .set_len(256 * 1024 * 1024)
        .unwrap();
    let job = begin(&mut host, &path).unwrap();
    fs::rename(&path, temp.chosen().join("original.bin")).unwrap();
    fs::write(&path, b"replacement").unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match call(&mut host, json!({"op":"poll","path":path,"job":job})) {
            Err(e) => {
                assert_eq!(e.code(), "changed_during_inspection");
                break;
            }
            Ok(status) => assert_eq!(status["state"], "pending"),
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        inspect(&mut host, &path).unwrap()["difference"]["kind"],
        "baseline_missing"
    );
}

#[cfg(windows)]
#[test]
fn trace_links_the_original_file_event_without_guessing_the_writer() {
    let temp = TestDir::new();
    let (_core, mut host) = temp.host();
    let watched = temp.chosen();
    host.set_trace_scope(std::slice::from_ref(&watched))
        .unwrap();
    host.enable("strata.trace").unwrap();
    let status = process::Command::new("cmd.exe")
        .args(["/d", "/c", "echo observed>trace.txt"])
        .current_dir(&watched)
        .status()
        .unwrap();
    assert!(status.success());
    let path = watched.join("trace.txt");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !host.trace_query().unwrap().iter().any(|e|matches!(&e.record,winstrata_protocols::Record::Observation{subject:Some(s),..} if Path::new(s.id.as_str())==path)) {
        assert!(Instant::now()<deadline,"trace failed to observe the real file event");
        thread::sleep(Duration::from_millis(30));
    }
    let report = inspect(&mut host, &path).unwrap();
    let source = &report["source_observation"];
    assert_eq!(source["source"]["device"], "strata.trace");
    assert_eq!(
        source["source"]["provider"],
        "windows.read_directory_changes"
    );
    assert!(
        host.trace_query()
            .unwrap()
            .iter()
            .any(|event| json!(event.source) == source["source"]
                && json!(event.time) == source["time"]
                && json!(event.sequence) == source["sequence"])
    );
    assert!(source["process"].is_null());
    host.disable("strata.trace").unwrap();
}
