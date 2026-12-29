use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, ObjectRef, Record,
    SignedNanos, Source, Version,
};

use super::{
    Batch, CAPTURES, CaptureWrite, Confidence, DataClass, Hybrid, INDEXES, METRICS, ObjectRecord,
    Point, RecordRef, Relation, RiskTag, STRUCTURED, Snapshot, SnapshotEntry,
};
#[cfg(target_os = "linux")]
use crate::StorageState;
use crate::platform::Anchor;
use crate::{Core, Filter, Limits, RunState, Runtime, Settings};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "winstrata-hybrid-{}",
            crate::platform::fresh_id().unwrap()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn user(&self) -> Anchor {
        Anchor::open(&self.0)
            .unwrap()
            .child(std::ffi::OsStr::new("user"), true, true)
            .unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn object(name: &str, token: &str) -> ObjectRecord {
    let mut body = Map::new();
    body.insert("token".into(), Value::String(token.into()));
    ObjectRecord {
        id: id(name),
        kind: id("app"),
        body,
    }
}

fn source() -> Source {
    Source {
        device: id("device-1"),
        provider: id("provider.events"),
        epoch: id("epoch-1"),
    }
}

fn observation(sequence: u64, event_type: &str, subject: Option<&str>, unix_ns: i64) -> Event {
    Event {
        version: Version::CURRENT,
        source: source(),
        sequence: Counter::new(sequence).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: id(event_type),
            subject: subject.map(|value| ObjectRef {
                kind: id("software"),
                id: id(value),
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: id("collector"),
            },
            completeness: Completeness::Complete,
        },
    }
}

fn tag(reason: &str) -> RiskTag {
    RiskTag {
        source: id("strata-tag"),
        reason: id(reason),
        unix_ns: 50,
        confidence: Confidence::Stated,
    }
}

fn count_token(store: &Hybrid, token: &str) -> usize {
    let mut count = 0;
    for category in 0..6 {
        for entry in fs::read_dir(store.category_path(category)).unwrap() {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            count += token_hits(&bytes, token);
        }
    }
    count
}

fn segment_count(store: &Hybrid, category: u8) -> usize {
    fs::read_dir(store.category_path(category))
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_str()
                .unwrap()
                .ends_with(".wsg")
        })
        .count()
}

#[test]
fn independently_opened_writers_preserve_every_acknowledged_commit() {
    use std::sync::{Arc, Barrier};
    let temp = Temp::new();
    let ready = Arc::new(Barrier::new(4));
    std::thread::scope(|threads| {
        for writer in 0..4 {
            let dir = temp.user();
            let ready = ready.clone();
            threads.spawn(move || {
                let mut store = Hybrid::open(&dir).unwrap();
                ready.wait();
                for sequence in 0..5 {
                    let name = format!("writer-{writer}-{sequence}");
                    let mut batch = Batch::new();
                    batch.put_object(object(&name, &name)).unwrap();
                    store.commit(batch).unwrap();
                }
            });
        }
    });
    let store = Hybrid::open(&temp.user()).unwrap();
    assert_eq!(store.commits(), 20);
    for writer in 0..4 {
        for sequence in 0..5 {
            let name = format!("writer-{writer}-{sequence}");
            assert!(store.get_object(&id(&name)).unwrap().is_some());
        }
    }
}

#[test]
fn writes_query_segments_index_and_capacity() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 256).unwrap();
    assert_eq!(store.segment_bytes(), 256);
    assert!(store.reserve(1).is_ok());
    assert_eq!(
        store.reserve(u64::MAX).unwrap_err().kind(),
        std::io::ErrorKind::StorageFull
    );

    let mut batch = Batch::new();
    for index in 0..8 {
        let mut record = object(
            &format!("obj-{index}"),
            &format!("payload-token-{index:04}"),
        );
        record
            .body
            .insert("pad".into(), Value::String("x".repeat(220)));
        batch.put_object(record).unwrap();
    }
    batch
        .put_relation(Relation {
            from: id("obj-0"),
            kind: id("runs"),
            to: id("obj-1"),
        })
        .unwrap();
    batch
        .append_event(observation(1, "process.start", Some("obj-0"), 1_000))
        .unwrap();
    batch
        .append_event(observation(3, "process.sample", None, 1_500))
        .unwrap();
    batch
        .append_event(Event {
            version: Version::CURRENT,
            source: source(),
            sequence: Counter::new(2).unwrap(),
            time: EventTime {
                unix_ns: SignedNanos::new(1_200),
                precision_ns: None,
            },
            record: Record::Gap {
                reason: GapReason::Lost,
                range: None,
            },
        })
        .unwrap();
    let points: Vec<_> = (0..64)
        .map(|index| Point {
            unix_ns: 10_000 + index,
            value: 5,
        })
        .collect();
    batch
        .append_metrics(id("cpu.percent"), points.clone())
        .unwrap();
    batch
        .append_capture(CaptureWrite {
            id: id("pkt-1"),
            tag: Some(tag("risk.connection")),
            link_type: 1,
            timestamp_ns: 2_000,
            bytes: b"\x45\x00tagged-packet".to_vec(),
        })
        .unwrap();
    batch
        .put_snapshot(Snapshot {
            id: id("snap-full"),
            base: None,
            entries: vec![
                SnapshotEntry {
                    path: r"C:\App\bin".into(),
                    state: id("present"),
                },
                SnapshotEntry {
                    path: "/var/log/app".into(),
                    state: id("present"),
                },
            ],
        })
        .unwrap();
    batch
        .put_snapshot(Snapshot {
            id: id("snap-inc"),
            base: Some(id("snap-full")),
            entries: vec![SnapshotEntry {
                path: r"C:\App\bin".into(),
                state: id("changed"),
            }],
        })
        .unwrap();
    let commit = store.commit(batch).unwrap();
    assert_eq!(commit, 1);

    let mut same = Batch::new();
    same.put_relation(Relation {
        from: id("obj-0"),
        kind: id("runs"),
        to: id("obj-1"),
    })
    .unwrap();
    assert_eq!(store.commit(same).unwrap(), 1);
    assert!(store.append_duplicate_sequence().is_err());

    assert!(segment_count(&store, STRUCTURED) >= 2);
    for index in 0..8 {
        let record = store
            .get_object(&id(&format!("obj-{index}")))
            .unwrap()
            .unwrap();
        assert_eq!(
            record.body["token"],
            json!(format!("payload-token-{index:04}"))
        );
        assert_eq!(count_token(&store, &format!("payload-token-{index:04}")), 1);
    }
    assert_eq!(store.relations_from(&id("obj-0")).unwrap().len(), 1);
    assert_eq!(
        store.event(&source(), 1).unwrap().unwrap().sequence.get(),
        1
    );
    let ranged = store.events_in_time(&source(), 1_000, 1_200).unwrap();
    assert_eq!(ranged.len(), 2);
    let metrics = store.metrics(&id("cpu.percent"), 10_010, 10_012).unwrap();
    assert_eq!(
        metrics,
        vec![
            Point {
                unix_ns: 10_010,
                value: 5
            },
            Point {
                unix_ns: 10_011,
                value: 5
            },
            Point {
                unix_ns: 10_012,
                value: 5
            },
        ]
    );
    let metric_bytes = fs::read_dir(store.category_path(METRICS))
        .unwrap()
        .map(|entry| fs::metadata(entry.unwrap().path()).unwrap().len())
        .sum::<u64>();
    assert!(
        metric_bytes < 64 * 16,
        "compressed metrics occupied {metric_bytes}"
    );

    let capture = store.capture(&id("pkt-1")).unwrap().unwrap();
    assert_eq!(capture.bytes, b"\x45\x00tagged-packet");
    assert_eq!(capture.link_type, 1);
    assert_eq!(capture.tag.reason, id("risk.connection"));
    let capture_file = fs::read_dir(store.category_path(CAPTURES))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        &fs::read(&capture_file).unwrap()[..4],
        &[0x0a, 0x0d, 0x0d, 0x0a]
    );

    let view = store.materialize_snapshot(&id("snap-inc")).unwrap();
    assert_eq!(view.get(r"C:\App\bin"), Some(&id("changed")));
    assert_eq!(view.get("/var/log/app"), Some(&id("present")));
    assert!(!temp.0.join("not-created-by-snapshot").exists());
    assert_eq!(count_token(&store, "FILE-BYTES-SHOULD-NOT-EXIST"), 0);

    let hits = store.lookup(&id("obj-0")).unwrap();
    assert!(
        hits.iter()
            .any(|hit| matches!(hit, RecordRef::Object { .. }))
    );
    assert!(
        hits.iter()
            .any(|hit| matches!(hit, RecordRef::Relation { .. }))
    );
    assert!(
        hits.iter()
            .any(|hit| matches!(hit, RecordRef::Event { sequence: 1, .. }))
    );

    let report = store.capacity().unwrap();
    let mut expected = [0; 6];
    for category in 0..6 {
        expected[category as usize] = fs::read_dir(store.category_path(category))
            .unwrap()
            .map(|entry| fs::symlink_metadata(entry.unwrap().path()).unwrap().len())
            .sum();
    }
    assert_eq!(
        [
            report.structured,
            report.events,
            report.metrics,
            report.captures,
            report.snapshots,
            report.indexes
        ],
        expected
    );
    assert!(report.captures > 0);
    assert_eq!(report.total(), expected.iter().sum::<u64>());
    drop(store);

    let mut reopened = Hybrid::open(&user).unwrap();
    assert_eq!(
        reopened.get_object(&id("obj-3")).unwrap().unwrap().body["token"],
        json!("payload-token-0003")
    );
    assert_eq!(reopened.recovery().rolled_back_commits, 0);
    let mut revised = Batch::new();
    let mut record = object("obj-0", "payload-token-revised");
    record
        .body
        .insert("pad".into(), Value::String("y".repeat(20)));
    revised.put_object(record).unwrap();
    reopened.commit(revised).unwrap();
    assert_eq!(
        reopened.get_object(&id("obj-0")).unwrap().unwrap().body["token"],
        json!("payload-token-revised")
    );
    assert_eq!(count_token(&reopened, "payload-token-0000"), 1);
    assert_eq!(count_token(&reopened, "payload-token-revised"), 1);
}

trait DuplicateProbe {
    fn append_duplicate_sequence(&mut self) -> std::io::Result<u64>;
}

impl DuplicateProbe for Hybrid {
    fn append_duplicate_sequence(&mut self) -> std::io::Result<u64> {
        let mut batch = Batch::new();
        batch
            .append_event(observation(1, "process.start", None, 1_000))
            .unwrap();
        self.commit(batch)
    }
}

#[test]
fn corruption_is_rejected_and_reopen_rolls_back() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 65_536).unwrap();
    let mut first = Batch::new();
    first.put_object(object("kept", "kept-token-aaa")).unwrap();
    store.commit(first).unwrap();
    let mut second = Batch::new();
    second
        .put_object(object("damaged", "damaged-token-bbb"))
        .unwrap();
    store.commit(second).unwrap();
    assert!(store.get_object(&id("damaged")).unwrap().is_some());

    let path = flip_token(store.category_path(STRUCTURED), "damaged-token-bbb");
    let error = store.get_object(&id("damaged")).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(store.get_object(&id("kept")).unwrap().is_some());
    drop(store);

    let restored = Hybrid::open(&user).unwrap();
    assert!(restored.recovery().rolled_back_commits >= 1);
    assert!(restored.recovery().truncated_bytes > 0);
    assert!(restored.get_object(&id("kept")).unwrap().is_some());
    assert!(restored.get_object(&id("damaged")).unwrap().is_none());
    let bytes = fs::read(fs::canonicalize(&path).unwrap_or(path)).unwrap();
    assert_eq!(token_hits(&bytes, "damaged-token-bbb"), 0);
}

#[test]
fn torn_journal_and_segment_tail_roll_back_without_dropping_prior_commit() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 65_536).unwrap();
    let mut batch = Batch::new();
    batch.put_object(object("kept", "kept-token-ccc")).unwrap();
    store.commit(batch).unwrap();
    let journal = fs::canonicalize(store.category_path(INDEXES))
        .unwrap()
        .join("journal.wsj");
    let segment = fs::canonicalize(
        fs::read_dir(store.category_path(STRUCTURED))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path(),
    )
    .unwrap();
    let mut journal_file = fs::OpenOptions::new().append(true).open(&journal).unwrap();
    journal_file.write_all(b"TORN!").unwrap();
    journal_file.sync_all().unwrap();
    let mut segment_file = fs::OpenOptions::new().append(true).open(&segment).unwrap();
    segment_file.write_all(b"TORN-SEGMENT").unwrap();
    segment_file.sync_all().unwrap();
    drop(journal_file);
    drop(segment_file);
    drop(store);

    let restored = Hybrid::open(&user).unwrap();
    assert_eq!(restored.recovery().rolled_back_commits, 0);
    assert!(restored.recovery().truncated_bytes >= 5 + b"TORN-SEGMENT".len() as u64);
    assert!(restored.get_object(&id("kept")).unwrap().is_some());
    assert_eq!(token_hits(&fs::read(&journal).unwrap(), "TORN!"), 0);
    assert_eq!(token_hits(&fs::read(&segment).unwrap(), "TORN-SEGMENT"), 0);
}

#[test]
fn untagged_packets_retention_and_failed_batch_do_not_extend_durable_bytes() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 65_536).unwrap();
    let mut batch = Batch::new();
    let error = batch.append_capture(CaptureWrite {
        id: id("pkt-hidden"),
        tag: None,
        link_type: 1,
        timestamp_ns: 10,
        bytes: b"raw".to_vec(),
    });
    assert_eq!(error.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
    batch.set_retention(DataClass::Events, Some(14)).unwrap();
    batch
        .append_event(observation(1, "process.start", None, 10))
        .unwrap();
    store.commit(batch).unwrap();
    let before = store.capacity().unwrap();
    assert_eq!(store.retention(DataClass::Events), Some(14));
    assert_eq!(store.retention(DataClass::Captures), None);
    assert_eq!(before.captures, 0);
    assert_eq!(segment_count(&store, CAPTURES), 0);

    let mut rejected = Batch::new();
    rejected
        .append_event(observation(1, "process.start", None, 11))
        .unwrap();
    assert!(store.commit(rejected).is_err());
    assert_eq!(store.capacity().unwrap().events, before.events);
    drop(store);

    let restored = Hybrid::open(&user).unwrap();
    assert_eq!(restored.retention(DataClass::Events), Some(14));
    assert!(restored.event(&source(), 1).unwrap().is_some());
    assert_eq!(restored.capacity().unwrap().events, before.events);
}

#[test]
fn session_stores_events_from_the_bus_and_migrates_the_record_once() {
    let temp = Temp::new();
    let locator = temp.0.join("locator");
    let source_root = temp.0.join("source");
    let destination = temp.0.join("destination");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&source_root).unwrap();
    fs::create_dir(&destination).unwrap();
    let watched = temp.0.join("watched");
    fs::create_dir(&watched).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&source_root).unwrap();
    core.update_settings(&Settings {
        start_at_login: false,
        monitored_roots: vec![watched],
    })
    .unwrap();
    core.start_live().unwrap();
    let runtime = Runtime::start(Limits::standard()).unwrap();
    let subscription = runtime.bus().subscribe(1, Filter::default()).unwrap();
    let event = observation(1, "process.start", Some("obj-bus"), 42);
    runtime.bus().publish(event.clone()).unwrap();
    let delivered = subscription
        .recv_batch(1, std::time::Duration::from_secs(2))
        .unwrap();
    assert_eq!(delivered.len(), 1);
    let mut store = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    batch
        .put_object(object("obj-bus", "bus-object-token"))
        .unwrap();
    batch.append_event((*delivered[0]).clone()).unwrap();
    core.commit_hybrid(&mut store, batch).unwrap();
    assert_eq!(store.event(&source(), 1).unwrap().unwrap(), event);
    assert_eq!(core.run_state(), RunState::Live);
    drop(store);
    runtime.shutdown();
    core.stop();
    let user = core.current_user().to_owned();
    core.select_directory(&destination).unwrap();
    let migrated = core.open_hybrid().unwrap();
    assert_eq!(
        migrated.get_object(&id("obj-bus")).unwrap().unwrap().body["token"],
        json!("bus-object-token")
    );
    assert_eq!(count_token(&migrated, "bus-object-token"), 1);
    drop(migrated);
    assert!(directory_contains(
        &source_root.join(&user).join("data"),
        "bus-object-token"
    ));
    assert!(directory_contains(
        &destination.join(&user).join("data"),
        "bus-object-token"
    ));
}

#[test]
fn measured_event_batch_round_trips() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 1024 * 1024).unwrap();
    let mut batch = Batch::new();
    for sequence in 1..=2_000 {
        batch
            .append_event(observation(
                sequence,
                "process.sample",
                None,
                sequence as i64,
            ))
            .unwrap();
    }
    let started = Instant::now();
    store.commit(batch).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(
        store.event(&source(), 1).unwrap().unwrap().sequence.get(),
        1
    );
    assert_eq!(
        store
            .event(&source(), 2_000)
            .unwrap()
            .unwrap()
            .sequence
            .get(),
        2_000
    );
    assert!(store.event(&source(), 2_001).unwrap().is_none());
    eprintln!("hybrid_commit_ms={}", elapsed.as_millis());
    assert!(elapsed.as_secs() < 30, "commit took {elapsed:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn unwritable_journal_suspends_live_mode_and_keeps_the_prior_commit() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Temp::new();
    let locator = temp.0.join("locator");
    let root = temp.0.join("root");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&root).unwrap();
    let watched = temp.0.join("watched");
    fs::create_dir(&watched).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&root).unwrap();
    core.update_settings(&Settings {
        start_at_login: false,
        monitored_roots: vec![watched],
    })
    .unwrap();
    core.start_live().unwrap();
    let mut store = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    batch.put_object(object("kept", "suspend-token")).unwrap();
    core.commit_hybrid(&mut store, batch).unwrap();
    let journal = store.category_path(INDEXES).join("journal.wsj");
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o400)).unwrap();
    let mut next = Batch::new();
    next.put_object(object("blocked", "blocked-token")).unwrap();
    let error = core.commit_hybrid(&mut store, next).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(matches!(
        core.storage_state(),
        StorageState::NeedsDirectory { .. }
    ));
    assert_eq!(core.run_state(), RunState::Stopped);
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o600)).unwrap();
    core.select_directory(&root).unwrap();
    assert!(matches!(core.storage_state(), StorageState::Ready));
    let reopened = core.open_hybrid().unwrap();
    assert!(reopened.get_object(&id("kept")).unwrap().is_some());
    assert!(reopened.get_object(&id("blocked")).unwrap().is_none());
}

fn token_hits(bytes: &[u8], token: &str) -> usize {
    if bytes.starts_with(super::format::SEGMENT_MAGIC) && bytes.len() >= super::format::HEADER_LEN {
        let mut cursor = super::format::HEADER_LEN;
        let mut hits = 0usize;
        while cursor + super::format::HEADER_LEN <= bytes.len() {
            if &bytes[cursor..cursor + 4] != super::format::FRAME_MAGIC {
                break;
            }
            let len = u32::from_le_bytes(
                bytes[cursor + 4..cursor + 8].try_into().expect("4 bytes"),
            ) as usize;
            let payload_start = cursor + super::format::HEADER_LEN;
            let Some(payload_end) = payload_start.checked_add(len) else {
                break;
            };
            if payload_end > bytes.len() {
                break;
            }
            let raw = &bytes[payload_start..payload_end];
            if let Ok(decoded) =
                super::compress::decompress_record(raw.to_vec(), super::format::MAX_RECORD)
            {
                hits += decoded
                    .windows(token.len())
                    .filter(|window| *window == token.as_bytes())
                    .count();
            } else {
                hits += raw
                    .windows(token.len())
                    .filter(|window| *window == token.as_bytes())
                    .count();
            }
            cursor = payload_end;
        }
        return hits;
    }
    bytes
        .windows(token.len())
        .filter(|window| *window == token.as_bytes())
        .count()
}

fn directory_contains(dir: &std::path::Path, token: &str) -> bool {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() && directory_contains(&path, token) {
            return true;
        }
        if path.is_file() && token_hits(&fs::read(&path).unwrap(), token) > 0 {
            return true;
        }
    }
    false
}

#[test]
fn confirmed_segment_drop_updates_the_index_after_reopen() {
    let temp = Temp::new();
    let mut store = Hybrid::create(&temp.user(), 256).unwrap();
    let mut state: u64 = 0x517C_C1B7_2722_0A95;
    let mut token = String::with_capacity(320);
    for _ in 0..20 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        token.push_str(&format!("{state:016x}"));
    }
    let mut batch = Batch::new();
    batch.put_object(object("kept-app", &token)).unwrap();
    batch
        .put_relation(Relation {
            from: id("kept-app"),
            kind: id("uses"),
            to: id("gone-app"),
        })
        .unwrap();
    store.commit(batch).unwrap();
    let mut batch = Batch::new();
    batch.put_object(object("gone-app", "drop")).unwrap();
    store.commit(batch).unwrap();
    let gone = store
        .pieces()
        .unwrap()
        .into_iter()
        .find(|piece| piece.id == "gone-app")
        .unwrap();
    let kept = store
        .pieces()
        .unwrap()
        .into_iter()
        .find(|piece| piece.id == "kept-app")
        .unwrap();
    assert_ne!(
        (gone.category, gone.segment),
        (kept.category, kept.segment),
        "the two objects share a segment, so this fixture does not isolate deletion"
    );
    let mut other = Hybrid::open(&temp.user()).unwrap();
    let mut extra = Batch::new();
    extra
        .append_metrics(
            id("latency"),
            vec![Point {
                unix_ns: 1,
                value: 7,
            }],
        )
        .unwrap();
    other.commit(extra).unwrap();
    assert_eq!(
        store
            .drop_segments(&[(gone.category, gone.segment)])
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert!(store.get_object(&id("gone-app")).unwrap().is_some());
    let gone = store
        .pieces()
        .unwrap()
        .into_iter()
        .find(|p| p.id == "gone-app")
        .unwrap();
    store
        .drop_segments(&[(gone.category, gone.segment)])
        .unwrap();
    assert!(store.get_object(&id("gone-app")).unwrap().is_none());
    assert!(store.get_object(&id("kept-app")).unwrap().is_some());
    assert!(store.relations_from(&id("kept-app")).unwrap().is_empty());
    let reopened = Hybrid::open(&temp.user()).unwrap();
    assert!(reopened.get_object(&id("gone-app")).unwrap().is_none());
    assert_eq!(
        reopened.get_object(&id("kept-app")).unwrap().unwrap().body["token"],
        token
    );
    assert!(reopened.relations_from(&id("kept-app")).unwrap().is_empty());
    assert!(
        !reopened
            .pieces()
            .unwrap()
            .iter()
            .any(|piece| piece.id == "gone-app")
    );
}

#[test]
fn failed_segment_preconditions_preserve_the_existing_file() {
    let temp = Temp::new();
    let dir = temp.user();
    let path = super::segment_path(&dir, 1);
    let mut existing = crate::files::create_private(&path).unwrap();
    existing.write_all(b"already written").unwrap();
    existing.sync_all().unwrap();
    drop(existing);
    let mut buffer = super::Buf {
        category: STRUCTURED,
        segment: 1,
        start: 2,
        bytes: b"new".to_vec(),
        new_file: true,
    };
    assert_eq!(
        super::write_buf(&dir, &buffer).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&path).unwrap(), b"already written");
    buffer.new_file = false;
    assert_eq!(
        super::write_buf(&dir, &buffer).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(fs::read(path).unwrap(), b"already written");
}

fn flip_token(dir: &std::path::Path, token: &str) -> PathBuf {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let mut bytes = fs::read(&path).unwrap();
        if let Some(position) = bytes
            .windows(token.len())
            .position(|window| window == token.as_bytes())
        {
            bytes[position] ^= 0xff;
            let real = fs::canonicalize(&path).unwrap();
            let mut file = fs::OpenOptions::new().write(true).open(&real).unwrap();
            file.seek(SeekFrom::Start(0)).unwrap();
            file.write_all(&bytes).unwrap();
            file.sync_all().unwrap();
            return real;
        }
    }
    panic!("token was not stored");
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[test]
fn external_pcapng_tools_read_risk_tagged_capture_segment() {
    let tshark = find_on_path(&["tshark", "tshark.exe"]);
    let editcap = find_on_path(&["editcap", "editcap.exe"]);
    if tshark.is_none() && editcap.is_none() {
        assert!(
            std::env::var_os("WINSTRATA_REQUIRE_PCAP_TOOLS").is_none(),
            "WINSTRATA_REQUIRE_PCAP_TOOLS is set, but tshark and editcap were not found on PATH"
        );
        return;
    }

    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::create(&user, 1024 * 1024).unwrap();

    // 最小以太网 + IPv4 + UDP 帧，便于 tshark 正常解析且无格式警告。
    #[rustfmt::skip]
    let frame: Vec<u8> = vec![
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // dst MAC
        0x02, 0x00, 0x00, 0x00, 0x00, 0x01, // src MAC
        0x08, 0x00,                         // EtherType: IPv4
        0x45, 0x00, 0x00, 0x20,             // IPv4, IHL=5, total len=32
        0x00, 0x01, 0x00, 0x00,             // id=1, flags/frag=0
        0x40, 0x11, 0x7c, 0xc9,             // TTL=64, UDP=17, checksum
        0x7f, 0x00, 0x00, 0x01,             // src 127.0.0.1
        0x7f, 0x00, 0x00, 0x01,             // dst 127.0.0.1
        0x30, 0x39, 0x30, 0x3a,             // UDP src=12345, dst=12346
        0x00, 0x0c, 0x00, 0x00,             // len=12, checksum=0
        b'w', b's', b'0', b'6',             // payload
    ];
    let mut batch = Batch::new();
    batch
        .append_capture(CaptureWrite {
            id: id("pkt-ext-1"),
            tag: Some(tag("risk.connection")),
            link_type: 1,
            timestamp_ns: 1_700_000_000_000_000_000,
            bytes: frame,
        })
        .unwrap();
    store.commit(batch).unwrap();

    let capture_file = fs::read_dir(store.category_path(CAPTURES))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_file())
        .expect("capture segment file");

    let capture_drive_path = temp
        .0
        .join("user")
        .join("data")
        .join("captures")
        .join(capture_file.file_name().expect("capture file name"));
    let capture_arg = capture_drive_path.to_str().expect("UTF-8 capture path");

    if let Some(tshark_bin) = &tshark {
        let output = std::process::Command::new(tshark_bin)
            .args([
                "-r",
                capture_arg,
                "-T",
                "fields",
                "-e",
                "frame.number",
                "-e",
                "frame.comment",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "tshark failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        let first_line = stdout.lines().next().expect("tshark frame line");
        let mut columns = first_line.splitn(2, '\t');
        assert_eq!(columns.next(), Some("1"), "{stdout}");
        let comment: Value =
            serde_json::from_str(columns.next().unwrap_or("")).expect("JSON frame comment");
        assert_eq!(comment["reason"], "risk.connection", "{comment}");
    }

    if let Some(editcap_bin) = &editcap {
        let copy = temp.0.join("rewritten.pcapng");
        let output = std::process::Command::new(editcap_bin)
            .args([
                "-F",
                "pcapng",
                capture_arg,
                copy.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "editcap failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = fs::read(&copy).unwrap();
        assert_eq!(&bytes[..4], &[0x0a, 0x0d, 0x0d, 0x0a]);
        if let Some(tshark_bin) = &tshark {
            let recheck = std::process::Command::new(tshark_bin)
                .args([
                    "-r",
                    copy.to_str().unwrap(),
                    "-T",
                    "fields",
                    "-e",
                    "frame.number",
                ])
                .output()
                .unwrap();
            assert!(
                recheck.status.success(),
                "tshark reread failed: {}",
                String::from_utf8_lossy(&recheck.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&recheck.stdout).trim(), "1");
        }
    }
}

#[test]
fn pending_metric_pages_preserve_10043_measurements_and_same_time_order() {
    use super::MetricPosition;
    let tmp = Temp::new();
    let user = tmp.user();
    let mut store = Hybrid::create(&user, 1_048_576).unwrap();
    let name = "pulse.memory.total.bytes";
    let input: Vec<Point> = (0..10_043i64)
        .map(|i| Point {
            unix_ns: 1_735_000_000_000_000_000 + (i / 6) * 200_000_000,
            value: (i / 3) % 7 - 3,
        })
        .collect();
    let mut stored = Vec::new();
    let mut waiting = Vec::new();
    let mut expected = Vec::new();
    for (i, &p) in input.iter().enumerate() {
        let pending = i % 2 != 0;
        if pending { waiting.push(p) } else { stored.push(p) }
        expected.push((p.unix_ns, p.value, pending));
    }
    expected.sort_unstable();
    waiting.sort_unstable_by_key(|p| (p.unix_ns, p.value));
    let tail: Vec<_> = waiting.iter().copied().enumerate()
        .map(|(i, p)| MetricPosition::pending(p, i + 1)).collect();
    // 先写后半段，再写前半段，核对跨提交按键排序。
    for pts in stored.chunks(2000).rev() {
        let mut batch = Batch::new();
        batch.append_metrics(id(name), pts.to_vec()).unwrap();
        store.commit(batch).unwrap();
    }
    let saved = store.commits();
    let range = (i64::MIN, i64::MAX);
    let collect = |reverse: bool| {
        let mut rows = Vec::new();
        let mut edge = None;
        let mut pages = 0usize;
        loop {
            let at = edge.map(|bound| {
                tail.partition_point(|p| if reverse { *p < bound } else { *p <= bound })
            }).unwrap_or(if reverse { tail.len() } else { 0 });
            let slice = if reverse {
                tail[..at].iter().rev().take(51).copied().collect()
            } else {
                tail[at..].iter().take(51).copied().collect()
            };
            let (points, more) = store.metric_window(name, range, 50, edge, reverse, slice).unwrap();
            assert!(points.windows(2).all(|w| w[0] < w[1]));
            assert!(points.len() <= 50 && !points.is_empty());
            edge = if reverse { points.first() } else { points.last() }.copied();
            let items = points.iter().map(|p| (p.point().unix_ns, p.point().value, p.is_pending()));
            if reverse { rows.extend(items.rev()) } else { rows.extend(items) }
            pages += 1;
            assert!(rows.len() <= input.len());
            if !more { break; }
            assert_eq!(points.len(), 50);
        }
        assert_eq!(pages, 201);
        if reverse { rows.reverse(); }
        rows
    };
    assert_eq!(collect(false), expected);
    assert_eq!(collect(true), expected);
    assert_eq!(store.commits(), saved);
    let missing = "pulse.memory.used.bytes";
    let (only, more) = store.metric_window(missing, range, 2, None, false, tail[..3].to_vec()).unwrap();
    assert!(more);
    assert_eq!(only, tail[..2]);
    let mut finish = Batch::new();
    finish.append_metrics(id(name), waiting).unwrap();
    store.commit(finish).unwrap();
    let reopened = Hybrid::open(&user).unwrap();
    let all = reopened.metrics(&id(name), range.0, range.1).unwrap();
    assert_eq!(all.len(), 10_043);
    assert_eq!(all.iter().map(|p| (p.unix_ns, p.value)).collect::<Vec<_>>(),
        expected.into_iter().map(|(t,v,_)| (t,v)).collect::<Vec<_>>());
}

fn metric_batch(value: i64) -> Batch {
    let mut batch = Batch::new();
    batch
        .append_metrics(
            id("pulse.session"),
            vec![Point {
                unix_ns: value * 10,
                value,
            }],
        )
        .unwrap();
    batch
}

fn sealed_metric_core(temp: &Temp) -> Core {
    let locator = temp.0.join("locator");
    let root = temp.0.join("source");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&root).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&root).unwrap();
    let (user, _) = core.ready_dir().unwrap();
    drop(Hybrid::create(&user, 256).unwrap());
    core.enable_encryption("sealed-test-077", 0).unwrap();
    core
}

fn try_metric_refresh(store: &mut Hybrid) -> std::io::Result<bool> {
    let _lock = super::writer_lock(&store.user)?;
    crate::vault::check_generation(&store.user, store.seal.as_ref())?;
    let path = store.category_path(INDEXES).join(super::JOURNAL);
    let mut file = crate::files::open_existing(&path, true)?;
    let revision = super::JournalRevision::read(&file)?;
    store.refresh_metrics(&mut file, revision)
}

fn metric_values(store: &Hybrid) -> Vec<i64> {
    store
        .metrics(&id("pulse.session"), 0, i64::MAX)
        .unwrap()
        .into_iter()
        .map(|point| point.value)
        .collect()
}

#[test]
fn sealed_metric_refresh_keeps_full_indexes_across_rollovers_and_lock() {
    let temp = Temp::new();
    let mut core = sealed_metric_core(&temp);
    let mut store = core.open_hybrid().unwrap();
    let mut first = metric_batch(1);
    first.put_object(object("shared", "kept")).unwrap();
    store.commit(first).unwrap();
    let state = temp
        .0
        .join("source")
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    let key = store.user.directory_key().unwrap();
    let seal = store.seal.clone().unwrap();
    for value in 2..=9 {
        assert_eq!(
            writer.commit_sealed(metric_batch(value), key, &seal).unwrap(),
            value as u64
        );
    }
    assert!(try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commits(), 9);
    assert!(store.index.tail[METRICS as usize].segment > 1);
    assert_eq!(metric_values(&store), (1..=9).collect::<Vec<_>>());
    assert_eq!(
        store.get_object(&id("shared")).unwrap().unwrap().body["token"],
        "kept"
    );
    store.commit(metric_batch(10)).unwrap();
    core.lock().unwrap();
    writer.commit_sealed(metric_batch(10), key, &seal).unwrap();
    store.commit(metric_batch(11)).unwrap();
    assert!(seal.is_locked());
    assert!(store.metrics(&id("pulse.session"), 0, 110).is_err());
    core.unlock("sealed-test-077").unwrap();
    let reopened = core.open_hybrid().unwrap();
    assert_eq!(reopened.commits(), 12);
    assert_eq!(metric_values(&store), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 11]);
    assert_eq!(metric_values(&reopened), metric_values(&store));
    assert!(reopened.get_object(&id("shared")).unwrap().is_some());
}

#[test]
fn sealed_metric_refresh_falls_back_on_missing_receipts_and_non_metric_writes() {
    let temp = Temp::new();
    let mut core = sealed_metric_core(&temp);
    let mut store = core.open_hybrid().unwrap();
    let mut other = core.open_hybrid().unwrap();
    for value in 1..=17 {
        other.commit(metric_batch(value)).unwrap();
    }
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commit(metric_batch(18)).unwrap(), 18);
    let mut mixed = metric_batch(19);
    mixed.put_object(object("outside", "verified")).unwrap();
    other.commit(mixed).unwrap();
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commit(metric_batch(20)).unwrap(), 20);
    assert!(store.get_object(&id("outside")).unwrap().is_some());

    let other_locator = temp.0.join("other-locator");
    fs::create_dir(&other_locator).unwrap();
    let mut foreign = Core::open_at(&other_locator, Some(&temp.0.join("source"))).unwrap();
    foreign.unlock("sealed-test-077").unwrap();
    foreign.open_hybrid().unwrap().commit(metric_batch(21)).unwrap();
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commit(metric_batch(22)).unwrap(), 22);
    assert_eq!(metric_values(&store), (1..=22).collect::<Vec<_>>());

    other.commit(metric_batch(23)).unwrap();
    core.unlock("sealed-test-077").unwrap();
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commit(metric_batch(24)).unwrap(), 24);
    let last = store.index.tail[METRICS as usize].segment;
    store.drop_segments(&[(METRICS, last)]).unwrap();
    assert!(!try_metric_refresh(&mut other).unwrap());
    assert_eq!(other.commit(metric_batch(25)).unwrap(), 26);
    assert_eq!(metric_values(&other), metric_values(&core.open_hybrid().unwrap()));
    assert!(!metric_values(&other).contains(&24));
}

#[test]
fn damaged_metric_suffix_never_publishes_a_partial_index() {
    let temp = Temp::new();
    let mut core = sealed_metric_core(&temp);
    let mut store = core.open_hybrid().unwrap();
    store.commit(metric_batch(1)).unwrap();
    let mut other = core.open_hybrid().unwrap();
    other.commit(metric_batch(2)).unwrap();
    other.commit(metric_batch(3)).unwrap();
    let tail = &other.index.tail[METRICS as usize];
    let file = super::segment_path(&other.dirs[METRICS as usize], tail.segment);
    let mut bytes = fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&file, bytes).unwrap();
    assert!(try_metric_refresh(&mut store).is_err());
    assert_eq!(store.commits(), 1);
    assert_eq!(metric_values(&store), [1]);
    assert_eq!(store.commit(metric_batch(4)).unwrap(), 3);
    assert_eq!(store.recovery().rolled_back_commits, 1);
    assert_eq!(metric_values(&store), [1, 2, 4]);
    assert_eq!(metric_values(&core.open_hybrid().unwrap()), [1, 2, 4]);
}

#[test]
fn torn_metric_journal_and_uncommitted_tail_use_full_recovery() {
    let temp = Temp::new();
    let mut core = sealed_metric_core(&temp);
    let mut store = core.open_hybrid().unwrap();
    let mut other = core.open_hybrid().unwrap();
    other.commit(metric_batch(1)).unwrap();
    let journal = store.category_path(INDEXES).join(super::JOURNAL);
    let saved = fs::read(&journal).unwrap();
    let mut changed = saved.clone();
    *changed.last_mut().unwrap() ^= 1;
    fs::write(&journal, changed).unwrap();
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commits(), 0);
    fs::write(&journal, saved).unwrap();
    let mut file = fs::OpenOptions::new().append(true).open(journal).unwrap();
    file.write_all(b"TORN").unwrap();
    file.sync_all().unwrap();
    drop(file);
    assert!(!try_metric_refresh(&mut store).unwrap());
    assert_eq!(store.commit(metric_batch(2)).unwrap(), 2);
    assert_eq!(store.recovery().truncated_bytes, 4);

    other.commit(metric_batch(3)).unwrap();
    let tail = &other.index.tail[METRICS as usize];
    let segment = super::segment_path(&other.dirs[METRICS as usize], tail.segment);
    let mut file = fs::OpenOptions::new().append(true).open(segment).unwrap();
    file.write_all(b"INCOMPLETE").unwrap();
    file.sync_all().unwrap();
    drop(file);
    assert!(try_metric_refresh(&mut store).is_err());
    assert_eq!(metric_values(&store), [1, 2]);
    assert_eq!(store.commit(metric_batch(4)).unwrap(), 4);
    assert_eq!(store.recovery().truncated_bytes, 10);
    assert_eq!(metric_values(&core.open_hybrid().unwrap()), [1, 2, 3, 4]);
}

#[cfg(windows)]
#[test]
fn plugin_commit_allows_net_opt_out_before_history_save_returns() {
    let temp = Temp::new();
    let locator = temp.0.join("locator");
    let root = temp.0.join("source");
    let scope = temp.0.join("scope");
    for dir in [&locator, &root, &scope] {
        fs::create_dir(dir).unwrap();
    }
    let mut core = Core::open_at(&locator, None).unwrap();
    core.choose_location(&root, Some("en"), false).unwrap();
    let ids = [
        "strata.pulse",
        "strata.health",
        "strata.budget",
        "strata.filter",
        "strata.script",
        "strata.net",
    ]
    .map(String::from);
    core.opt_in(&ids).unwrap();
    core.set_collection_scope(crate::CollectionScope {
        roots: vec![scope],
        ..Default::default()
    })
    .unwrap();
    core.build_baseline().unwrap();
    let state = root
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();

    // 精确停在指标已发布、兼容文件尚未保存的时点。开关必须在写者释放句柄前成功。
    let (started, ready) = std::sync::mpsc::channel();
    let (release, finish) = std::sync::mpsc::channel();
    let writer = std::thread::spawn(move || {
        super::PluginMetricWriter::new(&state).commit_with_history(metric_batch(1), || {
            started.send(()).unwrap();
            finish.recv().unwrap();
            Ok(())
        })
    });
    ready.recv().unwrap();
    let remaining = &ids[..5];
    let changed = core.opt_in(remaining);
    release.send(()).unwrap();
    writer.join().unwrap().unwrap();
    assert_eq!(changed.unwrap().opted_in, remaining);
    drop(core);
    let mut reopened = Core::open_at(&locator, None).unwrap();
    assert_eq!(reopened.onboarding().unwrap().opted_in, remaining);
    assert_eq!(metric_values(&reopened.open_hybrid().unwrap()), [1]);
}

#[cfg(windows)]
#[test]
fn plugin_workspace_rejects_inherited_directory_permissions() {
    let temp = Temp::new();
    let _private = temp.user();
    let workspace = temp.0.join("user/inherited");
    let state = workspace.join("plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let error = crate::plugin_workspace(&state).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(!workspace.join("data").exists());
}

#[test]
fn buffered_metrics_survive_a_failed_preflight_and_keep_the_directory_binding() {
    let temp = Temp::new();
    let user = temp.user();
    let state = temp.0.join("user/plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    assert!(!writer.protected().unwrap());
    let mut slot = Some(metric_batch(1));
    assert_eq!(writer.commit_buffered(&mut slot, |_| Ok(())).unwrap(), 1);
    assert!(slot.is_none());

    let metrics = temp.0.join("user/data/metrics");
    let original = temp.0.join("user/data/old-metrics");
    fs::rename(&metrics, &original).unwrap();
    user.child(std::ffi::OsStr::new("data"), false, true)
        .unwrap()
        .child(std::ffi::OsStr::new("metrics"), true, true)
        .unwrap();
    slot = Some(metric_batch(2));
    for _ in 0..2 {
        let result = writer.commit_buffered(&mut slot, |_| panic!("wrong target"));
        assert_eq!(result.unwrap_err().to_string(), "metric workspace directory changed");
        assert!(slot.is_some());
        assert_eq!(fs::read_dir(&metrics).unwrap().count(), 0);
    }
    fs::remove_dir(&metrics).unwrap();
    fs::rename(&original, &metrics).unwrap();
    assert_eq!(writer.commit_buffered(&mut slot, |_| Ok(())).unwrap(), 2);
    assert!(slot.is_none());
    assert_eq!(metric_values(&Hybrid::open(&user).unwrap()), [1, 2]);
}

#[test]
fn buffered_metrics_never_replay_after_a_failed_compatibility_save() {
    let temp = Temp::new();
    let user = temp.user();
    let state = temp.0.join("user/plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    let mut slot = Some(metric_batch(1));
    let mut reached = false;
    let failure = writer.commit_buffered(&mut slot, |sequence| {
        assert_eq!(sequence, 1);
        reached = true;
        Err(std::io::Error::other("compatibility write failed"))
    });
    assert_eq!(failure.unwrap_err().to_string(), "compatibility write failed");
    assert!(reached && slot.is_none());
    assert!(writer.commit_buffered(&mut slot, |_| panic!("duplicate")).is_err());
    slot = Some(Batch::new());
    let mut repaired = false;
    let commit = writer.commit_buffered(&mut slot, |sequence| {
        assert_eq!(sequence, 1);
        repaired = true;
        Ok(())
    }).unwrap();
    assert!(repaired && slot.is_none());
    let store = Hybrid::open(&user).unwrap();
    assert_eq!(commit, 1);
    assert_eq!(store.commits(), 1);
    assert_eq!(metric_values(&store), [1]);
}

#[test]
fn buffered_journal_failure_marks_the_batch_uncertain_before_publishing() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::open(&user).unwrap();
    let guard = super::writer_lock(&user).unwrap();
    let journal = store.category_path(INDEXES).join(super::JOURNAL);
    let kept = journal.with_extension("kept");
    fs::rename(&journal, &kept).unwrap();
    fs::create_dir(&journal).unwrap();
    let pending = store.prepare(metric_batch(1)).unwrap();
    let mut started = false;
    let failure = store.commit_prepared(pending, || started = true);
    assert!(failure.is_err() && started);
    assert_eq!(store.commits(), 0);
    fs::remove_dir(&journal).unwrap();
    fs::rename(&kept, &journal).unwrap();
    drop(guard);
    drop(store);
    assert!(metric_values(&Hybrid::open(&user).unwrap()).is_empty());
}

#[test]
fn metric_session_tracks_foreign_commits_and_segment_rollover() {
    let temp = Temp::new();
    let user = temp.user();
    let state = temp.0.join("user/plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut other = Hybrid::create(&user, 256).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    for value in 1..=32 {
        if value == 9 {
            let mut foreign = metric_batch(value);
            foreign.put_object(object("shared", "kept")).unwrap();
            assert_eq!(other.commit(foreign).unwrap(), 9);
        } else if value == 17 {
            assert_eq!(
                Core::commit_plugin_metrics(&state, metric_batch(value)).unwrap(),
                17
            );
        } else {
            assert_eq!(writer.commit(metric_batch(value)).unwrap(), value as u64);
        }
    }
    drop(writer);
    drop(other);
    let store = Hybrid::open(&user).unwrap();
    assert_eq!(store.commits(), 32);
    assert!(store.index.tail[METRICS as usize].segment > 0);
    assert_eq!(
        store.get_object(&id("shared")).unwrap().unwrap().body["token"],
        "kept"
    );
    let points = store.metrics(&id("pulse.session"), 0, 320).unwrap();
    assert_eq!(points.len(), 32);
    for (n, point) in points.iter().enumerate() {
        let value = n as i64 + 1;
        assert_eq!((point.unix_ns, point.value), (value * 10, value));
    }
}

#[test]
fn metric_session_rechecks_vault_and_rejects_unrelated_operations() {
    let temp = Temp::new();
    let user = temp.user();
    let state = temp.0.join("user/plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    writer.commit(metric_batch(1)).unwrap();
    let vault = temp.0.join("user").join(crate::vault::VAULT_NAME);
    fs::write(&vault, b"unreadable vault must also block writes").unwrap();
    let error = writer.commit(metric_batch(2)).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    fs::remove_file(vault).unwrap();
    let mut wrong = metric_batch(3);
    wrong.put_object(object("no", "rejected")).unwrap();
    assert_eq!(
        writer.commit(wrong).unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert_eq!(writer.commit(metric_batch(4)).unwrap(), 2);
    fs::remove_dir(&state).unwrap();
    assert!(writer.commit(metric_batch(5)).is_err());
    drop(writer);
    let store = Hybrid::open(&user).unwrap();
    assert!(store.get_object(&id("no")).unwrap().is_none());
    let points = store.metrics(&id("pulse.session"), 0, 50).unwrap();
    assert_eq!(points.iter().map(|p| p.value).collect::<Vec<_>>(), [1, 4]);
}

#[test]
fn metric_session_rejects_a_replaced_metric_directory() {
    let temp = Temp::new();
    let user = temp.user();
    let state = temp.0.join("user/plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    let mut writer = super::PluginMetricWriter::new(&state);
    writer.commit(metric_batch(1)).unwrap();
    let metrics = temp.0.join("user/data/metrics");
    let original = temp.0.join("user/data/old-metrics");
    fs::rename(&metrics, &original).unwrap();
    user.child(std::ffi::OsStr::new("data"), false, true)
        .unwrap()
        .child(std::ffi::OsStr::new("metrics"), true, true)
        .unwrap();
    let error = writer.commit(metric_batch(2)).unwrap_err();
    assert_eq!(error.to_string(), "metric workspace directory changed");
    assert_eq!(fs::read_dir(&metrics).unwrap().count(), 0);
    fs::remove_dir(&metrics).unwrap();
    fs::rename(&original, &metrics).unwrap();
    assert_eq!(writer.commit(metric_batch(3)).unwrap(), 2);
    assert_eq!(Hybrid::open(&user).unwrap().commits(), 2);
}

#[test]
fn limited_history_matches_stable_time_sequence_and_source_order() {
    let temp = Temp::new();
    let user = temp.user();
    let mut store = Hybrid::open(&user).unwrap();
    let mut expected = Vec::new();
    let mut batch = Batch::new();
    // 逆序写入来源，多个来源可有相同时间和序号。
    for series in ["zeta", "beta", "alpha"] {
        for seq in 1..=37 {
            let time = 8 - (seq % 9) as i64;
            let mut event = observation(seq, "activity", None, time);
            event.source.provider = id(series);
            batch.append_event(event).unwrap();
            if (2..=7).contains(&time) {
                expected.push((time, seq, series.to_owned()));
            }
        }
    }
    expected.sort();
    store.commit(batch).unwrap();
    let reopened = Hybrid::open(&user).unwrap();
    for current in [&store, &reopened] {
        for limit in [0, 1, 2, 3, 8, 11, 64, 100, usize::MAX] {
            let rows = current.all_events_in_time(2, 7, limit).unwrap();
            let actual: Vec<_> = rows
                .iter()
                .map(|event| {
                    (
                        event.time.unix_ns.get(),
                        event.sequence.get(),
                        event.source.provider.as_str().to_owned(),
                    )
                })
                .collect();
            assert_eq!(actual, expected[..limit.min(expected.len())]);
        }
        assert!(current.all_events_in_time(7, 2, 0).is_err());
        assert!(current.all_events_in_time(10, 13, 8).unwrap().is_empty());
    }
}

#[test]
fn late_validation_failure_cannot_publish_part_of_a_candidate_index() {
    let current = super::Index::default();
    let first = super::encode_object(&object("first", "ok")).unwrap();
    let bytes = vec![first, vec![255]];
    let len = bytes[0].len() as u64;
    let record = super::CommitRec {
        seq: 1,
        waters: vec![(STRUCTURED, 0, len + 1)],
        refs: bytes
            .iter()
            .enumerate()
            .map(|(n, b)| super::RefRec {
                category: STRUCTURED,
                segment: 0,
                offset: if n == 0 { 0 } else { len },
                len: b.len() as u32,
                crc: super::crc32(b),
            })
            .collect(),
        drops: Vec::new(),
        dropped_objects: Vec::new(),
    };
    let err = current
        .accepted(&record, &bytes, &bytes)
        .err()
        .expect("invalid second payload");
    assert_eq!(err.to_string(), "structured record type is unknown");
    assert!(current.objects.is_empty());
    assert!(current.water.is_empty());
    assert_eq!(current.commit, 0);
}
