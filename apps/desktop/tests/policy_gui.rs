use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use winstrata_core::POLICY_FILE_NAME;
use winstrata_desktop::Bridge;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "winstrata-policy-{name}-{}-{serial}-{nanos}",
        std::process::id()
    ))
}

fn first_page(bridge: &Bridge) -> String {
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    let request = format!(
        "GET /?token={} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        bridge.token()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

fn cookie_value(page: &str) -> String {
    let marker = "winstrata_gui=";
    let start = page.find(marker).expect("cookie");
    page[start + marker.len()..]
        .split([';', '\r'])
        .next()
        .unwrap()
        .to_owned()
}

fn http(bridge: &Bridge, method: &str, path: &str, body: Option<&str>, cookie: bool) -> String {
    let body = body.unwrap_or("");
    let cookie = if cookie {
        let page = first_page(bridge);
        format!("Cookie: winstrata_gui={}\r\n", cookie_value(&page))
    } else {
        String::new()
    };
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n{cookie}Connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    // Oversize requests can be rejected before the peer drains their
    // body. Read precisely the advertised response, without waiting for EOF.
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    loop {
        assert!(reader.read_line(&mut response).unwrap() > 0);
        assert!(response.len() <= 8192);
        if response.ends_with("\r\n\r\n") {
            break;
        }
    }
    let len: usize = response
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .unwrap()
        .parse()
        .unwrap();
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes).unwrap();
    response.push_str(std::str::from_utf8(&bytes).unwrap());
    response
}

fn json_body(response: &str) -> Value {
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("");
    serde_json::from_str(body).unwrap_or_else(|error| panic!("{error}: {response}"))
}

fn policy_post(bridge: &Bridge, request: Value) -> (String, Value) {
    let body = json!({"command": "policy-v1", "request": request}).to_string();
    let response = http(bridge, "POST", "/command", Some(&body), true);
    let parsed = json_body(&response);
    (response, parsed)
}

#[test]
fn policy_v1_auth_limits_malformed_and_empty_workspace_zero_side_effects() {
    let root = scratch("gates");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(root.join("prefs"), assets, locator.clone(), None).unwrap();

    // 1. 无 Cookie -> 403 forbidden
    let no_cookie = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"policy-v1","request":{"action":"get"}}"#),
        false,
    );
    assert!(no_cookie.starts_with("HTTP/1.1 403"), "{no_cookie}");
    assert_eq!(json_body(&no_cookie), json!({"error": "forbidden"}));

    // 2. 请求 > 16 KiB -> 413 too_large
    let huge = format!(
        r#"{{"command":"policy-v1","request":{{"action":"import_portable","portable_json":"{}","apply":false}}}}"#,
        "x".repeat(17 * 1024)
    );
    let too_large = http(&bridge, "POST", "/command", Some(&huge), true);
    assert!(too_large.starts_with("HTTP/1.1 413"), "{too_large}");
    assert_eq!(json_body(&too_large), json!({"error": "too_large"}));

    // 3. 非法 JSON / 未知字段 / 未知 action -> 400 invalid_record
    for bad in [
        r#"{"command":"policy-v1","request":{"action":"get","extra":1}}"#,
        r#"{"command":"policy-v1","extra":1,"request":{"action":"get"}}"#,
        r#"{"command":"policy-v1","request":{"action":"delete"}}"#,
        r#"{"command":"policy-v1","request":{"action":"preview","sample":{"kind":"preset","preset":"unknown"}}}"#,
        r#"{"command":"policy-v1","request":null}"#,
    ] {
        let reply = http(&bridge, "POST", "/command", Some(bad), true);
        assert!(reply.starts_with("HTTP/1.1 400"), "{bad}: {reply}");
        assert_eq!(json_body(&reply), json!({"error": "invalid_record"}));
    }

    // 4. 空工作区返回 unavailable 且零文件、零 plugins/ 创建
    let (resp, body) = policy_post(&bridge, json!({"action": "get"}));
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    assert_eq!(body, json!({"ok": false, "code": "unavailable"}));
    assert!(
        std::fs::read_dir(&locator).unwrap().next().is_none(),
        "empty workspace policy-v1 must not create any files in locator"
    );
    assert!(!locator.join("WinStrata").join("plugins").exists());

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn policy_v1_eight_actions_conflict_vault_lock_unknown_version_and_no_plugins_dir() {
    let root = scratch("lifecycle");
    let locator = root.join("state");
    let chosen = root.join("data");
    let watched = root.join("watched");
    for dir in [&locator, &chosen, &watched] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let start =
        || Bridge::start(root.join("prefs"), assets.clone(), locator.clone(), None).unwrap();

    let bridge = start();
    assert!(
        http(
            &bridge,
            "POST",
            "/command",
            Some(&json!({"command": "choose-location", "root": chosen}).to_string()),
            true,
        )
        .starts_with("HTTP/1.1 200")
    );
    assert!(
        http(
            &bridge,
            "POST",
            "/command",
            Some(r#"{"command":"skip-onboarding","step":"plugins"}"#),
            true,
        )
        .starts_with("HTTP/1.1 200")
    );
    assert!(
        http(
            &bridge,
            "POST",
            "/command",
            Some(&json!({"command": "set-scope", "roots": [watched]}).to_string()),
            true,
        )
        .starts_with("HTTP/1.1 200")
    );

    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    let user = state["user"].as_str().unwrap().to_owned();
    let user_dir = chosen.join(&user);
    let policy_file = user_dir.join(POLICY_FILE_NAME);

    // 1. get：老用户/无文件只读返 revision:0, persisted:false 且不写盘
    let (resp, get0) = policy_post(&bridge, json!({"action": "get"}));
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    assert_eq!(get0["ok"], true);
    assert_eq!(get0["result"]["schema_version"], 1);
    assert_eq!(get0["result"]["revision"], 0);
    assert_eq!(get0["result"]["persisted"], false);
    assert_eq!(get0["result"]["active_version_id"], "official-default");
    assert_eq!(get0["result"]["official_default_id"], "official-default");
    assert!(!policy_file.exists());

    // 2. preview：standard_10043 精确验算 + custom 边界校验（零落盘）
    let (_, prev_10043) = policy_post(
        &bridge,
        json!({
            "action": "preview",
            "draft": null,
            "sample": {"kind": "preset", "preset": "standard_10043"}
        }),
    );
    assert_eq!(prev_10043["ok"], true, "{prev_10043}");
    let acc = &prev_10043["result"]["accounting"];
    assert_eq!(acc["total_input"], 10_043);
    assert_eq!(acc["aggregated_input"], 10_000);
    assert_eq!(acc["duplicate_delivery"], 2);
    assert_eq!(acc["excluded"], 40);
    assert_eq!(acc["distinct_changes"], 1);
    assert_eq!(acc["lost"], 0);
    assert_eq!(acc["key_conflicts"], 0);
    assert!(!policy_file.exists());

    // custom 空数组 / 33 条 / >12 KiB -> invalid_input
    let (_, empty_custom) = policy_post(
        &bridge,
        json!({
            "action": "preview",
            "draft": null,
            "sample": {"kind": "custom", "items": []}
        }),
    );
    assert_eq!(empty_custom, json!({"ok": false, "code": "invalid_input"}));

    let too_many: Vec<Value> = (1..=33)
        .map(|seq| {
            json!({
                "provider": "strata.trace",
                "sequence": seq,
                "event": "file.cache_write",
                "path": watched.join("a.dat")
            })
        })
        .collect();
    let (_, over_count) = policy_post(
        &bridge,
        json!({
            "action": "preview",
            "draft": null,
            "sample": {"kind": "custom", "items": too_many}
        }),
    );
    assert_eq!(over_count, json!({"ok": false, "code": "invalid_input"}));

    let over_12k_items: Vec<Value> = (1..=18)
        .map(|seq| {
            json!({
                "provider": "strata.trace",
                "sequence": seq,
                "event": "file.cache_write",
                "diff_preview": "p".repeat(660)
            })
        })
        .collect();
    let (_, over_12k) = policy_post(
        &bridge,
        json!({
            "action": "preview",
            "draft": null,
            "sample": {"kind": "custom", "items": over_12k_items}
        }),
    );
    assert_eq!(over_12k, json!({"ok": false, "code": "invalid_input"}));

    // 3. save：版本冲突返回 current_revision，匹配则持久化
    let draft_v1 = json!({
        "name": "Balanced Custom",
        "rules": [{
            "id": "exclude-tmp",
            "field": "path",
            "action": "exclude",
            "pattern": watched.join("tmp"),
            "mode": "live_only",
            "priority": 100
        }],
        "sources": [{
            "source": "strata.trace",
            "mode": "aggregate",
            "aggregate_window_secs": 10,
            "flush_interval_secs": 300
        }]
    });
    let (_, conflict) = policy_post(
        &bridge,
        json!({
            "action": "save",
            "expected_revision": 7,
            "draft": draft_v1,
            "activate": true
        }),
    );
    assert_eq!(
        conflict,
        json!({"ok": false, "code": "revision_conflict", "current_revision": 0})
    );

    let (_, saved1) = policy_post(
        &bridge,
        json!({
            "action": "save",
            "expected_revision": 0,
            "draft": draft_v1,
            "activate": true
        }),
    );
    assert_eq!(saved1["ok"], true, "{saved1}");
    assert_eq!(saved1["result"]["revision"], 1);
    assert_eq!(saved1["result"]["persisted"], true);
    assert_eq!(saved1["result"]["active_version_id"], "v1");
    assert_eq!(
        saved1["result"]["last_healthy_version_id"],
        "official-default"
    );

    // 4. save v2 (不激活) + activate v2
    let (_, saved2) = policy_post(
        &bridge,
        json!({
            "action": "save",
            "expected_revision": 1,
            "draft": {"name": "Quiet Mode", "rules": [], "sources": []},
            "activate": false
        }),
    );
    assert_eq!(saved2["result"]["revision"], 2);
    assert_eq!(saved2["result"]["active_version_id"], "v1");

    let (_, missing_act) = policy_post(
        &bridge,
        json!({
            "action": "activate",
            "expected_revision": 2,
            "version_id": "v999"
        }),
    );
    assert_eq!(missing_act, json!({"ok": false, "code": "not_found"}));

    let (_, act2) = policy_post(
        &bridge,
        json!({
            "action": "activate",
            "expected_revision": 2,
            "version_id": "v2"
        }),
    );
    assert_eq!(act2["result"]["revision"], 3);
    assert_eq!(act2["result"]["active_version_id"], "v2");
    assert_eq!(act2["result"]["last_healthy_version_id"], "v1");

    // 5. rollback -> 回到 v1，再 rollback -> not_found
    let (_, rb1) = policy_post(
        &bridge,
        json!({"action": "rollback", "expected_revision": 3}),
    );
    assert_eq!(rb1["result"]["revision"], 4);
    assert_eq!(rb1["result"]["active_version_id"], "v1");
    assert!(rb1["result"]["last_healthy_version_id"].is_null());

    let (_, rb2) = policy_post(
        &bridge,
        json!({"action": "rollback", "expected_revision": 4}),
    );
    assert_eq!(rb2, json!({"ok": false, "code": "not_found"}));

    // 6. restore_official -> 恢复官方默认并保留历史版本
    let (_, restored) = policy_post(
        &bridge,
        json!({"action": "restore_official", "expected_revision": 4}),
    );
    assert_eq!(restored["result"]["revision"], 5);
    assert_eq!(restored["result"]["active_version_id"], "official-default");
    assert_eq!(restored["result"]["versions"].as_array().unwrap().len(), 3);

    // 7. export_portable + import_portable (预览与 apply:true)
    let (_, exp) = policy_post(
        &bridge,
        json!({"action": "export_portable", "version_id": "v1"}),
    );
    assert_eq!(exp["ok"], true, "{exp}");
    assert_eq!(exp["result"]["redacted"], true);
    let portable_json = exp["result"]["portable_json"].as_str().unwrap().to_owned();
    assert!(!portable_json.contains(&user));
    assert!(!portable_json.contains(&chosen.to_string_lossy().to_string()));

    let (_, imp_preview) = policy_post(
        &bridge,
        json!({
            "action": "import_portable",
            "portable_json": portable_json,
            "apply": false,
            "expected_revision": null
        }),
    );
    assert_eq!(imp_preview["ok"], true, "{imp_preview}");
    assert_eq!(imp_preview["result"]["applied"], false);
    assert!(imp_preview["result"]["store"].is_null());

    let (_, imp_missing_rev) = policy_post(
        &bridge,
        json!({
            "action": "import_portable",
            "portable_json": portable_json,
            "apply": true,
            "expected_revision": null
        }),
    );
    assert_eq!(
        imp_missing_rev,
        json!({"ok": false, "code": "invalid_input"})
    );

    let (_, imp_oversized) = policy_post(
        &bridge,
        json!({
            "action": "import_portable",
            "portable_json": " ".repeat(12 * 1024 + 1),
            "apply": false,
            "expected_revision": null
        }),
    );
    assert_eq!(imp_oversized, json!({"ok": false, "code": "invalid_input"}));

    let (_, imp_apply) = policy_post(
        &bridge,
        json!({
            "action": "import_portable",
            "portable_json": portable_json,
            "apply": true,
            "expected_revision": 5
        }),
    );
    assert_eq!(imp_apply["ok"], true, "{imp_apply}");
    assert_eq!(imp_apply["result"]["applied"], true);
    assert_eq!(imp_apply["result"]["store"]["revision"], 6);

    // 启用保险库加密并重启 Bridge，验证锁定门禁
    for cmd in [
        json!({"command": "skip-onboarding", "step": "retention"}),
        json!({"command": "skip-onboarding", "step": "boot"}),
        json!({"command": "enable-encryption", "password": "policy-lock-093", "autoLockSeconds": 0}),
    ] {
        assert!(
            http(&bridge, "POST", "/command", Some(&cmd.to_string()), true)
                .starts_with("HTTP/1.1 200")
        );
    }
    drop(bridge);

    let bridge = start();
    for req in [
        json!({"action": "get"}),
        json!({"action": "preview", "draft": null, "sample": {"kind": "preset", "preset": "small_mix"}}),
        json!({"action": "restore_official", "expected_revision": 6}),
        json!({"action": "export_portable", "version_id": null}),
    ] {
        let (resp, body) = policy_post(&bridge, req);
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        assert_eq!(body, json!({"ok": false, "code": "locked"}));
    }

    assert!(
        http(
            &bridge,
            "POST",
            "/command",
            Some(r#"{"command":"vault-unlock","password":"policy-lock-093"}"#),
            true,
        )
        .starts_with("HTTP/1.1 200")
    );
    let (_, unlocked) = policy_post(&bridge, json!({"action": "get"}));
    assert_eq!(unlocked["ok"], true, "{unlocked}");
    assert_eq!(unlocked["result"]["revision"], 6);

    // 未知 schema_version -> unsupported_version，且不覆盖磁盘文件
    let future = r#"{"schema_version":99}"#;
    std::fs::write(&policy_file, future).unwrap();
    let (_, unsup) = policy_post(&bridge, json!({"action": "get"}));
    assert_eq!(unsup, json!({"ok": false, "code": "unsupported_version"}));
    let (_, unsup_save) = policy_post(
        &bridge,
        json!({
            "action": "save",
            "expected_revision": 0,
            "draft": {"name": "Blocked", "rules": [], "sources": []},
            "activate": false
        }),
    );
    assert_eq!(
        unsup_save,
        json!({"ok": false, "code": "unsupported_version"})
    );
    assert_eq!(std::fs::read_to_string(&policy_file).unwrap(), future);

    // 全程不触碰 PluginHost、不创建 plugins/ 目录
    assert!(!user_dir.join("plugins").exists());
    assert!(!locator.join("WinStrata").join("plugins").exists());

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}
