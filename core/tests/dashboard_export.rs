use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};
use winstrata_core::{
    Batch, CollectionScope, Core, ExportFormat, ExportRequest, ObjectRecord, RunState,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-exp-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test dir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen", "outside"] {
            fs::create_dir(path.join(d)).unwrap();
        }
        Self(path)
    }

    fn chosen(&self) -> PathBuf {
        self.0.join("chosen")
    }

    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn real_json_csv_html_exports_plaintext_gate_and_history_mode() {
    let dir = TestDir::new();
    let app_file = dir.chosen().join("demo.exe");
    fs::write(&app_file, b"MZ-demo").unwrap();

    let mut core = Core::open_at(&dir.0.join("locator"), None).unwrap();
    core.choose_location(&dir.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.chosen()],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    core.enable_encryption("export-passphrase-042", 0).unwrap();

    // Commit real object + event including characters that must be CSV/HTML escaped
    let mut hybrid = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    let mut body: Map<String, Value> = Map::new();
    body.insert("name".into(), json!("Demo <App>, \"v1\""));
    body.insert("path".into(), json!(app_file.to_string_lossy()));
    body.insert("source".into(), json!("strata.apps"));
    body.insert("evidence".into(), json!("ev-042"));
    batch
        .put_object(ObjectRecord {
            id: Id::new("app.demo-042").unwrap(),
            kind: Id::new("application").unwrap(),
            body,
        })
        .unwrap();
    batch
        .append_event(Event {
            version: Version { major: 1, minor: 0 },
            source: Source {
                device: Id::new("local-host").unwrap(),
                provider: Id::new("strata.apps").unwrap(),
                epoch: Id::new("ep-42").unwrap(),
            },
            sequence: Counter::new(1).unwrap(),
            time: EventTime {
                unix_ns: SignedNanos::new(500_000),
                precision_ns: None,
            },
            record: Record::Observation {
                event_type: Id::new("app.started").unwrap(),
                subject: Some(ObjectRef {
                    kind: Id::new("application").unwrap(),
                    id: Id::new("app.demo-042").unwrap(),
                }),
                user: None,
                process: None,
                attribution: Attribution::Observed {
                    evidence: Id::new("ev-start-1").unwrap(),
                },
                completeness: Completeness::Complete,
            },
        })
        .unwrap();
    hybrid.commit(batch).unwrap();
    drop(hybrid);

    // Switch to history mode and verify exports work in history mode
    core.switch_to_history().unwrap();
    assert_eq!(core.run_state(), RunState::History);

    // Encrypted workspace plaintext export without confirmation is rejected
    let unconfirmed = core
        .export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir.chosen().join("report.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: false,
            title: "Test <Script>".into(),
        })
        .unwrap_err();
    assert_eq!(unconfirmed.kind(), std::io::ErrorKind::PermissionDenied);

    // Out-of-scope export path is rejected
    let out_err = core
        .export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir.outside().join("leak.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: true,
            title: "Leak".into(),
        })
        .unwrap_err();
    assert_eq!(out_err.kind(), std::io::ErrorKind::PermissionDenied);

    // JSON export
    let jpath = dir.chosen().join("report.json");
    let jr = core
        .export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: jpath.clone(),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: true,
            title: "Report <042>".into(),
        })
        .unwrap();
    assert!(jr.objects >= 1);
    assert!(jr.events >= 1, "expected app.started plus history marker");
    assert!(jr.plaintext_converted);
    assert_eq!(jr.sha256.len(), 64);
    let parsed: Value = serde_json::from_slice(&fs::read(&jpath).unwrap()).unwrap();
    assert!(
        parsed["objects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["id"] == "app.demo-042")
    );

    // CSV export
    let cpath = dir.chosen().join("report.csv");
    let cr = core
        .export_report(&ExportRequest {
            format: ExportFormat::Csv,
            dest_path: cpath.clone(),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: true,
            title: "CSV".into(),
        })
        .unwrap();
    assert!(cr.events >= 1);
    let csv = fs::read_to_string(&cpath).unwrap();
    assert!(csv.contains("object,app.demo-042,application,strata.apps"));
    assert!(csv.contains("event,,,strata.apps,app.started,500000"));

    // HTML export with proper escaping (no unescaped <script>)
    let hpath = dir.chosen().join("report.html");
    let hr = core
        .export_report(&ExportRequest {
            format: ExportFormat::Html,
            dest_path: hpath.clone(),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: true,
            title: "<script>alert(1)</script>".into(),
        })
        .unwrap();
    assert!(hr.bytes > 100);
    let html = fs::read_to_string(&hpath).unwrap();
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("app.demo-042"));

    // Locked vault denies exports
    core.lock().unwrap();
    let locked = core
        .export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir.chosen().join("locked.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            confirm_plaintext: true,
            title: "Locked".into(),
        })
        .unwrap_err();
    assert_eq!(locked.kind(), std::io::ErrorKind::PermissionDenied);
}
