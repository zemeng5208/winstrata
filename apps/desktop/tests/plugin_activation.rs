//! 在独立工作区使用本次构建的真实插件，验证桌面桥接发布的状态与会话生命周期。
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winstrata_core::{CollectionScope, Core};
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
            "winstrata-activation-{}-{stamp}-{seq}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        for dir in ["state", "data", "scope"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        Self(root)
    }

    fn core(&self) -> Core {
        Core::open_at(&self.0.join("state"), None).unwrap()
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

    fn select(&self, ids: &[&str]) {
        let mut core = self.core();
        core.choose_location(&self.0.join("data"), Some("en"), false)
            .unwrap();
        core.opt_in(&ids.iter().map(|id| id.to_string()).collect::<Vec<_>>())
            .unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![self.0.join("scope")],
            ..CollectionScope::default()
        })
        .unwrap();
        core.build_baseline().unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Cargo 的测试程序可位于 deps 或 build/<crate>/<hash>/out。将本次构建的真实
// 可执行文件复制到独立测试目录，按正常产品的“同目录”规则寻找运行时。
fn in_isolated_layout(test: &str) -> bool {
    let exe = std::env::current_exe().unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;
    if exe.file_stem().unwrap() == "monitor-integration-test" {
        return true;
    }
    let root = Fixture::new();
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_winstrata-desktop"))
        .parent()
        .unwrap();
    let child = root.0.join(format!("monitor-integration-test{suffix}"));
    fs::copy(&exe, &child).unwrap();
    for program in [
        "runtime",
        "strata-process",
        "strata-apps",
        "strata-dependency",
        "strata-security",
        "strata-services",
        "strata-startup",
        "strata-health",
        "strata-budget",
        "strata-disk",
        "strata-net",
        "strata-filter",
        "strata-script",
        "strata-pulse",
        "strata-tag",
        "strata-storage",
        "strata-trust",
        "strata-update",
        "strata-snapshot",
        "strata-rules",
        "strata-timeline",
        "strata-mcp",
    ] {
        let name = format!("winstrata-{program}{suffix}");
        fs::copy(bin.join(&name), root.0.join(name))
            .unwrap_or_else(|e| panic!("build {program} beside {} first: {e}", bin.display()));
    }
    #[cfg(unix)]
    if bin.join("libwinstrata_shim.so").is_file() {
        fs::copy(
            bin.join("libwinstrata_shim.so"),
            root.0.join("libwinstrata_shim.so"),
        )
        .unwrap();
    }
    let result = std::process::Command::new(child)
        .args(["--exact", test, "--nocapture"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    for line in String::from_utf8_lossy(&result.stderr).lines()
        .filter(|l| l.starts_with("WS_PAIR ") || l.starts_with("WS_SCAN ")).take(80) {
        eprintln!("WS_DIAG {test} {line}");
    }
    if String::from_utf8_lossy(&result.stderr).lines().any(|line| {
        line == "returned path admitted, expanded path admitted=false"
    }) {
        eprintln!("verified authorized path round trip across different root spellings");
    }
    assert!(
        result.status.success() && stdout.contains("1 passed"),
        "{stdout} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    false
}

fn runtime() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name(format!("winstrata-runtime{}", std::env::consts::EXE_SUFFIX))
}

fn exchange(bridge: &Bridge, body: Value, expected: u16) -> Value {
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let (request, data) = if body.is_null() {
        ("GET /state", String::new())
    } else {
        ("POST /command", body.to_string())
    };
    write!(stream, "{request} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nCookie: winstrata_gui={}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}", bridge.address(), bridge.token(), data.len()).unwrap();
    let mut result = String::new();
    stream.read_to_string(&mut result).unwrap();
    let (header, body) = result
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("no HTTP response to {request} {data}"));
    assert!(
        header.starts_with(&format!("HTTP/1.1 {expected} ")),
        "{request} {data}: {header}: {body}"
    );
    serde_json::from_str(body).unwrap()
}

fn plugin(bridge: &Bridge, id: &str) -> Value {
    let state = exchange(bridge, Value::Null, 200);
    state["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap()
        .clone()
}

fn command(bridge: &Bridge, name: &str) {
    assert_eq!(exchange(bridge, json!({"command":name}), 200)["ok"], true);
}

fn invoke(bridge: &Bridge, command: &str, payload: Value, expected: u16) -> Value {
    exchange(
        bridge,
        json!({"command":command,"payload":payload.to_string()}),
        expected,
    )
}

#[cfg(target_os = "linux")]
#[test]
fn first_launch_creates_only_the_default_private_locator() {
    use std::os::unix::fs::PermissionsExt;
    // 在独立进程设置 XDG，避免修改并发测试或真实用户的环境。
    const TEST: &str = "first_launch_creates_only_the_default_private_locator";
    let Some(root) = std::env::var_os("WINSTRATA_TEST_FIRST_LAUNCH") else {
        let root = Fixture::new();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture"])
            .env("WINSTRATA_TEST_FIRST_LAUNCH", &root.0)
            .env("XDG_STATE_HOME", root.0.join("fresh/state"))
            .status()
            .unwrap();
        assert!(status.success());
        return;
    };
    let root = PathBuf::from(root);
    let prefs = winstrata_desktop::preference_directory().unwrap();
    let locator = root.join("fresh/state");
    assert_eq!(prefs.parent(), Some(locator.as_path()));
    assert!(!locator.exists());
    let custom = root.join("custom");
    let bridge = Bridge::start(prefs.clone(), asset_directory(), custom.clone(), None).unwrap();
    let _ = exchange(&bridge, Value::Null, 200);
    drop(bridge);
    assert!(!custom.exists() && !locator.exists());
    let bridge = Bridge::start(prefs, asset_directory(), locator.clone(), None).unwrap();
    let selection = json!({"command":"choose-location","root":root.join("data"),"language":"en"});
    assert_eq!(exchange(&bridge, selection, 200)["ok"], true);
    for path in [root.join("fresh"), locator.clone(), locator.join("WinStrata")] {
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o700);
    }
}

#[test]
fn web_commands_cannot_expand_permissions_or_supply_executable_paths() {
    let root = Fixture::new();
    let bridge = root.bridge();
    for command in [
        json!({"command":"review-plugin","id":"strata.health"}),
        json!({"command":"opt-in","ids":["strata.health"],"grant":true}),
        json!({"command":"pulse-query","path":"arbitrary"}),
        json!({"command":"pulse-query","sample":{"sequence":"1"}}),
        json!({"command":"pulse-query","sourcePid":1}),
        json!({"command":"pulse-query","payload":"{}"}),
        #[cfg(windows)]
        json!({"command":"pick-folder","path":"arbitrary"}),
        json!({"command":"review-plugin","id":"strata.health","confirm":true}),
        json!({"command":"review-plugin","id":"strata.health","enabled":true}),
        json!({"command":"review-plugin","id":"strata.health","grants":[]}),
        json!({"command":"review-plugin","id":"strata.rescue"}),
        json!({"command":"set-plugin-enabled","id":"strata.script","enabled":true,"confirm":true}),
        json!({"command":"grant","id":"strata.script"}),
        json!({"command":"enable","id":"strata.script"}),
        json!({"command":"disable","id":"strata.script"}),
    ] {
        exchange(&bridge, command, 403);
    }
    for op in [
        "declare",
        "grant",
        "revoke",
        "tag",
        "storage",
        "ingest",
        "modules",
        "hot-reload",
    ] {
        invoke(&bridge, "script-workbench", json!({"op":op,"id":"s1"}), 403);
    }
    invoke(
        &bridge,
        "script-workbench",
        json!({"op":"run","id":"s1","emit":"script.finished"}),
        403,
    );
    invoke(
        &bridge,
        "script-workbench",
        json!({"op":"trigger","id":"s1","kind":"schedule"}),
        403,
    );
    invoke(
        &bridge,
        "filter-apply",
        json!({"op":"script","id":"s1"}),
        403,
    );
    assert!(!root.0.join("state/WinStrata/plugins").exists());
}

#[test]
fn selected_monitors_remain_stopped_until_live_and_reject_stale_reviews() {
    if !in_isolated_layout("selected_monitors_remain_stopped_until_live_and_reject_stale_reviews") {
        return;
    }
    let root = Fixture::new();
    let id = "strata.filter";
    root.select(&[id]);
    {
        let bridge = root.bridge();
        assert_eq!(plugin(&bridge, id)["enabled"], false);
        exchange(&bridge, json!({"command":"review-plugin","id":id}), 403);
        command(&bridge, "start-live");
        assert!(plugin(&bridge, id)["pid"].is_null());
        command(&bridge, "stop");
    }
    {
        let mut core = root.core();
        let mut host = core.open_plugins(&runtime()).unwrap();
        assert_eq!(
            host.monitor_candidate("strata.rescue").unwrap_err().code(),
            "builtin_closed"
        );
        for id in ["strata.tag", "strata.storage"] {
            assert!(host.monitor_candidate(id).is_ok(), "{id} should be selectable");
        }
        for name in [
            "strata.pulse",
            "strata.disk",
            "strata.net",
            "strata.health",
            "strata.budget",
            "strata.filter",
            "strata.script",
        ] {
            let original = host.monitor_candidate(name).unwrap();
            if name == "strata.health" {
                host.revoke(name, "storage.private").unwrap();
                assert_eq!(
                    host.monitor_candidate(name).unwrap_err().code(),
                    "permission_denied"
                );
                assert!(host.set_monitor_enabled(&original, true).is_err());
                let after = host.report(name).unwrap();
                assert!(!after.enabled);
                assert_eq!(after.pending, ["storage.private"]);
                host.grant(name, "storage.private").unwrap();
            }
            let updated = host.set_monitor_enabled(&original, true).unwrap();
            assert_eq!(updated.phase, "stopped");
            assert!(updated.pid.is_none());
            assert_eq!(original.grants, updated.grants);
            assert!(host.set_monitor_enabled(&original, true).is_err());
            if name != id {
                assert!(!host.set_monitor_enabled(&updated, false).unwrap().enabled);
            }
        }
    }
    {
        let bridge = root.bridge();
        assert_eq!(plugin(&bridge, id)["phase"], "stopped");
        command(&bridge, "start-live");
        let pid = plugin(&bridge, id)["pid"].as_u64().unwrap();
        let result = invoke(
            &bridge,
            "filter-apply",
            json!({"op":"rule","field":"event","mode":"exclude","value":"qa.event"}),
            200,
        );
        assert_eq!(result["phase"], "rule", "{result}");
        for key in ["kept", "avoided", "overhead"] {
            assert!(result[key].is_u64());
        }
        assert_eq!(
            invoke(&bridge, "filter-apply", json!({"op":"show"}), 200)["enabled"],
            true
        );
        assert_eq!(plugin(&bridge, id)["pid"], pid);
        command(&bridge, "pause");
        assert!(plugin(&bridge, id)["pid"].is_null());
        assert_eq!(
            invoke(&bridge, "filter-apply", json!({"op":"show"}), 200)["enabled"],
            false
        );
        command(&bridge, "resume");
        assert_eq!(plugin(&bridge, id)["phase"], "running");
        command(&bridge, "enter-history");
        assert!(plugin(&bridge, id)["pid"].is_null());
        command(&bridge, "start-live");
        command(&bridge, "stop");
        assert!(plugin(&bridge, id)["pid"].is_null());
    }
    let mut core = root.core();
    let mut host = core.open_plugins(&runtime()).unwrap();
    let reviewed = host.monitor_candidate(id).unwrap();
    assert!(reviewed.enabled);
    host.set_monitor_enabled(&reviewed, false).unwrap();
    drop(host);
    assert!(
        !core
            .open_plugins(&runtime())
            .unwrap()
            .report(id)
            .unwrap()
            .enabled
    );
}

#[test]
fn workbench_is_session_local_and_survives_unrelated_hot_toggles() {
    if !in_isolated_layout("workbench_is_session_local_and_survives_unrelated_hot_toggles") {
        return;
    }
    let root = Fixture::new();
    let id = "strata.script";
    root.select(&[]);
    let bridge = root.bridge();
    choose(&bridge, &[id]);
    command(&bridge, "start-live");
    let pid = plugin(&bridge, id)["pid"]
        .as_u64()
        .expect("script toolchain should be bound");
    let workbench = |payload, status| invoke(&bridge, "script-workbench", payload, status);
    let invalid = workbench(
        json!({"op":"create","language":"python","name":"bad name","data":"YQ=="}),
        200,
    );
    assert_eq!(invalid["ok"], false);
    let first = workbench(
        json!({"op":"create","language":"python","name":"hello","data":"cHJpbnQoMikK"}),
        200,
    );
    assert_eq!(first["enabled"], true, "{first}");
    assert_eq!(first["scriptEnabled"], false);
    let declared = std::env::var_os("WINSTRATA_PYTHON")
        .is_some_and(|p| PathBuf::from(p).is_absolute())
        && std::env::var_os("WINSTRATA_NODE").is_some_and(|p| PathBuf::from(p).is_absolute());
    if declared || runtime().with_file_name(".winstrata").is_dir() {
        assert_eq!(
            first["toolsReady"], true,
            "the declared interpreters must bind"
        );
    } else {
        assert_eq!(first["toolsReady"], false, "no implicit PATH lookup");
    }
    assert_eq!(first["presets"], 0);
    let draft = &first["id"];
    let second = workbench(json!({"op":"edit","id":draft,"data":"cHJpbnQoMykK"}), 200);
    assert_eq!(second["version"], 2);
    assert_eq!(
        workbench(json!({"op":"diagnose","id":draft}), 200)["ok"],
        true
    );
    assert_eq!(plugin(&bridge, id)["pid"], pid);
    for op in ["run", "grant"] {
        workbench(json!({"op":op,"id":draft}), 403);
    }
    let enable = workbench(json!({"op":"enable-script","id":draft}), 200);
    if first["toolsReady"] == true {
        assert_eq!(enable["ok"], true, "{enable}");
        assert_eq!(enable["scriptEnabled"], true, "{enable}");
        workbench(json!({"op":"edit","id":draft,"data":"YQ=="}), 403);
        let ran = workbench(json!({"op":"run","id":draft}), 200);
        assert_eq!(ran["code"], "ok", "{ran}");
        let debug = workbench(json!({"op":"debug-start","id":draft,"line":1}), 200);
        assert_eq!(debug["line"], 1, "{debug}");
    } else {
        assert_eq!(enable["code"], "toolchain_missing");
    }
    choose(&bridge, &[id, "strata.filter"]);
    assert_eq!(plugin(&bridge, id)["pid"], pid);
    assert_eq!(plugin(&bridge, "strata.filter")["phase"], "running");
    choose(&bridge, &[id]);
    assert_eq!(plugin(&bridge, id)["pid"], pid);
    assert_eq!(plugin(&bridge, "strata.filter")["enabled"], false);
    if first["toolsReady"] == true {
        let finished = workbench(json!({"op":"debug-continue"}), 200);
        assert_eq!(finished["ok"], true, "{finished}");
        let triggered = workbench(json!({"op":"trigger","id":draft,"kind":"manual"}), 200);
        assert_eq!(triggered["code"], "ok", "{triggered}");
        let disabled = workbench(json!({"op":"disable-script","id":draft}), 200);
        assert_eq!(disabled["scriptEnabled"], false, "{disabled}");
        workbench(json!({"op":"run","id":draft}), 403);
        assert_eq!(
            workbench(json!({"op":"enable-script","id":draft}), 200)["ok"],
            true
        );
    }
    command(&bridge, "pause");
    assert_eq!(workbench(json!({"op":"empty"}), 200)["enabled"], false);
    command(&bridge, "resume");
    workbench(json!({"op":"edit","id":draft,"data":"YQ=="}), 403);
    let repeated = workbench(
        json!({"op":"create","language":"python","name":"hello","data":"cHJpbnQoMykK"}),
        200,
    );
    assert_eq!(repeated["ok"], true, "{repeated}");
    assert_eq!(repeated["scriptEnabled"], false);
    assert_ne!(repeated["id"], *draft);
    choose(&bridge, &[id, "strata.filter"]);
    let filter_pid = plugin(&bridge, "strata.filter")["pid"].as_u64().unwrap();
    choose(&bridge, &["strata.filter"]);
    assert_eq!(plugin(&bridge, id)["enabled"], false);
    assert_eq!(plugin(&bridge, "strata.filter")["pid"], filter_pid);
    choose(&bridge, &[id, "strata.filter"]);
    assert_eq!(plugin(&bridge, "strata.filter")["pid"], filter_pid);
    workbench(json!({"op":"enable-script","id":repeated["id"]}), 403);
    command(&bridge, "stop");
}

fn choose(bridge: &Bridge, ids: &[&str]) {
    assert_eq!(
        exchange(bridge, json!({"command":"opt-in","ids":ids}), 200)["ok"],
        true
    );
}

#[test]
fn onboarding_activates_once_and_live_queries_are_read_only() {
    if !in_isolated_layout("onboarding_activates_once_and_live_queries_are_read_only") {
        return;
    }
    let root = Fixture::new();
    let bridge = root.bridge();
    let id = "strata.pulse";
    exchange(
        &bridge,
        json!({"command":"choose-location","root":root.0.join("data"),"language":"en"}),
        200,
    );
    let state = exchange(&bridge, Value::Null, 200);
    let supported = state["supportedMonitors"].as_array().unwrap();
    assert!(supported.contains(&json!(id)), "{supported:?}");
    assert!(!supported.contains(&json!("strata.rescue")));
    choose(&bridge, &[id, "strata.health", "strata.budget"]);
    assert_eq!(plugin(&bridge, id)["enabled"], false);
    exchange(
        &bridge,
        json!({"command":"set-scope","roots":[root.0.join("scope")]}),
        200,
    );
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        assert_eq!(plugin(&bridge, id)["enabled"], false);
        exchange(
            &bridge,
            json!({"command":"skip-onboarding","step":step}),
            200,
        );
    }
    assert_eq!(plugin(&bridge, id)["phase"], "stopped");
    let query = || exchange(&bridge, json!({"command":"pulse-query"}), 200);
    assert_eq!(query()["status"], "idle");
    command(&bridge, "start-live");
    let pid = plugin(&bridge, id)["pid"].as_u64().unwrap();
    for query in ["health-query", "budget-query"] {
        let reply = exchange(&bridge, json!({"command":query}), 200);
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(!reply["fields"].as_object().unwrap().is_empty(), "{reply}");
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let reply = query();
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(matches!(reply["history"].as_str(), Some("pending" | "saved")), "{reply}");
        let rows = reply["readings"].as_array().unwrap();
        if rows
            .iter()
            .any(|r| r["id"] == "cpu.usage.ppm" && r["value"].is_i64())
        {
            assert!(
                rows.iter().any(
                    |r| r["id"] == "memory.total.bytes" && r["value"].as_u64().unwrap_or(0) > 0
                )
            );
            assert_eq!(reply["sourcePid"], pid);
            let frame = &reply["sample"];
            assert!(frame["sequence"].as_str().and_then(|s| s.parse::<u64>().ok()).is_some_and(|n| n > 0));
            let sampled_ns = frame["sampledNs"].as_str().unwrap().parse::<i64>().unwrap();
            assert!(sampled_ns > 0, "{reply}");
            assert!(reply.get("processes").is_none());
            assert!(rows.len() <= 8);
            for r in rows {
                assert!(r["unit"].is_string() && r["source"].as_str().is_some_and(|s| !s.is_empty()), "{r}");
                if r["status"] == "cached" {
                    // 075 只允许实时温度沿用上次实测值，原始时间不能被替换成当前帧时间。
                    assert!(matches!(
                        r["id"].as_str(),
                        Some("cpu.temperature.millic" | "sensor.temperature.max.millic")
                    ), "{r}");
                    assert_eq!(r["unit"], "millic", "{r}");
                    assert!(r["value"].is_i64() && r.get("reason").is_none(), "{r}");
                    let observed_ms = r["observedAtMs"].as_i64().unwrap();
                    assert!(observed_ms > 0 && observed_ms < sampled_ns / 1_000_000, "{r}");
                } else {
                    assert!(r.get("observedAtMs").is_none(), "{r}");
                    assert_eq!(r["value"].is_i64(), r["status"] == "measured", "{r}");
                }
            }
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{reply}");
        std::thread::sleep(Duration::from_millis(100));
    }
    choose(&bridge, &[id, "strata.disk"]);
    assert_eq!(plugin(&bridge, id)["pid"], pid);
    let disk = exchange(
        &bridge,
        json!({"command":"disk-query","capability":"disk.observe","payload":"{}"}),
        200,
    );
    assert!(disk["volumes"].is_array(), "{disk}");
    assert!(disk["volume_count"].is_u64(), "{disk}");
    assert!(disk.get("processes").is_none() && disk.get("smart").is_none());
    invoke(&bridge, "disk-query", json!({"offset":2}), 400);
    let disk_pid = plugin(&bridge, "strata.disk")["pid"].as_u64().unwrap();
    choose(&bridge, &["strata.disk"]);
    assert_eq!(query()["status"], "idle");
    assert!(query().get("sample").is_none());
    assert_eq!(plugin(&bridge, "strata.disk")["pid"], disk_pid);
    exchange(&bridge, json!({"command":"set-scope","roots":[]}), 200);
    assert!(plugin(&bridge, "strata.disk")["pid"].is_null());
    choose(&bridge, &[]);
    assert_eq!(plugin(&bridge, "strata.disk")["enabled"], false);
    command(&bridge, "stop");
}

#[test]
fn revoked_monitor_can_be_disabled_but_not_reenabled_by_the_bridge() {
    if !in_isolated_layout("revoked_monitor_can_be_disabled_but_not_reenabled_by_the_bridge") {
        return;
    }
    let root = Fixture::new();
    let id = "strata.health";
    root.select(&[]);
    {
        let bridge = root.bridge();
        choose(&bridge, &[id]);
        assert_eq!(plugin(&bridge, id)["phase"], "stopped");
    }
    {
        let mut core = root.core();
        let mut host = core.open_plugins(&runtime()).unwrap();
        host.revoke(id, "storage.private").unwrap();
    }
    let bridge = root.bridge();
    let supported = || {
        exchange(&bridge, Value::Null, 200)["supportedMonitors"]
            .as_array()
            .unwrap()
            .contains(&json!(id))
    };
    assert!(supported());
    command(&bridge, "start-live");
    assert!(plugin(&bridge, id)["pid"].is_null());
    choose(&bridge, &[]);
    assert_eq!(plugin(&bridge, id)["enabled"], false);
    assert!(!supported());
    exchange(&bridge, json!({"command":"opt-in","ids":[id]}), 403);
    exchange(
        &bridge,
        json!({"command":"opt-in","ids":["strata.rescue"]}),
        400,
    );
    assert_eq!(plugin(&bridge, id)["pending"], json!(["storage.private"]));
    assert_eq!(
        exchange(&bridge, Value::Null, 200)["onboarding"]["optedIn"],
        json!([])
    );
    command(&bridge, "stop");
}

#[test]
fn one_changed_plugin_retries_prior_intent_and_net_waits_for_scope() {
    if !in_isolated_layout("one_changed_plugin_retries_prior_intent_and_net_waits_for_scope") {
        return;
    }
    let root = Fixture::new();
    let net = "strata.net";
    let filter = "strata.filter";
    let pulse = "strata.pulse";
    root.select(&[net, filter, pulse]);
    let bridge = root.bridge();
    let change = |id: &str, ids: &[&str], status| {
        exchange(
            &bridge,
            json!({"command":"opt-in","ids":ids,"changed":id}),
            status,
        )
    };
    assert_eq!(plugin(&bridge, filter)["enabled"], false);
    command(&bridge, "start-live");
    assert_eq!(plugin(&bridge, filter)["enabled"], false);
    change(filter, &[net, filter], 403);
    change(filter, &[net, pulse, filter, "strata.disk"], 403);
    change(net, &[pulse, filter, net], 400);
    change(filter, &[net, pulse, filter], 200);
    let pid = plugin(&bridge, filter)["pid"].as_u64().unwrap();
    assert_eq!(plugin(&bridge, pulse)["enabled"], false);
    assert_eq!(plugin(&bridge, net)["enabled"], false);
    exchange(
        &bridge,
        json!({"command":"set-scope","roots":[root.0.join("scope")],"interfaces":["Ethernet"]}),
        200,
    );
    assert_eq!(plugin(&bridge, filter)["pid"], pid);
    assert_eq!(plugin(&bridge, net)["phase"], "running");
    assert_eq!(plugin(&bridge, pulse)["enabled"], false);
    change(net, &[pulse, filter], 200);
    assert_eq!(plugin(&bridge, net)["enabled"], false);
    assert_eq!(plugin(&bridge, filter)["pid"], pid);
    change(pulse, &[filter, pulse], 200);
    assert_eq!(plugin(&bridge, filter)["pid"], pid);
    assert_eq!(plugin(&bridge, pulse)["phase"], "running");
    change(filter, &[pulse], 200);
    assert_eq!(plugin(&bridge, filter)["enabled"], false);
    command(&bridge, "stop");
}

#[test]
fn dropping_the_regular_host_finishes_all_sampler_checkpoints() {
    if !in_isolated_layout("dropping_the_regular_host_finishes_all_sampler_checkpoints") {
        return;
    }
    let root = Fixture::new();
    let providers = [
        ("strata.process", "process.observe"),
        ("strata.services", "services.observe"),
        ("strata.startup", "startup.observe"),
    ];
    root.select(&providers.map(|(id, _)| id));
    let mut core = root.core();
    let mut host = core.open_plugins(&runtime()).unwrap();
    let state = root.0.join("data").join(core.current_user()).join("plugins/state");
    for (id, _) in providers {
        host.enable(id).unwrap();
        assert!(!state.join(id).join("released").exists());
    }
    let observed = providers.map(|(id, capability)| {
        let start = std::time::Instant::now();
        loop {
            let status = host.call(id, capability, "status").unwrap();
            let count = status.split_whitespace().next().unwrap()
                .strip_prefix("samples=").unwrap().parse::<u64>().unwrap();
            if count >= 3 {
                break count;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "{id} did not sample three times (samples={count}, error marker={})",
                state.join(id).join("sample-error.txt").is_file(),
            );
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    drop(host);
    drop(core);
    let mut reopened = root.core();
    let host = reopened.open_plugins(&runtime()).unwrap();
    for ((id, _), minimum) in providers.into_iter().zip(observed) {
        let directory = state.join(id);
        assert_eq!(fs::read(directory.join("released")).unwrap(), b"joined");
        let persisted = fs::read_to_string(directory.join("samples")).unwrap().parse::<u64>().unwrap();
        assert!(persisted >= minimum, "{id} lost its last count: {persisted} < {minimum}");
        assert!(host.report(id).unwrap().pid.is_none());
    }
}

#[test]
fn dependency_selection_is_scoped_and_pages_end_when_the_source_pauses() {
    if !in_isolated_layout("dependency_selection_is_scoped_and_pages_end_when_the_source_pauses") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let exe = std::env::current_exe().unwrap();
    let ids = ["strata.process", "strata.dependency"];
    exchange(&bridge, json!({"command":"opt-in","ids":ids}), 400);
    exchange(&bridge, json!({
        "command":"set-scope","roots":[exe.parent().unwrap()],"watchProcesses":true,
        "software":["monitor-integration-test"]
    }), 200);
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let [source, consumer] = ids.map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap());
    let mut request = json!({"command":"shared-dependencies","sourcePid":source,
        "dependencyPid":consumer,"op":"programs"});
    for (key, value) in [("caller", json!(ids[0])), ("op", json!("shared")),
        ("sourcePid", json!(consumer)), ("dependencyPid", json!(source))]
    {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }
    let list = exchange(&bridge, request.clone(), 200);
    assert_eq!(list["paths"].as_array().unwrap().len(), 1);
    assert_eq!(list["sourcePid"], source);
    assert_eq!(list["dependencyPid"], consumer);
    assert_eq!(list["requests"], 1);
    let mut forged = request.clone();
    forged["reader"] = json!(1);
    exchange(&bridge, forged, 403);
    let selected = PathBuf::from(list["paths"][0].as_str().unwrap());
    let scope = CollectionScope {
        roots: vec![exe.parent().unwrap().to_owned()],
        watch_processes: true,
        ..Default::default()
    };
    assert!(scope.admits_file(&selected));
    assert_eq!(selected.canonicalize().unwrap(), exe.canonicalize().unwrap());
    let expanded = selected.canonicalize().unwrap();
    let name = expanded.to_str().unwrap();
    let long = name.strip_prefix(r"\\?\").unwrap_or(name);
    eprintln!("returned path admitted, expanded path admitted={}", scope.admits_file(std::path::Path::new(long)));
    request["op"] = json!("trace");
    request["paths"] = list["paths"].clone();
    let mut forged = request.clone();
    forged["reader"] = json!(2);
    exchange(&bridge, forged, 403);
    let first = exchange(&bridge, request.clone(), 200);
    let seq = |v: &Value| v.as_str().unwrap().parse::<u64>().unwrap();
    assert!(seq(&first["processSequence"]) > seq(&list["sequence"]));
    assert!(first["rows"].as_array().unwrap().iter().any(|r| r["pid"] == std::process::id()));
    let mut page = request.clone();
    page["op"] = json!("page");
    page["sample"] = first["sample"].clone();
    page["offset"] = json!(0);
    let mut foreign = page.clone();
    foreign["reader"] = json!(1);
    assert_eq!(exchange(&bridge, foreign, 400)["error"], "missing");
    exchange(&bridge, json!({"command":"shared-dependencies","op":"clear","sourcePid":source,
        "dependencyPid":consumer,"sample":first["sample"],"reader":1}), 200);
    assert_eq!(exchange(&bridge, page.clone(), 200), first);
    exchange(&bridge, json!({"command":"pause-sampler","plugin":ids[0],"pid":source}), 200);
    assert_eq!(exchange(&bridge, request.clone(), 400)["error"], "paused");
    exchange(&bridge, json!({"command":"resume-sampler","plugin":ids[0],"pid":source}), 200);
    assert_eq!(exchange(&bridge, page, 400)["error"], "missing");
    let second = exchange(&bridge, request.clone(), 200);
    assert!(seq(&second["processSequence"]) > seq(&first["processSequence"]));
    exchange(&bridge, json!({"command":"shared-dependencies","op":"clear","sourcePid":source,
        "dependencyPid":consumer,"sample":second["sample"]}), 200);
    choose(&bridge, &ids[..1]);
    exchange(&bridge, request, 403);
    assert_eq!(plugin(&bridge, ids[0])["pid"], source);
    command(&bridge, "stop");
}

#[test]
fn dependency_details_require_three_current_instances_and_one_sample() {
    if !in_isolated_layout("dependency_details_require_three_current_instances_and_one_sample") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let exe = std::env::current_exe().unwrap();
    let ids = ["strata.process", "strata.dependency", "strata.apps"];
    exchange(&bridge, json!({
        "command":"set-scope","roots":[exe.parent().unwrap()],"watchProcesses":true,
        "software":["monitor-integration-test"]
    }), 200);
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let [source, dependency, apps] = ids.map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap());
    let list = json!({"command":"shared-dependencies","sourcePid":source,
        "dependencyPid":dependency,"op":"programs"});
    let mut request = list.clone();
    request["op"] = json!("activity");
    exchange(&bridge, request.clone(), 403);
    request["appsPid"] = json!(apps);
    for (key, value) in [("caller", json!(ids[2])), ("op", json!("programs")),
        ("appsPid", json!(source)), ("appsPid", json!(dependency)), ("appsPid", json!(u64::MAX)),
        ("reader", json!(1)), ("paths", json!([])), ("sourcePid", json!(apps))]
    {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }
    let result = exchange(&bridge, request.clone(), 200);
    let (choices, activity) = (&result["list"], &result["activity"]);
    assert_eq!(choices["sourcePid"], source);
    assert_eq!(choices["dependencyPid"], dependency);
    assert_eq!(activity["sourcePid"], source);
    assert_eq!(activity["appsPid"], apps);
    assert_eq!(choices["requests"], 2);
    for key in ["sequence", "sampledNs", "requests"] {
        assert_eq!(choices[key], activity[key]);
    }
    assert_eq!(choices["paths"].as_array().unwrap().len(), 1);
    assert_eq!(activity["programs"].as_array().unwrap().len(), 1);
    let file = &activity["programs"][0];
    for path in [&choices["paths"][0], &file["image"]] {
        assert_eq!(PathBuf::from(path.as_str().unwrap()).canonicalize().unwrap(), exe.canonicalize().unwrap());
    }
    assert_eq!(file["logicalBytes"], fs::metadata(&exe).unwrap().len().to_string());
    assert!(file["processes"].as_array().unwrap().iter().any(|p| p["pid"] == std::process::id()));
    exchange(&bridge, json!({"command":"pause-sampler","plugin":ids[0],"pid":source}), 200);
    assert_eq!(exchange(&bridge, request.clone(), 400)["error"], "paused");
    exchange(&bridge, json!({"command":"resume-sampler","plugin":ids[0],"pid":source}), 200);
    let seq = |v: &Value| v["sequence"].as_str().unwrap().parse::<u64>().unwrap();
    let next = exchange(&bridge, request.clone(), 200);
    assert!(seq(&next["list"]) > seq(choices));
    choose(&bridge, &ids[..2]);
    exchange(&bridge, request, 403);
    let plain = exchange(&bridge, list, 200);
    assert_eq!(plain["requests"], 1);
    assert!(seq(&plain) > seq(&next["list"]));
    assert!(plain.get("activity").is_none() && plain.get("appsPid").is_none());
    command(&bridge, "stop");
}

#[test]
fn shared_activity_requires_both_selected_instances_and_current_scope() {
    if !in_isolated_layout("shared_activity_requires_both_selected_instances_and_current_scope") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let exe = std::env::current_exe().unwrap();
    let scope = |watch: bool| {
        exchange(&bridge, json!({
            "command":"set-scope","roots":[exe.parent().unwrap()],"watchProcesses":watch,
            "software":["monitor-integration-test"]
        }), 200);
    };
    let ids = ["strata.process", "strata.apps"];
    exchange(&bridge, json!({"command":"opt-in","ids":ids}), 400);
    scope(true);
    choose(&bridge, &ids);
    exchange(&bridge, json!({"command":"shared-activity","sourcePid":1,"appsPid":2}), 403);
    command(&bridge, "start-live");
    let [source, apps] = ids.map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap());
    let request = json!({"command":"shared-activity","sourcePid":source,"appsPid":apps});
    for (key, value) in [("path", json!(exe)), ("sourcePid", json!(apps)), ("appsPid", json!(source))] {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }
    let first = exchange(&bridge, request.clone(), 200);
    assert_eq!(first["sourcePid"], source);
    assert_eq!(first["appsPid"], apps);
    assert_eq!(first["requests"], 1);
    // 逐个核对同一批次的完整响应。调度较晚的请求应当等待新样本。
    let records = std::thread::scope(|threads| {
        let gate = std::sync::Arc::new(std::sync::Barrier::new(6));
        let tasks: Vec<_> = (0..6).map(|_| {
            let gate = gate.clone();
            let bridge = &bridge;
            let body = request.clone();
            threads.spawn(move || {
                gate.wait();
                exchange(bridge, body, 200)
            })
        }).collect();
        tasks.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
    });
    let mut batches = std::collections::BTreeMap::<&str, Vec<&Value>>::new();
    for sample in &records {
        assert_eq!(sample["sourcePid"], source);
        assert_eq!(sample["appsPid"], apps);
        let sequence = sample["sequence"].as_str().unwrap();
        assert_ne!(first["sequence"], sequence);
        batches.entry(sequence).or_default().push(sample);
    }
    for group in batches.values() {
        assert_eq!(group[0]["requests"], group.len());
        assert!(group.iter().all(|r| *r == group[0]));
    }
    eprintln!("activity requests={} samples={}", records.len(), batches.len());
    let rows = first["programs"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["logicalBytes"], fs::metadata(&exe).unwrap().len().to_string());
    assert!(rows[0]["processes"].as_array().unwrap().iter().any(|p| p["pid"] == std::process::id()));
    exchange(&bridge, json!({"command":"pause-sampler","plugin":ids[0],"pid":source}), 200);
    assert_eq!(exchange(&bridge, request.clone(), 400)["error"], "paused");
    exchange(&bridge, json!({"command":"resume-sampler","plugin":ids[0],"pid":source}), 200);
    let next = exchange(&bridge, request.clone(), 200);
    let seq = |v: &Value| v["sequence"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(seq(&next) > seq(&first));
    choose(&bridge, &ids[..1]);
    exchange(&bridge, request.clone(), 403);
    assert_eq!(plugin(&bridge, ids[0])["pid"], source);
    choose(&bridge, &ids);
    scope(false);
    exchange(&bridge, request, 403);
    for id in ids {
        assert!(plugin(&bridge, id)["pid"].is_null());
    }
    command(&bridge, "stop");
}

#[test]
fn individual_pauses_keep_live_counts_and_never_publish_private_inventories() {
    if !in_isolated_layout("individual_pauses_keep_live_counts_and_never_publish_private_inventories") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let ids = ["strata.process", "strata.services", "strata.startup"];
    let scope = |watch| {
        exchange(&bridge, json!({
            "command":"set-scope","roots":[root.0.join("scope")],"watchProcesses":watch
        }), 200);
    };
    exchange(&bridge, json!({"command":"opt-in","ids":ids}), 400);
    assert_eq!(plugin(&bridge, ids[0])["enabled"], false);
    scope(true);
    choose(&bridge, &ids);
    let request = |name: &str, id: &str, pid: u64, expected| {
        exchange(&bridge, json!({"command":name,"plugin":id,"pid":pid}), expected)
    };
    request("sampler-status", ids[0], 1, 403);
    command(&bridge, "start-live");
    let pids = ids.map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap());
    let count = |id: &str, pid| {
        let status = request("sampler-status", id, pid, 200);
        assert!(matches!(status["quality"].as_str(), Some("waiting" | "partial" | "ok" | "unavailable")));
        status["samples"].as_str().unwrap().parse::<u64>().unwrap()
    };
    let advance = |id: &str, pid, previous| {
        let start = std::time::Instant::now();
        while count(id, pid) <= previous {
            assert!(start.elapsed() < Duration::from_secs(8), "{id} did not sample");
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    request("pause-sampler", "strata.rescue", pids[0], 403);
    request("pause-sampler", ids[0], pids[1], 403);
    exchange(&bridge, json!({"command":"pause-sampler","plugin":ids[0],"pid":pids[0],"op":"stop"}), 403);
    for (id, pid) in ids.into_iter().zip(pids) {
        advance(id, pid, 0);
        assert_eq!(request("pause-sampler", id, pid, 200)["phase"], "paused");
        let paused = count(id, pid);
        request("pause-sampler", id, pid, 403);
        std::thread::sleep(Duration::from_millis(450));
        assert_eq!(count(id, pid), paused);
        for (other, before) in ids.into_iter().zip(pids) {
            let status = plugin(&bridge, other);
            assert_eq!(status["pid"], before);
            assert_eq!(status["phase"], if other == id { "paused" } else { "running" });
        }
        assert_eq!(request("resume-sampler", id, pid, 200)["phase"], "running");
        advance(id, pid, paused);
    }
    scope(false);
    assert!(plugin(&bridge, ids[0])["pid"].is_null());
    request("sampler-status", ids[0], pids[0], 403);
    assert_eq!(plugin(&bridge, ids[1])["pid"], pids[1]);
    choose(&bridge, &[ids[2]]);
    request("resume-sampler", ids[1], pids[1], 403);
    command(&bridge, "pause");
    request("sampler-status", ids[2], pids[2], 403);
    command(&bridge, "resume");
    let current = plugin(&bridge, ids[2])["pid"].as_u64().unwrap();
    advance(ids[2], current, 0);
    command(&bridge, "stop");
    request("sampler-status", ids[2], current, 403);
    let state = exchange(&bridge, Value::Null, 200);
    let base = root.0.join("data").join(state["user"].as_str().unwrap()).join("plugins/state");
    for id in ids {
        for file in ["tree.json", "state.json", "samples", "events.jsonl", "inventory.json", "released"] {
            assert!(!base.join(id).join(file).exists(), "{id} wrote {file}");
        }
    }
}

#[test]
fn live_network_can_join_five_monitors_after_saving_scope() {
    if !in_isolated_layout("live_network_can_join_five_monitors_after_saving_scope") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let mut ids = vec!["strata.pulse", "strata.health", "strata.budget"];
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let toggle = |id: &str, ids: &[&str]| {
        let result = exchange(
            &bridge,
            json!({"command":"opt-in","changed":id,"ids":ids}),
            200,
        );
        assert_eq!(result["ok"], true, "{result}");
    };
    for id in ["strata.disk", "strata.filter", "strata.script"] {
        ids.push(id);
        toggle(id, &ids);
        assert_eq!(plugin(&bridge, id)["phase"], "running");
    }
    ids.retain(|id| *id != "strata.disk");
    toggle("strata.disk", &ids);
    let pids = || {
        ids.iter()
            .map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    let before = pids();
    for (index, language) in ["python", "javascript", "typescript"]
        .into_iter()
        .enumerate()
    {
        let data = if language == "python" {
            "cHJpbnQoMikK"
        } else {
            "Y29uc29sZS5sb2coNikK"
        };
        let workbench = |payload| invoke(&bridge, "script-workbench", payload, 200);
        let draft = workbench(
            json!({"op":"create","language":language,"name":format!("qa{index}"),"data":data}),
        );
        assert_eq!(draft["ok"], true, "{draft}");
        if draft["toolsReady"] == true {
            for op in ["enable-script", "run", "disable-script"] {
                let result = workbench(json!({"op":op,"id":draft["id"]}));
                assert_eq!(result["ok"], true, "{result}");
            }
        }
    }
    let state = exchange(&bridge, Value::Null, 200);
    let logs = root
        .0
        .join("data")
        .join(state["user"].as_str().unwrap())
        .join("logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("qa.log"), [0; 4096]).unwrap();
    fs::write(logs.join("keep.log"), [0; 64]).unwrap();
    exchange(
        &bridge,
        json!({"command":"storage-configure","log_first":512,"log_repeat":1048576,"capture_first":512,"capture_repeat":1048576}),
        200,
    );
    exchange(
        &bridge,
        json!({"command":"storage-decline","category":"logs"}),
        200,
    );
    for confirm in [false, true] {
        let proposal = invoke(
            &bridge,
            "storage-propose",
            json!({"op":"selection","ids":["qa.log"]}),
            200,
        );
        assert_eq!(proposal["ok"], true, "{proposal}");
        let result = exchange(
            &bridge,
            json!({"command":"storage-confirm","proposal":proposal["id"],"confirm":confirm}),
            200,
        );
        assert_eq!(result["deleted"], confirm, "{result}");
    }
    assert!(!logs.join("qa.log").exists() && logs.join("keep.log").exists());
    let net = "strata.net";
    let mut with_net = ids.clone();
    with_net.push(net);
    exchange(
        &bridge,
        json!({"command":"set-scope","roots":[root.0.join("scope")],"interfaces":["Loopback Pseudo-Interface 1"]}),
        200,
    );
    for n in 0..30 {
        eprintln!("ERR-098 hot toggle {n}");
        toggle(net, &with_net);
        assert_eq!(plugin(&bridge, net)["phase"], "running");
        toggle(net, &ids);
        assert_eq!(plugin(&bridge, net)["enabled"], false);
    }
    assert_eq!(pids(), before);
    command(&bridge, "stop");
}

#[cfg(windows)]
#[test]
fn sharing_conflicts_leave_intent_and_history_consistent() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
    if !in_isolated_layout("sharing_conflicts_leave_intent_and_history_consistent") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    choose(&bridge, &["strata.filter"]);
    command(&bridge, "start-live");
    let state = exchange(&bridge, Value::Null, 200);
    let path = root
        .0
        .join("data")
        .join(state["user"].as_str().unwrap())
        .join("onboarding.json");
    let hold = || {
        fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&path)
            .unwrap()
    };
    let brief = || {
        let file = hold();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(file);
        })
    };
    exchange(
        &bridge,
        json!({"command":"set-scope","roots":[root.0.join("scope")],"interfaces":["Loopback Pseudo-Interface 1"]}),
        200,
    );
    let request =
        json!({"command":"opt-in","changed":"strata.net","ids":["strata.filter","strata.net"]});
    let pid = plugin(&bridge, "strata.filter")["pid"].as_u64().unwrap();
    let reader = brief();
    exchange(&bridge, request, 200);
    reader.join().unwrap();
    assert!(plugin(&bridge, "strata.net")["pid"].is_u64());
    assert_eq!(plugin(&bridge, "strata.filter")["pid"], pid);
    let locked = hold();
    let net_pid = plugin(&bridge, "strata.net")["pid"].as_u64().unwrap();
    let remove = json!({"command":"opt-in","changed":"strata.net","ids":["strata.filter"]});
    let busy = exchange(&bridge, remove.clone(), 400);
    assert_eq!(busy["code"], "control_busy");
    assert!(busy["error"].as_str().unwrap().contains("os error 32"));
    assert_eq!(plugin(&bridge, "strata.net")["pid"], net_pid);
    assert_eq!(plugin(&bridge, "strata.filter")["pid"], pid);
    let history = json!({"command":"enter-history"});
    let failure = exchange(&bridge, history.clone(), 400);
    assert!(
        failure["error"].as_str().unwrap().contains("os error 32"),
        "{failure}"
    );
    let unchanged = exchange(&bridge, Value::Null, 200);
    assert_eq!(unchanged["run"], "live");
    assert_eq!(unchanged["markers"], state["markers"]);
    assert_eq!(plugin(&bridge, "strata.filter")["pid"], pid);
    drop(locked);
    let reader = brief();
    exchange(&bridge, history, 200);
    reader.join().unwrap();
    let after = exchange(&bridge, Value::Null, 200);
    assert_eq!(after["run"], "history");
    let markers = after["markers"].as_array().unwrap();
    assert_eq!(
        markers
            .iter()
            .filter(|item| item["activity"] == "history")
            .count(),
        1
    );
    assert!(plugin(&bridge, "strata.filter")["pid"].is_null());
    assert!(plugin(&bridge, "strata.net")["pid"].is_null());
    exchange(&bridge, remove, 200);
    assert_eq!(plugin(&bridge, "strata.net")["enabled"], false);
    assert_eq!(exchange(&bridge, Value::Null, 200)["run"], "history");
}

#[test]
fn net_counters_survive_desktop_pause_stop_and_window_exit() {
    if !in_isolated_layout("net_counters_survive_desktop_pause_stop_and_window_exit") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let interface = if cfg!(windows) { "Loopback Pseudo-Interface 1" } else { "lo" };
    exchange(&bridge, json!({
        "command":"set-scope", "roots":[root.0.join("scope")], "interfaces":[interface]
    }), 200);
    choose(&bridge, &["strata.net"]);
    let info = exchange(&bridge, Value::Null, 200);
    let directory = root.0.join("data").join(info["user"].as_str().unwrap())
        .join("plugins/state/strata.net");
    let saved = || {
        let bytes = fs::read(directory.join("stats.json")).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        value["observations"].as_u64().unwrap()
    };
    for (start, end, count) in [("start-live", "pause", 1u64), ("resume", "stop", 2), ("start-live", "exit", 3)] {
        command(&bridge, start);
        let instance = plugin(&bridge, "strata.net");
        let pid = instance["pid"].as_u64().unwrap();
        let observed = exchange(&bridge, json!({"command":"net-query","capability":"net.observe"}), 200);
        assert_eq!(observed["stats_state"], "pending", "{observed}");
        let status = exchange(&bridge, json!({"command":"net-stats-status","pid":pid}), 200);
        assert_eq!(status["observations"], count.to_string());
        assert_eq!(saved(), count - 1);
        if end == "exit" {
            break;
        }
        command(&bridge, end);
        exchange(&bridge, json!({"command":"net-save-stats","pid":pid}), 403);
        assert_eq!(saved(), count);
        assert_eq!(fs::read_to_string(directory.join("released")).unwrap(), "joined");
    }
    drop(bridge);
    assert_eq!(saved(), 3);
    assert_eq!(fs::read_to_string(directory.join("released")).unwrap(), "joined");
}

#[test]
fn pulse_history_actions_check_pid_revision_scope_and_real_tail() {
    if !in_isolated_layout("pulse_history_actions_check_pid_revision_scope_and_real_tail") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let id = "strata.pulse";
    let current = || plugin(&bridge, id)["pid"].as_u64().unwrap();
    let status = |pid| exchange(&bridge, json!({"command":"pulse-buffer-status","pid":pid}), 200);
    let save = |pid| exchange(&bridge, json!({"command":"pulse-buffer-save","pid":pid}), 200);
    let wait = |pid| {
        let limit = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let reply = status(pid);
            assert_eq!(reply["ok"], true, "{reply}");
            if reply["buffer"]["status"]["points"].as_u64().unwrap() > 0 {
                return reply["buffer"].clone();
            }
            assert!(std::time::Instant::now() < limit, "{reply}");
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    let latest = || {
        let page = exchange(&bridge, json!({"command":"history-v1","request":{
            "action":"pulse","series":"memory.total.bytes","limit":1
        }}), 200);
        page["result"]["points"][0]["unix_ns"].as_str().unwrap().parse::<i64>().unwrap()
    };
    let denied = |request| { exchange(&bridge, request, 403); };
    choose(&bridge, &[id]);
    command(&bridge, "start-live");
    let pid = current();
    let first = wait(pid);
    assert_eq!(first["status"]["seconds"], 300);
    assert_eq!(first["revision"], "0");
    assert_eq!(first["status"]["confirmed"], "0");
    let oversized = exchange(&bridge, json!({
        "command": "pulse-buffer-interval",
        "pid": pid,
        "seconds": 60,
        "revision": "0".repeat(17 * 1024)
    }), 413);
    assert_eq!(oversized, json!({"error":"too_large"}));
    let unchanged = status(pid);
    assert_eq!(unchanged["buffer"]["revision"], "0");
    assert_eq!(unchanged["buffer"]["status"]["seconds"], 300);
    assert_eq!(unchanged["buffer"]["status"]["confirmed"], "0");
    denied(json!({"command":"pulse-buffer-status","pid":pid,"extra":false}));
    denied(json!({"command":"pulse-buffer-status","pid":pid,"seconds":null}));
    denied(json!({"command":"pulse-buffer-save","pid":0}));
    denied(json!({"command":"pulse-buffer-interval","pid":pid,"seconds":0,"revision":"0"}));
    denied(json!({"command":"pulse-buffer-interval","pid":pid,"seconds":60}));
    assert_eq!(status(pid)["buffer"]["status"]["since"], first["status"]["since"]);
    let history = |request| exchange(&bridge, json!({"command":"history-v1","request":request}), 200);
    let browse = |id: u64, limit: usize| history(json!({
        "action":"pulse","pending_pid":id,"series":"memory.total.bytes","limit":limit
    }));
    assert_eq!(browse(pid+1, 5)["ok"], false);
    let bound = std::time::Instant::now() + Duration::from_secs(8);
    while wait(pid)["status"]["frames"].as_u64().unwrap() < 4 {
        assert!(std::time::Instant::now() < bound);
        std::thread::sleep(Duration::from_millis(50));
    }
    let tail = browse(pid, 2);
    assert_eq!(tail["ok"], true, "{tail}");
    let page = &tail["result"];
    let token = page["snapshot"].as_str().unwrap();
    let move_to = |step: Value| history(json!({
        "action":"pulse_page","pending_pid":pid,"snapshot":token,"step":step
    }));
    assert!(page["tail"]["count"].as_u64().unwrap() >= 4);
    assert_eq!(page["tail"]["gap"], false);
    assert_eq!(page["tail"]["blocked"], false);
    assert!(page["points"].as_array().unwrap().iter().all(|p| p["pending"] == true));
    assert_eq!(status(pid)["buffer"]["status"]["confirmed"], "0");
    let unauth = history(json!({"action":"pulse_page","snapshot":token,"step":"last"}));
    assert_eq!(unauth["ok"], false);
    let retry_first = move_to(json!("first"));
    assert_eq!(retry_first["ok"], true);
    let first_pair = retry_first["result"]["points"].clone();
    let saved = save(pid);
    assert_eq!(saved["buffer"]["status"]["frames"], 0, "{saved}");
    assert_eq!(saved["buffer"]["status"]["issue"], "none");
    // 保存跨过分页边界后，原视图保持原状态。重新检索仅出现一次，且已提交。
    let previous = move_to(json!({"previous":page["previous"]}));
    assert_eq!(previous["ok"], true, "{previous}");
    let again = move_to(json!({"next":previous["result"]["next"]}));
    assert_eq!(again["result"]["points"], page["points"]);
    assert_eq!(again["result"]["commit"], page["commit"]);
    assert_eq!(move_to(json!("first"))["result"]["points"], first_pair);
    assert_eq!(move_to(json!("last"))["result"]["points"], page["points"]);
    let closed = history(json!({"action":"close","snapshot":token}));
    assert_eq!(closed["result"]["closed"], true);
    assert_eq!(move_to(json!("last"))["ok"], false);
    let range = history(json!({"action":"pulse","series":"memory.total.bytes","pending_pid":pid,
        "limit":5,"min_unix_ns":page["points"][0]["unix_ns"],"max_unix_ns":page["points"][1]["unix_ns"]
    }));
    let stored = range["result"]["points"].as_array().unwrap();
    assert_eq!(stored.len(), 2, "{range}");
    for (i, point) in stored.iter().enumerate() {
        assert_eq!(point["pending"], false);
        assert_eq!(point["unix_ns"], page["points"][i]["unix_ns"]);
        assert_eq!(point["value"], page["points"][i]["value"]);
    }
    let committed = latest();
    wait(pid);
    let update = |seconds, revision: &str| exchange(&bridge, json!({
        "command":"pulse-buffer-interval","pid":pid,"revision":revision,"seconds":seconds
    }), 200);
    let next = update(60, "0");
    assert_eq!(next["buffer"]["status"]["seconds"], 60);
    assert_eq!(next["buffer"]["revision"], "1");
    assert!(latest() > committed);
    let stale = update(300, "0");
    assert_eq!(stale["ok"], false, "{stale}");
    assert_eq!(stale["code"], "revision_conflict");
    wait(pid);
    exchange(&bridge, json!({"command":"reload-plugin","plugin":id}), 200);
    let next_pid = current();
    assert_ne!(next_pid, pid);
    denied(json!({"command":"pulse-buffer-save","pid":pid}));
    assert_eq!(wait(next_pid)["status"]["seconds"], 60);
    let previous = latest();
    exchange(&bridge, json!({"command":"set-scope","roots":[root.0.join("scope")],"interfaces":["Loopback"]}), 200);
    assert_eq!(current(), next_pid);
    assert!(latest() > previous);
    assert_eq!(status(next_pid)["buffer"]["status"]["seconds"], 60);
    denied(json!({"command":"pulse-buffer-status","pid":pid}));
    let last = current();
    wait(last);
    choose(&bridge, &[]);
    denied(json!({"command":"pulse-buffer-save","pid":last}));
    let final_time = latest();
    command(&bridge, "stop");
    assert!(final_time > previous);
}

#[test]
fn desktop_pause_and_stop_wait_for_pulse_history() {
    if !in_isolated_layout("desktop_pause_and_stop_wait_for_pulse_history") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    choose(&bridge, &["strata.pulse"]);
    let status = exchange(&bridge, Value::Null, 200);
    let state = root.0.join("data").join(status["user"].as_str().unwrap())
        .join("plugins/state/strata.pulse");
    let mut previous_latest_ns = 0i64;
    let mut previous_points = 0usize;
    for (start, stop) in [("start-live", "pause"), ("resume", "stop")] {
        command(&bridge, start);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let current = exchange(&bridge, json!({"command":"pulse-query"}), 200);
            if current["readings"].as_array().is_some_and(|rows| {
                rows.iter().any(|r| r["id"] == "memory.total.bytes" && r["value"].is_i64())
            }) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{current}");
            std::thread::sleep(Duration::from_millis(40));
        }
        command(&bridge, stop);
        assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
        assert!(!state.join("history.jsonl").exists());
        assert!(!state.join("latest.json").exists());
        let local_samples: u64 = fs::read_to_string(state.join("samples"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(local_samples >= 1);
        let peaks: Value =
            serde_json::from_str(&fs::read_to_string(state.join("peaks.json")).unwrap()).unwrap();
        assert!(peaks["pulse.memory.total.bytes"].as_i64().unwrap() > 0);
        // samples 是进程内序号，重启后会归零；通过压缩 Hybrid 最新页确认真实提交持续推进。
        let page = exchange(
            &bridge,
            json!({"command":"history-v1","request":{"action":"pulse","series":"memory.total.bytes","limit":50}}),
            200,
        );
        assert_eq!(page["ok"], true, "{page}");
        let points = page["result"]["points"].as_array().unwrap();
        assert!(!points.is_empty(), "{page}");
        let latest_ns = points
            .iter()
            .map(|p| p["unix_ns"].as_str().unwrap().parse::<i64>().unwrap())
            .max()
            .unwrap();
        assert!(
            latest_ns > previous_latest_ns,
            "expected newer Hybrid pulse point after {stop}: {latest_ns} <= {previous_latest_ns}"
        );
        assert!(points.len() >= previous_points);
        previous_latest_ns = latest_ns;
        previous_points = points.len();
        fs::remove_file(state.join("released")).unwrap();
    }
}

#[test]
fn pulse_archive_requires_a_live_approved_pid_and_unlock_for_history() {
    if !in_isolated_layout("pulse_archive_requires_a_live_approved_pid_and_unlock_for_history") {
        return;
    }
    let root = Fixture::new();
    let mut core = root.core();
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![root.0.join("scope")],
        ..Default::default()
    }).unwrap();
    let password = "desktop archive workspace";
    core.enable_encryption(password, 0).unwrap();
    core.build_baseline().unwrap();
    drop(core);
    let bridge = root.bridge();
    let history = |request: Value, status| {
        exchange(&bridge, json!({"command":"history-v1","request":request}), status)
    };
    let totals = || history(json!({"action":"pulse","series":"memory.total.bytes","limit":2}), 200);
    let change = |pid: &Value, enabled: bool, status| {
        exchange(&bridge, json!({"command":"pulse-archive-v1","pid":pid,"enabled":enabled}), status)
    };
    let view = exchange(&bridge, Value::Null, 200);
    assert_eq!(view["protection"]["locked"], true);
    change(&json!(1), true, 403);
    assert_eq!(totals()["code"], "locked");
    assert_eq!(exchange(&bridge, json!({"command":"vault-unlock","password":password}), 200)["ok"], true);
    choose(&bridge, &["strata.pulse"]);
    command(&bridge, "start-live");
    let pid = plugin(&bridge, "strata.pulse")["pid"].clone();
    assert!(pid.as_u64().is_some());
    let query = || exchange(&bridge, json!({"command":"pulse-query"}), 200);
    assert_eq!(query()["history"], "live_only");
    change(&json!(0), true, 403);
    exchange(&bridge, json!({"command":"pulse-archive-v1","pid":pid,"enabled":true,"path":"other"}), 403);
    assert!(totals()["result"]["points"].as_array().unwrap().is_empty());
    assert_eq!(change(&pid, true, 200)["archive"]["active"], true);
    let start = std::time::Instant::now();
    loop {
        let saved = query();
        if saved["history"] == "saved" {
            assert!(saved["archive"]["points"].as_u64().unwrap() > 0);
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(8), "{saved}");
        std::thread::sleep(Duration::from_millis(40));
    }
    assert_eq!(change(&pid, false, 200)["archive"]["active"], false);
    assert_eq!(query()["history"], "live_only");
    command(&bridge, "stop");
    change(&pid, true, 403);
    let result = totals()["result"].clone();
    assert_eq!(result["series"], "pulse.memory.total.bytes");
    let points = result["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    assert!(points[0]["unix_ns"].as_str().unwrap().parse::<i64>().unwrap() > (1 << 53));
    assert!(points[0]["value"].as_str().unwrap().parse::<i64>().unwrap() > 0);
    let previous = json!({"action":"pulse_page","snapshot":result["snapshot"],"step":{"previous":result["previous"]}});
    assert_eq!(history(previous.clone(), 200)["ok"], true);
    history(json!({"action":"pulse","series":"memory.total.bytes","limit":51}), 403);
    history(json!({"action":"pulse","series":"memory.total.bytes","limit":1,"key":"untrusted"}), 403);
    assert_eq!(history(json!({"action":"pulse","series":"other.private","limit":1}), 200)["ok"], false);
    command(&bridge, "vault-lock");
    assert_eq!(history(previous, 200)["code"], "locked");
    assert_eq!(exchange(&bridge, json!({"command":"vault-unlock","password":password}), 200)["ok"], true);
    assert_eq!(totals()["result"]["points"], result["points"]);
}

#[test]
fn pulse_archive_drains_before_scope_changes_and_deselection() {
    if !in_isolated_layout("pulse_archive_drains_before_scope_changes_and_deselection") {
        return;
    }
    let root = Fixture::new();
    let mut core = root.core();
    let dir = root.0.join("scope");
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.clone()],
        ..Default::default()
    }).unwrap();
    let password = "desktop archive scope test";
    core.enable_encryption(password, 0).unwrap();
    core.build_baseline().unwrap();
    drop(core);
    let bridge = root.bridge();
    exchange(&bridge, json!({"command":"vault-unlock","password":password}), 200);
    choose(&bridge, &["strata.pulse"]);
    command(&bridge, "start-live");
    let pid = plugin(&bridge, "strata.pulse")["pid"].clone();
    let begin = || {
        let status = exchange(&bridge, json!({"command":"pulse-archive-v1","pid":pid,"enabled":true}), 200);
        assert_eq!(status["archive"]["active"], true);
    };
    let query = || exchange(&bridge, json!({"command":"pulse-query"}), 200);
    let latest = || {
        let page = exchange(&bridge, json!({"command":"history-v1","request":{
            "action":"pulse","series":"memory.total.bytes","limit":1
        }}), 200);
        page["result"]["points"][0]["unix_ns"].as_str().unwrap().parse::<i64>().unwrap()
    };
    begin();
    exchange(&bridge, json!({"command":"set-scope","roots":[dir]}), 200);
    assert_eq!(query()["archive"]["active"], true);
    // 在正常的 1.4 秒收取周期之前改变范围，尾批仍应由旧授权提交。
    std::thread::sleep(Duration::from_millis(600));
    exchange(&bridge, json!({"command":"set-scope","roots":[dir],"interfaces":["Loopback"]}), 200);
    let stopped = query();
    assert_eq!(stopped["history"], "live_only");
    assert_eq!(stopped["archive"]["failed"], false);
    let first = latest();
    begin();
    std::thread::sleep(Duration::from_millis(600));
    choose(&bridge, &[]);
    assert_eq!(query()["status"], "idle");
    assert!(latest() > first);
    choose(&bridge, &["strata.pulse"]);
    assert_eq!(query()["history"], "live_only");
    command(&bridge, "stop");
}

#[test]
fn pending_resource_previews_share_only_during_continuous_authorization() {
    use std::sync::Arc;
    if !in_isolated_layout("pending_resource_previews_share_only_during_continuous_authorization") {
        return;
    }
    let root = Fixture::new();
    let ids = ["strata.pulse", "strata.health", "strata.budget"];
    let mut core = root.core();
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.opt_in(&ids.map(str::to_owned)).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![root.0.join("scope")],
        ..Default::default()
    }).unwrap();
    core.enable_encryption("resource-preview-test-090", 0).unwrap();
    core.build_baseline().unwrap();
    let mut host = core.open_plugins(&runtime()).unwrap();
    let scope = core.onboarding().unwrap().scope;
    assert!(!scope.watch_processes && scope.processes.is_empty());
    host.set_collection_scope(scope.clone()).unwrap();
    let [pulse, health, budget] = ids.map(|id| host.enable(id).unwrap().pid.unwrap());
    let inbox = host.activity_requests();
    let register = || inbox.register_resources(pulse, health, budget).unwrap();
    let start = std::time::Instant::now();
    loop {
        match host.deliver_resources(register()) {
            Ok(result) => {
                assert_eq!(result.requests, 1);
                break;
            }
            Err(e) if e.code() == "unavailable" && start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => panic!("missing first resource preview: {e:?}"),
        }
    }
    assert!(inbox.register_resources(pulse, health, pulse).is_err());
    assert!(inbox.register_resources(pulse, health, 0).is_err());
    let other = Fixture::new();
    other.select(&ids);
    let mut foreign = other.core().open_plugins(&runtime()).unwrap();
    assert!(foreign.deliver_resources(register()).is_err());
    drop(foreign);
    let mut readers: Vec<_> = (0..16).map(|_| register()).collect();
    assert!(matches!(inbox.register_resources(pulse, health, budget), Err(e) if e.code() == "resource_limit"));
    drop(readers.pop().unwrap());
    let first = host.deliver_resources(readers.pop().unwrap()).unwrap();
    assert_eq!(first.requests, 15);
    let next = register();
    for reader in readers {
        let same = host.deliver_resources(reader).unwrap();
        assert!(Arc::ptr_eq(&first, &same));
    }
    let next = host.deliver_resources(next).unwrap();
    assert_eq!(next.requests, 1);
    assert!(!Arc::ptr_eq(&first, &next));
    assert!(next.sequence.parse::<u64>().unwrap() >= first.sequence.parse::<u64>().unwrap());
    if next.sequence == first.sequence {
        assert_eq!(next.sampled_ns, first.sampled_ns);
    }

    // 已封组和未封组的请求都不能跨越任一提供方的暂停、恢复或权限变化。
    for id in [ids[1], ids[2], ids[0]] {
        let saved = register();
        assert_eq!(host.deliver_resources(register()).unwrap().requests, 2);
        let waiting = register();
        host.pause(id).unwrap();
        assert!(host.deliver_resources(register()).is_err());
        host.resume(id).unwrap();
        for ticket in [saved, waiting] {
            assert!(host.deliver_resources(ticket).is_err());
        }
    }
    let waiting = register();
    host.set_collection_scope(CollectionScope::default()).unwrap();
    host.set_collection_scope(scope).unwrap();
    assert!(host.deliver_resources(waiting).is_err());
    let waiting = register();
    core.opt_in(&ids[..2].iter().map(|id| id.to_string()).collect::<Vec<_>>()).unwrap();
    assert!(host.deliver_resources(waiting).is_err());
    core.opt_in(&ids.map(str::to_owned)).unwrap();
    let waiting = register();
    core.lock().unwrap();
    assert!(host.deliver_resources(waiting).is_err());
    drop(host);
    assert!(inbox.register_resources(pulse, health, budget).is_err());
}

#[test]
fn resource_preview_is_read_only_and_bound_to_three_providers() {
    if !in_isolated_layout("resource_preview_is_read_only_and_bound_to_three_providers") {
        return;
    }
    let root = Fixture::new();
    let ids = ["strata.pulse", "strata.health", "strata.budget"];
    root.select(&[]);
    let bridge = root.bridge();
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let [pulse, health, budget] = ids.map(|id| {
        let provider = plugin(&bridge, id);
        assert_eq!(provider["phase"], "running", "{id}: {provider}");
        provider["pid"].as_u64().unwrap()
    });
    let request = json!({"command":"resource-preview","sourcePid":pulse,"healthPid":health,"budgetPid":budget});
    for (key, value) in [("sourcePid", json!(null)), ("budgetPid", json!(pulse)), ("healthPid", json!(0)),
        ("cpu_ppm", json!(0)), ("payload", json!("preview-v1/")), ("budgetPid", json!(u32::MAX))]
    {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }
    let start = std::time::Instant::now();
    let read = || exchange(&bridge, json!({"command":"pulse-query"}), 200);
    let first = loop {
        let r = read();
        if r["sample"]["sequence"].is_string() { break r; }
        assert!(start.elapsed() < Duration::from_secs(8), "no live frame");
        std::thread::sleep(Duration::from_millis(30));
    };
    let mut ordinal = first["sample"]["sequence"].as_str().unwrap().parse::<u64>().unwrap();
    for _ in 0..3 {
        let r = exchange(&bridge, request.clone(), 200);
        assert_eq!(r["sourcePid"], pulse);
        assert_eq!(r["healthPid"], health);
        assert_eq!(r["budgetPid"], budget);
        assert_eq!(r["requests"], 1);
        let next = r["sequence"].as_str().unwrap().parse::<u64>().unwrap();
        assert!(next >= ordinal && r["checkedNs"].is_string());
        ordinal = next;
        let total = ["measured", "cached", "unavailable"].map(|key|
            r["health"][key].as_str().unwrap().parse::<usize>().unwrap());
        assert_eq!(total.iter().sum::<usize>(), 8);
        assert!(total[1] <= 2);
        assert!(r["budget"]["system_mem_ppm"].as_str().unwrap().parse::<u64>().unwrap() <= 1_000_000);
        assert!(r["budget"].get("plugin").is_none());
        let newer = read();
        if newer["sample"]["sequence"] == r["sequence"] {
            assert_eq!(r["sampledNs"], newer["sample"]["sampledNs"]);
        }
    }
    // 预览没有消耗正式报告编号，也没有设定调节器的 CPU 基线。
    for cmd in ["health-query", "budget-query"] {
        let regular = exchange(&bridge, json!({"command":cmd}), 200);
        assert_eq!(regular["fields"]["reports"], "1");
        if cmd == "budget-query" {
            assert!(matches!(regular["fields"]["cpu"].as_str(), Some("baseline" | "absent")));
        }
    }
    choose(&bridge, &ids[..2]);
    exchange(&bridge, request.clone(), 403);
    assert_eq!(read()["sourcePid"], pulse);
    assert_eq!(exchange(&bridge, json!({"command":"health-query"}), 200)["fields"]["reports"], "2");
    command(&bridge, "pause");
    exchange(&bridge, request, 403);
}

#[test]
fn security_view_requires_current_providers_and_exact_fields() {
    if !in_isolated_layout("security_view_requires_current_providers_and_exact_fields") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let exe = std::env::current_exe().unwrap();
    exchange(&bridge, json!({
        "command":"set-scope", "roots":[exe.parent().unwrap()], "watchProcesses":true,
        "software":["monitor-integration-test"]
    }), 200);
    choose(&bridge, &["strata.security"]);
    command(&bridge, "start-live");
    let consumer = plugin(&bridge, "strata.security")["pid"].as_u64().unwrap();
    let mut request = json!({"command":"security-view","sourcePid":null,
        "securityPid":consumer,"paths":[exe]});
    let ordinary = exchange(&bridge, request.clone(), 200);
    assert_eq!(ordinary["requests"], 1);
    assert_eq!(ordinary["securityPid"], consumer);
    assert!(ordinary["sampledNs"].is_null());
    let rows = ordinary["items"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["kind"] == "acl"));
    assert!(rows.iter().any(|r| r["kind"] == "posture"));
    assert!(rows.iter().all(|r| r["kind"] != "module"));
    for (key, value) in [("caller", json!("strata.security")), ("sourcePid", json!(consumer)),
        ("securityPid", json!(0)), ("paths", json!([false])), ("modules", json!([]))]
    {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }
    choose(&bridge, &["strata.security", "strata.process"]);
    let source = plugin(&bridge, "strata.process")["pid"].as_u64().unwrap();
    request["sourcePid"] = json!(source);
    let sample = exchange(&bridge, request.clone(), 200);
    assert_eq!(sample["sourcePid"], source);
    assert!(!sample["processSequence"].as_str().unwrap().is_empty());
    assert!(sample["items"].as_array().unwrap().iter().any(|i| i["kind"] == "module"
        && i["id"].as_str().unwrap().starts_with(&format!("{}@", std::process::id()))));
    exchange(&bridge, json!({"command":"pause-sampler","plugin":"strata.process","pid":source}), 200);
    assert_eq!(exchange(&bridge, request.clone(), 400)["error"], "paused");
    request["sourcePid"] = Value::Null;
    exchange(&bridge, request.clone(), 200);
    command(&bridge, "pause");
    exchange(&bridge, request, 403);
}

#[test]
fn pending_disk_previews_share_only_during_continuous_authorization() {
    use std::sync::Arc;
    if !in_isolated_layout("pending_disk_previews_share_only_during_continuous_authorization") {
        return;
    }
    let root = Fixture::new();
    let ids = ["strata.disk", "strata.pulse"];
    let mut core = root.core();
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.opt_in(&ids.map(str::to_owned)).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![root.0.join("scope")],
        ..Default::default()
    }).unwrap();
    core.enable_encryption("disk-preview-test-091", 0).unwrap();
    core.build_baseline().unwrap();
    let mut host = core.open_plugins(&runtime()).unwrap();
    assert_eq!(
        host.monitor_candidate("strata.rescue").unwrap_err().code(),
        "builtin_closed"
    );
    assert!(host.monitor_candidate("strata.storage").is_ok());
    let scope = core.onboarding().unwrap().scope;
    assert!(!scope.watch_processes && scope.processes.is_empty() && scope.interfaces.is_empty());
    host.set_collection_scope(scope.clone()).unwrap();
    let [mut disk, mut pulse] = ids.map(|id| host.enable(id).unwrap().pid.unwrap());

    // 公开 PluginHost::call 绝不能绕过 inject_host_context 触发 preview-v1。
    assert_eq!(
        host.call("strata.disk", "disk.observe", "preview-v1")
            .unwrap_err()
            .code(),
        "invalid_input"
    );

    let inbox = host.activity_requests();
    let register_pair = |d: u32, p: u32| inbox.register_disk(d, p).unwrap();
    let start = std::time::Instant::now();
    loop {
        match host.deliver_disk(register_pair(disk, pulse)) {
            Ok(result) => {
                assert_eq!(result.requests, 1);
                assert_eq!(result.source_pid, disk);
                assert_eq!(result.pulse_pid, pulse);
                assert!(result.disk.vault_locked);
                break;
            }
            Err(e) if e.code() == "unavailable" && start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => panic!("missing first disk preview: {e:?}"),
        }
    }
    assert!(inbox.register_disk(disk, disk).is_err());
    assert!(inbox.register_disk(disk, 0).is_err());
    assert!(inbox.register_disk(0, pulse).is_err());

    let other = Fixture::new();
    other.select(&ids);
    let mut foreign = other.core().open_plugins(&runtime()).unwrap();
    assert!(foreign.deliver_disk(register_pair(disk, pulse)).is_err());
    drop(foreign);

    let mut readers: Vec<_> = (0..16).map(|_| register_pair(disk, pulse)).collect();
    assert!(matches!(inbox.register_disk(disk, pulse), Err(e) if e.code() == "resource_limit"));
    drop(readers.pop().unwrap());
    let first = host.deliver_disk(readers.pop().unwrap()).unwrap();
    assert_eq!(first.requests, 15);
    let next = register_pair(disk, pulse);
    for reader in readers {
        let same = host.deliver_disk(reader).unwrap();
        assert!(Arc::ptr_eq(&first, &same));
    }
    let next = host.deliver_disk(next).unwrap();
    assert_eq!(next.requests, 1);
    assert!(!Arc::ptr_eq(&first, &next));
    assert!(
        next.disk_sequence.parse::<u64>().unwrap()
            > first.disk_sequence.parse::<u64>().unwrap()
    );
    if next.disk.drives > 0 {
        assert!(next.disk.smart_cached);
    }

    // 预览必须零写盘且不改变磁盘插件计数或存储告警文件。
    let budget: Value = serde_json::from_str(
        &host.call("strata.disk", "disk.budget", "{}").unwrap()
    ).unwrap();
    assert_eq!(budget["self_plugin_written_bytes"], 0);
    assert_eq!(budget["warnings_raised"], 0);
    assert_eq!(budget["budget_lost"], 0);
    assert_eq!(budget["metrics_committed"], 0);
    let user_dir = root.0.join("data").join(core.current_user());
    assert!(!user_dir.join("storage-alerts.json").exists());
    assert!(!user_dir.join("plugins/state/strata.disk/stats.json").exists());

    // 已封组和未封组请求都不能跨越任一提供方的暂停与恢复。
    for id in ids {
        let saved = register_pair(disk, pulse);
        assert_eq!(host.deliver_disk(register_pair(disk, pulse)).unwrap().requests, 2);
        let waiting = register_pair(disk, pulse);
        host.pause(id).unwrap();
        assert_eq!(
            host.deliver_disk(register_pair(disk, pulse)).unwrap_err().code(),
            "paused"
        );
        host.resume(id).unwrap();
        for ticket in [saved, waiting] {
            assert!(host.deliver_disk(ticket).is_err());
        }
    }

    // Disk 与 Pulse 分别异常退出后，旧 PID 被拒、重启后的新 PID 可正常恢复。
    for id in ids {
        let stale = register_pair(disk, pulse);
        host.fault(id).unwrap();
        assert!(host.deliver_disk(stale).is_err());
        let restarted = host.start(id).unwrap().pid.unwrap();
        let old = (disk, pulse);
        if id == "strata.disk" {
            disk = restarted;
        } else {
            pulse = restarted;
        }
        if old != (disk, pulse) {
            assert!(host.deliver_disk(register_pair(old.0, old.1)).is_err());
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            match host.deliver_disk(register_pair(disk, pulse)) {
                Ok(recovered) => {
                    assert_eq!(recovered.source_pid, disk);
                    assert_eq!(recovered.pulse_pid, pulse);
                    break;
                }
                Err(e) if e.code() == "unavailable" && std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(30));
                }
                Err(e) => panic!("disk preview did not recover after {id} fault: {e:?}"),
            }
        }
    }

    let waiting = register_pair(disk, pulse);
    host.set_collection_scope(CollectionScope::default()).unwrap();
    host.set_collection_scope(scope).unwrap();
    assert!(host.deliver_disk(waiting).is_err());

    let waiting = register_pair(disk, pulse);
    core.opt_in(&["strata.pulse".to_owned()]).unwrap();
    assert!(host.deliver_disk(waiting).is_err());
    core.opt_in(&ids.map(str::to_owned)).unwrap();

    let waiting = register_pair(disk, pulse);
    core.lock().unwrap();
    assert!(host.deliver_disk(waiting).is_err());
    drop(host);
    assert!(inbox.register_disk(disk, pulse).is_err());
}

#[test]
fn disk_preview_is_read_only_and_bound_to_disk_and_pulse() {
    if !in_isolated_layout("disk_preview_is_read_only_and_bound_to_disk_and_pulse") {
        return;
    }
    let root = Fixture::new();
    let ids = ["strata.disk", "strata.pulse"];
    root.select(&[]);
    let bridge = root.bridge();
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let [disk, pulse] = ids.map(|id| {
        let provider = plugin(&bridge, id);
        assert_eq!(provider["phase"], "running", "{id}: {provider}");
        provider["pid"].as_u64().unwrap()
    });
    let request = json!({"command":"disk-preview","sourcePid":disk,"pulsePid":pulse});
    for (key, value) in [
        ("sourcePid", json!(null)),
        ("sourcePid", json!(0)),
        ("pulsePid", json!(0)),
        ("pulsePid", json!(disk)),
        ("sourcePid", json!(pulse)),
        ("pulsePid", json!(u32::MAX)),
        ("payload", json!("preview-v1")),
        ("force_smart", json!(true)),
    ] {
        let mut bad = request.clone();
        bad[key] = value;
        exchange(&bridge, bad, 403);
    }

    let read_pulse = || exchange(&bridge, json!({"command":"pulse-query"}), 200);
    let wait_pulse = || {
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let r = read_pulse();
            if r["sample"]["sequence"].is_string() {
                break r;
            }
            assert!(std::time::Instant::now() < deadline, "no live pulse frame: {r}");
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    let _ = wait_pulse();

    // 6 路并发请求应合并共享，且每批成员响应完全一致。
    let records = std::thread::scope(|threads| {
        let gate = std::sync::Arc::new(std::sync::Barrier::new(6));
        let tasks: Vec<_> = (0..6)
            .map(|_| {
                let gate = gate.clone();
                let bridge = &bridge;
                let body = request.clone();
                threads.spawn(move || {
                    gate.wait();
                    exchange(bridge, body, 200)
                })
            })
            .collect();
        tasks.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
    });
    let mut batches = std::collections::BTreeMap::<&str, Vec<&Value>>::new();
    for sample in &records {
        assert_eq!(sample["sourcePid"], disk);
        assert_eq!(sample["pulsePid"], pulse);
        let seq = sample["diskSequence"].as_str().unwrap();
        assert!(seq.parse::<u64>().unwrap() > 0);
        batches.entry(seq).or_default().push(sample);
    }
    for group in batches.values() {
        assert_eq!(group[0]["requests"], group.len());
        assert!(group.iter().all(|r| *r == group[0]));
    }

    let sample = &records[0];
    assert!(sample["diskSampledNs"].as_str().unwrap().parse::<i64>().unwrap() >= 0);
    assert!(sample["pulseSequence"].as_str().unwrap().parse::<u64>().unwrap() > 0);
    assert!(sample["pulseSampledNs"].as_str().unwrap().parse::<i64>().unwrap() >= 0);
    assert!(sample["checkedNs"].as_str().unwrap().parse::<i64>().unwrap() >= 0);

    let p = &sample["pulse"];
    let measured = p["measured"].as_u64().unwrap();
    let cached = p["cached"].as_u64().unwrap();
    let unavailable = p["unavailable"].as_u64().unwrap();
    assert_eq!(measured + cached + unavailable, 8);
    assert!(cached <= 2);
    assert!(matches!(
        p["storage"].as_str(),
        Some("pending" | "saved" | "live_only" | "failed" | "gap" | "unknown")
    ));

    let d = &sample["disk"];
    assert!(d["drives"].as_u64().unwrap() <= 64);
    assert!(d["volumes"].as_u64().unwrap() <= 64);
    let vol_total = d["volTotalBytes"].as_str().unwrap().parse::<u64>().unwrap();
    let vol_free = d["volFreeBytes"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(vol_free <= vol_total);
    let _ = d["wsLogicalBytes"].as_str().unwrap().parse::<u64>().unwrap();
    let _ = d["hybridBytes"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(d["vaultLocked"].is_boolean());
    let os_state = d["osWrite"]["state"].as_str().unwrap();
    assert!(matches!(os_state, "ok" | "inaccessible" | "unsupported"));
    assert_eq!(d["osWrite"]["value"].is_string(), os_state == "ok");
    assert!(d["osWrite"].get("os_err").is_none());
    let smart_state = d["smartWrite"]["state"].as_str().unwrap();
    assert!(matches!(smart_state, "ok" | "cached" | "inaccessible" | "unsupported"));
    assert_eq!(
        d["smartWrite"]["value"].is_string(),
        matches!(smart_state, "ok" | "cached")
    );
    assert!(d["smartWrite"].get("os_err").is_none());
    assert!(d["warnCodes"].is_array());

    let s = &sample["storage"];
    let _ = s["captureUsageBytes"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(s["captureArmedBytes"].as_str().unwrap().parse::<u64>().unwrap() >= 1);
    let _ = s["logsUsageBytes"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(s["logsArmedBytes"].as_str().unwrap().parse::<u64>().unwrap() >= 1);
    assert_eq!(
        s["pending"].as_bool().unwrap(),
        s["capturePending"].as_bool().unwrap() || s["logsPending"].as_bool().unwrap()
    );
    assert_eq!(s["hasProposal"], false);
    for forbidden in ["proposal_id", "proposal", "id", "logs"] {
        assert!(s.get(forbidden).is_none(), "storage leaked {forbidden}: {s}");
    }

    // 确认零写盘且不改变插件计数。
    let state = exchange(&bridge, Value::Null, 200);
    let user_dir = root.0.join("data").join(state["user"].as_str().unwrap());
    assert!(!user_dir.join("storage-alerts.json").exists());
    assert!(!user_dir.join("plugins/state/strata.disk/stats.json").exists());
    let budget = exchange(
        &bridge,
        json!({"command":"disk-query","capability":"disk.budget","payload":"{}"}),
        200,
    );
    assert_eq!(budget["self_plugin_written_bytes"], 0);
    assert_eq!(budget["warnings_raised"], 0);
    assert_eq!(budget["budget_lost"], 0);
    assert_eq!(budget["metrics_committed"], 0);

    // 取消勾选任一提供方时预览被拒，但另一提供方进程保持原 PID 不受干扰。
    choose(&bridge, &["strata.pulse"]);
    exchange(&bridge, request.clone(), 403);
    assert_eq!(read_pulse()["sourcePid"], pulse);
    choose(&bridge, &ids);
    let disk2 = plugin(&bridge, "strata.disk")["pid"].as_u64().unwrap();
    if disk2 != disk {
        exchange(&bridge, request.clone(), 403);
    }
    let request2 = json!({"command":"disk-preview","sourcePid":disk2,"pulsePid":pulse});
    assert_eq!(exchange(&bridge, request2.clone(), 200)["sourcePid"], disk2);

    choose(&bridge, &["strata.disk"]);
    exchange(&bridge, request2, 403);
    assert_eq!(plugin(&bridge, "strata.disk")["pid"], disk2);
    choose(&bridge, &ids);
    let pulse2 = plugin(&bridge, "strata.pulse")["pid"].as_u64().unwrap();
    let _ = wait_pulse();
    let request3 = json!({"command":"disk-preview","sourcePid":disk2,"pulsePid":pulse2});
    assert_eq!(exchange(&bridge, request3.clone(), 200)["pulsePid"], pulse2);

    command(&bridge, "pause");
    exchange(&bridge, request3, 403);
    command(&bridge, "stop");
}

#[test]
fn pending_persistence_views_share_paginate_and_isolate_providers() {
    if !in_isolated_layout("pending_persistence_views_share_paginate_and_isolate_providers") {
        return;
    }
    let root = Fixture::new();
    let ids = ["strata.services", "strata.startup", "strata.security", "strata.dependency"];
    let mut core = root.core();
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.opt_in(&ids.map(str::to_owned)).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![root.0.join("scope")],
        ..Default::default()
    })
    .unwrap();
    core.enable_encryption("persistence-view-test-092", 0).unwrap();
    core.build_baseline().unwrap();
    let mut host = core.open_plugins(&runtime()).unwrap();
    let scope = core.onboarding().unwrap().scope;
    assert!(!scope.watch_processes);
    host.set_collection_scope(scope.clone()).unwrap();

    let start_sampler = |host: &mut winstrata_core::PluginHost, id: &str| {
        let report = host.monitor_candidate(id).unwrap();
        host.set_monitor_enabled(&report, true).unwrap();
        host.start_activity_view(id).unwrap().pid.unwrap()
    };
    let mut services = start_sampler(&mut host, "strata.services");
    let mut startup = start_sampler(&mut host, "strata.startup");
    let mut security = host.enable("strata.security").unwrap().pid.unwrap();
    let _dependency = host.enable("strata.dependency").unwrap().pid.unwrap();

    // 公开 PluginHost::call 必须显式以 permission_denied 拦截所有宿主专属内部传输指令。
    for (plugin_id, cap, payload) in [
        ("strata.services", "services.observe", "activity-v1/take"),
        ("strata.startup", "startup.observe", "activity-v1/take"),
        ("strata.security", "security.observe", "persistence-v1/build"),
        ("strata.dependency", "dependency.inspect", "services-v1/x"),
        ("strata.dependency", "dependency.inspect", "startup-v1/x"),
    ] {
        assert_eq!(
            host.call(plugin_id, cap, payload).unwrap_err().code(),
            "permission_denied",
            "{plugin_id} {payload}"
        );
    }

    let inbox = host.activity_requests();
    assert!(inbox.register_persistence(None, None, security, "all").is_err());
    assert!(inbox.register_persistence(Some(0), Some(startup), security, "all").is_err());
    assert!(inbox.register_persistence(Some(security), Some(startup), security, "all").is_err());
    assert_eq!(
        inbox
            .register_persistence(None, Some(startup), security, "service")
            .err()
            .unwrap()
            .code(),
        "invalid_input"
    );
    assert_eq!(
        inbox
            .register_persistence(Some(services), None, security, "startup")
            .err()
            .unwrap()
            .code(),
        "invalid_input"
    );

    // 跨宿主票据必须被拒绝。
    let other = Fixture::new();
    other.select(&ids[..3]);
    let mut foreign = other.core().open_plugins(&runtime()).unwrap();
    assert!(
        foreign
            .deliver_persistence(
                inbox.register_persistence(Some(services), Some(startup), security, "all").unwrap(),
                "all",
            )
            .is_err()
    );
    drop(foreign);

    // 16 槽上限 + 第 17 个返回 resource_limit，同组不同初始 kind 共用一次采样并独立分页与释放。
    let mut tickets = Vec::new();
    for i in 0..16 {
        let k = if i % 2 == 0 { "all" } else { "service" };
        tickets.push((
            k,
            inbox
                .register_persistence(Some(services), Some(startup), security, k)
                .unwrap(),
        ));
    }
    assert_eq!(
        inbox
            .register_persistence(Some(services), Some(startup), security, "all")
            .err()
            .unwrap()
            .code(),
        "resource_limit"
    );
    drop(tickets.pop().unwrap());
    let (first_kind, first_ticket) = tickets.remove(0);
    let first: Value =
        serde_json::from_str(&host.deliver_persistence(first_ticket, first_kind).unwrap()).unwrap();
    assert_eq!(first["requests"], 15);
    assert_eq!(first["reader"], 1);
    assert_eq!(first["flaggedOnly"], false);
    assert_eq!(first["kind"], "all");
    let sample = first["sample"].as_str().unwrap().to_owned();
    let svc_seq = first["servicesSequence"].as_str().unwrap().to_owned();
    let st_seq = first["startupSequence"].as_str().unwrap().to_owned();

    let mut reader_ids = vec![1u8];
    for (idx, (k, ticket)) in tickets.into_iter().enumerate() {
        let page: Value =
            serde_json::from_str(&host.deliver_persistence(ticket, k).unwrap()).unwrap();
        assert_eq!(page["sample"], sample);
        assert_eq!(page["servicesSequence"], svc_seq);
        assert_eq!(page["startupSequence"], st_seq);
        assert_eq!(page["requests"], 15);
        assert_eq!(page["kind"], k);
        assert_eq!(page["flaggedOnly"], false);
        let r = page["reader"].as_u64().unwrap() as u8;
        assert_eq!(r, (idx + 2) as u8);
        reader_ids.push(r);
    }

    // 释放读者 1 后，读者 2 仍可零重采独立翻页；全部释放后触发 forget，后续翻页返回 missing。
    host.release_persistence_reader(Some(services), Some(startup), security, &sample, Some(1))
        .unwrap();
    assert_eq!(
        host.persistence_page(
            Some(services),
            Some(startup),
            security,
            &sample,
            "all",
            false,
            0,
            Some(1),
        )
        .unwrap_err()
        .code(),
        "missing"
    );
    let r2_page: Value = serde_json::from_str(
        &host
            .persistence_page(
                Some(services),
                Some(startup),
                security,
                &sample,
                "all",
                true,
                0,
                Some(2),
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(r2_page["sample"], sample);
    assert_eq!(r2_page["servicesSequence"], svc_seq);
    assert_eq!(r2_page["startupSequence"], st_seq);
    assert_eq!(r2_page["flaggedOnly"], true);
    assert_eq!(r2_page["reader"], 2);
    assert_eq!(r2_page["requests"], 15);

    for r in reader_ids.into_iter().skip(1) {
        host.release_persistence_reader(Some(services), Some(startup), security, &sample, Some(r))
            .unwrap();
    }
    assert_eq!(
        host.persistence_page(
            Some(services),
            Some(startup),
            security,
            &sample,
            "all",
            false,
            0,
            Some(2),
        )
        .unwrap_err()
        .code(),
        "missing"
    );

    // --activity-view 模式下 Services/Startup 零写盘，且不污染 strata.security 的 state.json。
    let state_base = root
        .0
        .join("data")
        .join(core.current_user())
        .join("plugins/state");
    for id in ["strata.services", "strata.startup"] {
        for file in ["state.json", "inventory.json", "events.jsonl", "samples", "released"] {
            assert!(!state_base.join(id).join(file).exists(), "{id} wrote {file}");
        }
    }
    assert!(!state_base.join("strata.security/state.json").exists());

    // 暂停 Services 不误伤纯 Startup 持久化视图；恢复与强退重启后恢复正常。
    let st_only: Value = serde_json::from_str(
        &host
            .deliver_persistence(
                inbox.register_persistence(None, Some(startup), security, "all").unwrap(),
                "all",
            )
            .unwrap(),
    )
    .unwrap();
    let st_only_sample = st_only["sample"].as_str().unwrap().to_owned();
    host.pause("strata.services").unwrap();
    assert_eq!(
        host.deliver_persistence(
            inbox.register_persistence(Some(services), None, security, "all").unwrap(),
            "all",
        )
        .unwrap_err()
        .code(),
        "paused"
    );
    let st_still_ok: Value = serde_json::from_str(
        &host
            .persistence_page(
                None,
                Some(startup),
                security,
                &st_only_sample,
                "all",
                false,
                0,
                None,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(st_still_ok["sample"], st_only_sample);
    host.resume("strata.services").unwrap();
    host.release_persistence_reader(None, Some(startup), security, &st_only_sample, None)
        .unwrap();

    for id in ["strata.services", "strata.startup", "strata.security"] {
        let stale = inbox
            .register_persistence(Some(services), Some(startup), security, "all")
            .unwrap();
        host.fault(id).unwrap();
        assert!(host.deliver_persistence(stale, "all").is_err());
        let restarted = if id == "strata.security" {
            host.start(id).unwrap().pid.unwrap()
        } else {
            host.start_activity_view(id).unwrap().pid.unwrap()
        };
        match id {
            "strata.services" => services = restarted,
            "strata.startup" => startup = restarted,
            _ => security = restarted,
        }
        let recovered: Value = serde_json::from_str(
            &host
                .deliver_persistence(
                    inbox
                        .register_persistence(Some(services), Some(startup), security, "all")
                        .unwrap(),
                    "all",
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(recovered["servicesPid"], services);
        assert_eq!(recovered["startupPid"], startup);
        assert_eq!(recovered["securityPid"], security);
        host.release_persistence_reader(
            Some(services),
            Some(startup),
            security,
            recovered["sample"].as_str().unwrap(),
            None,
        )
        .unwrap();
    }

    // 范围变更、取消勾选、锁库与宿主析构均阻断旧票据。
    let waiting = inbox
        .register_persistence(Some(services), Some(startup), security, "all")
        .unwrap();
    host.set_collection_scope(CollectionScope::default()).unwrap();
    host.set_collection_scope(scope).unwrap();
    assert!(host.deliver_persistence(waiting, "all").is_err());

    let waiting = inbox
        .register_persistence(Some(services), Some(startup), security, "all")
        .unwrap();
    core.opt_in(&["strata.security".to_owned()]).unwrap();
    assert!(host.deliver_persistence(waiting, "all").is_err());
    core.opt_in(&ids.map(str::to_owned)).unwrap();

    let waiting = inbox
        .register_persistence(Some(services), Some(startup), security, "all")
        .unwrap();
    core.lock().unwrap();
    assert!(host.deliver_persistence(waiting, "all").is_err());
    drop(host);
    assert!(inbox.register_persistence(Some(services), Some(startup), security, "all").is_err());
}

#[test]
fn shared_persistence_and_dependency_reuse_over_bridge() {
    if !in_isolated_layout("shared_persistence_and_dependency_reuse_over_bridge") {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let exe = std::env::current_exe().unwrap();
    let ids = [
        "strata.process",
        "strata.dependency",
        "strata.services",
        "strata.startup",
        "strata.security",
    ];
    exchange(
        &bridge,
        json!({
            "command": "set-scope",
            "roots": [exe.parent().unwrap()],
            "watchProcesses": true,
            "software": ["monitor-integration-test"]
        }),
        200,
    );
    choose(&bridge, &ids);
    command(&bridge, "start-live");
    let [process, dependency, services, startup, security] =
        ids.map(|id| plugin(&bridge, id)["pid"].as_u64().unwrap());

    let open = json!({
        "command": "shared-persistence",
        "op": "open",
        "securityPid": security,
        "servicesPid": services,
        "startupPid": startup,
        "kind": "all"
    });
    for bad in [
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":null,"startupPid":null,"kind":"all"}),
        json!({"command":"shared-persistence","op":"open","securityPid":0,"servicesPid":services,"startupPid":startup,"kind":"all"}),
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":security,"startupPid":startup,"kind":"all"}),
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":services,"startupPid":services,"kind":"all"}),
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":services,"startupPid":startup,"kind":"all","reader":1}),
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":services,"startupPid":startup,"kind":"all","flaggedOnly":true}),
        json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":services,"startupPid":startup,"kind":"unknown"}),
    ] {
        exchange(&bridge, bad, 403);
    }
    assert_eq!(
        exchange(
            &bridge,
            json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":null,"startupPid":startup,"kind":"service"}),
            400,
        )["error"],
        "invalid_input"
    );
    assert_eq!(
        exchange(
            &bridge,
            json!({"command":"shared-persistence","op":"open","securityPid":security,"servicesPid":services,"startupPid":null,"kind":"task"}),
            400,
        )["error"],
        "invalid_input"
    );

    // 6 线程并发打开持久化视图，每批合流共享同一采样且初始 flaggedOnly 恒为 false。
    let pages = std::thread::scope(|threads| {
        let gate = std::sync::Arc::new(std::sync::Barrier::new(6));
        let tasks: Vec<_> = (0..6)
            .map(|_| {
                let gate = gate.clone();
                let bridge = &bridge;
                let body = open.clone();
                threads.spawn(move || {
                    gate.wait();
                    exchange(bridge, body, 200)
                })
            })
            .collect();
        tasks.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
    });
    let mut groups = std::collections::BTreeMap::<String, Vec<&Value>>::new();
    for page in &pages {
        assert_eq!(page["securityPid"], security);
        assert_eq!(page["servicesPid"], services);
        assert_eq!(page["startupPid"], startup);
        assert_eq!(page["flaggedOnly"], false);
        assert!(page["rows"].as_array().unwrap().len() <= 24);
        groups
            .entry(page["sample"].as_str().unwrap().to_owned())
            .or_default()
            .push(page);
    }
    for (sample, batch) in &groups {
        let first_svc = batch[0]["servicesSequence"].as_str().unwrap();
        let first_st = batch[0]["startupSequence"].as_str().unwrap();
        let mut seen_readers = std::collections::BTreeSet::new();
        for item in batch {
            assert_eq!(item["servicesSequence"], first_svc);
            assert_eq!(item["startupSequence"], first_st);
            if batch.len() == 1 {
                assert!(item.get("reader").is_none());
                assert!(item.get("requests").is_none());
            } else {
                assert_eq!(item["requests"], batch.len());
                assert!(seen_readers.insert(item["reader"].as_u64().unwrap()));
            }
        }
        // 清理每批读者，重复 clear 无害返回 ok:true。
        for item in batch {
            let mut clear = json!({
                "command": "shared-persistence",
                "op": "clear",
                "securityPid": security,
                "servicesPid": services,
                "startupPid": startup,
                "sample": sample
            });
            if let Some(reader) = item.get("reader") {
                clear["reader"] = reader.clone();
            }
            assert_eq!(exchange(&bridge, clear.clone(), 200)["ok"], true);
            assert_eq!(exchange(&bridge, clear, 200)["ok"], true);
        }
    }

    // 7 键 shared-dependencies 复用共享 Services + Startup，并校验与纯 Process+Dependency 隔离。
    let list = exchange(
        &bridge,
        json!({"command":"shared-dependencies","op":"programs","sourcePid":process,"dependencyPid":dependency}),
        200,
    );
    let paths = list["paths"].clone();
    exchange(
        &bridge,
        json!({"command":"shared-dependencies","op":"trace","sourcePid":process,"dependencyPid":dependency,"paths":paths,"servicesPid":null,"startupPid":null}),
        403,
    );
    let traced = exchange(
        &bridge,
        json!({"command":"shared-dependencies","op":"trace","sourcePid":process,"dependencyPid":dependency,"paths":paths,"servicesPid":services,"startupPid":startup}),
        200,
    );
    assert!(traced["servicesSequence"].as_str().unwrap().parse::<u64>().unwrap() > 0);
    assert!(traced["startupSequence"].as_str().unwrap().parse::<u64>().unwrap() > 0);
    assert!(matches!(
        traced["startup"].as_str(),
        Some("windows" | "host_files" | "partial")
    ));
    let traced_sample = traced["sample"].as_str().unwrap().to_owned();
    assert_eq!(
        exchange(
            &bridge,
            json!({"command":"shared-dependencies","op":"page","sourcePid":process,"dependencyPid":dependency,"paths":paths,"sample":traced_sample,"offset":0}),
            200,
        )["servicesSequence"],
        traced["servicesSequence"]
    );

    // 暂停 Services 必须使绑定 services 的依赖图失效，但不能误伤纯 Process+Dependency 图。
    exchange(
        &bridge,
        json!({"command":"pause-sampler","plugin":"strata.services","pid":services}),
        200,
    );
    assert_eq!(
        exchange(
            &bridge,
            json!({"command":"shared-dependencies","op":"page","sourcePid":process,"dependencyPid":dependency,"paths":paths,"sample":traced_sample,"offset":0}),
            400,
        )["error"],
        "missing"
    );
    exchange(
        &bridge,
        json!({"command":"resume-sampler","plugin":"strata.services","pid":services}),
        200,
    );
    let pure = exchange(
        &bridge,
        json!({"command":"shared-dependencies","op":"trace","sourcePid":process,"dependencyPid":dependency,"paths":paths}),
        200,
    );
    assert!(pure.get("servicesSequence").is_none());
    let pure_sample = pure["sample"].as_str().unwrap().to_owned();
    exchange(
        &bridge,
        json!({"command":"pause-sampler","plugin":"strata.services","pid":services}),
        200,
    );
    assert_eq!(
        exchange(
            &bridge,
            json!({"command":"shared-dependencies","op":"page","sourcePid":process,"dependencyPid":dependency,"paths":paths,"sample":pure_sample,"offset":0}),
            200,
        )["sample"],
        pure_sample
    );
    exchange(
        &bridge,
        json!({"command":"resume-sampler","plugin":"strata.services","pid":services}),
        200,
    );

    // 确认 --activity-view 零写盘。
    let state = exchange(&bridge, Value::Null, 200);
    let base = root
        .0
        .join("data")
        .join(state["user"].as_str().unwrap())
        .join("plugins/state");
    for id in ["strata.services", "strata.startup"] {
        for file in ["state.json", "inventory.json", "events.jsonl", "samples", "released"] {
            assert!(!base.join(id).join(file).exists(), "{id} wrote {file}");
        }
    }
    command(&bridge, "stop");
}

#[test]
fn all_24_official_plugins_toggle_run_and_hot_reload_without_expanding_grants() {
    if !in_isolated_layout(
        "all_24_official_plugins_toggle_run_and_hot_reload_without_expanding_grants",
    ) {
        return;
    }
    let root = Fixture::new();
    root.select(&[]);
    let bridge = root.bridge();
    let interface = if cfg!(windows) {
        "Loopback Pseudo-Interface 1"
    } else {
        "lo"
    };
    exchange(
        &bridge,
        json!({
            "command": "set-scope",
            "roots": [root.0.join("scope")],
            "watchProcesses": true,
            "interfaces": [interface]
        }),
        200,
    );
    let out_of_process = [
        "strata.pulse",
        "strata.net",
        "strata.apps",
        "strata.process",
        "strata.services",
        "strata.startup",
        "strata.security",
        "strata.snapshot",
        "strata.rules",
        "strata.health",
        "strata.timeline",
        "strata.budget",
        "strata.mcp",
        "strata.filter",
        "strata.disk",
        "strata.script",
        "strata.dependency",
        "strata.trust",
        "strata.update",
        "strata.tag",
        "strata.storage",
    ];
    let in_process = ["strata.registry", "strata.env", "strata.trace"];
    let state = exchange(&bridge, Value::Null, 200);
    let supported = state["supportedMonitors"].as_array().unwrap();
    for id in out_of_process.into_iter().chain(in_process) {
        assert!(
            supported.contains(&json!(id)),
            "supportedMonitors missing {id}: {supported:?}"
        );
    }
    assert!(!supported.contains(&json!("strata.rescue")));
    assert_eq!(supported.len(), 24);

    // 救援插件严格排除，且非法重载请求一律返回 403。
    exchange(
        &bridge,
        json!({"command":"opt-in","ids":["strata.rescue"]}),
        400,
    );
    for bad in [
        json!({"command":"reload-plugin","plugin":"strata.rescue"}),
        json!({"command":"reload-plugin","plugin":"unknown.plugin"}),
        json!({"command":"reload-plugin","plugin":"strata.pulse","extra":true}),
    ] {
        exchange(&bridge, bad, 403);
    }

    let mut initial_grants = std::collections::BTreeMap::new();
    for id in out_of_process.into_iter().chain(in_process) {
        let entry = plugin(&bridge, id);
        initial_grants.insert(id, entry["grants"].clone());
    }

    let active_ids: Vec<&str> = if cfg!(windows) {
        out_of_process.into_iter().chain(in_process).collect()
    } else {
        out_of_process.into_iter().collect()
    };
    choose(&bridge, &active_ids);
    command(&bridge, "start-live");

    let mut pids = std::collections::BTreeMap::new();
    for id in out_of_process {
        let entry = plugin(&bridge, id);
        assert_eq!(entry["phase"], "running", "{id}: {entry}");
        assert_eq!(entry["grants"], initial_grants[id], "{id} grants changed");
        pids.insert(id, entry["pid"].as_u64().expect(id));
    }
    #[cfg(windows)]
    for id in in_process {
        let entry = plugin(&bridge, id);
        assert_eq!(entry["phase"], "running", "{id}: {entry}");
        assert_eq!(entry["grants"], initial_grants[id], "{id} grants changed");
        let reloaded = exchange(
            &bridge,
            json!({"command":"reload-plugin","plugin":id}),
            200,
        );
        assert_eq!(reloaded["ok"], true, "{id}: {reloaded}");
        assert_eq!(reloaded["plugin"]["id"], id);
        assert_eq!(reloaded["plugin"]["phase"], "running");
        assert_eq!(reloaded["plugin"]["grants"], initial_grants[id]);
    }

    let pid = pids["strata.net"];
    let query = json!({"command":"net-query","capability":"net.observe"});
    let sample = exchange(&bridge, query.clone(), 200);
    assert_eq!(sample["stats_state"], "pending", "{sample}");
    let status = json!({"command":"net-stats-status","pid":pid});
    let pending = exchange(&bridge, status.clone(), 200);
    assert_eq!(pending["state"], "pending", "{pending}");
    assert_eq!(pending["since"], sample["stats_since"]);
    assert_eq!(exchange(&bridge, status.clone(), 200), pending);
    let save = json!({"command":"net-save-stats","pid":pid});
    for cmd in ["net-stats-status", "net-save-stats"] {
        exchange(&bridge, json!({"command":cmd}), 403);
        exchange(&bridge, json!({"command":cmd,"pid":0}), 403);
        exchange(&bridge, json!({"command":cmd,"pid":pid,"payload":"{}"}), 403);
        exchange(&bridge, json!({"command":cmd,"pid":pid,"capability":"net.policy"}), 403);
    }
    assert_eq!(exchange(&bridge, status.clone(), 200), pending);
    let committed = exchange(&bridge, save.clone(), 200);
    assert_eq!(committed["state"], "saved", "{committed}");
    assert_eq!(committed["observations"], pending["observations"]);
    assert!(committed["since"].is_null());
    assert_eq!(exchange(&bridge, status.clone(), 200), committed);
    assert_eq!(exchange(&bridge, save.clone(), 200), committed);
    assert_eq!(exchange(&bridge, query, 200)["stats_state"], "pending");
    let tail = exchange(&bridge, status.clone(), 200);
    assert_eq!(
        tail["observations"].as_str().unwrap().parse::<u64>().unwrap(),
        committed["observations"].as_str().unwrap().parse::<u64>().unwrap() + 1
    );

    for id in out_of_process {
        let old_pid = pids[id];
        let reloaded = exchange(
            &bridge,
            json!({"command":"reload-plugin","plugin":id}),
            200,
        );
        assert_eq!(reloaded["ok"], true, "{id}: {reloaded}");
        let view = &reloaded["plugin"];
        assert_eq!(view["id"], id);
        assert_eq!(view["phase"], "running", "{id}: {reloaded}");
        assert_eq!(view["grants"], initial_grants[id], "{id} grants changed");
        let new_pid = view["pid"].as_u64().expect(id);
        assert_ne!(new_pid, old_pid, "{id} did not restart with a new PID");
        if id == "strata.net" {
            exchange(&bridge, save.clone(), 403);
            exchange(&bridge, status.clone(), 403);
            let restored = exchange(&bridge, json!({"command":"net-stats-status","pid":new_pid}), 200);
            assert_eq!(restored["state"], "saved", "{restored}");
            assert_eq!(restored["observations"], tail["observations"]);
        }
        pids.insert(id, new_pid);
        let state_after = exchange(&bridge, Value::Null, 200);
        let plugins_after = state_after["plugins"].as_array().unwrap();
        for other in out_of_process {
            if other == id {
                continue;
            }
            let sibling = plugins_after
                .iter()
                .find(|entry| entry["id"] == other)
                .unwrap();
            assert_eq!(sibling["pid"], pids[other], "{other} changed during reload of {id}");
            assert_eq!(sibling["grants"], initial_grants[other]);
        }
    }

    command(&bridge, "stop");
}

#[test]
fn cross_consumer_persistence_and_dependency_share_one_sample() {
    if !in_isolated_layout("cross_consumer_persistence_and_dependency_share_one_sample") {
        return;
    }
    let root = Fixture::new();
    let exe = std::env::current_exe().unwrap();
    let ids = [
        "strata.process",
        "strata.dependency",
        "strata.services",
        "strata.startup",
        "strata.security",
    ];
    let mut core = root.core();
    core.choose_location(&root.0.join("data"), Some("en"), false).unwrap();
    core.opt_in(&ids.map(str::to_owned)).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![exe.parent().unwrap().to_owned()],
        watch_processes: true,
        software: vec!["monitor-integration-test".to_owned()],
        ..Default::default()
    })
    .unwrap();
    core.build_baseline().unwrap();
    let mut host = core.open_plugins(&runtime()).unwrap();
    let scope = core.onboarding().unwrap().scope;
    host.set_collection_scope(scope).unwrap();
    let start_sampler = |host: &mut winstrata_core::PluginHost, id: &str| {
        let report = host.monitor_candidate(id).unwrap();
        host.set_monitor_enabled(&report, true).unwrap();
        host.start_activity_view(id).unwrap().pid.unwrap()
    };
    let process = start_sampler(&mut host, "strata.process");
    let services = start_sampler(&mut host, "strata.services");
    let startup = start_sampler(&mut host, "strata.startup");
    let dependency = host.enable("strata.dependency").unwrap().pid.unwrap();
    let security = host.enable("strata.security").unwrap().pid.unwrap();

    let inbox = host.activity_requests();
    let trace = json!({"op":"trace","paths":[exe]}).to_string();

    // 方向 1：Persistence 先封组，Dependency 复用同一份 Services + Startup 采样。
    let per_ticket = inbox
        .register_persistence(Some(services), Some(startup), security, "all")
        .unwrap();
    let dep_ticket = inbox
        .register_dependencies_with_persistence(
            process,
            dependency,
            &trace,
            Some(services),
            Some(startup),
        )
        .unwrap();
    let per: Value =
        serde_json::from_str(&host.deliver_persistence(per_ticket, "all").unwrap()).unwrap();
    let dep: Value = serde_json::from_str(&host.deliver_dependencies(dep_ticket).unwrap()).unwrap();
    assert_eq!(dep["servicesSequence"], per["servicesSequence"]);
    assert_eq!(dep["startupSequence"], per["startupSequence"]);
    host.release_persistence_reader(
        Some(services),
        Some(startup),
        security,
        per["sample"].as_str().unwrap(),
        None,
    )
    .unwrap();
    host.release_dependency_reader(process, dependency, dep["sample"].as_str().unwrap(), None)
        .unwrap();

    // 方向 2：Dependency 先封组，Persistence 复用同一份 Services + Startup 采样。
    let dep_ticket2 = inbox
        .register_dependencies_with_persistence(
            process,
            dependency,
            &trace,
            Some(services),
            Some(startup),
        )
        .unwrap();
    let per_ticket2 = inbox
        .register_persistence(Some(services), Some(startup), security, "service")
        .unwrap();
    let dep2: Value = serde_json::from_str(&host.deliver_dependencies(dep_ticket2).unwrap()).unwrap();
    let per2: Value =
        serde_json::from_str(&host.deliver_persistence(per_ticket2, "service").unwrap()).unwrap();
    assert_eq!(per2["servicesSequence"], dep2["servicesSequence"]);
    assert_eq!(per2["startupSequence"], dep2["startupSequence"]);
    assert_eq!(per2["kind"], "service");
    host.release_persistence_reader(
        Some(services),
        Some(startup),
        security,
        per2["sample"].as_str().unwrap(),
        None,
    )
    .unwrap();
    host.release_dependency_reader(process, dependency, dep2["sample"].as_str().unwrap(), None)
        .unwrap();

    // 第三组在首次实测后才登记。中间组能转交新取的来源，不能把继承的旧帧再交一次。
    for (svc, st, inherited, fresh) in [
        (Some(services), None, "servicesSequence", "startupSequence"),
        (None, Some(startup), "startupSequence", "servicesSequence"),
    ] {
        let first = inbox.register_persistence(svc, st, security, "all").unwrap();
        let middle = inbox
            .register_dependencies_with_persistence(
                process, dependency, &trace, Some(services), Some(startup),
            )
            .unwrap();
        let a: Value = serde_json::from_str(&host.deliver_persistence(first, "all").unwrap()).unwrap();
        host.release_persistence_reader(svc, st, security, a["sample"].as_str().unwrap(), None)
            .unwrap();
        let last = inbox
            .register_persistence(Some(services), Some(startup), security, "all")
            .unwrap();
        let b: Value = serde_json::from_str(&host.deliver_dependencies(middle).unwrap()).unwrap();
        let c: Value = serde_json::from_str(&host.deliver_persistence(last, "all").unwrap()).unwrap();
        let sequence = |row: &Value, field: &str| row[field].as_str().unwrap().parse::<u64>().unwrap();
        assert_eq!(sequence(&a, inherited), sequence(&b, inherited));
        assert_eq!(sequence(&b, fresh), sequence(&c, fresh));
        assert!(sequence(&c, inherited) > sequence(&b, inherited), "late reader reused {inherited}");
        host.release_dependency_reader(process, dependency, b["sample"].as_str().unwrap(), None)
            .unwrap();
        host.release_persistence_reader(
            Some(services), Some(startup), security, c["sample"].as_str().unwrap(), None,
        )
        .unwrap();
    }
}
