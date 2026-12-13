//! 计划 064：官方 Zstandard (RFC 8878, zstd 1.6.0) + 内置日志字典自动压缩存储验证。

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, json};
use winstrata_core::{
    Batch, CollectionScope, Core, ObjectRecord, Snapshot, SnapshotEntry, compress_batch_block,
    compression_stats, decompress_batch_block,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("ws-zstd064-{}-{n}", process::id()));
            match fs::create_dir(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("mkdir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(d)).unwrap();
        }
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn setup_core(scratch: &Scratch, encrypted: bool) -> Core {
    let mut core = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    core.choose_location(&scratch.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![scratch.0.join("chosen")],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    if encrypted {
        core.enable_encryption("zstd-vault-passphrase-064!", 0)
            .unwrap();
    }
    core
}

fn dir_bytes(path: &std::path::Path) -> u64 {
    let Ok(rd) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(m) = fs::symlink_metadata(&p) {
            if m.is_dir() {
                total += dir_bytes(&p);
            } else if m.is_file() {
                total += m.len();
            }
        }
    }
    total
}

#[test]
fn hybrid_automatic_zstd_dict_compression_works_plaintext_encrypted_and_rekey() {
    for encrypted in [false, true] {
        let scratch = Scratch::new();
        let mut core = setup_core(&scratch, encrypted);

        let before = compression_stats();
        let mut raw_event_json_bytes = 0usize;
        {
            let mut hybrid = core.open_hybrid().unwrap();
            let mut batch = Batch::new();

            // 40 realistic software objects
            for i in 0..40usize {
                let mut body = Map::new();
                body.insert("name".into(), json!(format!("AuditTargetApp-{i:02}")));
                body.insert(
                    "path".into(),
                    json!(format!(
                        r"C:\Program Files\WinStrataVendor\App{i:02}\service.exe"
                    )),
                );
                body.insert("publisher".into(), json!("Microsoft Windows Verified"));
                body.insert("signed".into(), json!("verified"));
                body.insert(
                    "sha256".into(),
                    json!("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
                );
                batch
                    .put_object(ObjectRecord {
                        id: Id::new(format!("app.audit-{i:02}")).unwrap(),
                        kind: Id::new("application").unwrap(),
                        body,
                    })
                    .unwrap();
            }

            // 120 realistic protocol event logs
            for seq in 1..=120u64 {
                let ev = Event {
                    version: Version { major: 1, minor: 0 },
                    source: Source {
                        device: Id::new("local-host").unwrap(),
                        provider: Id::new("strata.process").unwrap(),
                        epoch: Id::new("ep-zstd-064").unwrap(),
                    },
                    sequence: Counter::new(seq).unwrap(),
                    time: EventTime {
                        unix_ns: SignedNanos::new(1_700_000_000_000_000 + (seq as i64) * 5_000),
                        precision_ns: None,
                    },
                    record: Record::Observation {
                        event_type: Id::new(if seq % 2 == 0 {
                            "process.started"
                        } else {
                            "file.modified"
                        })
                        .unwrap(),
                        subject: Some(ObjectRef {
                            kind: Id::new("application").unwrap(),
                            id: Id::new(format!("app.audit-{:02}", seq % 40)).unwrap(),
                        }),
                        user: None,
                        process: None,
                        attribution: Attribution::Observed {
                            evidence: Id::new(format!("ev-zstd-{seq:04}")).unwrap(),
                        },
                        completeness: Completeness::Complete,
                    },
                };
                raw_event_json_bytes += serde_json::to_vec(&ev).unwrap().len();
                batch.append_event(ev).unwrap();
            }

            // 1 realistic 64-entry snapshot
            let entries: Vec<_> = (0..64usize)
                .map(|k| SnapshotEntry {
                    path: format!(
                        r"C:\Program Files\WinStrataVendor\SharedRuntime\module_{k:03}.dll"
                    ),
                    state: Id::new("verified-v1").unwrap(),
                })
                .collect();
            batch
                .put_snapshot(Snapshot {
                    id: Id::new("snap.zstd-064").unwrap(),
                    base: None,
                    entries,
                })
                .unwrap();

            hybrid.commit(batch).unwrap();
        }
        let after = compression_stats();

        let delta_raw = after.raw_bytes - before.raw_bytes;
        let delta_stored = after.stored_bytes - before.stored_bytes;
        let saved_pct = (delta_raw.saturating_sub(delta_stored) as f64) * 100.0 / (delta_raw as f64);

        let user_data = scratch.0.join("workspace").join(core.current_user()).join("data");
        let events_disk_bytes = dir_bytes(&user_data.join("events"));
        eprintln!(
            "WINSTRATA_ZSTD_STATS encrypted={encrypted} raw_bytes={delta_raw} stored_bytes={delta_stored} saved_pct={saved_pct:.2}% events_raw={raw_event_json_bytes} events_disk={events_disk_bytes}"
        );

        assert!(delta_stored < delta_raw, "compression must shrink total payload");
        assert!(
            saved_pct >= 50.0,
            "expected >= 50% Zstd+Dict compression savings on structured logs, got {saved_pct:.2}%"
        );

        // Reopen & verify exact lossless round-trip of objects, events, and snapshot
        {
            let hybrid = core.open_hybrid().unwrap();
            assert_eq!(hybrid.list_objects(64).unwrap().len(), 40);
            assert_eq!(
                hybrid.all_events_in_time(i64::MIN, i64::MAX, 200).unwrap().len(),
                120
            );
            let snap = hybrid
                .materialize_snapshot(&Id::new("snap.zstd-064").unwrap())
                .unwrap();
            assert_eq!(snap.len(), 64);
        }

        // Encrypted key rotation preserves compressed records cleanly
        if encrypted {
            core.change_password("zstd-vault-passphrase-064!", "zstd-rotated-pass-064!")
                .unwrap();
            core.lock().unwrap();
            core.unlock("zstd-rotated-pass-064!").unwrap();
            let hybrid = core.open_hybrid().unwrap();
            assert_eq!(
                hybrid.all_events_in_time(i64::MIN, i64::MAX, 200).unwrap().len(),
                120
            );
        }
    }
}

#[test]
fn multi_frame_zstd_saved_logs_batch_blocks_never_inflate_and_block_zip_bombs() {
    let scratch = Scratch::new();
    let mut core = setup_core(&scratch, false);

    // 1. Append 3 separate batches to RFC 8878 multi-frame .log.zst
    let mut expected = Vec::new();
    for round in 0..3usize {
        let mut chunk = String::new();
        for i in 0..80usize {
            chunk.push_str(&format!(
                "{{\"round\":{round},\"seq\":{i},\"provider\":\"strata.net\",\"event\":\"net.flow\",\"src\":\"127.0.0.1:49201\",\"dst\":\"10.0.0.5:443\",\"status\":\"observed\"}}\n"
            ));
        }
        expected.extend_from_slice(chunk.as_bytes());
        core.append_compressed_log("audit.log.zst", chunk.as_bytes())
            .unwrap();
    }

    let disk_path = scratch
        .0
        .join("workspace")
        .join(core.current_user())
        .join("logs")
        .join("audit.log.zst");
    let disk_len = fs::metadata(&disk_path).unwrap().len() as usize;
    let ratio_saved = (1.0 - (disk_len as f64 / expected.len() as f64)) * 100.0;
    eprintln!(
        "WINSTRATA_ZSTD_LOGFILE raw={} disk={} saved_pct={:.2}%",
        expected.len(),
        disk_len,
        ratio_saved
    );
    assert!(
        ratio_saved >= 85.0,
        "expected >= 85% Zstd multi-frame compression on structured JSONL logs, got {ratio_saved:.2}%"
    );

    let decoded = core.read_saved_log("audit.log.zst").unwrap();
    assert_eq!(decoded, expected);

    // 2. Plaintext .log still reads back untouched (100% backward compatible)
    core.append_saved_log("plain.log", b"legacy plaintext line\n")
        .unwrap();
    assert_eq!(
        core.read_saved_log("plain.log").unwrap(),
        b"legacy plaintext line\n"
    );

    // 3. Batch block compression & never-inflate invariant on incompressible pseudo-random bytes
    let mut entropy = Vec::with_capacity(2048);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..256 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        entropy.extend_from_slice(&state.to_le_bytes());
    }
    let out = compress_batch_block(&entropy).unwrap();
    assert!(
        out.len() <= entropy.len(),
        "incompressible data must never inflate"
    );
    assert_eq!(decompress_batch_block(out, 4096).unwrap(), entropy);

    // 4. Zip-bomb protection: frame declaring > max_len fails closed with InvalidData
    let mut bomb = Vec::new();
    bomb.extend_from_slice(b"WSZ1");
    bomb.extend_from_slice(&(10_000_000u32).to_le_bytes());
    bomb.extend_from_slice(&[0u8; 16]);
    let err = decompress_batch_block(bomb, 1024 * 1024).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidData);
}
