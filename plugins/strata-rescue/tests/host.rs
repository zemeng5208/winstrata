use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use winstrata_core::{CollectionScope, Core, EventBus, Filter, Limits, PluginError, PluginHost};

const PLUGIN: &str = "strata.rescue";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-rescue-{}-{serial}", process::id()));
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

        let mut host = core.open_plugins(&runtime()).unwrap();
        let bus = EventBus::new(Limits::standard()).unwrap();
        host.attach_bus(bus.clone());
        (core, host, bus)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-rescue"));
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
fn strata_rescue_enforces_default_off_restrictions_harmless_targets_revocation_and_audit() {
    let dir = TestDir::new();
    let (_core, mut host, bus) = dir.setup();
    let sub = bus.subscribe(1, Filter::default()).unwrap();

    // 1. Default off, batch = false, excluded from enable_batch.
    let report = host.report(PLUGIN).unwrap();
    assert!(!report.enabled);
    assert!(!report.batch);
    assert_eq!(report.phase, "disabled");
    assert_eq!(report.availability, "ready");
    let batch_started = host.enable_batch().unwrap();
    assert!(!batch_started.iter().any(|id| id == PLUGIN));

    // 2. Explicitly enable rescue (starts running, no presets / malware DB / auto-repair).
    assert_eq!(host.enable(PLUGIN).unwrap().phase, "running");

    let st = call(&mut host, "rescue.session", json!({"op": "status"})).unwrap();
    assert_eq!(st["active"], false);
    assert_eq!(st["presets"], 0);
    assert_eq!(st["malware_db"], false);
    assert_eq!(st["auto_repair"], false);

    // 3. Remote peer is strictly rejected.
    let remote_err = call(
        &mut host,
        "rescue.session",
        json!({
            "op": "open",
            "agent_id": "lan-agent",
            "peer": "192.168.1.50",
            "user_authorized": true,
            "ttl_sec": 60,
            "allowed_actions": ["quarantine_file"]
        }),
    )
    .unwrap_err();
    assert_eq!(remote_err.code(), "remote_rejected");

    // 4. Unconfirmed user authorization is rejected.
    let unauth_err = call(
        &mut host,
        "rescue.session",
        json!({
            "op": "open",
            "agent_id": "local-claude",
            "peer": "stdio",
            "user_authorized": false,
            "ttl_sec": 60,
            "allowed_actions": ["quarantine_file"]
        }),
    )
    .unwrap_err();
    assert_eq!(unauth_err.code(), "permission_denied");

    // 5. Open valid local user-authorized temporary session.
    let opened = call(
        &mut host,
        "rescue.session",
        json!({
            "op": "open",
            "agent_id": "local-claude",
            "peer": "stdio",
            "user_authorized": true,
            "ttl_sec": 120,
            "allowed_actions": [
                "quarantine_file",
                "restore_file",
                "terminate_process",
                "cleanup_remnant"
            ]
        }),
    )
    .unwrap();
    let session_id = opened["session_id"].as_str().unwrap().to_owned();
    assert_eq!(opened["local_only"], true);

    // 6. Arbitrary shell/PowerShell/registry/service commands are strictly rejected.
    for forbidden in ["shell", "powershell", "registry_write", "service_modify"] {
        let err = call(
            &mut host,
            "rescue.action",
            json!({
                "op": "execute",
                "session_id": session_id,
                "agent_id": "local-claude",
                "action": forbidden
            }),
        )
        .unwrap_err();
        assert_eq!(err.code(), "action_denied", "action={forbidden}");
    }

    // 7. Protected OS path, outside-scope file, and system/self PID are rejected.
    let protected_path = if cfg!(windows) {
        r"C:\Windows\System32\cmd.exe"
    } else {
        "/etc/passwd"
    };
    let prot_err = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "quarantine_file",
            "path": protected_path
        }),
    )
    .unwrap_err();
    assert_eq!(prot_err.code(), "protected_target");

    let outside_file = dir.0.join("outside").join("outside.txt");
    fs::write(&outside_file, b"outside").unwrap();
    let out_err = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "quarantine_file",
            "path": outside_file.to_string_lossy()
        }),
    )
    .unwrap_err();
    assert_eq!(out_err.code(), "permission_denied");

    let pid_err = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "terminate_process",
            "pid": process::id()
        }),
    )
    .unwrap_err();
    assert_eq!(pid_err.code(), "protected_target");

    // 8. Reversible quarantine + restore of a harmless isolated file.
    let harmless = dir.0.join("chosen").join("harmless-sample.txt");
    fs::write(&harmless, b"winstrata harmless rescue test payload").unwrap();
    let q_res = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "quarantine_file",
            "path": harmless.to_string_lossy()
        }),
    )
    .unwrap();
    assert_eq!(q_res["reversible"], true);
    assert!(!harmless.exists());
    let qid = q_res["quarantine_id"].as_str().unwrap().to_owned();

    let r_res = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "restore_file",
            "quarantine_id": qid
        }),
    )
    .unwrap();
    assert_eq!(r_res["restored"], true);
    assert_eq!(
        fs::read(&harmless).unwrap(),
        b"winstrata harmless rescue test payload"
    );

    // 9. Remnant cleanup requires confirmed ownership.
    let unconfirmed = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "cleanup_remnant",
            "path": harmless.to_string_lossy(),
            "ownership_confirmed": false
        }),
    )
    .unwrap_err();
    assert_eq!(unconfirmed.code(), "permission_denied");

    let cleaned = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "cleanup_remnant",
            "path": harmless.to_string_lossy(),
            "ownership_confirmed": true
        }),
    )
    .unwrap();
    assert_eq!(cleaned["removed"], true);
    assert!(!harmless.exists());

    // 10. Terminate a harmless spawned child process cleanly.
    let mut child = if cfg!(windows) {
        let mut c = Command::new("ping");
        c.args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c.spawn().expect("spawn harmless ping child")
    } else {
        Command::new("sleep")
            .arg("30")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("spawn harmless sleep child")
    };
    let child_pid = child.id();
    let term = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "terminate_process",
            "pid": child_pid
        }),
    )
    .unwrap();
    assert_eq!(term["terminated"], true);
    let _ = child.wait();

    // 11. Closing the session immediately revokes the channel.
    let closed = call(
        &mut host,
        "rescue.session",
        json!({"op": "close", "reason": "completed"}),
    )
    .unwrap();
    assert_eq!(closed["closed"], true);

    let after_close = call(
        &mut host,
        "rescue.action",
        json!({
            "op": "execute",
            "session_id": session_id,
            "agent_id": "local-claude",
            "action": "terminate_process",
            "pid": child_pid
        }),
    )
    .unwrap_err();
    assert_eq!(after_close.code(), "session_inactive");

    // 12. Audit trail and EventBus events captured both allowed & denied operations.
    let audit = call(&mut host, "rescue.audit", json!({"op": "list", "limit": 8})).unwrap();
    assert!(audit["total"].as_u64().unwrap() >= 10);

    let events = sub.recv_batch(32, Duration::from_millis(50)).unwrap();
    assert!(events
        .iter()
        .any(|e| format!("{e:?}").contains("rescue.session-opened")));
    assert!(events
        .iter()
        .any(|e| format!("{e:?}").contains("rescue.action-executed")));
    assert!(events
        .iter()
        .any(|e| format!("{e:?}").contains("rescue.action-denied")));
    assert!(events
        .iter()
        .any(|e| format!("{e:?}").contains("rescue.session-closed")));

    host.disable(PLUGIN).unwrap();
}
