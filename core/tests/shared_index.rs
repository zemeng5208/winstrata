use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};
use winstrata_core::{Batch, CollectionScope, Core, ObjectRecord, Relation, SearchQuery};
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
            let path = std::env::temp_dir().join(format!("ws-idx-{}-{serial}", process::id()));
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

fn obj(id: &str, kind: &str, props: Value) -> ObjectRecord {
    let map: Map<String, Value> = props.as_object().cloned().unwrap_or_default();
    ObjectRecord {
        id: Id::new(id).unwrap(),
        kind: Id::new(kind).unwrap(),
        body: map,
    }
}

fn rel(from: &str, kind: &str, to: &str) -> Relation {
    Relation {
        from: Id::new(from).unwrap(),
        kind: Id::new(kind).unwrap(),
        to: Id::new(to).unwrap(),
    }
}

fn obs_event(provider: &str, seq: u64, ev_type: &str, subj_kind: &str, subj_id: &str, t: i64) -> Event {
    Event {
        version: Version { major: 1, minor: 0 },
        source: Source {
            device: Id::new("local-host").unwrap(),
            provider: Id::new(provider).unwrap(),
            epoch: Id::new("ep-40").unwrap(),
        },
        sequence: Counter::new(seq).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(t),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(ev_type).unwrap(),
            subject: Some(ObjectRef {
                kind: Id::new(subj_kind).unwrap(),
                id: Id::new(subj_id).unwrap(),
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("ev-{provider}-{seq}")).unwrap(),
            },
            completeness: Completeness::Complete,
        },
    }
}

#[test]
fn cross_source_search_profiles_relations_scope_and_vault_gate() {
    let dir = TestDir::new();
    let app_bin = dir.chosen().join("sample-tool.exe");
    let secret_outside = dir.outside().join("private-secret.exe");
    fs::write(&app_bin, b"MZ-sample").unwrap();
    fs::write(&secret_outside, b"MZ-secret").unwrap();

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
    core.enable_encryption("index-passphrase-040", 0).unwrap();

    // Commit multi-source objects, relations, and cross-source events
    let mut hybrid = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    batch
        .put_object(obj(
            "app.sample-tool",
            "application",
            json!({
                "name": "SampleTool",
                "path": app_bin.to_string_lossy(),
                "source": "strata.apps",
                "confidence": "observed",
                "evidence": "install-session-1"
            }),
        ))
        .unwrap();
    batch
        .put_object(obj(
            "proc.sample-tool.42",
            "process",
            json!({
                "name": "sample-tool.exe",
                "path": app_bin.to_string_lossy(),
                "source": "strata.process",
                "confidence": "observed",
                "evidence": "toolhelp-42"
            }),
        ))
        .unwrap();
    batch
        .put_object(obj(
            "net.flow.1",
            "network-flow",
            json!({
                "name": "198.51.100.10:443",
                "source": "strata.net",
                "confidence": "observed",
                "evidence": "tcp-table-1"
            }),
        ))
        .unwrap();
    batch
        .put_object(obj(
            "app.outside-secret",
            "application",
            json!({
                "name": "SampleToolSecret",
                "path": secret_outside.to_string_lossy(),
                "source": "strata.apps",
                "confidence": "observed",
                "evidence": "outside-1"
            }),
        ))
        .unwrap();
    batch
        .put_relation(rel("app.sample-tool", "runs", "proc.sample-tool.42"))
        .unwrap();
    batch
        .put_relation(rel("proc.sample-tool.42", "connects-to", "net.flow.1"))
        .unwrap();
    batch
        .put_relation(rel("app.sample-tool", "references", "app.outside-secret"))
        .unwrap();
    batch
        .append_event(obs_event(
            "strata.apps",
            1,
            "app.installed",
            "application",
            "app.sample-tool",
            1_000_000,
        ))
        .unwrap();
    batch
        .append_event(obs_event(
            "strata.trust",
            1,
            "trust.verified",
            "application",
            "app.sample-tool",
            2_000_000,
        ))
        .unwrap();
    hybrid.commit(batch).unwrap();
    drop(hybrid);

    // Search matches SampleTool across authorized scope, excluding out-of-scope secret
    let res = core
        .search_index(&SearchQuery {
            text: "SampleTool".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(res.unauthorized_excluded, 1, "outside object must be excluded");
    assert_eq!(res.hits.len(), 1);
    let hit = &res.hits[0];
    assert_eq!(hit.id, "app.sample-tool");
    assert_eq!(hit.provenance.source, "strata.apps");
    assert_eq!(hit.provenance.evidence, "install-session-1");
    assert!(hit.sources.contains(&"strata.apps".to_owned()));
    assert!(hit.sources.contains(&"strata.trust".to_owned()));
    assert_eq!(hit.event_count, 2);
    assert!(res.missing_sources.contains(&"strata.security".to_owned()));

    // Unified profile merges cross-source events, provenance, relations, and missing sources
    let profile = core.object_profile("app.sample-tool").unwrap().unwrap();
    assert_eq!(profile.id, "app.sample-tool");
    assert!(profile.sources.contains(&"strata.apps".to_owned()));
    assert!(profile.sources.contains(&"strata.trust".to_owned()));
    assert_eq!(profile.recent_events.len(), 2);
    // Out-of-scope relation peer must not be exposed
    assert_eq!(profile.relations.len(), 1);
    assert_eq!(profile.relations[0].to, "proc.sample-tool.42");
    assert!(profile.missing_sources.contains(&"strata.update".to_owned()));

    // Direct profile lookup of out-of-scope object is denied
    let denied = core.object_profile("app.outside-secret").unwrap_err();
    assert_eq!(denied.kind(), std::io::ErrorKind::PermissionDenied);

    // 2-hop relation graph traverses app -> process -> network-flow and excludes outside peer
    let graph = core.relation_graph("app.sample-tool", 2).unwrap();
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.edges.len(), 2);
    assert_eq!(graph.unauthorized_excluded, 1);
    assert!(!graph.nodes.iter().any(|n| n.id == "app.outside-secret"));

    // Locking vault blocks search, profile, and relation graph
    core.lock().unwrap();
    assert_eq!(
        core.search_index(&SearchQuery {
            text: "SampleTool".into(),
            ..Default::default()
        })
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        core.object_profile("app.sample-tool").unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    core.unlock("index-passphrase-040").unwrap();
    assert_eq!(
        core.search_index(&SearchQuery {
            text: "SampleTool".into(),
            ..Default::default()
        })
        .unwrap()
        .hits
        .len(),
        1
    );
}
