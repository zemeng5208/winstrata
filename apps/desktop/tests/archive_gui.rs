use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use winstrata_core::{
    AppArchiveInput, AppSegmentInput, AppSessionInput, CollectionScope, Core, PINS_FILE,
    REL_USES_SHARED_FILE, SharedFileRelationInput,
};
use winstrata_desktop::Bridge;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "winstrata-archive-gui-{name}-{}-{serial}-{nanos}",
        process::id()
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
    eprintln!("ARCHIVE_TEST request {method} cookie={cookie} bytes={}",body.len());
    let cookie_header = if cookie {
        let page = first_page(bridge);
        format!("Cookie: winstrata_gui={}\r\n", cookie_value(&page))
    } else {
        String::new()
    };
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n{cookie_header}Connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

fn json_body(response: &str) -> Value {
    let (_, body) = response.split_once("\r\n\r\n").expect("http body");
    serde_json::from_str(body).expect("valid json body")
}

#[test]
fn archive_v1_http_security_empty_workspace_and_vault_lock() {
    let root = scratch("security-lock");
    let _ = fs::remove_dir_all(&root);
    let prefs = root.join("prefs");
    let locator = root.join("state");
    fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(prefs.clone(), assets.clone(), locator.clone(), None).unwrap();

    let post = |body: &str, cookie: bool| http(&bridge, "POST", "/command", Some(body), cookie);

    // 403：无 Cookie 拒绝。
    let no_cookie = post(
        &json!({"command":"archive-v1","request":{"action":"pin_list"}}).to_string(),
        false,
    );
    assert!(no_cookie.starts_with("HTTP/1.1 403"), "{no_cookie}");

    // 413：超过 16 KiB 请求体拒绝。
    let huge = json!({
        "command": "archive-v1",
        "request": {
            "action": "apps_list",
            "text": "a".repeat(17 * 1024),
            "limit": 10
        }
    })
    .to_string();
    eprintln!("ARCHIVE_TEST sending oversized, bytes={}",huge.len());
    let too_large = post(&huge, true);
    eprintln!("ARCHIVE_TEST received rejection");
    assert!(too_large.starts_with("HTTP/1.1 413"), "{too_large}");

    // 400：未知顶层字段、未知请求字段、未知 action、非规范纳秒串。
    for bad in [
        json!({"command":"archive-v1","extra":true,"request":{"action":"pin_list"}}),
        json!({"command":"archive-v1","request":{"action":"pin_list","unknown_key":1}}),
        json!({"command":"archive-v1","request":{"action":"purge_history"}}),
        json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"+10"}}),
        json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"min_unix_ns":"-0"}}),
        json!({"command":"archive-v1","request":{"action":"apps_list","limit":10,"max_unix_ns":123}}),
    ] {
        let resp = post(&bad.to_string(), true);
        assert!(resp.starts_with("HTTP/1.1 400"), "{bad}: {resp}");
        assert_eq!(json_body(&resp)["error"], "invalid_record");
    }

    // 空工作区：apps_list / shared_files / pin_list / pin_preview 均返 unavailable，零 pins.json、零 plugins/。
    for req in [
        json!({"action":"apps_list","limit":10}),
        json!({"action":"shared_files","shared_only":true,"include_deleted":true,"limit":10}),
        json!({"action":"pin_list"}),
        json!({"action":"pin_preview","root_id":"app:0000000000000000","depth":1,"relation_kinds":[]}),
    ] {
        let resp = post(&json!({"command":"archive-v1","request":req}).to_string(), true);
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        assert_eq!(json_body(&resp), json!({"ok":false,"code":"unavailable"}));
    }
    assert!(!locator.join("WinStrata").join(PINS_FILE).exists());
    assert!(!locator.join("WinStrata").join("plugins").exists());
    drop(bridge);

    // 准备加密并锁定的工作区，校验全部 9 个 action 返回 locked。
    let workspace = root.join("workspace");
    let chosen = root.join("chosen");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(&chosen).unwrap();
    {
        let mut core = Core::open_at(&locator, None).unwrap();
        core.choose_location(&workspace, None, true).unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![chosen],
            watch_processes: true,
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        core.enable_encryption("archive-lock-pass-095", 0).unwrap();
    }

    let bridge = Bridge::start(prefs, assets, locator, None).unwrap();
    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["protection"]["locked"], true);

    for req in [
        json!({"action":"apps_list","limit":10}),
        json!({"action":"app_detail","app_id":"app:0000000000000000","sessions_limit":10,"facts_limit":10}),
        json!({"action":"shared_files","shared_only":true,"include_deleted":true,"limit":10}),
        json!({"action":"file_relations","file_obj_id":"file:0000000000000000:00000000000000000000000000000000:0","include_stale":true,"limit":10}),
        json!({"action":"pin_list"}),
        json!({"action":"pin_preview","root_id":"app:0000000000000000","depth":1,"relation_kinds":[]}),
        json!({"action":"pin_create","expected_revision":0,"preview_hash":"0000000000000000","root_id":"app:0000000000000000","depth":1,"relation_kinds":[]}),
        json!({"action":"pin_release","expected_revision":0,"pin_id":"pin-0000000000000000"}),
        json!({"action":"pin_inspect","record_id":"app:0000000000000000"}),
    ] {
        let resp = http(
            &bridge,
            "POST",
            "/command",
            Some(&json!({"command":"archive-v1","request":req}).to_string()),
            true,
        );
        assert!(resp.starts_with("HTTP/1.1 200"), "{req}: {resp}");
        assert_eq!(json_body(&resp), json!({"ok":false,"code":"locked"}), "{req}");
    }

    drop(bridge);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn archive_v1_end_to_end_shared_dll_and_pin_lifecycle() {
    let root = scratch("e2e-pin");
    let _ = fs::remove_dir_all(&root);
    let prefs = root.join("prefs");
    let locator = root.join("state");
    let workspace = root.join("workspace");
    let chosen = root.join("chosen");
    let dir_a = chosen.join("app_a");
    let dir_b = chosen.join("app_b");
    let common = chosen.join("common");
    for d in [&locator, &workspace, &chosen, &dir_a, &dir_b, &common] {
        fs::create_dir_all(d).unwrap();
    }
    let exe_a = dir_a.join("studio.exe");
    let exe_b = dir_b.join("player.exe");
    let dll = common.join("shared_codec.dll");
    let dll_link = common.join("shared_codec_link.dll");
    fs::write(&exe_a, b"MZ-studio").unwrap();
    fs::write(&exe_b, b"MZ-player").unwrap();
    fs::write(&dll, vec![0x33u8; 3072]).unwrap();
    fs::hard_link(&dll, &dll_link).unwrap();

    let (app_a_id, file_obj_id) = {
        let mut core = Core::open_at(&locator, None).unwrap();
        core.choose_location(&workspace, None, true).unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![chosen],
            watch_processes: true,
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        core.enable_encryption("archive-e2e-pass-095", 0).unwrap();

        let app_a = core
            .record_app_archive(&AppArchiveInput {
                name: "StudioApp".into(),
                install_root: dir_a,
                exe_path: Some(exe_a),
                package_id: Some("pkg.studio".into()),
                install_instance_id: None,
                version: Some("3.0.0".into()),
                exclusive_bytes: 1024,
                observed_at_ns: 10_000,
                source: "strata.apps".into(),
                evidence: "msix-studio".into(),
                disambiguator: None,
                identity_confidence_override: None,
            })
            .unwrap();
        let app_b = core
            .record_app_archive(&AppArchiveInput {
                name: "PlayerApp".into(),
                install_root: dir_b,
                exe_path: Some(exe_b),
                package_id: Some("pkg.player".into()),
                install_instance_id: None,
                version: Some("1.5.0".into()),
                exclusive_bytes: 2048,
                observed_at_ns: 11_000,
                source: "strata.apps".into(),
                evidence: "msix-player".into(),
                disambiguator: None,
                identity_confidence_override: None,
            })
            .unwrap();
        let sess_a = core
            .record_app_session(&AppSessionInput {
                app_id: app_a.clone(),
                boot_id: "boot-e2e".into(),
                pid: 1001,
                started_unix_ns: 10_000,
                ended_unix_ns: Some(20_000),
                monotonic_duration_ms: 500,
                sealed: true,
                parent: None,
                attribution_confidence: None,
                source: "strata.process".into(),
                evidence: "proc-studio".into(),
            })
            .unwrap();
        core.append_app_segment(&AppSegmentInput {
            app_id: app_a.clone(),
            session_id: sess_a,
            window_start_ns: 10_000,
            window_end_ns: 20_000,
            seq: 1,
            monotonic_duration_ms: 500,
            action_category: "file_io".into(),
            count: 7,
            read_bytes: 4096,
            write_bytes: 512,
            outcome: "normal".into(),
            peak_or_delta: None,
            key_fact_refs: vec![],
            overflow_ref_count: 0,
            is_amendment: false,
            amendment_of: None,
            policy_version: "u05-v1".into(),
            precision_ns: Some(100),
            gap_reason: None,
            source: "strata.trace".into(),
            confidence: "observed".into(),
            evidence: "seg-1".into(),
        })
        .unwrap();
        let (fid, _) = core
            .record_shared_file_relation(&SharedFileRelationInput {
                app_id: app_a.clone(),
                file_path: dll,
                verb: REL_USES_SHARED_FILE.into(),
                actual_bytes: Some(3072),
                runtime_hint: Some("codec".into()),
                observed_at_ns: 12_000,
                action_count: 2,
                source: "strata.dependency".into(),
                confidence: "observed".into(),
                evidence: "dll-a".into(),
                override_identity: None,
            })
            .unwrap();
        core.record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_b,
            file_path: dll_link,
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(3072),
            runtime_hint: Some("codec".into()),
            observed_at_ns: 13_000,
            action_count: 1,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "dll-b".into(),
            override_identity: None,
        })
        .unwrap();
        (app_a, fid)
    };

    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(prefs, assets, locator, None).unwrap();
    let _ = http(&bridge, "GET", "/state", None, true);
    let unlock = http(
        &bridge,
        "POST",
        "/command",
        Some(&json!({"command":"vault-unlock","password":"archive-e2e-pass-095"}).to_string()),
        true,
    );
    assert!(unlock.starts_with("HTTP/1.1 200"), "{unlock}");

    let call = |request: Value| -> Value {
        let resp = http(
            &bridge,
            "POST",
            "/command",
            Some(&json!({"command":"archive-v1","request":request}).to_string()),
            true,
        );
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        json_body(&resp)
    };

    // 1. apps_list 校验全局单次计费（3072 B，非 6144 B）。
    let apps = call(json!({"action":"apps_list","limit":20}));
    assert_eq!(apps["ok"], true, "{apps}");
    assert_eq!(apps["result"]["apps"].as_array().unwrap().len(), 2);
    assert_eq!(apps["result"]["global_shared_file_count"], 1);
    assert_eq!(apps["result"]["global_shared_logical_bytes"], 3072);
    assert_eq!(apps["result"]["global_shared_actual_bytes"], 3072);

    // 2. app_detail 正查与 file_relations 反查。
    let detail = call(json!({
        "action": "app_detail",
        "app_id": app_a_id,
        "sessions_limit": 10,
        "facts_limit": 10
    }));
    assert_eq!(detail["ok"], true, "{detail}");
    assert_eq!(detail["result"]["files"][0]["shared"], true);
    assert_eq!(detail["result"]["files"][0]["shared_app_count"], 2);

    let shared = call(json!({
        "action": "shared_files",
        "shared_only": true,
        "include_deleted": true,
        "limit": 10
    }));
    assert_eq!(shared["ok"], true, "{shared}");
    assert_eq!(shared["result"]["files"].as_array().unwrap().len(), 1);
    assert_eq!(shared["result"]["files"][0]["file_obj_id"], file_obj_id);

    let rels = call(json!({
        "action": "file_relations",
        "file_obj_id": file_obj_id,
        "direction": "in",
        "include_stale": true,
        "limit": 10
    }));
    assert_eq!(rels["ok"], true, "{rels}");
    assert_eq!(rels["result"]["relations"].as_array().unwrap().len(), 2);

    // 3. Pin 闭环：pin_list -> pin_preview -> pin_create -> 并发冲突 -> pin_inspect -> pin_release。
    let list0 = call(json!({"action":"pin_list"}));
    assert_eq!(list0["ok"], true);
    assert_eq!(list0["result"]["schema_version"], 1);
    assert_eq!(list0["result"]["revision"], 0);
    assert_eq!(list0["result"]["persisted"], false);

    let preview = call(json!({
        "action": "pin_preview",
        "root_id": app_a_id,
        "depth": 2,
        "relation_kinds": []
    }));
    assert_eq!(preview["ok"], true, "{preview}");
    assert_eq!(preview["result"]["cannot_recover_dropped"], true);
    assert_eq!(preview["result"]["does_not_grant_delete_or_capture"], true);
    let preview_hash = preview["result"]["preview_hash"].as_str().unwrap().to_owned();

    let created = call(json!({
        "action": "pin_create",
        "expected_revision": 0,
        "preview_hash": preview_hash,
        "root_id": app_a_id,
        "depth": 2,
        "relation_kinds": [],
        "note": "e2e bridge pin"
    }));
    assert_eq!(created["ok"], true, "{created}");
    let pin_id = created["result"]["created_pin_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(created["result"]["store"]["revision"], 1);

    let conflict = call(json!({
        "action": "pin_create",
        "expected_revision": 0,
        "preview_hash": preview_hash,
        "root_id": app_a_id,
        "depth": 2,
        "relation_kinds": []
    }));
    assert_eq!(
        conflict,
        json!({"ok":false,"code":"revision_conflict","current_revision":1})
    );

    let inspected = call(json!({"action":"pin_inspect","record_id":app_a_id}));
    assert_eq!(inspected["ok"], true, "{inspected}");
    assert_eq!(inspected["result"]["pinned"], true);

    let released = call(json!({
        "action": "pin_release",
        "expected_revision": 1,
        "pin_id": pin_id
    }));
    assert_eq!(released["ok"], true, "{released}");
    assert_eq!(released["result"]["deleted_history_records"], 0);
    assert_eq!(released["result"]["store"]["released_count"], 1);

    // 解除后历史归档与共享文件数量零减少。
    let apps_after = call(json!({"action":"apps_list","limit":20}));
    assert_eq!(apps_after["result"]["apps"].as_array().unwrap().len(), 2);
    assert_eq!(apps_after["result"]["global_shared_file_count"], 1);

    drop(bridge);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn archive_frontend_static_security_gates() {
    let compose = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/compose");
    let forbidden_literals = ["\"enable\"", "'enable'", "\"grant\"", "'grant'"];

    // 新增与 U05-C 关联的前端文件：零 "enable"/'enable'/"grant"/'grant' 且零内联 style=。
    for file in [
        "archive-page.tsx",
        "pin-preview-dialog.tsx",
        "archive-query.ts",
        "dependency-reading.tsx",
    ] {
        let source = fs::read_to_string(compose.join(file))
            .unwrap_or_else(|e| panic!("missing expected UI source {file}: {e}"));
        for lit in forbidden_literals {
            assert!(!source.contains(lit), "{file} must not contain {lit}");
        }
        assert!(
            !source.contains("style="),
            "{file} must keep style-src 'self' with zero inline style="
        );
    }

    let query_src = fs::read_to_string(compose.join("archive-query.ts")).unwrap();
    assert!(query_src.contains("archive-v1"));
    let dep_src = fs::read_to_string(compose.join("dependency-reading.tsx")).unwrap();
    assert!(dep_src.contains("/history/apps"));

    // 保留 filter-page.tsx / tag-page.tsx / storage-page.tsx 原安全门禁断言。
    for (file, required) in [
        ("filter-page.tsx", &["filter-apply", "Button", "Input", "Badge"][..]),
        ("tag-page.tsx", &["tag-apply"][..]),
        ("storage-page.tsx", &["storage-status", "Button", "Input", "Badge"][..]),
    ] {
        let source = fs::read_to_string(compose.join(file)).unwrap();
        for lit in forbidden_literals {
            assert!(!source.contains(lit), "{file} must not contain {lit}");
        }
        for token in required {
            assert!(source.contains(token), "{file} must contain {token}");
        }
    }
}
