use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use winstrata_core::{Batch, Core, EventBus, Filter, Limits, ObjectRecord, PluginHost};
use winstrata_protocols::{GapReason, Id, Record};
use winstrata_strata_disk::PLUGIN_ID;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "winstrata-strata-disk-test-{prefix}-{}-{nanos}",
            process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn disk_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_winstrata-strata-disk"))
}

fn stage_bin_dir(dir: &Path, include_disk: bool) -> PathBuf {
    fs::create_dir_all(dir).expect("create bin dir");
    let src_disk = disk_bin();
    let src_dir = src_disk.parent().expect("bin dir");
    let runtime_name = if cfg!(windows) {
        "winstrata-runtime.exe"
    } else {
        "winstrata-runtime"
    };
    let runtime_dst = dir.join(runtime_name);
    let src_runtime = src_dir.join(runtime_name);
    if src_runtime.is_file() {
        fs::copy(&src_runtime, &runtime_dst).expect("copy runtime binary");
    } else {
        fs::copy(&src_disk, &runtime_dst).expect("stage placeholder runtime binary");
    }
    let disk_name = if cfg!(windows) {
        "winstrata-strata-disk.exe"
    } else {
        "winstrata-strata-disk"
    };
    let disk_dst = dir.join(disk_name);
    if include_disk {
        fs::copy(&src_disk, &disk_dst).expect("copy strata-disk binary");
    } else if disk_dst.exists() {
        fs::remove_file(&disk_dst).expect("remove extra strata-disk binary");
    }
    runtime_dst
}

fn open_core(root: &Path) -> Core {
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir_all(&locator).expect("create locator");
    fs::create_dir_all(&data).expect("create data");
    let mut core = Core::open_at(&locator, None).expect("open core");
    core.select_directory(&data).expect("select directory");
    core
}

fn call_json(host: &mut PluginHost, capability: &str, payload: Value) -> Value {
    let encoded = payload.to_string();
    let detail = host
        .call(PLUGIN_ID, capability, &encoded)
        .unwrap_or_else(|e| panic!("{capability} failed ({}): {}", e.code(), e.detail()));
    assert!(
        detail.len() <= 1024,
        "plugin reply exceeds frame cap: {} bytes",
        detail.len()
    );
    serde_json::from_str(&detail).unwrap_or_else(|e| panic!("invalid JSON ({e}): {detail}"))
}

#[test]
fn disk_plugin_absent_until_beside_then_fault_isolates_and_releases() {
    let absent_root = TempDir::new("absent");
    let rt_absent = stage_bin_dir(&absent_root.path().join("bin"), false);
    let mut core_absent = open_core(absent_root.path());
    let mut host_absent = core_absent.open_plugins(&rt_absent).expect("open plugins");
    let absent_report = host_absent.report(PLUGIN_ID).expect("report strata.disk");
    assert_eq!(
        absent_report.availability, "implementation_absent",
        "strata.disk must stay implementation_absent when binary is not beside runtime"
    );
    assert!(!absent_report.enabled);
    assert_eq!(
        host_absent.enable(PLUGIN_ID).unwrap_err().code(),
        "implementation_absent"
    );

    let root = TempDir::new("lifecycle");
    let rt = stage_bin_dir(&root.path().join("bin"), true);
    let mut core = open_core(root.path());
    let mut host = core.open_plugins(&rt).expect("open plugins");
    let seeded = host.report(PLUGIN_ID).expect("report strata.disk");
    assert_eq!(seeded.kind, "builtin");
    assert_eq!(seeded.availability, "ready");
    assert_eq!(seeded.phase, "disabled");
    assert!(!seeded.enabled);

    let enabled = host.enable(PLUGIN_ID).expect("enable strata.disk");
    assert!(enabled.enabled);
    assert_eq!(enabled.phase, "running");

    let (pid, version) = host.ping(PLUGIN_ID).expect("ping strata.disk");
    assert!(pid > 0);
    assert_eq!(version.major, 1);

    let first = call_json(&mut host, "disk.budget", json!({}));
    assert_eq!(first["paused"], false);

    let faulted = host.fault(PLUGIN_ID).expect("fault strata.disk");
    assert_eq!(faulted.phase, "faulted");
    let recovered = host.recover(PLUGIN_ID).expect("recover strata.disk");
    assert_eq!(recovered.phase, "running");

    let after_restart = call_json(&mut host, "disk.budget", json!({}));
    assert_eq!(after_restart["paused"], false);

    let disabled = host.disable(PLUGIN_ID).expect("disable strata.disk");
    assert!(!disabled.enabled);
    assert_eq!(disabled.phase, "disabled");
    let released_path = root
        .path()
        .join("data")
        .join(core.current_user())
        .join("plugins")
        .join("state")
        .join(PLUGIN_ID)
        .join("released");
    let released = fs::read_to_string(&released_path).expect("read private released marker");
    assert_eq!(released, "joined");
}

#[test]
fn volume_only_observation_is_read_only_and_respects_budget_pause() {
    let root = TempDir::new("volumes");
    let rt = stage_bin_dir(&root.path().join("bin"), true);
    let mut core = open_core(root.path());
    let mut host = core.open_plugins(&rt).expect("open plugins");
    host.enable(PLUGIN_ID).expect("enable strata.disk");
    let before = call_json(&mut host, "disk.budget", json!({}));
    let read = json!({"volumes_only": true});
    let page = call_json(&mut host, "disk.observe", read.clone());
    let rows = page["volumes"].as_array().expect("volumes");
    assert!(!rows.is_empty());
    assert!(page["volume_count"].as_u64().unwrap() >= rows.len() as u64);
    for row in rows {
        assert!(!row["mount"].as_str().unwrap().is_empty());
        assert!(row["total_bytes"].as_u64().unwrap() >= row["free_bytes"].as_u64().unwrap());
        assert!(row["fs"].is_null() || row["fs"].is_string());
    }
    assert!(page.get("proc_seen").is_none() && page.get("drives").is_none());
    for flag in ["persist", "persist_stats", "force_smart"] {
        let mut bad = read.clone();
        bad[flag] = json!(true);
        assert!(
            host.call(PLUGIN_ID, "disk.observe", &bad.to_string())
                .is_err()
        );
    }
    assert_eq!(call_json(&mut host, "disk.budget", json!({})), before);
    call_json(&mut host, "disk.budget", json!({"pause": true}));
    let paused = call_json(&mut host, "disk.observe", read);
    assert_eq!(paused["paused"], true);
    assert!(paused.get("volumes").is_none());
    host.disable(PLUGIN_ID).unwrap();
}

#[test]
fn real_drive_io_smart_cooldown_and_three_way_write_distinction() {
    let root = TempDir::new("real-io");
    let rt = stage_bin_dir(&root.path().join("bin"), true);
    let mut core = open_core(root.path());
    let mut host = core.open_plugins(&rt).expect("open plugins");
    host.enable(PLUGIN_ID).expect("enable strata.disk");

    // 1. Read-only `disk.observe` MUST NOT write files via strata.disk (`self_plugin_written_bytes == 0`).
    let obs1 = call_json(&mut host, "disk.observe", json!({}));
    assert_eq!(obs1["smart_cached"], false);
    assert_eq!(obs1["self_plugin_written_bytes"], 0);
    assert!(
        obs1["volumes"].as_u64().unwrap_or(0) >= 1,
        "live host must report at least one mounted volume: {obs1}"
    );
    assert!(
        obs1["proc_seen"].as_u64().unwrap_or(0) >= 1,
        "live host must observe real OS processes: {obs1}"
    );

    // Every SMART / OS write summary must carry an explicit state and never invent 0 when absent/denied.
    for key in ["os_write", "smart_write"] {
        let st = obs1[key]["s"].as_str().expect("state field");
        if matches!(st, "unsupported" | "inaccessible") {
            assert!(
                obs1[key]["v"].is_null(),
                "{key} must report null instead of inventing 0: {obs1}"
            );
        }
    }

    // 2. Immediate second poll hits cooldown cache (`smart_cached == true`) and writes 0 bytes.
    let obs2 = call_json(&mut host, "disk.observe", json!({}));
    assert_eq!(obs2["smart_cached"], true);
    assert_eq!(obs2["self_plugin_written_bytes"], 0);

    // 3. `force_smart: true` bypasses cooldown cache.
    let obs3 = call_json(&mut host, "disk.observe", json!({ "force_smart": true }));
    assert_eq!(obs3["smart_cached"], false);

    // 4. `disk.smart` reports per-drive explicit status without fabricating zeros.
    let smart0 = call_json(&mut host, "disk.smart", json!({ "index": 0 }));
    if smart0["drives"].as_u64().unwrap_or(0) > 0 {
        assert_eq!(smart0["found"], true);
        assert!(smart0["health"].is_string());
        for m in ["wear_pct", "life_pct", "temp_c", "smart_w", "os_w"] {
            let st = smart0[m]["s"].as_str().expect("metric state");
            if matches!(st, "unsupported" | "inaccessible") {
                assert!(smart0[m]["v"].is_null(), "drive {m} must not fabricate 0");
            }
        }
    }

    // 5. Commit structured data into Hybrid storage and verify WinStrata logical bytes grow cleanly.
    let before_ws = obs1["ws_logical_w"].as_u64().unwrap_or(0);
    let mut store = core.open_hybrid().expect("open hybrid");
    let mut batch = Batch::new();
    let oid = Id::new("disk-test-obj").expect("oid");
    let mut body = Map::new();
    body.insert("payload".to_owned(), json!("x".repeat(4096)));
    batch
        .put_object(ObjectRecord {
            id: oid,
            kind: Id::new("note").expect("kind"),
            body,
        })
        .expect("put_object");
    core.commit_hybrid(&mut store, batch)
        .expect("commit hybrid");
    drop(store);

    let io_after = call_json(
        &mut host,
        "disk.io",
        json!({ "target_pid": process::id(), "limit": 3 }),
    );
    let after_ws = io_after["ws_logical_w"].as_u64().unwrap_or(0);
    assert!(
        after_ws > before_ws,
        "ws_logical_w must grow after Hybrid write: before={before_ws}, after={after_ws}"
    );
    assert_eq!(io_after["self_plugin_written_bytes"], 0);
    let top = io_after["top"].as_array().expect("top processes");
    assert!(
        !top.is_empty(),
        "process attribution must return active rows"
    );
}

#[test]
fn budget_warnings_pause_gap_hybrid_persist_and_locked_vault() {
    let root = TempDir::new("budget");
    let rt = stage_bin_dir(&root.path().join("bin"), true);
    let mut core = open_core(root.path());
    let bus = EventBus::new(Limits::standard()).expect("open bus");
    let sub = bus.subscribe(1, Filter::default()).expect("subscribe");

    let mut host = core.open_plugins(&rt).expect("open plugins");
    host.attach_bus(bus);
    host.enable(PLUGIN_ID).expect("enable strata.disk");

    // 1. Configure threshold (`free_warn_pct = 100`) and write private `stats.json`.
    let budget = call_json(
        &mut host,
        "disk.budget",
        json!({
            "free_warn_pct": 100,
            "logical_warn_bytes": 0,
            "persist_stats": true
        }),
    );
    assert_eq!(budget["free_warn_pct"], 100);
    assert!(
        budget["self_plugin_written_bytes"].as_u64().unwrap_or(0) > 0,
        "persist_stats=true should account private stats write bytes"
    );

    // 2. Persist snapshot metrics into Hybrid via Core::commit_plugin_metrics.
    let obs_persist = call_json(&mut host, "disk.observe", json!({ "persist": true }));
    assert!(obs_persist["warnings"].as_u64().unwrap_or(0) > 0);
    assert!(obs_persist["metrics_now"].as_u64().unwrap_or(0) >= 2);

    // 3. Budget pause via disk.budget (`pause: true`) skips probe and emits `disk.gap` (Lost).
    let paused_cfg = call_json(&mut host, "disk.budget", json!({ "pause": true }));
    assert_eq!(paused_cfg["paused"], true);
    let paused_obs = call_json(&mut host, "disk.observe", json!({}));
    assert_eq!(paused_obs["paused"], true);
    assert_eq!(paused_obs["budget_lost_delta"], 1);
    call_json(&mut host, "disk.budget", json!({ "pause": false }));

    let mut saw_warning = false;
    let mut saw_gap_lost = false;
    let events = sub
        .recv_batch(32, Duration::from_millis(200))
        .expect("recv bus events");
    for ev in &events {
        match &ev.record {
            Record::Observation { event_type, .. } if event_type.as_str() == "disk.warning" => {
                saw_warning = true;
            }
            Record::Gap {
                reason: GapReason::Lost,
                ..
            } => {
                saw_gap_lost = true;
            }
            _ => {}
        }
    }
    assert!(saw_warning, "threshold trigger must publish disk.warning");
    assert!(saw_gap_lost, "paused poll must publish GapReason::Lost");

    // 4. Enable vault encryption BEFORE first write on a fresh workspace, lock it, and confirm clean skip.
    let vault_root = TempDir::new("vault");
    let rt_vault = stage_bin_dir(&vault_root.path().join("bin"), true);
    let mut vault_core = open_core(vault_root.path());
    vault_core
        .enable_encryption("correct horse battery staple", 60)
        .expect("enable vault");
    vault_core.lock().expect("lock vault");

    let mut vault_host = vault_core
        .open_plugins(&rt_vault)
        .expect("open vault plugins");
    vault_host
        .enable(PLUGIN_ID)
        .expect("enable strata.disk under vault");
    let locked_obs = call_json(&mut vault_host, "disk.observe", json!({ "persist": true }));
    assert_eq!(locked_obs["vault_locked"], true);
    assert_eq!(locked_obs["metrics_now"], 0);
}
