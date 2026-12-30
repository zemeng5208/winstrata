//! Integration tests for the authenticated `lifecycle-v1` desktop bridge command.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use winstrata_core::Core;
use winstrata_desktop::{Bridge, asset_directory};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "winstrata-lifecycle-gui-{}-{stamp}-{seq}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        for dir in ["state", "data", "prefs"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        Self(root)
    }

    fn init_core(&self) {
        let mut core = Core::open_at(&self.0.join("state"), None).unwrap();
        core.choose_location(&self.0.join("data"), Some("en"), false)
            .unwrap();
    }

    fn bridge(&self) -> Bridge {
        Bridge::start(
            self.0.join("prefs"),
            asset_directory(),
            self.0.join("state"),
            None,
        )
        .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn post(bridge: &Bridge, token: Option<&str>, payload: &Value) -> (u16, String) {
    let body = serde_json::to_vec(payload).unwrap();
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    let auth = match token {
        Some(t) => format!("Cookie: winstrata_gui={t}\r\n"),
        None => String::new(),
    };
    let req = format!(
        "POST /command HTTP/1.1\r\nHost: {}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bridge.address(),
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    stream.write_all(&body).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, rest) = raw.split_once("\r\n\r\n").unwrap();
    let status = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, rest.to_owned())
}

#[test]
fn lifecycle_v1_rejects_unauth_unknown_fields_and_rescue() {
    let fixture = Fixture::new();
    fixture.init_core();
    let bridge = fixture.bridge();
    let token = bridge.token().to_owned();

    // Missing token is rejected.
    let (status, _) = post(
        &bridge,
        None,
        &json!({"command": "lifecycle-v1", "request": {"action": "status"}}),
    );
    assert!(matches!(status, 401 | 403), "expected 401/403, got {status}");

    // Unknown field is rejected (deny_unknown_fields).
    let (status, _) = post(
        &bridge,
        Some(&token),
        &json!({"command": "lifecycle-v1", "request": {"action": "status", "extra": true}}),
    );
    assert_eq!(status, 403);

    // Status works cleanly even when live monitor host is inactive (honest empty/unavailable).
    let (status, body) = post(
        &bridge,
        Some(&token),
        &json!({"command": "lifecycle-v1", "request": {"action": "status"}}),
    );
    assert_eq!(status, 200, "unexpected status body: {body}");
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["ok"], true);
    assert!(parsed["plugins"].is_array());

    // Mutating requests before onboarding completes are denied (403).
    for req in [
        json!({"action": "sleep", "plugin": "strata.health"}),
        json!({"action": "sleep", "plugin": "BAD_ID"}),
        json!({"action": "sleep", "plugin": "strata.rescue"}),
        json!({"action": "wake", "plugin": "strata.rescue"}),
        json!({"action": "reset_fault", "plugin": "strata.health"}),
        json!({
            "action": "set_budget",
            "plugin": "strata.rescue",
            "budget": {"memKib": 1024}
        }),
    ] {
        let (status, _) = post(
            &bridge,
            Some(&token),
            &json!({"command": "lifecycle-v1", "request": req}),
        );
        assert_eq!(status, 403, "expected 403 for {req}");
    }
}

#[test]
fn lifecycle_v1_returns_400_for_invalid_id_and_403_for_rescue_after_onboarding() {
    let fixture = Fixture::new();
    {
        let mut core = Core::open_at(&fixture.0.join("state"), None).unwrap();
        core.choose_location(&fixture.0.join("data"), Some("en"), false)
            .unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(winstrata_core::CollectionScope {
            roots: vec![fixture.0.join("data")],
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
    }
    let bridge = fixture.bridge();
    let token = bridge.token().to_owned();

    // Invalid IDs return 400 invalid_input (never misclassified as rescue_excluded).
    for action in ["sleep", "wake", "reset_fault", "clear_budget"] {
        let (status, body) = post(
            &bridge,
            Some(&token),
            &json!({"command": "lifecycle-v1", "request": {"action": action, "plugin": "BAD..ID"}}),
        );
        assert_eq!(status, 400, "{action}: {body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["code"], "invalid_input");
    }
    // strata.rescue returns 403 rescue_excluded.
    for action in ["sleep", "wake", "reset_fault", "clear_budget"] {
        let (status, body) = post(
            &bridge,
            Some(&token),
            &json!({"command": "lifecycle-v1", "request": {"action": action, "plugin": "strata.rescue"}}),
        );
        assert_eq!(status, 403, "{action}: {body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["code"], "rescue_excluded");
    }
}

#[test]
fn lifecycle_v1_rejects_bad_token() {
    let fixture = Fixture::new();
    fixture.init_core();
    let bridge = fixture.bridge();
    let (status, _) = post(
        &bridge,
        Some("wrong-token"),
        &json!({"command": "lifecycle-v1", "request": {"action": "status"}}),
    );
    assert!(matches!(status, 401 | 403), "expected 401/403, got {status}");
}
