use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::Record;

const PLUGIN: &str = "strata.snapshot";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-snap-{}-{serial}", process::id()));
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
            core.enable_encryption("snapshot-test-passphrase-038", 0)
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
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-snapshot"));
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
fn full_incremental_snapshots_and_diff_view() {
    let dir = TestDir::new();
    fs::create_dir(dir.chosen().join("sub")).unwrap();
    fs::write(dir.chosen().join("alpha.txt"), b"version-1").unwrap();
    fs::write(dir.chosen().join("sub").join("beta.txt"), b"unchanged").unwrap();
    fs::write(dir.chosen().join("drop.txt"), b"to-be-removed").unwrap();

    let (_core, mut host, bus) = dir.host(false);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    // Incremental without any base fails cleanly
    let err = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "create", "kind": "incremental", "label": "no-base" }),
    )
    .unwrap_err();
    assert_eq!(err.code(), "missing_base");

    // Full manual snapshot
    let full = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "create", "kind": "full", "label": "baseline" }),
    )
    .unwrap();
    assert_eq!(full["id"], "snap-1");
    assert_eq!(full["kind"], "full");
    assert_eq!(full["entries"], 4); // sub, alpha.txt, sub/beta.txt, drop.txt
    assert_eq!(full["delta_entries"], 4);
    assert_eq!(full["imported"], false);

    // Mutate files inside authorized root
    fs::write(dir.chosen().join("alpha.txt"), b"version-2-longer").unwrap();
    fs::write(dir.chosen().join("added.txt"), b"brand-new").unwrap();
    fs::remove_file(dir.chosen().join("drop.txt")).unwrap();

    // Incremental manual snapshot against snap-1
    let inc = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "create", "kind": "incremental", "base_id": "snap-1", "label": "delta-1" }),
    )
    .unwrap();
    assert_eq!(inc["id"], "snap-2");
    assert_eq!(inc["kind"], "incremental");
    assert_eq!(inc["base_id"], "snap-1");
    assert_eq!(inc["entries"], 4);
    assert!(
        inc["delta_entries"].as_u64().unwrap() < inc["entries"].as_u64().unwrap(),
        "incremental snapshot should only store delta entries: {inc}"
    );
    assert_eq!(inc["removed"], 1);

    // Diff snap-1 -> snap-2
    let diff = call(
        &mut host,
        "snapshot.diff",
        json!({ "op": "compare", "from_id": "snap-1", "to_id": "snap-2", "offset": 0 }),
    )
    .unwrap();
    assert_eq!(diff["added"], 1);
    assert_eq!(diff["modified"], 1);
    assert_eq!(diff["removed"], 1);
    let items = diff["items"].as_array().unwrap();
    assert!(items.iter().any(|i| i["p"] == "r0/added.txt" && i["k"] == "a"));
    assert!(
        items
            .iter()
            .any(|i| i["p"] == "r0/alpha.txt" && i["k"] == "m" && i["hc"] == true)
    );
    assert!(items.iter().any(|i| i["p"] == "r0/drop.txt" && i["k"] == "r"));

    // Deleting base while incremental depends on it is rejected
    let dep_err = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "delete", "id": "snap-1" }),
    )
    .unwrap_err();
    assert_eq!(dep_err.code(), "has_dependents");

    // Deleting incremental then base succeeds
    let d2 = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "delete", "id": "snap-2" }),
    )
    .unwrap();
    assert_eq!(d2["deleted"], true);
    let d1 = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "delete", "id": "snap-1" }),
    )
    .unwrap();
    assert_eq!(d1["remaining"], 0);

    // Verify EventBus projection
    let evs = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    let types: Vec<String> = evs
        .iter()
        .filter_map(|e| match &e.record {
            Record::Observation { event_type, .. } => Some(event_type.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert!(types.contains(&"snapshot.created".to_owned()), "{types:?}");
    assert!(types.contains(&"snapshot.diffed".to_owned()), "{types:?}");
    assert!(types.contains(&"snapshot.deleted".to_owned()), "{types:?}");
}

#[test]
fn authorized_export_import_checksum_traversal_and_plaintext_gate() {
    let dir = TestDir::new();
    fs::write(dir.chosen().join("doc.txt"), b"sensitive-local-data").unwrap();

    let (mut core, mut host, bus) = dir.host(true);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    let snap = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "create", "kind": "full", "label": "enc-snap" }),
    )
    .unwrap();
    assert_eq!(snap["id"], "snap-1");

    let export_file = dir.chosen().join("bundle.wsnap.json");

    // Plaintext conversion of encrypted workspace without explicit confirmation is rejected
    let err = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "export",
            "id": "snap-1",
            "dest_path": export_file,
            "plaintext": true,
            "confirm_plaintext": false
        }),
    )
    .unwrap_err();
    assert_eq!(err.code(), "authorization_required");

    // Outside-scope export is rejected
    let outside_err = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "export",
            "id": "snap-1",
            "dest_path": dir.outside().join("leak.json"),
            "plaintext": true,
            "confirm_plaintext": true
        }),
    )
    .unwrap_err();
    assert_eq!(outside_err.code(), "permission_denied");

    // Traversal export path is rejected
    let trav_err = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "export",
            "id": "snap-1",
            "dest_path": dir.chosen().join("..").join("outside").join("leak.json"),
            "plaintext": true,
            "confirm_plaintext": true
        }),
    )
    .unwrap_err();
    assert_eq!(trav_err.code(), "permission_denied");

    // Authorized plaintext export succeeds
    let exp = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "export",
            "id": "snap-1",
            "dest_path": export_file,
            "plaintext": true,
            "confirm_plaintext": true
        }),
    )
    .unwrap();
    assert_eq!(exp["exported"], true);
    assert_eq!(exp["plaintext_converted"], true);
    let sha = exp["sha256"].as_str().unwrap().to_owned();

    // Import without explicit authorization is rejected
    let imp_unauth = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "import",
            "src_path": export_file,
            "confirm_import": false
        }),
    )
    .unwrap_err();
    assert_eq!(imp_unauth.code(), "authorization_required");

    // Authorized import succeeds and verifies checksum
    let imp = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "import",
            "src_path": export_file,
            "confirm_import": true,
            "expected_sha256": sha
        }),
    )
    .unwrap();
    assert_eq!(imp["imported"], true);
    assert_eq!(imp["id"], "imp-1");

    // Tampered bundle is rejected with checksum_mismatch
    let tampered_file = dir.chosen().join("tampered.wsnap.json");
    let mut parsed: Value =
        serde_json::from_slice(&fs::read(&export_file).unwrap()).unwrap();
    parsed["snapshot"]["entries"][0]["size"] = json!(999999);
    fs::write(&tampered_file, serde_json::to_vec(&parsed).unwrap()).unwrap();
    let bad_sum = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "import",
            "src_path": tampered_file,
            "confirm_import": true
        }),
    )
    .unwrap_err();
    assert_eq!(bad_sum.code(), "checksum_mismatch");

    // Malicious bundle with traversal entry path is rejected with traversal_denied
    let evil_file = dir.chosen().join("evil.wsnap.json");
    let mut evil: Value =
        serde_json::from_slice(&fs::read(&export_file).unwrap()).unwrap();
    evil["snapshot"]["entries"][0]["path"] = json!("../escape.txt");
    fs::write(&evil_file, serde_json::to_vec(&evil).unwrap()).unwrap();
    let evil_err = call(
        &mut host,
        "snapshot.transfer",
        json!({
            "op": "import",
            "src_path": evil_file,
            "confirm_import": true
        }),
    )
    .unwrap_err();
    assert_eq!(evil_err.code(), "traversal_denied");

    // Locking vault blocks snapshot operations until unlocked
    core.lock().unwrap();
    let locked_err = call(
        &mut host,
        "snapshot.capture",
        json!({ "op": "list" }),
    )
    .unwrap_err();
    assert_eq!(locked_err.code(), "locked");

    core.unlock("snapshot-test-passphrase-038").unwrap();
    let list_ok = call(&mut host, "snapshot.capture", json!({ "op": "list" })).unwrap();
    assert_eq!(list_ok["total"], 2); // snap-1 + imp-1

    let evs = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    let types: Vec<String> = evs
        .iter()
        .filter_map(|e| match &e.record {
            Record::Observation { event_type, .. } => Some(event_type.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert!(types.contains(&"snapshot.exported".to_owned()), "{types:?}");
    assert!(types.contains(&"snapshot.imported".to_owned()), "{types:?}");
}

#[test]
fn default_off_automation_zero_presets_and_persistence() {
    let dir = TestDir::new();
    let (_core, mut host, _bus) = dir.host(false);

    // Default state: automation OFF, zero bundled presets, zero rules
    let initial = call(&mut host, "snapshot.policy", json!({ "op": "get" })).unwrap();
    assert_eq!(initial["auto_enabled"], false);
    assert_eq!(initial["presets"], 0);
    assert_eq!(initial["rule_count"], 0);
    assert_eq!(initial["rules"].as_array().unwrap().len(), 0);

    // User defines a custom automation rule and explicitly enables automation
    let added = call(
        &mut host,
        "snapshot.policy",
        json!({
            "op": "add_rule",
            "name": "hourly-work-delta",
            "kind": "incremental",
            "interval_sec": 3600
        }),
    )
    .unwrap();
    assert_eq!(added["added"], "rule-1");
    assert_eq!(added["auto_enabled"], false);
    assert_eq!(added["presets"], 0);

    let enabled = call(
        &mut host,
        "snapshot.policy",
        json!({ "op": "set_auto", "enabled": true }),
    )
    .unwrap();
    assert_eq!(enabled["auto_enabled"], true);
    assert_eq!(enabled["rule_count"], 1);

    // Restart plugin and verify user policy persists cleanly
    host.stop(PLUGIN).unwrap();
    assert_eq!(host.start(PLUGIN).unwrap().phase, "running");
    let after_restart = call(&mut host, "snapshot.policy", json!({ "op": "get" })).unwrap();
    assert_eq!(after_restart["auto_enabled"], true);
    assert_eq!(after_restart["presets"], 0);
    assert_eq!(after_restart["rule_count"], 1);

    // Remove rule
    let after_rm = call(
        &mut host,
        "snapshot.policy",
        json!({ "op": "remove_rule", "rule_id": "rule-1" }),
    )
    .unwrap();
    assert_eq!(after_rm["rule_count"], 0);
    assert_eq!(after_rm["presets"], 0);
}
