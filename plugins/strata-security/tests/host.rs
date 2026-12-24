use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::Record;

const PLUGIN: &str = "strata.security";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-sec-{}-{serial}", process::id()));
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
            core.enable_encryption("security-test-passphrase-037", 0)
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
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-security"));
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
fn observe_real_os_security_posture_certs_and_acl_changes_read_only() {
    let dir = TestDir::new();
    let target_file = dir.chosen().join("policy.cfg");
    fs::write(&target_file, "read-only-test").unwrap();

    // 基线安全项清单
    fs::write(
        dir.chosen().join("security.json"),
        json!({
            "items": [
                {"kind":"cert","id":"custom-root-1","title":"Test Root CA","state":"present","detail":"thumb=AAAA"},
                {"kind":"policy","id":"audit-policy","title":"Audit Policy","state":"enabled","detail":"v1"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let (_core, mut host, bus) = dir.host(false);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let first = call(
        &mut host,
        "security.observe",
        json!({
            "op": "scan",
            "include_os": true,
            "include_modules": true,
            "audit_paths": [dir.chosen(), target_file]
        }),
    )
    .unwrap();
    assert!(first["posture"].as_u64().unwrap() >= 5);
    assert!(first["certs"].as_u64().unwrap() >= 1);
    assert!(first["acls"].as_u64().unwrap() >= 2);

    // 真实修改文件只读权限 + 证书/策略状态变化
    let mut perms = fs::metadata(&target_file).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&target_file, perms).unwrap();

    fs::write(
        dir.chosen().join("security.json"),
        json!({
            "items": [
                {"kind":"cert","id":"custom-root-1","title":"Test Root CA","state":"present","detail":"thumb=BBBB"},
                {"kind":"policy","id":"audit-policy","title":"Audit Policy","state":"disabled","detail":"v2"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let second = call(
        &mut host,
        "security.observe",
        json!({
            "op": "scan",
            "include_os": true,
            "include_modules": false,
            "audit_paths": [dir.chosen(), target_file]
        }),
    )
    .unwrap();
    assert!(second["acl_changes"].as_u64().unwrap() >= 1);
    assert!(second["cert_changes"].as_u64().unwrap() >= 1);
    assert!(second["policy_changes"].as_u64().unwrap() >= 1);

    let sample = second["sample"].as_str().unwrap().to_owned();
    let changes = read_all_pages(
        &mut host,
        "security.items",
        json!({"op":"changes","sample":sample,"offset":0}),
    );
    assert!(changes.len() >= 3);

    let summary = call(&mut host, "security.audit", json!({"op":"summary"})).unwrap();
    assert!(summary["total"].as_u64().unwrap() >= 5);

    let mut bus_types = Vec::new();
    for ev in sub.recv_batch(64, Duration::from_millis(50)).unwrap() {
        if let Record::Observation { event_type, .. } = &ev.record {
            bus_types.push(event_type.as_str().to_owned());
        }
    }
    assert!(bus_types.iter().any(|t| t == "security.acl.changed"));
    assert!(bus_types.iter().any(|t| t == "security.cert.changed"));
    assert!(bus_types.iter().any(|t| t == "security.policy.changed"));

    // 恢复可写权限确保临时目录顺利清理
    let mut perms = fs::metadata(&target_file).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    fs::set_permissions(&target_file, perms).unwrap();
}

#[test]
fn host_security_boundaries_scope_vault_pause_and_revocation() {
    let dir = TestDir::new();
    let (mut core, mut host, _bus) = dir.host(true);

    assert_eq!(
        host.uninstall(PLUGIN).unwrap_err().code(),
        "builtin_retained"
    );

    let outside_file = dir.outside().join("secret.txt");
    fs::write(&outside_file, "outside").unwrap();
    assert_eq!(
        call(
            &mut host,
            "security.observe",
            json!({"op":"scan","include_os":false,"audit_paths":[outside_file]})
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );

    host.pause(PLUGIN).unwrap();
    assert_eq!(
        call(
            &mut host,
            "security.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "paused"
    );
    host.resume(PLUGIN).unwrap();

    core.lock().unwrap();
    assert_eq!(
        call(
            &mut host,
            "security.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "locked"
    );
    core.unlock("security-test-passphrase-037").unwrap();

    host.revoke(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(
            &mut host,
            "security.observe",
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
            "security.observe",
            json!({"op":"scan","include_os":false})
        )
        .is_ok()
    );

    let disabled = host.disable(PLUGIN).unwrap();
    assert!(!disabled.enabled);
    assert_eq!(disabled.phase, "disabled");
}

#[test]
fn live_security_is_read_only_and_rechecks_every_registered_reader() {
    use std::sync::Arc;
    let dir = TestDir::new();
    let (mut core, mut host, _) = dir.host(false);
    let pid = host.monitor_candidate(PLUGIN).unwrap().pid.unwrap();
    core.opt_in(&[PLUGIN.into()]).unwrap();
    host.set_collection_scope(core.onboarding().unwrap().scope).unwrap();
    let inbox = host.activity_requests();
    let paths = [dir.chosen(), dir.chosen().join("note.txt")];
    fs::write(&paths[1], "unchanged").unwrap();
    fs::write(dir.chosen().join("security.json"), r#"{"items":[{"kind":"policy","id":"from-file","title":"untrusted","state":"present","detail":"content"}]}"#).unwrap();

    assert!(inbox.register_security(Some(0), pid, &paths).is_err());
    assert!(inbox.register_security(Some(pid), pid, &paths).is_err());
    assert!(inbox.register_security(None, pid, &[PathBuf::from("relative")]).is_err());
    assert!(inbox.register_security(None, pid, &vec![dir.chosen(); 5]).is_err());
    let outside = inbox.register_security(None, pid, &[dir.outside()]).unwrap();
    assert!(host.deliver_security(outside).is_err());
    assert!(host.call(PLUGIN, "security.observe", "activity-v1/take").is_err());
    let scan = |host: &mut PluginHost| call(host, "security.observe", json!({"op":"scan","include_os":true})).unwrap();
    let original = scan(&mut host);
    let request = || inbox.register_security(None, pid, &paths).unwrap();
    let (one, two, cancelled) = (request(), request(), request());
    drop(cancelled);
    let reordered = inbox.register_security(None, pid, &[paths[1].clone(), paths[0].clone()]).unwrap();
    let first = host.deliver_security(one).unwrap();
    assert_eq!(first.requests, 2);
    assert_eq!(first.source_pid, None);
    assert_eq!(first.process_sequence, None);
    assert!(first.observation.items.iter().any(|i| i.kind == "posture"));
    assert!(first.observation.items.iter().any(|i| i.kind == "cert"));
    assert_eq!(first.observation.items.iter().filter(|i| i.kind == "acl").count(), 2);
    assert!(!first.observation.items.iter().any(|i| i.kind == "module" || i.id == "from-file"));
    assert!(Arc::ptr_eq(&first, &host.deliver_security(two).unwrap()));
    assert_eq!(host.deliver_security(reordered).unwrap().requests, 1);
    assert_eq!(fs::read_to_string(&paths[1]).unwrap(), "unchanged");
    assert!(!read_all_pages(&mut host, "security.items", json!({"op":"list","sample":original["sample"]})).is_empty());
    let (read, after) = (request(), request());
    host.deliver_security(read).unwrap();
    fs::remove_file(&paths[1]).unwrap();
    assert!(host.deliver_security(after).is_err());
    fs::write(&paths[1], "new file").unwrap();
    let pending = request();
    core.opt_in(&[]).unwrap();
    core.opt_in(&[PLUGIN.into()]).unwrap();
    assert!(host.deliver_security(pending).is_err());
    let pending = request();
    host.pause(PLUGIN).unwrap();
    host.resume(PLUGIN).unwrap();
    assert!(host.deliver_security(pending).is_err());
    host.deliver_security(request()).unwrap();
    let pending = request();
    host.revoke(PLUGIN, "history.read").unwrap();
    host.grant(PLUGIN, "history.read").unwrap();
    assert!(host.deliver_security(pending).is_err());
}

#[test]
fn security_shares_one_process_sample_and_filters_image_and_module_paths() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::Arc;

    const PROCESS: &str = "strata.process";
    let dir = TestDir::new();
    let exe = dir.chosen().join(format!("sec-probe{}", std::env::consts::EXE_SUFFIX));
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../strata-apps/tests/support/sample_app.rs");
    assert!(Command::new("rustc").arg(src).arg("-o").arg(&exe).status().unwrap().success());
    let outside = dir.outside().join(exe.file_name().unwrap());
    fs::copy(&exe, &outside).unwrap();
    let launch = |path: &Path| {
        let mut child = Command::new(path).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut id = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut id).unwrap();
        assert_eq!(id.trim(), child.id().to_string());
        child
    };
    let mut a = launch(&exe);
    let mut b = launch(&outside);
    let (mut core, mut host, _) = dir.host(false);
    core.opt_in(&[PLUGIN.into(), PROCESS.into()]).unwrap();
    host.set_collection_scope(core.onboarding().unwrap().scope).unwrap();
    let provision = host.monitor_candidate(PROCESS).unwrap();
    host.set_monitor_enabled(&provision, true).unwrap();
    let source = host.start_activity_view(PROCESS).unwrap().pid.unwrap();
    let consumer = host.monitor_candidate(PLUGIN).unwrap().pid.unwrap();
    let inbox = host.activity_requests();
    let read = || inbox.register_security(Some(source), consumer, &[]).unwrap();
    let (one, two) = (read(), read());
    let first = host.deliver_security(one).unwrap();
    let later = read();
    assert_eq!(first.requests, 2);
    assert!(Arc::ptr_eq(&first, &host.deliver_security(two).unwrap()));
    let found: Vec<_> = first.observation.items.iter().filter(|i| i.kind == "module").collect();
    assert!(!found.is_empty());
    assert!(found.iter().all(|i| i.id.starts_with(&format!("{}@", a.id()))));
    assert!(found.iter().any(|i| Path::new(&i.detail).file_name() == exe.file_name()));
    let second = host.deliver_security(later).unwrap();
    assert_eq!(second.requests, 1);
    let sequence = |s: &winstrata_core::SecurityReading| s.process_sequence.as_ref().unwrap().parse::<u64>().unwrap();
    assert!(sequence(&second) > sequence(&first));
    // 独立检查不依赖 Process。只有实际订阅了它的请求在撤回和停止时失效。
    let settings = || inbox.register_security(None, consumer, &[]).unwrap();
    let (one, two, three) = (settings(), settings(), settings());
    let system = host.deliver_security(one).unwrap();
    assert_eq!(system.requests, 3);
    assert!(system.source_pid.is_none());
    let pending = read();
    core.opt_in(&[PLUGIN.into()]).unwrap();
    core.opt_in(&[PLUGIN.into(), PROCESS.into()]).unwrap();
    assert!(host.deliver_security(pending).is_err());
    let after_reselect = host.deliver_security(two).expect("independent settings after Process reselect");
    assert!(Arc::ptr_eq(&system, &after_reselect));
    let pending = read();
    let independent = settings();
    host.stop(PROCESS).unwrap();
    assert!(host.deliver_security(pending).is_err());
    assert!(host.deliver_security(read()).is_err());
    assert!(Arc::ptr_eq(&system, &host.deliver_security(three).unwrap()));
    assert_eq!(host.deliver_security(independent).unwrap().requests, 1);
    let pending = settings();
    core.opt_in(&[]).unwrap();
    core.opt_in(&[PLUGIN.into(), PROCESS.into()]).unwrap();
    assert!(host.deliver_security(pending).is_err());
    host.deliver_security(settings()).unwrap();
    assert!(a.wait().unwrap().success());
    assert!(b.wait().unwrap().success());
}
