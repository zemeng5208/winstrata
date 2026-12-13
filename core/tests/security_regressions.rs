//! 计划 049：跨模块安全、兼容性与真实端到端回归测试矩阵。

use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};
use winstrata_core::{
    Batch, CollectionScope, ComponentKind, Core, ExportFormat, ExportRequest, ObjectRecord,
    PacketClass, PacketLedger, PersistFailure, SearchQuery, SignedUpdateEnvelope, sha256_reader,
    sign_update_envelope,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, PluginVersion, Record,
    SignedNanos, Source, Version,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("ws-sec049-{}-{n}", process::id()));
            match fs::create_dir(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("mkdir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen", "outside", "bad-pkg"] {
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

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = sha256_reader(bytes).unwrap();
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[test]
fn cross_module_security_vault_export_updates_mcp_rescue_and_capture_boundaries() {
    let dir = Scratch::new();
    let mut core = Core::open_at(&dir.0.join("locator"), None).unwrap();
    core.choose_location(&dir.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.0.join("chosen")],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }

    // 1. Enable AES-256-GCM encryption & commit sensitive + XSS-like payload
    core.enable_encryption("sec-reg-passphrase-049!", 0)
        .unwrap();
    {
        let mut hybrid = core.open_hybrid().unwrap();
        let mut batch = Batch::new();
        let mut body: Map<String, Value> = Map::new();
        body.insert("name".into(), json!("<script>alert(1)</script>SecureApp"));
        body.insert(
            "path".into(),
            json!(dir.0.join("chosen").join("app.exe").to_string_lossy()),
        );
        batch
            .put_object(ObjectRecord {
                id: Id::new("app.sec-049").unwrap(),
                kind: Id::new("application").unwrap(),
                body,
            })
            .unwrap();
        batch
            .append_event(Event {
                version: Version { major: 1, minor: 0 },
                source: Source {
                    device: Id::new("sec-host").unwrap(),
                    provider: Id::new("strata.apps").unwrap(),
                    epoch: Id::new("ep-sec").unwrap(),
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
                        id: Id::new("app.sec-049").unwrap(),
                    }),
                    user: None,
                    process: None,
                    attribution: Attribution::Observed {
                        evidence: Id::new("ev-sec-1").unwrap(),
                    },
                    completeness: Completeness::Complete,
                },
            })
            .unwrap();
        hybrid.commit(batch).unwrap();
    }

    // 2. Lock vault: search, profile, and export MUST fail closed
    core.lock().unwrap();
    assert!(
        core.search_index(&SearchQuery {
            text: "SecureApp".into(),
            limit: 10,
            ..Default::default()
        })
        .is_err()
    );
    assert!(core.object_profile("app.sec-049").is_err());
    assert!(
        core.export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir.0.join("chosen").join("locked.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            title: "locked".into(),
            confirm_plaintext: true,
        })
        .is_err()
    );
    assert!(core.unlock("wrong-passphrase").is_err());
    core.unlock("sec-reg-passphrase-049!").unwrap();

    // 3. Export plaintext gate, outside-scope rejection, traversal rejection & HTML escaping
    assert_eq!(
        core.export_report(&ExportRequest {
            format: ExportFormat::Html,
            dest_path: dir.0.join("chosen").join("unconfirmed.html"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            title: "unconfirmed".into(),
            confirm_plaintext: false,
        })
        .unwrap_err()
        .kind(),
        ErrorKind::PermissionDenied
    );
    assert!(
        core.export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir.0.join("outside").join("escaped.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            title: "outside".into(),
            confirm_plaintext: true,
        })
        .is_err()
    );
    assert!(
        core.export_report(&ExportRequest {
            format: ExportFormat::Json,
            dest_path: dir
                .0
                .join("chosen")
                .join("..")
                .join("outside")
                .join("x.json"),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            title: "traversal".into(),
            confirm_plaintext: true,
        })
        .is_err()
    );
    let html_out = dir.0.join("chosen").join("report.html");
    let report = core
        .export_report(&ExportRequest {
            format: ExportFormat::Html,
            dest_path: html_out.clone(),
            query: String::new(),
            start_ns: None,
            end_ns: None,
            title: "<script>alert(1)</script>Security Report".into(),
            confirm_plaintext: true,
        })
        .unwrap();
    assert_eq!(report.objects, 1);
    let html = fs::read_to_string(&html_out).unwrap();
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

    // 4. Signed update tamper rejection + rollback preserves encrypted history
    let key = b"winstrata-sec049-signing-key-32b";
    let payload = b"authentic-driver-package-v1.1.0";
    let mut env = SignedUpdateEnvelope {
        component_id: "winstrata.driver.net".into(),
        kind: ComponentKind::Driver,
        target_version: PluginVersion {
            major: 1,
            minor: 1,
            patch: 0,
        },
        min_protocol: Version { major: 1, minor: 0 },
        payload_sha256: hex_sha256(payload),
        signature_hex: String::new(),
        requires_driver_restart: true,
    };
    env.signature_hex = sign_update_envelope(&env, key).unwrap();

    // Tampered payload rejected
    assert_eq!(
        core.apply_signed_update(&env, b"tampered-payload", key, |_| Ok(()))
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    // Tampered signature rejected
    let mut bad_sig = env.clone();
    bad_sig.signature_hex = "00".repeat(32);
    assert_eq!(
        core.apply_signed_update(&bad_sig, payload, key, |_| Ok(()))
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    // Authentic signed update succeeds & signals driver restart
    let outcome = core
        .apply_signed_update(&env, payload, key, |_| Ok(()))
        .unwrap();
    assert!(outcome.pending_restart);
    assert!(!outcome.restart_prompt.is_empty());
    // Rollback preserves encrypted history record
    let rolled = core.rollback_component("winstrata.driver.net").unwrap();
    assert_eq!(rolled.active_version.major, 1);
    assert_eq!(rolled.active_version.minor, 0);
    let hit = core
        .search_index(&SearchQuery {
            text: "SecureApp".into(),
            limit: 10,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(hit.hits.len(), 1);

    // 5. Local-only MCP dev security: remote peer + credential leak + monitoring leak + consent
    assert_eq!(
        core.mcp_dev_scaffold(
            "10.0.0.5:8080",
            "ext.remote",
            "Remote",
            "native",
            "ext.remote.op",
            "ok"
        )
        .unwrap_err()
        .kind(),
        ErrorKind::PermissionDenied
    );
    assert_eq!(
        core.mcp_dev_scaffold(
            "stdio",
            "ext.secret",
            "Secret",
            "native",
            "ext.secret.op",
            "ANTHROPIC_API_KEY=sk-ant-secret12345"
        )
        .unwrap_err()
        .kind(),
        ErrorKind::PermissionDenied
    );

    // 6. Third-party rescue escalation blocked + all 25 built-ins default off + rescue batch=false
    let stub = dir.0.join("stub-runtime");
    fs::write(&stub, b"stub").unwrap();
    let mut host = core.open_plugins(&stub).unwrap();
    let bad_manifest = json!({
        "version": {"major": 1, "minor": 0},
        "id": "third.party.escalate",
        "name": "Fake Rescue",
        "plugin_version": {"major": 1, "minor": 0, "patch": 0},
        "kind": "third_party",
        "runtime": "native",
        "capabilities": ["fake.rescue"],
        "permissions": [],
        "dependencies": [],
        "events": [],
        "rescue": true
    });
    fs::write(
        dir.0.join("bad-pkg").join("manifest.json"),
        serde_json::to_vec(&bad_manifest).unwrap(),
    )
    .unwrap();
    assert_eq!(
        host.install(&dir.0.join("bad-pkg")).unwrap_err().code(),
        "rescue_isolated"
    );
    let builtins: Vec<_> = host
        .list()
        .into_iter()
        .filter(|r| r.kind == "builtin")
        .collect();
    assert_eq!(builtins.len(), 25);
    assert!(builtins.iter().all(|r| !r.enabled));
    assert!(!host.report("strata.rescue").unwrap().batch);

    // 7. PacketLedger untagged capture zero-disk-write security boundary
    let mut ledger = PacketLedger::memory_only();
    let pkt_id = ledger.stage(PacketClass::Plain, vec![0x42; 64]);
    let persist_err = ledger
        .persist(pkt_id, None, &dir.0.join("chosen").join("never.pcapng"))
        .unwrap_err();
    assert_eq!(persist_err, PersistFailure::MemoryOnly);
    assert!(!dir.0.join("chosen").join("never.pcapng").exists());
}
