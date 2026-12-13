use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};
use winstrata_core::{
    Batch, CollectionScope, Core, EventBus, Filter, Limits, ObjectRecord, PluginError, PluginHost,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};

const PLUGIN: &str = "strata.mcp";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-mcp-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test workspace: {e}"),
            }
        };
        for dir in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(dir)).unwrap();
        }
        Self(path)
    }

    fn setup(&self) -> (Core, PluginHost, EventBus) {
        let mut core = Core::open_at(&self.0.join("locator"), None).unwrap();
        core.choose_location(&self.0.join("workspace"), None, true)
            .unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![self.0.join("chosen")],
            watch_processes: true,
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        core.enable_encryption("mcp-test-passphrase-045", 0).unwrap();

        let mut hybrid = core.open_hybrid().unwrap();
        let mut batch = Batch::new();
        let mut body = Map::new();
        body.insert("name".into(), json!("McpDemoApp"));
        batch
            .put_object(ObjectRecord {
                id: Id::new("app.mcp-demo").unwrap(),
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
                    epoch: Id::new("ep-45").unwrap(),
                },
                sequence: Counter::new(1).unwrap(),
                time: EventTime {
                    unix_ns: SignedNanos::new(100_000),
                    precision_ns: None,
                },
                record: Record::Observation {
                    event_type: Id::new("app.started").unwrap(),
                    subject: Some(ObjectRef {
                        kind: Id::new("application").unwrap(),
                        id: Id::new("app.mcp-demo").unwrap(),
                    }),
                    user: None,
                    process: None,
                    attribution: Attribution::Observed {
                        evidence: Id::new("ev-mcp-1").unwrap(),
                    },
                    completeness: Completeness::Complete,
                },
            })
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

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-mcp"));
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
fn local_auth_dynamic_tools_remote_rejection_budget_revocation_and_history_query() {
    let dir = TestDir::new();
    let (mut core, mut host, bus) = dir.setup();
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    // Remote LAN / WAN registration MUST be rejected
    for bad_peer in ["192.168.1.50:443", "10.0.0.2:8080", "8.8.8.8:53", "0.0.0.0:1234"] {
        let err = call(
            &mut host,
            "mcp.auth",
            json!({
                "op": "register",
                "agent_id": "remote-agent",
                "pid": 1234,
                "token": "local-secret-token-001",
                "peer": bad_peer
            }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "remote_rejected", "peer={bad_peer}");
    }

    // Forbidden general admin / shell tools MUST be rejected
    for bad_tool in ["shell", "powershell", "cmd", "exec_admin"] {
        let err = call(
            &mut host,
            "mcp.tools",
            json!({ "op": "register", "name": bad_tool, "read_only": false }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "policy_rejected", "tool={bad_tool}");
    }

    // Register local agent on loopback with call budget = 2
    let reg = call(
        &mut host,
        "mcp.auth",
        json!({
            "op": "register",
            "agent_id": "local-ide-agent",
            "pid": 4242,
            "token": "local-secret-token-045",
            "peer": "127.0.0.1:50123",
            "allowed_tools": ["query.history"],
            "max_calls": 2
        }),
    )
    .unwrap();
    assert_eq!(reg["registered"], true);
    assert_eq!(reg["local_only"], true);

    // Dynamically register query.history tool
    let t_reg = call(
        &mut host,
        "mcp.tools",
        json!({ "op": "register", "name": "query.history", "description": "Read-only local history" }),
    )
    .unwrap();
    assert_eq!(t_reg["registered"], true);

    // Authorized local agent queries encrypted history via loopback
    let res1 = call(
        &mut host,
        "mcp.call",
        json!({
            "op": "invoke",
            "agent_id": "local-ide-agent",
            "pid": 4242,
            "token": "local-secret-token-045",
            "peer": "127.0.0.1:50123",
            "tool": "query.history"
        }),
    )
    .unwrap();
    assert_eq!(res1["ok"], true);
    assert_eq!(res1["calls_used"], 1);
    assert_eq!(res1["data"]["objects"], 1);
    assert_eq!(res1["data"]["events"], 1);

    // Remote invocation even with valid token MUST be rejected
    let rem_call = call(
        &mut host,
        "mcp.call",
        json!({
            "op": "invoke",
            "agent_id": "local-ide-agent",
            "pid": 4242,
            "token": "local-secret-token-045",
            "peer": "198.51.100.7:9000",
            "tool": "query.history"
        }),
    )
    .unwrap_err();
    assert_eq!(rem_call.code(), "remote_rejected");

    // Second valid call via stdio hits budget limit (2/2), third call gets budget_exceeded
    let res2 = call(
        &mut host,
        "mcp.call",
        json!({
            "op": "invoke",
            "agent_id": "local-ide-agent",
            "pid": 4242,
            "token": "local-secret-token-045",
            "peer": "stdio",
            "tool": "query.history"
        }),
    )
    .unwrap();
    assert_eq!(res2["calls_used"], 2);
    assert_eq!(
        call(
            &mut host,
            "mcp.call",
            json!({
                "op": "invoke",
                "agent_id": "local-ide-agent",
                "pid": 4242,
                "token": "local-secret-token-045",
                "peer": "stdio",
                "tool": "query.history"
            })
        )
        .unwrap_err()
        .code(),
        "budget_exceeded"
    );

    // Revoking agent & unregistering tool take effect immediately
    call(
        &mut host,
        "mcp.auth",
        json!({ "op": "revoke", "agent_id": "local-ide-agent" }),
    )
    .unwrap();
    assert_eq!(
        call(
            &mut host,
            "mcp.call",
            json!({
                "op": "invoke",
                "agent_id": "local-ide-agent",
                "pid": 4242,
                "token": "local-secret-token-045",
                "peer": "stdio",
                "tool": "query.history"
            })
        )
        .unwrap_err()
        .code(),
        "permission_denied"
    );

    call(
        &mut host,
        "mcp.tools",
        json!({ "op": "unregister", "name": "query.history" }),
    )
    .unwrap();
    let list_after = call(&mut host, "mcp.tools", json!({ "op": "list" })).unwrap();
    assert_eq!(list_after["total"], 0);

    // Audit trail recorded both accepted and rejected calls
    let audit = call(&mut host, "mcp.call", json!({ "op": "audit" })).unwrap();
    assert!(audit["total"].as_u64().unwrap() >= 6);

    // Locking vault blocks MCP queries
    core.lock().unwrap();
    assert_eq!(
        call(&mut host, "mcp.tools", json!({ "op": "list" }))
            .unwrap_err()
            .code(),
        "locked"
    );
    core.unlock("mcp-test-passphrase-045").unwrap();

    // EventBus received connected, tools-updated, called, denied, revoked
    let evs = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    let types: Vec<String> = evs
        .iter()
        .filter_map(|e| match &e.record {
            Record::Observation { event_type, .. } => Some(event_type.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert!(types.contains(&"mcp.connected".to_owned()), "{types:?}");
    assert!(types.contains(&"mcp.called".to_owned()), "{types:?}");
    assert!(types.contains(&"mcp.denied".to_owned()), "{types:?}");
    assert!(types.contains(&"mcp.revoked".to_owned()), "{types:?}");
}
