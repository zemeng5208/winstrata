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

fn obs_event(
    provider: &str,
    seq: u64,
    ev_type: &str,
    subj_kind: &str,
    subj_id: &str,
    t: i64,
) -> Event {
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
    assert_eq!(
        res.unauthorized_excluded, 1,
        "outside object must be excluded"
    );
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
    assert!(
        profile
            .missing_sources
            .contains(&"strata.update".to_owned())
    );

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

fn history_workspace(dir: &TestDir) -> Core {
    let mut core = Core::open_at(&dir.0.join("locator"), None).unwrap();
    core.choose_location(&dir.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.chosen()],
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    core
}

#[test]
fn pages_cross_the_legacy_limit_without_losing_ties_or_following_new_appends() {
    use winstrata_core::HistoryStep::{First, Last, Next, Previous};

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    const OBJECTS: usize = 4113;
    const SUBJECT: &str = "item.04112";
    let query = SearchQuery {
        kinds: vec!["sample".into()],
        limit: 97,
        ..Default::default()
    };
    let mut writer = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    let mut ids = Vec::new();
    for i in 0..OBJECTS {
        let key = format!("item.{i:05}");
        batch
            .put_object(obj(&key, "sample", json!({"name":format!("Object {i}")})))
            .unwrap();
        ids.push(key);
    }
    writer.commit(batch).unwrap();
    let mut expected = Vec::new();
    for provider in ["strata.trust", "strata.apps"] {
        let mut batch = Batch::new();
        for seq in 1..=2053 {
            let time = match seq {
                1 => i64::MAX,
                2 => i64::MIN,
                _ => 1_700_000_000_000_000_000 + (seq % 7) as i64,
            };
            let kind = if seq == 1 && provider == "strata.trust" {
                "proof.final"
            } else {
                "observed"
            };
            let event = obs_event(provider, seq, kind, "sample", SUBJECT, time);
            batch.append_event(event.clone()).unwrap();
            expected.push(event);
        }
        writer.commit(batch).unwrap();
    }
    expected.sort_by(|a, b| {
        (
            a.time.unix_ns.get(),
            a.sequence.get(),
            a.source.provider.as_str(),
        )
            .cmp(&(
                b.time.unix_ns.get(),
                b.sequence.get(),
                b.source.provider.as_str(),
            ))
    });
    let search = core
        .search_index(&SearchQuery {
            text: "PROOF.FINAL".into(),
            sources: vec!["strata.trust".into()],
            ..query.clone()
        })
        .unwrap();
    assert_eq!(search.hits.len(), 1);
    assert_eq!(search.hits[0].matched_fields, ["events"]);
    assert_eq!(search.hits[0].event_count, expected.len());
    assert_eq!(search.hits[0].id, SUBJECT);
    let mut page = core.open_history(query.clone()).unwrap();
    let token = page.snapshot.clone();
    let commit = page.commit.clone();
    assert!(page.previous.is_none());
    assert_eq!(commit, writer.commits().to_string());

    // 使用另一个已打开的写入者追加，包含更早的时间、同一对象的新版本和插入页中的新键。
    let mut more = Batch::new();
    more.put_object(obj("item.00100-a", "sample", json!({"name":"New arrival"})))
        .unwrap();
    more.put_object(obj(SUBJECT, "sample", json!({"name":"New version"})))
        .unwrap();
    more.append_event(obs_event(
        "strata.trust",
        3001,
        "late",
        "sample",
        SUBJECT,
        i64::MIN,
    ))
    .unwrap();
    writer.commit(more).unwrap();
    drop(writer);

    let mut seen = Vec::new();
    loop {
        assert_eq!(page.commit, commit);
        seen.extend(page.result.hits.iter().map(|r| r.id.to_owned()));
        let Some(edge) = page.next else { break };
        page = core.history_page(&token, Next(edge)).unwrap();
    }
    assert_eq!(seen, ids);
    assert_eq!(page.result.hits.last().unwrap().event_count, expected.len());
    assert_eq!(page.result.hits.last().unwrap().label, "Object 4112");
    let last = core.history_page(&token, Last).unwrap();
    assert!(last.next.is_none());
    assert_eq!(last.result.hits.first().unwrap().id, ids[OBJECTS - 97]);
    let prior = core
        .history_page(&token, Previous(last.previous.unwrap()))
        .unwrap();
    assert_eq!(prior.result.hits.last().unwrap().id, ids[OBJECTS - 98]);
    assert!(prior.next.is_some());

    let detail = core.history_detail(&token, SUBJECT).unwrap();
    assert_eq!(detail.profile.label, "Object 4112");
    assert_eq!(detail.profile.recent_events.len(), 64);
    assert_eq!(
        detail.profile.recent_events.last().unwrap().event_type,
        "proof.final"
    );
    assert_eq!(detail.history.events, expected[expected.len() - 97..]);
    let mut events = core.history_events(&token, SUBJECT, First).unwrap();
    let mut all = Vec::new();
    loop {
        all.extend(events.events);
        let Some(edge) = events.next else { break };
        events = core.history_events(&token, SUBJECT, Next(edge)).unwrap();
    }
    assert_eq!(all, expected);
    let prev = core
        .history_events(&token, SUBJECT, Previous(events.previous.unwrap()))
        .unwrap();
    assert_eq!(prev.events, expected[41 * 97..42 * 97]);
    let tail = core
        .history_events(&token, SUBJECT, Next(prev.next.unwrap()))
        .unwrap();
    assert_eq!(tail.events, expected[42 * 97..]);

    let fresh = core
        .open_history(SearchQuery {
            text: "new version".into(),
            ..query.clone()
        })
        .unwrap();
    assert_ne!(fresh.snapshot, token);
    assert_eq!(fresh.result.hits[0].event_count, expected.len() + 1);
    assert!(core.history_page(&token, First).is_err());
    assert!(!core.close_history(&token));
    assert!(core.close_history(&fresh.snapshot));
    assert!(core.history_page(&fresh.snapshot, First).is_err());
    drop(core);

    let mut reopened = Core::open_at(&dir.0.join("locator"), None).unwrap();
    let page = reopened
        .open_history(SearchQuery {
            min_unix_ns: Some(i64::MAX),
            max_unix_ns: Some(i64::MAX),
            text: "proof.final".into(),
            ..query
        })
        .unwrap();
    assert_eq!(page.result.hits[0].event_count, 2);
    let range = reopened
        .history_events(&page.snapshot, SUBJECT, First)
        .unwrap();
    assert_eq!(range.events, expected[expected.len() - 2..]);
    assert!(range.next.is_none() && range.previous.is_none());
}

#[test]
fn paging_respects_explicit_process_software_registry_and_interface_selections() {
    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    let image = dir.chosen().join("tool.exe");
    fs::write(&image, b"test").unwrap();
    let mut writer = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    for i in ["chosen", "other"] {
        for (kind, body) in [
            ("process", json!({"name":i,"image":image})),
            ("software", json!({"name":i})),
            ("network-flow", json!({"interface":i})),
            (
                "registry-key",
                json!({"subkey":format!(r"Software\{i}\test")}),
            ),
        ] {
            batch
                .put_object(obj(&format!("{i}-{kind}"), kind, body))
                .unwrap();
        }
    }
    writer.commit(batch).unwrap();
    drop(writer);
    let choose = |name: &str| CollectionScope {
        roots: vec![dir.chosen()],
        processes: vec![name.into()],
        software: vec![name.into()],
        interfaces: vec![name.into()],
        registry: vec![format!(r"Software\{name}")],
        ..Default::default()
    };
    core.set_collection_scope(choose("chosen")).unwrap();
    let page = core.open_history(SearchQuery::default()).unwrap();
    assert_eq!(page.result.hits.len(), 4);
    assert!(
        page.result
            .hits
            .iter()
            .all(|hit| hit.id.starts_with("chosen-"))
    );
    assert!(core.object_profile("other-process").is_err());
    core.set_collection_scope(choose("other")).unwrap();
    assert!(
        core.history_detail(&page.snapshot, "chosen-software")
            .is_err()
    );
    let fresh = core.open_history(SearchQuery::default()).unwrap();
    assert_eq!(fresh.result.hits.len(), 4);
    assert!(
        fresh
            .result
            .hits
            .iter()
            .all(|hit| hit.id.starts_with("other-"))
    );
}

#[test]
fn history_keeps_object_kinds_and_source_devices_distinct_across_time_filters() {
    use winstrata_core::HistoryStep::First;

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    let mut writer = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    batch
        .put_object(obj("shared", "file", json!({"name":"local"})))
        .unwrap();
    batch
        .put_object(obj("base", "baseline", json!({"label":"reconstructed"})))
        .unwrap();
    batch
        .append_event(obs_event("files", 1, "visible", "file", "shared", 1))
        .unwrap();
    batch
        .append_event(obs_event("other", 1, "other-kind", "process", "shared", 2))
        .unwrap();
    writer.commit(batch).unwrap();
    let page = core.open_history(SearchQuery::default()).unwrap();
    let local = core.history_detail(&page.snapshot, "shared").unwrap();
    assert_eq!(local.profile.provenance[0].confidence, "unknown");
    assert_eq!(local.history.events.len(), 1);
    assert_eq!(local.profile.recent_events[0].event_type, "visible");
    assert!(!local.profile.ambiguous_device);
    assert_eq!(page.result.hits[0].provenance.confidence, "reconstructed");
    assert_eq!(page.result.hits[1].event_count, 1);
    assert!(
        core.search_index(&SearchQuery {
            text: "other-kind".into(),
            ..Default::default()
        })
        .unwrap()
        .hits
        .is_empty()
    );
    let mut remote = obs_event("files", 2, "remote", "file", "shared", 3);
    remote.source.device = Id::new("another-host").unwrap();
    let mut batch = Batch::new();
    batch.append_event(remote).unwrap();
    writer.commit(batch).unwrap();
    assert_eq!(
        core.history_events(&page.snapshot, "shared", First)
            .unwrap()
            .events
            .len(),
        1
    );
    let fresh = core
        .open_history(SearchQuery {
            text: "local".into(),
            max_unix_ns: Some(1),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(fresh.result.hits.len(), 1);
    let hit = &fresh.result.hits[0];
    assert!(hit.ambiguous_device);
    assert_eq!(hit.event_count, 0);
    assert_eq!(hit.sources, ["core.hybrid"]);
    let detail = core.history_detail(&fresh.snapshot, "shared").unwrap();
    assert!(detail.profile.ambiguous_device);
    assert!(detail.profile.recent_events.is_empty());
    assert!(detail.history.events.is_empty());
    assert!(
        core.history_events(&fresh.snapshot, "shared", First)
            .unwrap()
            .events
            .is_empty()
    );
}

#[test]
fn retained_pages_detect_updates_cleanup_torn_commits_and_directory_replacement() {
    use std::io::Write;
    use winstrata_core::HistoryStep::First;

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    let marker = core.switch_to_history().unwrap();
    let id = format!("mode-{}", marker.sequence);
    let query = SearchQuery::default();
    let page = core.open_history(query.clone()).unwrap();
    let mut writer = core.open_hybrid().unwrap();
    let mut update = Batch::new();
    update
        .put_object(obj(
            &id,
            "mode",
            json!({"activity":"changed","reason":"retained"}),
        ))
        .unwrap();
    writer.commit(update).unwrap();
    assert_eq!(core.markers().unwrap()[0].activity, "changed");
    let frozen = core.history_detail(&page.snapshot, &id).unwrap();
    assert_eq!(frozen.profile.attributes["activity"], "history");

    let piece = writer
        .pieces()
        .unwrap()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    writer
        .drop_segments(&[(piece.category, piece.segment)])
        .unwrap();
    drop(writer);
    assert!(core.history_page(&page.snapshot, First).is_err());
    assert!(core.markers().unwrap().is_empty());
    let page = core.open_history(query.clone()).unwrap();
    assert!(page.result.hits.is_empty());

    let data = dir
        .0
        .join("workspace")
        .join(core.current_user())
        .join("data");
    let journal = data.join("indexes/journal.wsj");
    let prior = fs::metadata(&journal).unwrap().len();
    fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .unwrap()
        .write_all(b"TORN")
        .unwrap();
    assert!(core.history_page(&page.snapshot, First).is_err());
    let recovered = core.open_history(query.clone()).unwrap();
    assert_eq!(recovered.commit, page.commit);
    assert_eq!(fs::metadata(&journal).unwrap().len(), prior);

    // 两页之间没有保留目录句柄。替换同名目录后，旧快照必须失效。
    let original = data.join("events");
    let backup = data.join("events.saved");
    fs::rename(&original, &backup).unwrap();
    fs::create_dir(&original).unwrap();
    assert!(core.history_page(&recovered.snapshot, First).is_err());
    fs::remove_dir(&original).unwrap();
    fs::rename(&backup, &original).unwrap();
    assert!(core.history_page(&recovered.snapshot, First).is_err());
    assert_eq!(core.open_history(query).unwrap().commit, page.commit);
}

#[test]
fn gaps_exclude_subjectless_observations_and_use_the_same_snapshot() {
    use winstrata_core::HistoryStep::{First, Last, Next};
    use winstrata_protocols::GapReason;

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    let mut writer = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    for source in ["sensor-a", "sensor-b"] {
        for seq in 1..=5 {
            let mut event = obs_event(source, seq, "test", "sample", "id", seq as i64);
            if seq == 3 {
                if let Record::Observation { subject, .. } = &mut event.record {
                    *subject = None;
                }
            } else {
                event.record = Record::Gap {
                    reason: GapReason::Lost,
                    range: None,
                };
            }
            batch.append_event(event).unwrap();
        }
    }
    writer.commit(batch).unwrap();
    let page = core
        .open_history(SearchQuery {
            min_unix_ns: Some(2),
            max_unix_ns: Some(4),
            sources: vec!["sensor-b".into()],
            limit: 1,
            ..Default::default()
        })
        .unwrap();
    let token = &page.snapshot;
    let gaps = core.history_gaps(token, First).unwrap();
    assert_eq!(gaps.events.len(), 1);
    assert_eq!(gaps.events[0].source.provider.as_str(), "sensor-b");
    assert_eq!(gaps.events[0].sequence.get(), 2);
    let rest = core.history_gaps(token, Next(gaps.next.unwrap())).unwrap();
    assert_eq!(rest.events.len(), 1);
    assert_eq!(rest.events[0].sequence.get(), 4);
    assert_eq!(rest.events, core.history_gaps(token, Last).unwrap().events);
    assert!(rest.next.is_none());
}

#[test]
fn locked_revoked_and_malformed_scopes_cannot_reuse_a_history_page() {
    use std::io::ErrorKind;
    use winstrata_core::HistoryStep::{First, Next};

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    core.enable_encryption("page-passphrase-076", 0).unwrap();
    let path = dir.chosen().join("proof.txt");
    let other = dir.chosen().join("other.bin");
    fs::write(&path, b"chosen").unwrap();
    fs::write(&other, b"other").unwrap();
    let mut writer = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    for (id, file) in [("item.allowed", &path), ("item.filtered", &other)] {
        batch
            .put_object(obj(id, "sample", json!({"path":file})))
            .unwrap();
    }
    batch
        .put_relation(rel("item.allowed", "uses", "item.filtered"))
        .unwrap();
    batch
        .append_event(obs_event(
            "strata.trust",
            1,
            "private",
            "sample",
            "item.filtered",
            8,
        ))
        .unwrap();
    writer.commit(batch).unwrap();
    drop(writer);
    let query = SearchQuery {
        kinds: vec!["sample".into()],
        limit: 1,
        ..Default::default()
    };
    let open = core.open_history(query.clone()).unwrap();
    let next = Next(open.next.unwrap());
    core.lock().unwrap();
    assert_eq!(
        core.history_page(&open.snapshot, next.clone())
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    core.unlock("page-passphrase-076").unwrap();
    assert!(core.history_page(&open.snapshot, next.clone()).is_err());
    let open = core.open_history(query.clone()).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.chosen()],
        file_types: vec!["txt".into()],
        ..Default::default()
    })
    .unwrap();
    assert!(core.history_page(&open.snapshot, next).is_err());
    let filtered = core.open_history(query.clone()).unwrap();
    assert_eq!(filtered.result.hits.len(), 1);
    assert_eq!(filtered.result.hits[0].id, "item.allowed");
    assert_eq!(filtered.result.hits[0].relation_count, 0);
    assert!(filtered.next.is_none());
    assert!(
        filtered
            .result
            .missing_sources
            .iter()
            .any(|s| s == "strata.trust")
    );
    assert_eq!(
        core.history_events(&filtered.snapshot, "item.filtered", First)
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    core.set_collection_scope(CollectionScope::default())
        .unwrap();
    assert!(core.search_index(&query).unwrap().hits.is_empty());
    assert!(core.object_profile("item.allowed").is_err());
    let token = core.open_history(query.clone()).unwrap().snapshot;
    let metadata = dir
        .0
        .join("workspace")
        .join(core.current_user())
        .join("onboarding.json");
    let saved = fs::read(&metadata).unwrap();
    fs::write(&metadata, b"{").unwrap();
    assert!(core.history_page(&token, First).is_err());
    assert!(core.search_index(&query).is_err());
    assert!(core.relation_graph("item.allowed", 2).is_err());
    fs::write(&metadata, saved).unwrap();
    assert!(core.history_page(&token, First).is_err());
    assert!(
        core.open_history(SearchQuery {
            min_unix_ns: Some(2),
            max_unix_ns: Some(1),
            ..query
        })
        .is_err()
    );
}

#[test]
fn pulse_metric_pages_preserve_repeated_points_and_expire_with_the_vault() {
    use winstrata_core::{
        HistoryStep::{First, Last, Next, Previous},
        Point,
    };

    let dir = TestDir::new();
    let mut core = history_workspace(&dir);
    core.enable_encryption("page-passphrase-077", 0).unwrap();
    let mut store = core.open_hybrid().unwrap();
    let series = Id::new("pulse.memory.used.bytes").unwrap();
    let mut batch = Batch::new();
    // 每批按时间有序，批次之间交错。同刻同值也必须逐个返回。
    for part in (0..65).rev() {
        let points = (0..65)
            .map(|i| Point {
                unix_ns: 9_007_199_254_740_993 + part / 3 + i,
                value: i % 4 - 1,
            })
            .collect();
        batch.append_metrics(series.clone(), points).unwrap();
    }
    for (unix_ns, value) in [(i64::MIN, i64::MIN), (i64::MAX, i64::MAX)] {
        batch
            .append_metrics(series.clone(), vec![Point { unix_ns, value }])
            .unwrap();
    }
    store.commit(batch).unwrap();
    let all = store.metrics(&series, i64::MIN, i64::MAX).unwrap();
    assert_eq!(all.len(), 4227);
    let latest = core
        .open_pulse_history("memory.used.bytes", None, None, 89)
        .unwrap();
    let token = latest.snapshot.clone();
    assert_eq!(latest.points, all[all.len() - 89..]);
    assert!(latest.next.is_none());
    let mut late = Batch::new();
    late.append_metrics(
        series.clone(),
        vec![Point {
            unix_ns: 0,
            value: 5,
        }],
    )
    .unwrap();
    store.commit(late).unwrap();

    let mut direction = First;
    let mut seen = Vec::new();
    loop {
        let page = core.pulse_history_page(&token, direction).unwrap();
        assert_eq!(page.commit, latest.commit);
        assert!(page.points.len() <= 89);
        seen.extend(page.points);
        let Some(next) = page.next else { break };
        direction = Next(next);
    }
    assert_eq!(seen, all);
    let mut direction = Last;
    let mut seen = Vec::new();
    loop {
        let page = core.pulse_history_page(&token, direction).unwrap();
        seen.extend(page.points.into_iter().rev());
        let Some(prev) = page.previous else { break };
        direction = Previous(prev);
    }
    seen.reverse();
    assert_eq!(seen, all);
    let same = core
        .open_pulse_history("memory.used.bytes", Some(0), Some(0), 1)
        .unwrap();
    assert_eq!(
        same.points,
        vec![Point {
            unix_ns: 0,
            value: 5
        }]
    );
    assert!(core.pulse_history_page(&token, First).is_err());
    assert!(core.history_page(&same.snapshot, First).is_err());
    assert!(
        core.open_pulse_history("other.plugin", None, None, 1)
            .is_err()
    );
    assert!(
        core.open_pulse_history("memory.used.bytes", Some(2), Some(1), 1)
            .is_err()
    );
    assert!(
        core.open_pulse_history("memory.used.bytes", None, None, 0)
            .is_err()
    );
    let empty = core
        .open_pulse_history("cpu.usage.ppm", None, None, 1)
        .unwrap();
    assert!(empty.points.is_empty());
    assert!(empty.next.is_none() && empty.previous.is_none());
    let latest = core
        .open_pulse_history("memory.used.bytes", None, None, 18)
        .unwrap();
    core.lock().unwrap();
    assert!(core.pulse_history_page(&latest.snapshot, First).is_err());
    core.unlock("page-passphrase-077").unwrap();
    assert!(core.pulse_history_page(&latest.snapshot, First).is_err());
    assert_eq!(
        core.open_pulse_history("memory.used.bytes", None, None, 18)
            .unwrap()
            .points,
        latest.points
    );
}
