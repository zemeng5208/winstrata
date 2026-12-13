use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::Record;

const PLUGIN: &str = "strata.update";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-upd-{}-{serial}", process::id()));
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
            core.enable_encryption("update-test-passphrase-036", 0)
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
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-update"));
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
fn observe_updates_features_drivers_errors_reboot_and_events_read_only() {
    let dir = TestDir::new();
    let cache = dir.chosen().join("wu-cache");
    fs::create_dir_all(&cache).unwrap();

    // 基线状态
    fs::write(
        cache.join("updates.json"),
        json!({
            "items": [
                {"kind":"kb","id":"KB5040001","title":"Security Update","state":"installed","version":"1.0","detail":"baseline"},
                {"kind":"driver","id":"gpu/0000","title":"Display Adapter","state":"installed","version":"31.0.1","detail":"display.inf"},
                {"kind":"feature","id":"OpenSSH-Client","title":"OpenSSH Client","state":"disabled","version":"1.0","detail":"fod"}
            ],
            "reboot_pending": false,
            "reboot_reasons": []
        })
        .to_string(),
    )
    .unwrap();

    let (_core, mut host, bus) = dir.host(false);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let first = call(
        &mut host,
        "update.observe",
        json!({"op":"scan","include_os":false,"cache_dirs":[cache]}),
    )
    .unwrap();
    assert_eq!(first["kbs"], 1);
    assert_eq!(first["drivers"], 1);
    assert_eq!(first["features"], 1);
    assert_eq!(first["errors"], 0);
    assert_eq!(first["reboot_pending"], false);

    // 模拟真实更新变更：新增 KB、驱动版本更新、可选功能启用、更新错误与待重启标记
    fs::write(
        cache.join("updates.json"),
        json!({
            "items": [
                {"kind":"kb","id":"KB5040001","title":"Security Update","state":"installed","version":"1.0","detail":"baseline"},
                {"kind":"kb","id":"KB5049999","title":"Cumulative Update","state":"installed","version":"2.0","detail":"new"},
                {"kind":"driver","id":"gpu/0000","title":"Display Adapter","state":"installed","version":"32.0.5","detail":"display.inf"},
                {"kind":"feature","id":"OpenSSH-Client","title":"OpenSSH Client","state":"installed","version":"1.0","detail":"fod"},
                {"kind":"error","id":"wu-install-0x8024002e","title":"WU Install Error","state":"error","version":"0x8024002E","detail":"policy"}
            ],
            "reboot_pending": true,
            "reboot_reasons": ["cbs_reboot_pending"]
        })
        .to_string(),
    )
    .unwrap();

    let second = call(
        &mut host,
        "update.observe",
        json!({"op":"scan","include_os":false,"cache_dirs":[cache]}),
    )
    .unwrap();
    assert_eq!(second["kbs"], 2);
    assert_eq!(second["new_kbs"], 1);
    assert_eq!(second["changed_drivers"], 1);
    assert_eq!(second["changed_features"], 1);
    assert_eq!(second["new_errors"], 1);
    assert_eq!(second["reboot_pending"], true);
    assert_eq!(second["reboot_changed"], true);

    let sample = second["sample"].as_str().unwrap().to_owned();
    let kbs = read_all_pages(
        &mut host,
        "update.items",
        json!({"op":"list","sample":sample,"kind":"kb","offset":0}),
    );
    assert_eq!(kbs.len(), 2);

    let changes = read_all_pages(
        &mut host,
        "update.items",
        json!({"op":"changes","sample":sample,"offset":0}),
    );
    assert!(changes.len() >= 5);

    let mut bus_types = Vec::new();
    for ev in sub.recv_batch(64, Duration::from_millis(50)).unwrap() {
        if let Record::Observation { event_type, .. } = &ev.record {
            bus_types.push(event_type.as_str().to_owned());
        }
    }
    for expected in [
        "update.kb.detected",
        "update.driver.detected",
        "update.feature.changed",
        "update.error.detected",
        "update.reboot.pending",
    ] {
        assert!(
            bus_types.iter().any(|t| t == expected),
            "missing bus event {expected} in {bus_types:?}"
        );
    }
}

#[test]
fn update_cache_measures_real_size_read_only_and_host_os_scan_succeeds() {
    let dir = TestDir::new();
    let cache = dir.chosen().join("cache-sample");
    fs::create_dir_all(&cache).unwrap();
    let f1 = cache.join("pkg1.cab");
    let f2 = cache.join("pkg2.msu");
    fs::write(&f1, vec![1u8; 8192]).unwrap();
    fs::write(&f2, vec![2u8; 16384]).unwrap();

    let (_core, mut host, _bus) = dir.host(false);
    let scan = call(
        &mut host,
        "update.observe",
        json!({"op":"scan","include_os":true,"cache_dirs":[cache]}),
    )
    .unwrap();
    assert!(scan["cache_logical"].as_u64().unwrap() >= 24_576);

    let summary = call(&mut host, "update.cache", json!({"op":"summary"})).unwrap();
    let locs = summary["locations"].as_array().unwrap();
    assert!(
        locs.iter()
            .any(|l| l["lbl"] == "authorized_0" && l["st"] == "ok" && l["files"] == 2)
    );
    // 只读承诺：缓存文件原样保留
    assert!(f1.is_file() && f2.is_file());
}

#[test]
fn host_security_boundaries_scope_vault_pause_and_revocation() {
    let dir = TestDir::new();
    let (mut core, mut host, _bus) = dir.host(true);

    assert_eq!(
        host.uninstall(PLUGIN).unwrap_err().code(),
        "builtin_retained"
    );

    // 越界缓存目录拒绝
    let outside_cache = dir.outside().join("rogue-cache");
    fs::create_dir_all(&outside_cache).unwrap();
    assert_eq!(
        call(
            &mut host,
            "update.observe",
            json!({"op":"scan","include_os":false,"cache_dirs":[outside_cache]})
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );

    // 暂停拒绝
    host.pause(PLUGIN).unwrap();
    assert_eq!(
        call(
            &mut host,
            "update.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "paused"
    );
    host.resume(PLUGIN).unwrap();

    // 锁定拒绝
    core.lock().unwrap();
    assert_eq!(
        call(
            &mut host,
            "update.observe",
            json!({"op":"scan","include_os":false})
        )
        .unwrap_err()
        .code(),
        "locked"
    );
    core.unlock("update-test-passphrase-036").unwrap();

    // 撤权拒绝
    host.revoke(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(
            &mut host,
            "update.observe",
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
            "update.observe",
            json!({"op":"scan","include_os":false})
        )
        .is_ok()
    );

    let disabled = host.disable(PLUGIN).unwrap();
    assert!(!disabled.enabled);
    assert_eq!(disabled.phase, "disabled");
}
