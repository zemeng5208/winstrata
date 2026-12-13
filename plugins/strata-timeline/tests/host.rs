use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{Batch, CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, ObjectRef, Record,
    SignedNanos, Source, Version,
};

const PLUGIN: &str = "strata.timeline";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-tl-{}-{serial}", process::id()));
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

    fn setup(&self, with_vault: bool) -> (Core, PluginHost, EventBus) {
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
        if with_vault {
            core.enable_encryption("timeline-test-passphrase-041", 0)
                .unwrap();
        }
        // Populate real multi-track events + gap marker in Hybrid storage
        let mut hybrid = core.open_hybrid().unwrap();
        let mut batch = Batch::new();
        batch
            .append_event(obs(
                "strata.apps",
                1,
                "app.installed",
                "app.demo",
                100_000,
                Attribution::Observed {
                    evidence: Id::new("ev-app-1").unwrap(),
                },
            ))
            .unwrap();
        batch
            .append_event(obs(
                "strata.net",
                1,
                "net.flow",
                "app.demo",
                200_000,
                Attribution::Inferred {
                    evidence: Id::new("ev-net-inferred").unwrap(),
                },
            ))
            .unwrap();
        batch
            .append_event(Event {
                version: Version { major: 1, minor: 0 },
                source: Source {
                    device: Id::new("local-host").unwrap(),
                    provider: Id::new("strata.net").unwrap(),
                    epoch: Id::new("ep-41").unwrap(),
                },
                sequence: Counter::new(2).unwrap(),
                time: EventTime {
                    unix_ns: SignedNanos::new(300_000),
                    precision_ns: None,
                },
                record: Record::Gap {
                    reason: GapReason::Paused,
                    range: None,
                },
            })
            .unwrap();
        batch
            .append_event(obs(
                "strata.security",
                1,
                "sec.checked",
                "app.demo",
                400_000,
                Attribution::Unknown,
            ))
            .unwrap();
        hybrid.commit(batch).unwrap();
        drop(hybrid);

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

fn obs(
    provider: &str,
    seq: u64,
    ev_type: &str,
    subj: &str,
    unix_ns: i64,
    attribution: Attribution,
) -> Event {
    Event {
        version: Version { major: 1, minor: 0 },
        source: Source {
            device: Id::new("local-host").unwrap(),
            provider: Id::new(provider).unwrap(),
            epoch: Id::new("ep-41").unwrap(),
        },
        sequence: Counter::new(seq).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(ev_type).unwrap(),
            subject: Some(ObjectRef {
                kind: Id::new("application").unwrap(),
                id: Id::new(subj).unwrap(),
            }),
            user: None,
            process: None,
            attribution,
            completeness: Completeness::Complete,
        },
    }
}

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-timeline"));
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
fn multi_track_timeline_gaps_confidence_playback_jump_and_exports() {
    let dir = TestDir::new();
    let (mut core, mut host, bus) = dir.setup(true);
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    // Load multi-track timeline window with zoom buckets
    let loaded = call(
        &mut host,
        "timeline.query",
        json!({ "op": "load", "start_ns": 50_000, "end_ns": 500_000, "bucket_ns": 150_000 }),
    )
    .unwrap();
    assert_eq!(loaded["total"], 4);
    assert_eq!(loaded["gaps"], 1);
    assert_eq!(loaded["observed"], 2); // app.installed + gap
    assert_eq!(loaded["inferred"], 1);
    assert_eq!(loaded["unknown"], 1);
    assert!(loaded["zoom_buckets"].as_u64().unwrap() >= 2);
    assert_eq!(loaded["tracks"].as_array().unwrap().len(), 3);

    // Source jump resolves exact provenance for inferred entry
    let jumped = call(&mut host, "timeline.query", json!({ "op": "jump", "index": 1 })).unwrap();
    assert_eq!(jumped["provider"], "strata.net");
    assert_eq!(jumped["confidence"], "inferred");
    assert_eq!(jumped["evidence"], "ev-net-inferred");

    // Analysis-only historical playback (zero system side effects)
    let p0 = call(&mut host, "timeline.playback", json!({ "op": "start" })).unwrap();
    assert_eq!(p0["analysis_only"], true);
    assert_eq!(p0["system_side_effects"], 0);
    assert_eq!(p0["cursor"], 0);
    assert_eq!(p0["track"], "strata.apps");

    let p1 = call(&mut host, "timeline.playback", json!({ "op": "step", "count": 2 })).unwrap();
    assert_eq!(p1["cursor"], 2);
    assert_eq!(p1["is_gap"], true);
    assert_eq!(p1["system_side_effects"], 0);

    let p2 = call(
        &mut host,
        "timeline.playback",
        json!({ "op": "seek", "cursor_ns": 350_000 }),
    )
    .unwrap();
    assert_eq!(p2["cursor"], 3);
    assert_eq!(p2["track"], "strata.security");

    // Range export outside scope is rejected
    assert_eq!(
        call(
            &mut host,
            "timeline.export",
            json!({
                "op": "range",
                "format": "json",
                "dest_path": dir.outside().join("leak.json")
            })
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );

    // Range export JSON + CSV inside authorized scope succeeds
    let json_path = dir.chosen().join("range.json");
    let csv_path = dir.chosen().join("range.csv");
    let ej = call(
        &mut host,
        "timeline.export",
        json!({ "op": "range", "format": "json", "dest_path": json_path }),
    )
    .unwrap();
    assert_eq!(ej["exported"], true);
    assert_eq!(ej["count"], 4);
    let parsed: Value = serde_json::from_slice(&fs::read(&json_path).unwrap()).unwrap();
    assert_eq!(parsed["entries"].as_array().unwrap().len(), 4);

    let ec = call(
        &mut host,
        "timeline.export",
        json!({ "op": "range", "format": "csv", "dest_path": csv_path }),
    )
    .unwrap();
    assert_eq!(ec["exported"], true);
    let csv_text = fs::read_to_string(&csv_path).unwrap();
    assert!(csv_text.contains("strata.apps,app.installed"));
    assert!(csv_text.contains("true,paused"));

    // Locked vault blocks timeline queries
    core.lock().unwrap();
    assert_eq!(
        call(
            &mut host,
            "timeline.query",
            json!({ "op": "load", "start_ns": 0, "end_ns": 500_000 })
        )
        .unwrap_err()
        .code(),
        "locked"
    );
    core.unlock("timeline-test-passphrase-041").unwrap();

    // EventBus projection verified
    let evs = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    let types: Vec<String> = evs
        .iter()
        .filter_map(|e| match &e.record {
            Record::Observation { event_type, .. } => Some(event_type.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert!(types.contains(&"timeline.queried".to_owned()), "{types:?}");
    assert!(types.contains(&"timeline.exported".to_owned()), "{types:?}");
}
