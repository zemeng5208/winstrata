use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

use winstrata_core::OFFICIAL;
use winstrata_desktop::{
    Bridge, ClosePreference, Language, Preferences, Theme, format_tray_tip, observe_at,
    uninstall_official_gui,
};
use winstrata_service::{Endpoint, Service};

fn scratch(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "winstrata-{name}-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn bridge_rejects_incomplete_commands_and_reaps_slow_connections() {
    use std::time::{Duration, Instant};

    let root = scratch("incomplete");
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(root.join("prefs"), assets, root.join("state"), None).unwrap();
    let cookie = cookie_value(&first_page(&bridge));
    let body = r#"{"command":"set-theme","theme":"black-acrylic"}"#;
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    write!(stream, "POST /command HTTP/1.1\r\nCookie: winstrata_gui={cookie}\r\nContent-Length: {}\r\n\r\n{body}", body.len()+1).unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.is_empty(), "{response}");
    assert!(Preferences::load(&root.join("prefs")).unwrap().theme.is_none());

    let mut clients = Vec::new();
    for _ in 0..16 {
        let mut client = TcpStream::connect(bridge.address()).unwrap();
        client.write_all(b"GET /state HTTP/1.1\r\n").unwrap();
        clients.push(client);
    }
    let mut excess = TcpStream::connect(bridge.address()).unwrap();
    excess.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let closed = |socket: &mut TcpStream| match socket.read(&mut [0u8; 1]) {
        Ok(0) => true,
        Err(e) => matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted),
        _ => false,
    };
    assert!(closed(&mut excess));
    let now = Instant::now();
    drop(bridge);
    assert!(now.elapsed() < Duration::from_secs(1));
    for mut client in clients {
        client.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        assert!(closed(&mut client));
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn preferences_round_trip_and_reject_corruption() {
    let directory = scratch("gui");
    let _ = std::fs::remove_dir_all(&directory);
    let mut preferences = Preferences::default();
    assert!(preferences.theme.is_none());
    preferences.theme = Some(Theme::LiquidGlass);
    preferences.language = Some(Language::ZhCn);
    preferences.close = Some(ClosePreference::Tray);
    preferences.save(&directory).unwrap();
    let loaded = Preferences::load(&directory).unwrap();
    assert_eq!(loaded.theme, Some(Theme::LiquidGlass));
    assert_eq!(loaded.language, Some(Language::ZhCn));
    assert_eq!(loaded.close, Some(ClosePreference::Tray));
    std::fs::write(directory.join("gui.json"), b"{").unwrap();
    assert!(Preferences::load(&directory).is_err());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn bridge_persists_theme_and_rejects_driver_commands() {
    let root = scratch("bridge");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences.clone(), assets, locator.clone(), None).unwrap();
    let page = http(&bridge, "GET", &format!("/?token={}", bridge.token()), None, false);
    assert!(page.contains("200"), "{page}");
    let cookie = cookie(&page);
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"subscribe"}"#), false);
    assert!(denied.contains("403"), "{denied}");
    let theme = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-theme","theme":"black-acrylic"}"#),
        true,
    );
    assert!(theme.contains("200"), "{theme}");
    let stored = Preferences::load(&preferences).unwrap();
    assert_eq!(stored.theme, Some(Theme::BlackAcrylic));
    let state = http(&bridge, "GET", "/state", None, true);
    assert!(state.contains("black-acrylic"), "{state}");
    assert!(state.contains("not_windows") || state.contains("ordinary") || state.contains("not_configured"), "{state}");
    assert!(!locator.join("WinStrata").join("plugins").exists());
    drop(bridge);
    let _ = cookie;
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn filter_page_stays_idle_and_does_not_create_plugins_before_a_location() {
    let root = scratch("filter");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();
    let idle = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"filter-apply","payload":"{\"op\":\"show\"}"}"#),
        true,
    );
    assert!(idle.contains("200"), "{idle}");
    assert!(idle.contains("\"enabled\":false"), "{idle}");
    assert!(idle.contains("\"kept\":0"), "{idle}");
    assert!(idle.contains("\"avoided\":0"), "{idle}");
    assert!(!locator.join("WinStrata").join("plugins").exists());
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/compose/filter-page.tsx"),
    )
    .unwrap();
    assert!(source.contains("filter-apply"));
    assert!(!source.contains("\"enable\""));
    assert!(source.contains("Button"));
    assert!(source.contains("Input"));
    assert!(source.contains("Badge"));
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tag_page_stays_idle_and_does_not_create_plugins_before_a_location() {
    let root = scratch("tag");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();
    let idle = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"tag-apply","payload":"{\"kind\":\"event\",\"subject\":\"desk\"}"}"#),
        true,
    );
    assert!(idle.contains("200"), "{idle}");
    assert!(idle.contains("\"enabled\":false"), "{idle}");
    assert!(idle.contains("\"safety\":\"none\""), "{idle}");
    assert!(!locator.join("WinStrata").join("plugins").exists());
    let broken = http(
        &bridge,
        "POST",
        "/command",
        Some("{\"command\":\"tag-apply\",\"payload\":\"{\\\"kind\\\":\\\"event\\\"}\\n\"}"),
        true,
    );
    assert!(broken.contains("400"), "{broken}");
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"enable"}"#), true);
    assert!(denied.contains("403"), "{denied}");
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn storage_page_stays_idle_and_does_not_create_plugins_before_a_location() {
    let root = scratch("storage");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();
    let idle = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"storage-status"}"#),
        true,
    );
    assert!(idle.contains("200"), "{idle}");
    assert!(idle.contains("\"enabled\":false"), "{idle}");
    assert!(idle.contains("\"storage\":\"unavailable\""), "{idle}");
    assert!(!locator.join("WinStrata").join("plugins").exists());
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/compose/storage-page.tsx"),
    )
    .unwrap();
    assert!(source.contains("storage-status"));
    assert!(source.contains("storage-configure"));
    assert!(source.contains("storage-decline"));
    assert!(source.contains("storage-propose"));
    assert!(source.contains("storage-confirm"));
    assert!(!source.contains("\"enable\""));
    assert!(source.contains("Button"));
    assert!(source.contains("Input"));
    assert!(source.contains("Badge"));
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn script_page_stays_idle_and_does_not_create_plugins_before_a_location() {
    let root = scratch("script");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();
    let idle = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"script-workbench","payload":"{\"op\":\"empty\"}"}"#),
        true,
    );
    assert!(idle.contains("200"), "{idle}");
    assert!(idle.contains("\"enabled\":false"), "{idle}");
    assert!(idle.contains("\"presets\":0"), "{idle}");
    assert!(!locator.join("WinStrata").join("plugins").exists());
    let broken = http(
        &bridge,
        "POST",
        "/command",
        Some("{\"command\":\"script-workbench\",\"payload\":\"{\\\"op\\\":\\\"empty\\\"}\\n\"}"),
        true,
    );
    assert!(broken.contains("400"), "{broken}");
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"enable"}"#), true);
    assert!(denied.contains("403"), "{denied}");
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn gui_client_reads_status_without_taking_the_service() {
    let parent = scratch("observe");
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let endpoint = Endpoint::unique().unwrap();
    let mut service = Service::listen_catalog(endpoint).unwrap();
    let client = service.client_endpoint();
    let observed = observe_at(&parent, Some(&client));
    assert!(observed.service.contains("connected"), "{}", observed.service);
    assert!(observed.service.contains("idle"), "{}", observed.service);
    assert_eq!(observed.plugins.len(), OFFICIAL.len());
    assert!(observed.run.contains("stopped"), "{}", observed.run);
    service.shutdown();
    let after = observe_at(&parent, Some(&client));
    assert!(after.service.contains("unavailable"), "{}", after.service);
    assert!(uninstall_official_gui().is_err());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn pending_launch_is_saved_once_if_the_first_session_exits_before_the_next_poll() {
    let root = scratch("overlapping-windows");
    let locator = root.join("state");
    let storage = root.join("data");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&storage).unwrap();
    let mut owner = winstrata_core::Core::open_at(&locator, None).unwrap();
    owner.select_directory(&storage).unwrap();
    let log = storage.join(owner.current_user()).join("logs/desktop-startup.log");
    let start = || Bridge::start(root.join("prefs"), root.join("assets"), locator.clone(), None).unwrap();
    let blocked = |bridge: &Bridge| {
        let state = json_body(&http(bridge, "GET", "/state", None, true));
        assert_eq!(state["run"], "not_observed");
        assert_eq!(state["storage"], "unavailable: session_busy");
        assert_eq!(state["startup"]["status"], "pending");
        assert!(state["selectedRoot"].is_null());
        state
    };
    let closed_first = start();
    blocked(&closed_first);
    drop(closed_first);
    assert!(!log.exists(), "a busy workspace must not admit a second writer");

    let next = start();
    let first = blocked(&next);
    assert_eq!(blocked(&next)["startup"], first["startup"]);
    drop(owner);
    drop(next);
    let lines = std::fs::read_to_string(&log).unwrap();
    assert_eq!(lines.lines().count(), 1);
    let saved: serde_json::Value = serde_json::from_str(&lines).unwrap();
    let mut expected = first["startup"].clone();
    expected.as_object_mut().unwrap().remove("status");
    assert_eq!(saved, expected);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn desktop_exit_before_first_state_is_recorded_only_for_a_selected_workspace() {
    let root = scratch("closed-during-startup");
    let locator = root.join("state");
    let store = root.join("data");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&store).unwrap();
    let start = || Bridge::start(root.join("prefs"), root.join("assets"), locator.clone(), None).unwrap();
    drop(start());
    assert!(!locator.join("WinStrata/location.json").exists());
    assert!(!locator.join("WinStrata/logs").exists());
    let log = {
        let mut core = winstrata_core::Core::open_at(&locator, None).unwrap();
        core.select_directory(&store).unwrap();
        store.join(core.current_user()).join("logs/desktop-startup.log")
    };
    drop(start());
    let bridge = start();
    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["startup"]["status"], "saved");
    drop(bridge);
    let history = std::fs::read_to_string(log).unwrap();
    let records: Vec<serde_json::Value> = history.lines()
        .map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(records.len(), 2);
    assert!(records[0]["closedBeforeStateUs"].is_u64());
    assert!(records[0]["elapsedUs"].is_null());
    assert!(records[0]["peakRssKiB"].is_u64());
    assert!(records[1].get("closedBeforeStateUs").is_none());
    assert!(records[1]["elapsedUs"].is_u64());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bridge_checks_setup_inputs_and_keeps_an_encrypted_workspace_stopped_on_restart() {
    let root = scratch("retention-and-lock");
    let locator = root.join("state");
    let chosen = root.join("data");
    let watched = root.join("watched");
    for dir in [&locator, &chosen, &watched] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let start = || Bridge::start(root.join("prefs"), assets.clone(), locator.clone(), None).unwrap();
    let bridge = start();
    let send = |body: serde_json::Value, code: &str| {
        let reply = http(&bridge, "POST", "/command", Some(&body.to_string()), true);
        assert!(reply.starts_with(code), "{reply}");
    };
    use serde_json::json;
    let initial = json_body(&http(&bridge, "GET", "/state", None, true));
    assert!(initial["storageSummary"].is_null());
    assert_eq!(initial["startup"]["status"], "pending");
    assert!(!locator.join("WinStrata/logs").exists());
    assert!(initial["protection"].is_null());
    assert_eq!(initial["plugins"].as_array().unwrap().len(), OFFICIAL.len());
    for plugin in initial["plugins"].as_array().unwrap() {
        let fields = plugin.as_object().unwrap();
        let expected = ["id", "name", "plan", "kind", "phase", "availability", "enabled", "grants", "pending", "pid"];
        assert_eq!(fields.len(), expected.len(), "{plugin}");
        assert!(expected.iter().all(|&key| fields.contains_key(key)), "{plugin}");
        assert_eq!(plugin["availability"], "not_observed");
        assert!(plugin["pid"].is_null());
    }
    send(json!({"command":"choose-location","root":chosen}), "HTTP/1.1 200");
    let saved = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(saved["startup"]["status"], "saved");
    assert_eq!(saved["startup"]["elapsedUs"], initial["startup"]["elapsedUs"]);
    let log = chosen.join(saved["user"].as_str().unwrap()).join("logs/desktop-startup.log");
    send(json!({"command":"skip-onboarding","step":"plugins"}), "HTTP/1.1 200");
    send(json!({"command":"set-scope","roots":[]}), "HTTP/1.1 400");
    send(json!({"command":"set-scope","roots":[watched]}), "HTTP/1.1 200");
    send(json!({"command":"start-live"}), "HTTP/1.1 400");
    for days in [json!(0), json!(-1), json!(1.5), json!("30天"), json!(4294967296_u64)] {
        send(json!({"command":"confirm-retention","days":days}), "HTTP/1.1 400");
    }
    send(json!({"command":"confirm-retention","days":30}), "HTTP/1.1 200");
    send(json!({"command":"skip-onboarding","step":"boot"}), "HTTP/1.1 200");
    send(json!({"command":"enable-encryption","password":"test-only-key","autoLockSeconds":0}), "HTTP/1.1 200");
    send(json!({"command":"skip-onboarding","step":"mcp"}), "HTTP/1.1 200");
    send(json!({"command":"build-baseline"}), "HTTP/1.1 200");
    drop(bridge);

    let bridge = start();
    let reply = http(&bridge, "POST", "/command", Some(r#"{"command":"start-live"}"#), true);
    assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["onboarding"]["retentionDays"], 30);
    assert_eq!(state["protection"]["locked"], true);
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"self-usage"}"#), true);
    assert!(denied.starts_with("HTTP/1.1 403"), "{denied}");
    assert_eq!(state["run"], "stopped");
    assert_eq!(state["markers"], json!([]));
    assert_eq!(state["startup"]["status"], "saved");
    let again = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(again["startup"], state["startup"]);
    let history = std::fs::read_to_string(log).unwrap();
    assert_eq!(history.lines().count(), 2);
    for line in history.lines() {
        let record: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(record["version"], 1);
        assert!(record["startedUnixMs"].is_u64());
        assert!(record["elapsedUs"].is_u64());
        assert!(record["rssKiB"].as_u64().is_some_and(|n| n > 0));
        assert!(record["peakRssKiB"].as_u64().is_some_and(|n| n > 0));
        assert!(record["cpuUs"].is_u64());
        assert!(record.as_object().unwrap().values().all(|value| value.is_null() || value.is_u64()));
    }
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bridge_onboarding_keeps_scope_pause_history_and_loss_distinct() {
    let root = scratch("onboard");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    let chosen = root.join("chosen");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&chosen).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();
    let missing = http(
        &bridge,
        "POST",
        "/command",
        Some(&serde_json::json!({
            "command": "choose-location",
            "root": root.join("missing-parent").join("store"),
        }).to_string()),
        true,
    );
    assert!(missing.contains("400") || missing.contains("404"), "{missing}");
    let before = json_body(&http(&bridge, "GET", "/state", None, true));
    assert!(before["settings"]["monitoredRoots"].as_array().unwrap().is_empty(), "{before}");
    assert_eq!(before["onboarding"]["step"], "language");
    let located = http(
        &bridge,
        "POST",
        "/command",
        Some(&serde_json::json!({
            "command": "choose-location",
            "root": &chosen,
            "language": "en",
        }).to_string()),
        true,
    );
    assert!(located.contains("200"), "{located}");
    std::fs::write(chosen.join("keep.txt"), b"keep").unwrap();
    std::fs::write(root.join("secret.txt"), b"secret").unwrap();
    let rescue = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"opt-in","ids":["strata.rescue"]}"#),
        true,
    );
    assert!(rescue.contains("400"), "{rescue}");
    let opted = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"opt-in","ids":["strata.trace","strata.health"]}"#),
        true,
    );
    assert!(opted.contains("200"), "{opted}");
    let marked = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-rescue","enabled":true}"#),
        true,
    );
    assert!(marked.contains("200"), "{marked}");
    let scoped = http(
        &bridge,
        "POST",
        "/command",
        Some(&serde_json::json!({
            "command": "set-scope",
            "roots": [&chosen],
            "fileTypes": ["txt"],
            "watchProcesses": false,
        }).to_string()),
        true,
    );
    assert!(scoped.contains("200"), "{scoped}");
    let retention = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"confirm-retention","days":null}"#),
        true,
    );
    assert!(retention.contains("200"), "{retention}");
    let boot = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-boot","startAtLogin":false}"#),
        true,
    );
    assert!(boot.contains("200"), "{boot}");
    let weak = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"enable-encryption","password":"short","autoLockSeconds":0}"#),
        true,
    );
    assert!(weak.contains("400"), "{weak}");
    assert!(!weak.contains("short"), "{weak}");
    let sealed = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"enable-encryption","password":"correct-horse","autoLockSeconds":0}"#),
        true,
    );
    assert!(sealed.contains("200"), "{sealed}");
    let mcp = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-mcp","enabled":false}"#),
        true,
    );
    assert!(mcp.contains("200"), "{mcp}");
    let baseline = http(&bridge, "POST", "/command", Some(r#"{"command":"build-baseline"}"#), true);
    assert!(baseline.contains("200"), "{baseline}");
    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["onboarding"]["complete"], true, "{state}");
    assert_eq!(state["onboarding"]["baselineLabel"], "reconstructed", "{state}");
    assert_eq!(state["onboarding"]["scripts"], false, "{state}");
    assert_eq!(state["onboarding"]["automaticSnapshots"], false, "{state}");
    assert_eq!(state["onboarding"]["rescue"], true, "{state}");
    assert_eq!(state["settings"]["startAtLogin"], false, "{state}");
    assert!(state["onboarding"]["optedIn"].as_array().unwrap().iter().any(|id| id == "strata.trace"));
    assert!(!state["onboarding"]["optedIn"].as_array().unwrap().iter().any(|id| id == "strata.rescue"));
    assert!(state["plugins"].as_array().unwrap().iter().all(|plugin| plugin["enabled"] == false), "{state}");
    assert!(!state.to_string().contains("secret"));
    assert!(!state.to_string().contains("correct-horse"));
    let live = http(&bridge, "POST", "/command", Some(r#"{"command":"start-live"}"#), true);
    assert!(live.contains("200"), "{live}");
    let running = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(running["run"], "live", "{running}");
    assert_eq!(running["paused"], false, "{running}");
    // 勾选仅代表意愿。未获启用授权的健康插件在实时模式也不能被网页启动。
    let health = json_body(&http(&bridge, "POST", "/command", Some(r#"{"command":"health-query"}"#), true));
    assert_eq!(health["enabled"], false, "{health}");
    let collectors = running["collectors"].as_str().unwrap();
    assert!(collectors == "unsupported" || collectors == "ready", "{running}");
    let paused = http(&bridge, "POST", "/command", Some(r#"{"command":"pause"}"#), true);
    assert!(paused.contains("200"), "{paused}");
    let held = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(held["paused"], true, "{held}");
    assert!(held["markers"].as_array().unwrap().iter().any(|marker| {
        marker.as_object().is_some_and(|fields| fields.len() == 4)
            && marker["sequence"].is_u64()
            && marker["activity"] == "pause"
            && marker["reason"] == "paused"
            && marker["releaseDrivers"] == false
    }), "{held}");
    let resumed = http(&bridge, "POST", "/command", Some(r#"{"command":"resume"}"#), true);
    assert!(resumed.contains("200"), "{resumed}");
    let history = http(&bridge, "POST", "/command", Some(r#"{"command":"enter-history"}"#), true);
    assert!(history.contains("200"), "{history}");
    let archived = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(archived["run"], "history", "{archived}");
    assert_eq!(archived["drivers"], "not_configured", "{archived}");
    assert!(archived["markers"].as_array().unwrap().iter().any(|marker| {
        marker["activity"] == "history" && marker["releaseDrivers"] == true
    }), "{archived}");
    assert!(!archived["markers"].as_array().unwrap().iter().any(|marker| marker["activity"] == "loss"));
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"enable"}"#), true);
    assert!(denied.contains("403"), "{denied}");
    let started = http(&bridge, "POST", "/command", Some(r#"{"command":"start-live"}"#), true);
    assert!(started.contains("200"), "{started}");
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

fn json_body(response: &str) -> serde_json::Value {
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("");
    serde_json::from_str(body).unwrap_or_else(|error| panic!("{error}: {response}"))
}

#[test]
fn saved_history_requires_the_local_session_and_drops_expired_pages() {
    use serde_json::{Value, json};
    use winstrata_core::{CollectionScope, Core};

    let root = scratch("history-pages");
    let locator = root.join("state");
    let folder = root.join("data");
    let scope = root.join("watched");
    for dir in [&locator, &folder, &scope] {
        std::fs::create_dir_all(dir).unwrap();
    }
    {
        let mut core = Core::open_at(&locator, None).unwrap();
        core.choose_location(&folder, Some("en"), false).unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![scope],
            ..Default::default()
        }).unwrap();
        for step in ["retention", "boot"] {
            core.skip_onboarding(step).unwrap();
        }
        core.enable_onboarding_encryption("read-only-076", 0).unwrap();
        for step in ["mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        core.begin_live().unwrap();
        core.pause_monitoring().unwrap();
        core.resume_monitoring().unwrap();
        core.stop_monitoring().unwrap();
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(root.join("prefs"), assets, locator, None).unwrap();
    let post = |body: Value, cookie: bool| {
        http(&bridge, "POST", "/command", Some(&body.to_string()), cookie)
    };
    let history = |request: Value| {
        let response = post(json!({"command":"history-v1","request":request}), true);
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        json_body(&response)
    };
    let open = json!({"action":"open","text":"","limit":1,"kind":"mode"});
    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["protection"]["locked"], true);
    assert!(post(json!({"command":"history-v1","request":open}), false).starts_with("HTTP/1.1 403"));
    assert_eq!(history(open.clone()), json!({"ok":false,"code":"locked"}));
    assert!(post(json!({"command":"vault-unlock","password":"read-only-076"}), true).starts_with("HTTP/1.1 200"));
    for bad in [
        json!({"action":"open","text":"文".repeat(43),"limit":2}),
        json!({"action":"open","text":"","limit":0}),
        json!({"action":"open","text":"","limit":51}),
        json!({"action":"open","text":"","limit":2,"min_unix_ns":1}),
        json!({"action":"open","text":"","limit":2,"min_unix_ns":"1","max_unix_ns":"0"}),
        json!({"action":"open","text":"","limit":2,"max_unix_ns":"9223372036854775808"}),
        json!({"action":"open","text":"","limit":2,"root":folder}),
        json!({"action":"page","snapshot":"","step":"first"}),
        json!({"action":"events","snapshot":"0".repeat(32),"id":"x","step":{"next":""}}),
        json!({"action":"delete","id":"mode-1"}),
    ] {
        let response = post(json!({"command":"history-v1","request":bad}), true);
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    }
    let first = history(open.clone());
    let snap = &first["result"]["snapshot"];
    assert_eq!(snap.as_str().unwrap().len(), 32);
    assert_eq!(first["result"]["result"]["hits"][0]["id"], "mode-1");
    let next = history(json!({"action":"page","snapshot":snap,"step":{"next":first["result"]["next"]}}));
    assert_eq!(next["result"]["result"]["hits"][0]["id"], "mode-2");
    let detail = history(json!({"action":"detail","snapshot":snap,"id":"mode-2"}));
    assert_eq!(detail["result"]["profile"]["kind"], "mode");
    assert_eq!(detail["result"]["history"]["events"], json!([]));
    let gaps = history(json!({"action":"gaps","snapshot":snap,"step":"first"}));
    let gap = &gaps["result"]["events"][0];
    assert_eq!(gap["record"]["reason"], "paused");
    assert_eq!(gap["sequence"], "2");
    assert!(gap["time"]["unix_ns"].is_string());
    let more = history(json!({"action":"gaps","snapshot":snap,"step":{"next":gaps["result"]["next"]}}));
    assert_eq!(more["result"]["events"][0]["sequence"], "4");
    assert!(more["result"]["next"].is_null());
    let new = history(open);
    let token = &new["result"]["snapshot"];
    assert_eq!(history(json!({"action":"close","snapshot":snap}))["result"]["closed"], false);
    assert_eq!(history(json!({"action":"page","snapshot":snap,"step":"first"})),
        json!({"ok":false,"code":"expired"}));
    assert_eq!(history(json!({"action":"close","snapshot":token}))["result"]["closed"], true);
    assert_eq!(history(json!({"action":"detail","snapshot":token,"id":"mode-1"}))["code"], "expired");
    drop(bridge);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn vendored_shell_is_built_from_the_approved_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui");
    let source = std::fs::read_to_string(root.join("compose/shell.tsx")).unwrap();
    for required in [
        "white-acrylic",
        "black-acrylic",
        "liquid-glass",
        "AuthenticatedLayout",
        "liquidGlass",
        "FadeIn",
        "InkSwitch",
        "SignalReturn",
        "choose-location",
        "start-live",
        "enter-history",
        "strata.rescue",
    ] {
        assert!(source.contains(required), "{required}");
    }
    let stamp: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("dist/stamp.json")).unwrap())
            .unwrap();
    for item in stamp["files"].as_array().unwrap() {
        let path = root.join(item["path"].as_str().unwrap());
        let digest = sha256(&read_source(&path));
        assert_eq!(digest, item["sha256"].as_str().unwrap(), "{}", path.display());
    }
    let register: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("upstream.json")).unwrap()).unwrap();
    assert!(register["files"].as_array().unwrap().iter().any(|row| {
        row["repository"].as_str() == Some("satnaing/shadcn-admin")
    }));
    assert!(register["files"].as_array().unwrap().iter().any(|row| {
        row["repository"].as_str() == Some("kubai087/glasswork")
    }));
    assert!(register["files"].as_array().unwrap().iter().any(|row| {
        row["repository"].as_str() == Some("Subhan-code/Amicro--Micro-transitions-")
    }));
    for row in register["files"].as_array().unwrap() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(row["productPath"].as_str().unwrap());
        let digest = sha256(&read_source(&path));
        assert_eq!(digest, row["sha256"].as_str().unwrap(), "{}", path.display());
        if row["modifications"].as_str() == Some("none") {
            assert_eq!(row["sha256"], row["upstreamSha256"], "{}", path.display());
        } else {
            assert_ne!(row["sha256"], row["upstreamSha256"], "{}", path.display());
        }
    }
    let glass = std::fs::read(root.join("vendor/glasswork/glass.css")).unwrap();
    assert_eq!(glass, std::fs::read(root.join("dist/glass.css")).unwrap());
    let bundle = std::fs::read_to_string(root.join("dist/shell.js")).unwrap();
    assert_eq!(bundle.matches("react/cjs/react.production.js:").count(), 1);
    assert!(!root.join("static/shell.js").exists());
    assert!(!root.join("static/themes.css").exists());
    let workspace = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).unwrap();
    assert!(!workspace.to_ascii_lowercase().contains("fluent"));
    assert!(!workspace.to_ascii_lowercase().contains("astryx"));
    let moments = root.join("vendor/ui-moments");
    let moments_text = std::fs::read_to_string(moments.join("gallery/originals/index.html")).unwrap()
        + &std::fs::read_to_string(moments.join("gallery/loaders/originals.mjs")).unwrap()
        + &std::fs::read_to_string(moments.join("gallery/loaders/motifs.mjs")).unwrap();
    let lowered = moments_text.to_ascii_lowercase();
    assert!(!lowered.contains("fluentui"));
    assert!(!lowered.contains("astryx"));
    assert!(moments_text.contains("standalone:ink-switch"));
    assert!(moments_text.contains("signal-return"));
    let html = std::fs::read_to_string(moments.join("gallery/originals/index.html")).unwrap();
    let script = section(&html, "/* standalone:ink-switch-script */", "/* /standalone:ink-switch-script */");
    let mounted = std::fs::read_to_string(root.join("compose/ink-switch.js")).unwrap();
    assert!(
        normalize(&mounted).contains(&normalize(script.trim())),
        "ink switch script drifted"
    );
}

fn normalize(text: &str) -> String {
    text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
}

fn read_source(path: &std::path::Path) -> Vec<u8> {
    // 登记记录的是 LF 字节。Windows 检出可能把文本改成 CRLF。
    let bytes = std::fs::read(path).unwrap();
    if bytes.contains(&b'\r') {
        bytes.into_iter().filter(|byte| *byte != b'\r').collect()
    } else {
        bytes
    }
}

fn section(source: &str, start: &str, end: &str) -> String {
    let from = source.find(start).expect(start) + start.len();
    let to = source[from..].find(end).expect(end) + from;
    source[from..to].to_owned()
}

fn sha256(bytes: &[u8]) -> String {
    // 测试只核对登记，不引入新的摘要 crate。
    fn encode(input: &[u8]) -> [u8; 32] {
        // SHA-256，FIPS 180-4。
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut state = [
            0x6a09e667u32, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (input.len() as u64) * 8;
        let mut data = input.to_vec();
        data.push(0x80);
        while (data.len() % 64) != 56 {
            data.push(0);
        }
        data.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in data.chunks(64) {
            let mut words = [0u32; 64];
            for (index, word) in chunk.chunks(4).enumerate() {
                words[index] = u32::from_be_bytes(word.try_into().unwrap());
            }
            for index in 16..64 {
                let s0 = words[index - 15].rotate_right(7)
                    ^ words[index - 15].rotate_right(18)
                    ^ (words[index - 15] >> 3);
                let s1 = words[index - 2].rotate_right(17)
                    ^ words[index - 2].rotate_right(19)
                    ^ (words[index - 2] >> 10);
                words[index] = words[index - 16]
                    .wrapping_add(s0)
                    .wrapping_add(words[index - 7])
                    .wrapping_add(s1);
            }
            let mut value = state;
            for index in 0..64 {
                let s1 = value[4].rotate_right(6) ^ value[4].rotate_right(11) ^ value[4].rotate_right(25);
                let ch = (value[4] & value[5]) ^ (!value[4] & value[6]);
                let temp1 = value[7]
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[index])
                    .wrapping_add(words[index]);
                let s0 = value[0].rotate_right(2) ^ value[0].rotate_right(13) ^ value[0].rotate_right(22);
                let maj = (value[0] & value[1]) ^ (value[0] & value[2]) ^ (value[1] & value[2]);
                let temp2 = s0.wrapping_add(maj);
                value[7] = value[6];
                value[6] = value[5];
                value[5] = value[4];
                value[4] = value[3].wrapping_add(temp1);
                value[3] = value[2];
                value[2] = value[1];
                value[1] = value[0];
                value[0] = temp1.wrapping_add(temp2);
            }
            for index in 0..8 {
                state[index] = state[index].wrapping_add(value[index]);
            }
        }
        let mut out = [0u8; 32];
        for (index, word) in state.iter().enumerate() {
            out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
    encode(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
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
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap_or_else(|error| {
        let command = serde_json::from_str::<serde_json::Value>(body).ok();
        let verb = command.as_ref().and_then(|v| v["command"].as_str()).unwrap_or("");
        panic!("{method} {path} {verb} failed: {error}");
    });
    response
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

fn cookie(page: &str) -> String {
    cookie_value(page)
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

#[test]
fn tray_tip_shows_pending_storage_categories_and_keeps_files() {
    assert_eq!(format_tray_tip("not-json"), "WinStrata");
    assert_eq!(
        format_tray_tip(r#"{"capture":{"pending":false},"logs":{"pending":false}}"#),
        "WinStrata"
    );
    assert_eq!(
        format_tray_tip(r#"{"capture":{"pending":true},"logs":{"pending":false}}"#),
        "WinStrata — storage pending: capture"
    );
    assert_eq!(
        format_tray_tip(r#"{"capture":{"pending":false},"logs":{"pending":true}}"#),
        "WinStrata — storage pending: logs"
    );

    let root = scratch("tray-tip");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("locator");
    let storage = root.join("storage");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&storage).unwrap();
    let user = {
        let mut core = winstrata_core::Core::open_at(&locator, None).unwrap();
        core.select_directory(&storage).unwrap();
        core.append_saved_log("probe.log", b"retained-log-bytes\n")
            .unwrap();
        core.configure_storage(1, 1, 1, 1).unwrap();
        core.current_user().to_owned()
    };
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();
    let status = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"storage-status"}"#),
        true,
    );
    let body = status.split("\r\n\r\n").nth(1).unwrap_or("");
    assert_eq!(format_tray_tip(body), "WinStrata — storage pending: logs");
    assert!(storage.join(user).join("logs/probe.log").is_file());
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(windows)]
static WINDOW_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(windows)]
struct WindowThreadGuard {
    thread: Option<std::thread::JoinHandle<()>>,
    address: std::net::SocketAddr,
    token: String,
}

#[cfg(windows)]
impl WindowThreadGuard {
    fn spawn(bridge: &Bridge) -> Self {
        let address = bridge.address();
        let token = bridge.token().to_owned();
        let url = format!("http://{address}/?token={token}");
        let window_token = token.clone();
        let action = bridge.action();
        let thread = std::thread::spawn(move || {
            winstrata_desktop::run_window(&url, &window_token, action);
        });
        Self {
            thread: Some(thread),
            address,
            token,
        }
    }

    fn is_finished(&self) -> bool {
        self.thread
            .as_ref()
            .is_none_or(std::thread::JoinHandle::is_finished)
    }

    fn join(mut self) -> std::thread::Result<()> {
        match self.thread.take() {
            Some(thread) => thread.join(),
            None => Ok(()),
        }
    }
}

#[cfg(windows)]
impl Drop for WindowThreadGuard {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        if !thread.is_finished() {
            // 仅在提前 panic 展开时自动请求退出并回收窗口与 WebView2 进程树，绝不二次 panic。
            for body in [
                r#"{"command":"set-close","close":"exit"}"#,
                r#"{"command":"window-close-click"}"#,
            ] {
                if let Ok(mut stream) =
                    TcpStream::connect_timeout(&self.address, std::time::Duration::from_secs(2))
                {
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
                    let request = format!(
                        "POST /command HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCookie: winstrata_gui={}\r\nConnection: close\r\n\r\n{body}",
                        body.len(),
                        self.token
                    );
                    if stream.write_all(request.as_bytes()).is_ok() {
                        let mut sink = [0u8; 256];
                        let _ = stream.read(&mut sink);
                    }
                }
            }
            let _ = winstrata_desktop::close_current_window();
        }
        let _ = thread.join();
    }
}

#[cfg(windows)]
#[test]
fn windows_official_window_attaches_webview2_resizes_hides_to_tray_and_quits() {
    let _window_guard = WINDOW_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use winstrata_desktop::{
        close_current_window, current_window_visible, last_window_snapshot, loader_present,
        resize_current_window, restore_current_window,
    };

    assert!(loader_present(), "WebView2Loader.dll was not discovered");
    let root = scratch("win-host");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("locator");
    let storage = root.join("storage");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&storage).unwrap();
    let user = {
        let mut core = winstrata_core::Core::open_at(&locator, None).unwrap();
        core.select_directory(&storage).unwrap();
        core.append_saved_log("probe.log", b"tray-keeps-this-log\n")
            .unwrap();
        core.configure_storage(1, 1, 1, 1).unwrap();
        core.current_user().to_owned()
    };
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();
    let set_tray = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-close","close":"tray"}"#),
        true,
    );
    assert!(set_tray.contains("200"), "{set_tray}");

    let profiles = || {
        let prefix = format!("winstrata-official-gui-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir()).unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| entry.path())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let existing = profiles();
    let log = storage.join(&user).join("logs/desktop-startup.log");
    assert!(!log.exists());
    let thread = WindowThreadGuard::spawn(&bridge);

    let started = std::time::Instant::now();
    let deadline = started + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        if last_window_snapshot().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        last_window_snapshot().0,
        "WebView2 controller did not attach within 10s (window thread finished: {})",
        thread.is_finished()
    );
    let _ = writeln!(std::io::stderr(), "WebView2 attachment observed after {:?}", started.elapsed());
    // 不代替 WebView 发状态请求。真实页面完成认证和首次读状态后才会写启动记录。
    let added = profiles().difference(&existing).cloned().collect::<Vec<_>>();
    assert_eq!(added.len(), 1, "the window must have a dedicated profile");
    let ready = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let sample = loop {
        if let Ok(line) = std::fs::read_to_string(&log)
            && let Ok(row) = serde_json::from_str::<serde_json::Value>(&line)
        {
            break row;
        }
        assert!(std::time::Instant::now() < ready, "WebView2 did not load the official state");
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert!(sample["elapsedUs"].is_u64() && sample["rssKiB"].as_u64().is_some_and(|v| v > 0));
    let _ = writeln!(std::io::stderr(), "WebView2 launch counters {sample}");
    assert!(resize_current_window(480, 700));
    let wait_visible = |visible| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if current_window_visible() == Some(visible) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(current_window_visible(), Some(visible));
    };
    assert!(close_current_window());
    wait_visible(false);
    assert_eq!(
        last_window_snapshot().1,
        "WinStrata — storage pending: logs"
    );
    assert!(storage.join(&user).join("logs/probe.log").is_file());

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
        WM_LBUTTONUP, WM_MOUSEMOVE,
    };
    // 只给本测试进程的窗口同步发送托盘通知。消息处理完毕后再断言窗口状态。
    let class = "WinStrataOfficialGui\0".encode_utf16().collect::<Vec<_>>();
    let mut hwnd = std::ptr::null_mut();
    loop {
        hwnd =
            unsafe { FindWindowExW(std::ptr::null_mut(), hwnd, class.as_ptr(), std::ptr::null()) };
        assert!(!hwnd.is_null(), "test window not found");
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == std::process::id() {
            break;
        }
    }
    let notify = |wparam, lparam: u32| {
        let handled = unsafe {
            SendMessageTimeoutW(
                hwnd,
                0x8001,
                wparam,
                lparam as isize,
                SMTO_ABORTIFHUNG,
                5000,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(handled, 0);
    };
    notify(1, WM_MOUSEMOVE);
    assert_eq!(current_window_visible(), Some(false));
    notify(0, (1 << 16) | WM_MOUSEMOVE);
    assert_eq!(current_window_visible(), Some(false));
    assert!(restore_current_window());
    wait_visible(true);

    let quiet = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"storage-configure","capture_first":1,"capture_repeat":1,"log_first":1048576,"log_repeat":1048576}"#,
        ),
        true,
    );
    assert!(quiet.contains("200"), "{quiet}");
    assert!(close_current_window());
    wait_visible(false);
    assert_eq!(last_window_snapshot().1, "WinStrata");
    notify(0, (1 << 16) | WM_LBUTTONUP);
    wait_visible(true);
    assert!(storage.join(user).join("logs/probe.log").is_file());

    let set_exit = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-close","close":"exit"}"#),
        true,
    );
    assert!(set_exit.contains("200"), "{set_exit}");
    assert!(close_current_window());
    thread.join().unwrap();
    assert_eq!(last_window_snapshot(), (false, "WinStrata".to_owned()));
    assert!(!added[0].try_exists().unwrap(), "WebView2 profile still present after exit");
    drop(bridge);
    assert_eq!(std::fs::read_to_string(log).unwrap().lines().count(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn language_selection_persists_across_set_language_and_choose_location() {
    let root = scratch("lang-persist");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    let chosen = root.join("chosen");
    std::fs::create_dir_all(&locator).unwrap();
    std::fs::create_dir_all(&chosen).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences.clone(), assets, locator, None).unwrap();

    let shell_css = http(&bridge, "GET", "/shell.css", None, true);
    assert!(shell_css.contains("200") && shell_css.contains("text/css"), "{shell_css}");
    let moments_css = http(&bridge, "GET", "/moments.css", None, true);
    assert!(
        moments_css.contains("200") && moments_css.contains("text/css"),
        "{moments_css}"
    );

    let initial = json_body(&http(&bridge, "GET", "/state", None, true));
    assert!(initial["systemLocale"].is_string(), "{initial}");
    assert!(initial["language"].is_null(), "{initial}");

    let set_zh = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-language","language":"zh-CN"}"#),
        true,
    );
    assert!(set_zh.contains("200"), "{set_zh}");
    let after_zh = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(after_zh["language"], "zh-CN");
    assert_eq!(
        Preferences::load(&preferences).unwrap().language,
        Some(Language::ZhCn)
    );

    let set_en = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-language","language":"en"}"#),
        true,
    );
    assert!(set_en.contains("200"), "{set_en}");
    let after_en = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(after_en["language"], "en");
    assert_eq!(
        Preferences::load(&preferences).unwrap().language,
        Some(Language::En)
    );

    let located = http(
        &bridge,
        "POST",
        "/command",
        Some(
            &serde_json::json!({
                "command": "choose-location",
                "root": &chosen,
                "language": "zh-CN",
            })
            .to_string(),
        ),
        true,
    );
    assert!(located.contains("200"), "{located}");
    let after_choose = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(after_choose["language"], "zh-CN");
    assert_eq!(after_choose["onboarding"]["language"], "zh-CN");
    assert_eq!(
        Preferences::load(&preferences).unwrap().language,
        Some(Language::ZhCn)
    );

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn dashboard_layout_persists_and_resets() {
    let root = scratch("dashboard-layout");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences.clone(), assets, locator, None).unwrap();

    let invalid_density = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"set-dashboard","layout":{"widgets":["overview"],"hidden":[],"density":"huge","refreshMs":2000}}"#,
        ),
        true,
    );
    assert!(invalid_density.contains("400"), "{invalid_density}");

    let invalid_refresh = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"set-dashboard","layout":{"widgets":["overview"],"hidden":[],"density":"compact","refreshMs":1234}}"#,
        ),
        true,
    );
    assert!(invalid_refresh.contains("400"), "{invalid_refresh}");

    let saved = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"set-dashboard","layout":{"widgets":["overview","resources"],"hidden":["quick-actions"],"density":"compact","refreshMs":2000}}"#,
        ),
        true,
    );
    assert!(saved.contains("200"), "{saved}");

    let state_after_save = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state_after_save["dashboard"]["density"], "compact");
    assert_eq!(state_after_save["dashboard"]["refreshMs"], 2000);
    assert_eq!(
        state_after_save["dashboard"]["widgets"],
        serde_json::json!(["overview", "resources"])
    );
    assert_eq!(
        Preferences::load(&preferences)
            .unwrap()
            .dashboard
            .unwrap()
            .density,
        "compact"
    );

    let reset = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"reset-dashboard"}"#),
        true,
    );
    assert!(reset.contains("200"), "{reset}");
    let state_after_reset = json_body(&http(&bridge, "GET", "/state", None, true));
    assert!(state_after_reset["dashboard"].is_null(), "{state_after_reset}");
    assert!(Preferences::load(&preferences).unwrap().dashboard.is_none());

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_plugin_queries_stay_idle_before_location() {
    let root = scratch("idle-queries");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();

    for (command, capability) in [
        ("disk-query", "disk.observe"),
        ("net-query", "net.observe"),
        ("health-query", "health.status"),
        ("budget-query", "budget.status"),
    ] {
        let body = serde_json::json!({
            "command": command,
            "capability": capability,
            "payload": "{}",
        })
        .to_string();
        let response = http(&bridge, "POST", "/command", Some(&body), true);
        assert!(response.contains("200"), "{command}: {response}");
        let parsed = json_body(&response);
        assert_eq!(parsed["enabled"], false, "{command}: {parsed}");
    }

    for command in ["net-stats-status", "net-save-stats"] {
        let body = serde_json::json!({"command":command, "pid":1}).to_string();
        let response = http(&bridge, "POST", "/command", Some(&body), true);
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    }

    for (command, capability, payload) in [
        ("net-query", "net.discover", r#"{"action":"start"}"#),
        ("net-query", "net.policy", r#"{"mode":"tagged_only"}"#),
        ("disk-query", "disk.observe", r#"{"persist":true}"#),
        ("budget-query", "budget.regulate", "rss=1"),
    ] {
        let body = serde_json::json!({
            "command": command, "capability": capability, "payload": payload,
        });
        let response = http(&bridge, "POST", "/command", Some(&body.to_string()), true);
        assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    }

    assert!(
        !locator.join("WinStrata").join("plugins").exists(),
        "querying unconfigured plugins must not create locator/WinStrata/plugins"
    );

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn index_html_keeps_strict_csp_without_unsafe_inline_and_links_external_css() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let html = std::fs::read_to_string(root.join("packages/ui/dist/index.html")).unwrap();
    assert!(html.contains("style-src 'self'"), "{html}");
    assert!(!html.contains("'unsafe-inline'"), "{html}");
    assert!(html.contains("./shell.css"), "{html}");
    assert!(root.join("packages/ui/dist/shell.css").is_file());
    assert!(root.join("packages/ui/dist/moments.css").is_file());
    let css = std::fs::read_to_string(root.join("packages/ui/dist/shell.css")).unwrap();
    assert!(css.contains("html:has(> body[data-scroll-locked])"));
    let bundle = std::fs::read_to_string(root.join("packages/ui/dist/shell.js")).unwrap();
    assert!(bundle.contains("data-scroll-locked"));
    assert!(!bundle.contains(".with-scroll-bars-hidden {"));

    let moments_src = std::fs::read_to_string(root.join("packages/ui/compose/moments.tsx")).unwrap();
    assert!(moments_src.contains("./moments.css"), "{moments_src}");
    assert!(!moments_src.contains("<style>"), "{moments_src}");
}

#[test]
fn layout_css_compiles_sidebar_width_utilities() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let layout = std::fs::read_to_string(root.join("packages/ui/dist/layout.css")).unwrap();
    assert!(
        layout.contains("--sidebar-width"),
        "layout.css must include compiled Tailwind v4 sidebar-width utilities (ERR-033)"
    );
    assert!(
        layout.contains("sidebar-width-icon"),
        "layout.css must include compiled collapsed sidebar-width-icon utilities (ERR-033)"
    );
}

#[test]
fn ui_style_persists_validates_and_window_commands_respond() {
    let root = scratch("ui-style");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences.clone(), assets, locator, None).unwrap();

    let invalid = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"set-ui-style","style":{"titlebar":"1C","sidebar":"2C","whitePreset":"3C","blackPreset":"4C","glassPreset":"5C","card":"6C","table":"7C","controls":"8A","backdrop":"desktop","entrance":"fade-in","hover":"card-hover","switchStyle":"ink-switch","confirmStyle":"dialog","loader":"signal-return","radiusPx":99,"blurPx":18,"opacityPct":68}}"#,
        ),
        true,
    );
    assert!(invalid.contains("400"), "{invalid}");

    let saved = http(
        &bridge,
        "POST",
        "/command",
        Some(
            r#"{"command":"set-ui-style","style":{"titlebar":"1B","sidebar":"2A","whitePreset":"3B","blackPreset":"4B","glassPreset":"5B","card":"6B","table":"7B","controls":"8B","backdrop":"aurora","entrance":"zoom-in","hover":"tilt-card","switchStyle":"switch","confirmStyle":"hold-to-confirm","loader":"tide-ring","radiusPx":16,"blurPx":20,"opacityPct":72}}"#,
        ),
        true,
    );
    assert!(saved.contains("200"), "{saved}");

    let after = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(after["uiStyle"]["titlebar"], "1B");
    assert_eq!(after["uiStyle"]["loader"], "tide-ring");
    assert_eq!(
        Preferences::load(&preferences)
            .unwrap()
            .ui_style
            .unwrap()
            .confirm_style,
        "hold-to-confirm"
    );

    for cmd in ["window-minimize", "window-toggle-maximize", "window-drag"] {
        let body = serde_json::json!({ "command": cmd }).to_string();
        let res = http(&bridge, "POST", "/command", Some(&body), true);
        assert!(res.contains("200"), "{cmd}: {res}");
    }

    let reset = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"reset-ui-style"}"#),
        true,
    );
    assert!(reset.contains("200"), "{reset}");
    let after_reset = json_body(&http(&bridge, "GET", "/state", None, true));
    assert!(after_reset["uiStyle"].is_null(), "{after_reset}");

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn self_usage_only_reads_own_tree_and_requires_comparable_samples() {
    let root = scratch("self-usage");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(root.join("prefs"), assets, locator.clone(), None).unwrap();
    let query = r#"{"command":"self-usage"}"#;
    for (body, auth) in [(r#"{"command":"self-usage","pid":1}"#, true), (query, false)] {
        let reply = http(&bridge, "POST", "/command", Some(body), auth);
        assert!(reply.contains("403"), "{reply}");
    }
    let read = || json_body(&http(&bridge, "POST", "/command", Some(query), true));
    let first = read();
    let host = &first["rows"][0];
    assert_eq!(host["host"], true, "{first}");
    assert_eq!(host["pid"], std::process::id());
    assert!(first["gaps"].is_number());
    assert_eq!(first["shared"], serde_json::json!([]));
    for key in ["cores", "writeBps", "plugin"] {
        assert!(host.get(key).is_some_and(|v| v.is_null()), "{host}");
    }

    std::thread::sleep(std::time::Duration::from_millis(150));
    let next = read();
    for key in ["cores", "cpuUs", "rssKiB", "readBytes", "writeBytes", "writeBps"] {
        assert!(next["rows"][0][key].is_number(), "{key}: {next}");
    }
    assert!(std::fs::read_dir(&locator).unwrap().next().is_none());
    drop(bridge);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn process_query_returns_live_groups_without_touching_workspace() {
    let root = scratch("process-query");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator.clone(), None).unwrap();

    let denied = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"process-query","extra":true}"#),
        true,
    );
    assert!(denied.contains("403"), "{denied}");

    let first = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"process-query"}"#),
        true,
    );
    assert!(first.contains("200"), "{first}");
    let body = json_body(&first);
    assert_eq!(body["ok"], true, "{body}");
    assert!(body["totalProcesses"].as_u64().unwrap_or(0) > 0, "{body}");
    assert!(body["logicalCpus"].as_u64().unwrap_or(0) >= 1, "{body}");
    assert!(
        body["groups"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{body}"
    );
    assert!(
        body["processes"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{body}"
    );

    std::thread::sleep(std::time::Duration::from_millis(80));
    let second = json_body(&http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"process-query"}"#),
        true,
    ));
    assert_eq!(second["ok"], true, "{second}");
    assert!(second["elapsedMs"].as_u64().is_some(), "{second}");
    assert!(second["elevatedCount"].as_u64().is_some(), "{second}");
    assert!(second["flaggedCount"].as_u64().is_some(), "{second}");
    assert!(second["wow64Count"].as_u64().is_some(), "{second}");
    assert!(second["session0Count"].as_u64().is_some(), "{second}");
    let first_proc = &second["processes"][0];
    assert!(first_proc["arch"].as_str().is_some(), "{first_proc}");
    assert!(first_proc["integrity"].as_str().is_some(), "{first_proc}");
    assert!(first_proc["pathZone"].as_str().is_some(), "{first_proc}");
    assert!(first_proc["auditFlags"].is_array(), "{first_proc}");
    let first_group = &second["groups"][0];
    assert!(first_group["pathZone"].as_str().is_some(), "{first_group}");
    assert!(first_group["archSummary"].as_str().is_some(), "{first_group}");
    assert!(first_group["auditFlags"].is_array(), "{first_group}");

    let state = json_body(&http(&bridge, "GET", "/state", None, true));
    assert_eq!(state["compression"]["algorithm"], "zstd-1.6+dict-v1", "{state}");
    assert_eq!(state["compression"]["level"], 6, "{state}");

    assert!(
        !locator.join("WinStrata").join("plugins").exists(),
        "read-only process-query must not create workspace plugin directories"
    );

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bridge_responses_disable_webview_http_cache() {
    let root = scratch("no-cache-headers");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();

    let assert_no_cache = |label: &str, response: &str, expected_status: &str| {
        let headers = response.split("\r\n\r\n").next().unwrap_or("");
        assert!(
            headers.starts_with(expected_status),
            "{label}: unexpected status line in {headers}"
        );
        assert!(
            headers.contains("Cache-Control: no-store"),
            "{label}: missing Cache-Control: no-store in {headers}"
        );
        assert!(
            headers.contains("Pragma: no-cache"),
            "{label}: missing Pragma: no-cache in {headers}"
        );
    };

    let page = first_page(&bridge);
    assert_no_cache("GET /", &page, "HTTP/1.1 200 OK");
    let state = http(&bridge, "GET", "/state", None, true);
    assert_no_cache("GET /state", &state, "HTTP/1.1 200 OK");
    let command = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-theme","theme":"black-acrylic"}"#),
        true,
    );
    assert_no_cache("POST /command", &command, "HTTP/1.1 200 OK");
    let asset = http(&bridge, "GET", "/shell.js", None, true);
    assert_no_cache("GET /shell.js", &asset, "HTTP/1.1 200 OK");
    let denied = http(&bridge, "POST", "/command", Some(r#"{"command":"subscribe"}"#), true);
    assert_no_cache("403 /command", &denied, "HTTP/1.1 403 Forbidden");

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reload_plugin_rejects_rescue_and_malformed_requests() {
    let root = scratch("reload-plugin-guards");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("state");
    std::fs::create_dir_all(&locator).unwrap();
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();

    for payload in [
        r#"{"command":"reload-plugin","plugin":"strata.rescue"}"#,
        r#"{"command":"reload-plugin","plugin":"unknown.plugin"}"#,
        r#"{"command":"reload-plugin"}"#,
        r#"{"command":"reload-plugin","plugin":"strata.pulse","extra":true}"#,
        r#"{"command":"reload-plugin","plugin":"strata.pulse"}"#,
        r#"{"command":"script-workbench","payload":"{\"op\":\"hot-reload\"}"}"#,
    ] {
        let reply = http(&bridge, "POST", "/command", Some(payload), true);
        assert!(reply.starts_with("HTTP/1.1 403"), "{payload}: {reply}");
    }

    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[test]
fn windows_webview2_live_polling_bounds_cache_writes_and_host_reads() {
    use winstrata_desktop::{
        close_current_window, current_window_visible, last_window_snapshot, loader_present,
    };

    let _window_guard = WINDOW_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert!(loader_present(), "WebView2Loader.dll was not discovered");

    fn snapshot_dir(
        root: &Path,
        current: &Path,
        out: &mut std::collections::BTreeMap<String, (u64, Option<std::time::SystemTime>)>,
    ) {
        let entries = std::fs::read_dir(current).expect("read WebView2 HTTP cache");
        for entry in entries {
            let entry = entry.expect("enumerate WebView2 HTTP cache");
            let path = entry.path();
            let meta = entry.metadata().expect("read WebView2 cache file metadata");
            if meta.is_dir() {
                snapshot_dir(root, &path, out);
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, (meta.len(), Some(meta.modified().expect("cache modification time"))));
            }
        }
    }

    fn cache_snapshot(
        dir: &Path,
    ) -> std::collections::BTreeMap<String, (u64, Option<std::time::SystemTime>)> {
        let mut out = std::collections::BTreeMap::new();
        if dir.try_exists().expect("query WebView2 HTTP cache") {
            snapshot_dir(dir, dir, &mut out);
        }
        out
    }

    fn snapshot_total(
        snap: &std::collections::BTreeMap<String, (u64, Option<std::time::SystemTime>)>,
    ) -> u64 {
        snap.values()
            .fold(0u64, |acc, (len, _)| acc.saturating_add(*len))
    }

    fn current_process_read_bytes() -> u64 {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetProcessIoCounters, IO_COUNTERS,
        };
        let mut counters = unsafe { std::mem::zeroed::<IO_COUNTERS>() };
        let ok = unsafe { GetProcessIoCounters(GetCurrentProcess(), &mut counters) };
        assert_ne!(ok, 0, "GetProcessIoCounters failed");
        counters.ReadTransferCount
    }

    let root = scratch("win-live-poll-bounds");
    let _ = std::fs::remove_dir_all(&root);
    let preferences = root.join("prefs");
    let locator = root.join("locator");
    let storage = root.join("storage");
    let watched = root.join("watched");
    for dir in [&locator, &storage, &watched] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let user = {
        let mut core = winstrata_core::Core::open_at(&locator, None).unwrap();
        core.choose_location(&storage, Some("en"), false).unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(winstrata_core::CollectionScope {
            roots: vec![watched],
            ..Default::default()
        })
        .unwrap();
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        core.begin_live().unwrap();
        core.pause_monitoring().unwrap();
        core.resume_monitoring().unwrap();
        core.stop_monitoring().unwrap();
        assert!(
            core.onboarding().unwrap().marker_count > 0,
            "workspace must have persisted markers so Core::markers() exercises journal caching"
        );
        core.current_user().to_owned()
    };

    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
    let bridge = Bridge::start(preferences, assets, locator, None).unwrap();
    let set_exit = http(
        &bridge,
        "POST",
        "/command",
        Some(r#"{"command":"set-close","close":"exit"}"#),
        true,
    );
    assert!(set_exit.contains("200"), "{set_exit}");

    let profiles = || {
        let prefix = format!("winstrata-official-gui-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| entry.path())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let existing = profiles();
    let log = storage.join(&user).join("logs/desktop-startup.log");
    let thread = WindowThreadGuard::spawn(&bridge);

    let started = std::time::Instant::now();
    let deadline = started + std::time::Duration::from_secs(10);
    // Serialize against any stale SNAPSHOT.0 == true left behind by an earlier window test:
    // require this run's new profile directory AND live window handle before checking readiness.
    let added = loop {
        let found = profiles().difference(&existing).cloned().collect::<Vec<_>>();
        if found.len() == 1 && current_window_visible().is_some() && last_window_snapshot().0 {
            break found;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "WebView2 window/profile did not appear within 10s (profiles: {}, window visible: {:?}, thread finished: {})",
            found.len(),
            current_window_visible(),
            thread.is_finished()
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let ready = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !log.is_file() || !last_window_snapshot().0 {
        assert!(
            std::time::Instant::now() < ready,
            "WebView2 did not load the official state (attached: {}, log exists: {})",
            last_window_snapshot().0,
            log.is_file()
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    // Let initial page load settle (~3 s), then measure steady-state polling over 5 s (~8 s total).
    std::thread::sleep(std::time::Duration::from_secs(3));
    let cache_dir = added[0]
        .join("EBWebView")
        .join("Default")
        .join("Cache")
        .join("Cache_Data");
    let cache_snap_before = cache_snapshot(&cache_dir);
    let cache_before = snapshot_total(&cache_snap_before);
    let reads_before = current_process_read_bytes();
    std::thread::sleep(std::time::Duration::from_secs(5));
    let read_delta = current_process_read_bytes().saturating_sub(reads_before);
    let cache_snap_after = cache_snapshot(&cache_dir);
    let cache_after = snapshot_total(&cache_snap_after);
    let cache_delta = cache_after.saturating_sub(cache_before);
    let mut changed_data_files = Vec::new();
    let all_names: std::collections::BTreeSet<&str> = cache_snap_before
        .keys()
        .chain(cache_snap_after.keys())
        .map(String::as_str)
        .collect();
    for name in all_names {
        let leaf = Path::new(name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(name);
        if leaf.starts_with("data_") && cache_snap_before.get(name) != cache_snap_after.get(name) {
            changed_data_files.push(format!(
                "{name} ({:?} -> {:?})",
                cache_snap_before.get(name).map(|(len, _)| *len),
                cache_snap_after.get(name).map(|(len, _)| *len),
            ));
        }
    }
    let _ = writeln!(
        std::io::stderr(),
        "WebView2 live poll bounds: cache_before={cache_before} cache_after={cache_after} cache_delta={cache_delta} changed_data={changed_data_files:?} read_delta_5s={read_delta}"
    );
    let _ = writeln!(
        std::io::stderr(),
        "WebView2 Cache_Data before: {cache_snap_before:?}"
    );
    let _ = writeln!(
        std::io::stderr(),
        "WebView2 Cache_Data after: {cache_snap_after:?}"
    );
    assert!(close_current_window());
    thread.join().unwrap();
    assert_eq!(last_window_snapshot(), (false, "WinStrata".to_owned()));
    let profile_cleaned = !added[0].try_exists().unwrap();
    drop(bridge);
    let _ = std::fs::remove_dir_all(&root);
    assert!(profile_cleaned, "WebView2 profile still present after exit");
    assert!(
        cache_before < 512 * 1024 && cache_after < 512 * 1024,
        "WebView2 HTTP cache exceeded the original 512 KiB limit ({cache_before} -> {cache_after} bytes)"
    );
    assert!(
        cache_delta <= 16 * 1024,
        "WebView2 HTTP cache grew by {cache_delta} bytes during 5s steady-state polling (> 16 KiB)"
    );
    assert!(
        changed_data_files.is_empty(),
        "WebView2 Cache_Data data_* files mutated during 5s steady-state polling: {changed_data_files:?}"
    );
    assert!(
        read_delta < 2 * 1024 * 1024,
        "host steady-state ReadTransferCount delta was {read_delta} bytes over 5s (>= 2 MiB)"
    );
}
