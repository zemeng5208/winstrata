use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::Record;

const PLUGIN: &str = "strata.rules";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-rules-{}-{serial}", process::id()));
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
            core.enable_encryption("rules-test-passphrase-039", 0)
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
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-rules"));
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

#[test]
fn thresholds_correlations_notifications_and_read_only_enforcement() {
    let dir = TestDir::new();
    let (_core, mut host, bus) = dir.host(false);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    // Zero bundled presets by default
    let list0 = call(&mut host, "rules.manage", json!({ "op": "list" })).unwrap();
    assert_eq!(list0["presets"], 0);
    assert_eq!(list0["total"], 0);
    assert_eq!(list0["read_only"], true);

    // Non-read-only actions are strictly rejected
    for forbidden in ["kill", "delete", "exec", "block", "rescue"] {
        let err = call(
            &mut host,
            "rules.manage",
            json!({
                "op": "create",
                "name": "bad-rule",
                "event_prefix": "pulse.",
                "action": forbidden
            }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "read_only_violation", "action={forbidden}");
    }

    // Create a numeric threshold rule (CPU > 85 -> notify, 60s cooldown)
    let r1 = call(
        &mut host,
        "rules.manage",
        json!({
            "op": "create",
            "name": "high-cpu-alert",
            "event_prefix": "pulse.",
            "conditions": [
                { "field": "metric", "op": "eq", "value": "cpu_pct" },
                { "field": "value", "op": "gt", "value": "85" }
            ],
            "action": "notify",
            "cooldown_sec": 60
        }),
    )
    .unwrap();
    assert_eq!(r1["id"], "r-1");
    assert_eq!(r1["read_only"], true);

    // Create a multi-source correlation rule (2 distinct sources within 120s -> analyze)
    let r2 = call(
        &mut host,
        "rules.manage",
        json!({
            "op": "create",
            "name": "net-and-file-burst",
            "event_prefix": "obs.",
            "correlation": {
                "min_hits": 2,
                "window_sec": 120,
                "distinct_sources": true
            },
            "action": "analyze"
        }),
    )
    .unwrap();
    assert_eq!(r2["id"], "r-2");

    // Below threshold does not trigger
    let e_low = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "pulse.sample",
            "source": "strata.pulse",
            "subject": "host",
            "metric": "cpu_pct",
            "value": "42.5",
            "unix_sec": 1000
        }),
    )
    .unwrap();
    assert_eq!(e_low["triggered"], 0);
    assert_eq!(e_low["system_writes"], 0);

    // Above threshold triggers and notifies
    let e_high = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "pulse.sample",
            "source": "strata.pulse",
            "subject": "host",
            "metric": "cpu_pct",
            "value": "93.2",
            "unix_sec": 1010
        }),
    )
    .unwrap();
    assert_eq!(e_high["triggered"], 1);
    assert_eq!(e_high["notified"], 1);
    assert_eq!(e_high["read_only"], true);
    assert_eq!(e_high["system_writes"], 0);

    // Second spike within cooldown (60s) is suppressed
    let e_cool = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "pulse.sample",
            "source": "strata.pulse",
            "subject": "host",
            "metric": "cpu_pct",
            "value": "95.0",
            "unix_sec": 1030
        }),
    )
    .unwrap();
    assert_eq!(e_cool["triggered"], 0);

    // Correlation: 2 hits from SAME source do not fire when distinct_sources=true
    let c1 = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "obs.net",
            "source": "strata.net",
            "subject": "app.exe",
            "unix_sec": 2000
        }),
    )
    .unwrap();
    assert_eq!(c1["triggered"], 0);
    let c2 = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "obs.net",
            "source": "strata.net",
            "subject": "app.exe",
            "unix_sec": 2010
        }),
    )
    .unwrap();
    assert_eq!(c2["triggered"], 0);

    // Hit from SECOND distinct source within 120s window fires correlation rule!
    let c3 = call(
        &mut host,
        "rules.eval",
        json!({
            "op": "ingest",
            "event_type": "obs.file",
            "source": "strata.trace",
            "subject": "app.exe",
            "unix_sec": 2020
        }),
    )
    .unwrap();
    assert_eq!(c3["triggered"], 1);
    assert_eq!(c3["rule_ids"], json!(["r-2"]));

    // Check unacked notification and acknowledge it
    let notif = call(
        &mut host,
        "rules.notify",
        json!({ "op": "list", "only_unacked": true }),
    )
    .unwrap();
    assert_eq!(notif["total"], 1);
    let hid = notif["items"][0]["id"].as_str().unwrap().to_owned();
    let ack = call(&mut host, "rules.notify", json!({ "op": "ack", "id": hid })).unwrap();
    assert_eq!(ack["acked"], true);
    let summary = call(&mut host, "rules.notify", json!({ "op": "summary" })).unwrap();
    assert_eq!(summary["unacked_notifications"], 0);
    assert_eq!(summary["presets"], 0);

    // Verify EventBus projection
    let evs = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    let types: Vec<String> = evs
        .iter()
        .filter_map(|e| match &e.record {
            Record::Observation { event_type, .. } => Some(event_type.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert!(types.contains(&"rules.updated".to_owned()), "{types:?}");
    assert!(types.contains(&"rules.triggered".to_owned()), "{types:?}");
    assert!(types.contains(&"rules.notified".to_owned()), "{types:?}");
}

#[test]
fn import_export_permissions_vault_lock_and_persistence() {
    let dir = TestDir::new();
    let (mut core, mut host, _bus) = dir.host(true);

    let created = call(
        &mut host,
        "rules.manage",
        json!({
            "op": "create",
            "name": "disk-warn",
            "event_prefix": "disk.",
            "action": "record"
        }),
    )
    .unwrap();
    assert_eq!(created["id"], "r-1");

    // Export outside authorized scope is rejected
    let out_err = call(
        &mut host,
        "rules.manage",
        json!({ "op": "export", "dest_path": dir.outside().join("r.json") }),
    )
    .unwrap_err();
    assert_eq!(out_err.code(), "permission_denied");

    // Export inside authorized root succeeds
    let bundle = dir.chosen().join("my-rules.json");
    let exp = call(
        &mut host,
        "rules.manage",
        json!({ "op": "export", "dest_path": bundle }),
    )
    .unwrap();
    assert_eq!(exp["exported"], true);
    assert_eq!(exp["count"], 1);

    // Importing a bundle with a forbidden mutating action is rejected
    let evil = dir.chosen().join("evil-rules.json");
    fs::write(
        &evil,
        serde_json::to_vec(&json!({
            "format_version": 1,
            "rules": [{ "name": "evil", "action": "kill_process" }]
        }))
        .unwrap(),
    )
    .unwrap();
    let evil_err = call(
        &mut host,
        "rules.manage",
        json!({ "op": "import", "src_path": evil }),
    )
    .unwrap_err();
    assert_eq!(evil_err.code(), "read_only_violation");

    // Valid import succeeds
    let imp = call(
        &mut host,
        "rules.manage",
        json!({ "op": "import", "src_path": bundle }),
    )
    .unwrap();
    assert_eq!(imp["imported"], 1);
    assert_eq!(imp["total"], 2);

    // Vault lock denies calls; unlock restores; restart preserves persisted rules
    core.lock().unwrap();
    assert_eq!(
        call(&mut host, "rules.manage", json!({ "op": "list" }))
            .unwrap_err()
            .code(),
        "locked"
    );
    core.unlock("rules-test-passphrase-039").unwrap();

    host.stop(PLUGIN).unwrap();
    assert_eq!(host.start(PLUGIN).unwrap().phase, "running");
    let after = call(&mut host, "rules.manage", json!({ "op": "list" })).unwrap();
    assert_eq!(after["total"], 2);
    assert_eq!(after["presets"], 0);

    // Revoking permission denies further rule calls
    host.revoke(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(&mut host, "rules.notify", json!({ "op": "summary" }))
            .unwrap_err()
            .code(),
        "permission_denied"
    );
}
