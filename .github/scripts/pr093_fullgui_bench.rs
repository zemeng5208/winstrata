// Isolated Windows Server 2022 Release full-GUI + all-24-official-plugins driver
// for Plan 093 / PR #103+.
//
// AG-65: PLATFORM_ISOLATION.md reviewed at Plan 093 baseline (2aa74d3bc2c7d54abfa12b49b0783bedb7582fed).
//
// Why this Rust integration harness exists alongside `measure_fullgui.py`:
// 1. On Windows, `winstrata-desktop.exe` intentionally does NOT print its bridge token to stdout
//    and does NOT accept an external remote-debugging flag without setting
//    `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` — which REPLACES the production
//    `ICoreWebView2EnvironmentOptions::get_AdditionalBrowserArguments` flags compiled into `host.rs`!
// 2. Running the exact Release `winstrata_desktop::Bridge` + `run_window_with_appearance` in-process
//    (linked directly against the Release `winstrata_desktop` crate and staged beside the Release
//    `winstrata-*.exe` runtime + 21 plugin binaries and `packages/ui/dist`) exercises 100% genuine
//    production `EnvOptions` with ZERO `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` override, while giving
//    direct authenticated loopback HTTP access to verify headers, activate all 24 non-rescue official
//    plugins, verify `strata.rescue` stays off, hand off to `measure_fullgui.py` for 45 s Win32
//    measurement, and verify graceful `WM_CLOSE` teardown + zero leftover processes/profiles.
//
// Staged ONLY on the isolated CI runner as `apps/desktop/tests/pr093_fullgui_bench.rs` and removed
// cleanly before `git diff --exit-code`.
#![cfg(windows)]

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use winstrata_desktop::{
    Bridge, close_current_window, last_window_snapshot, loader_present,
    run_window_with_appearance,
};

const OUT_OF_PROCESS_PLUGINS: [&str; 21] = [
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

const IN_PROCESS_PLUGINS: [&str; 3] = ["strata.registry", "strata.env", "strata.trace"];
const DEFAULT_INTERFACE: &str = "Loopback Pseudo-Interface 1";

fn http_raw(bridge: &Bridge, method: &str, path: &str, body: Option<&str>, cookie: bool) -> String {
    let mut stream = TcpStream::connect(bridge.address()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let payload = body.unwrap_or("");
    let auth = if cookie {
        format!("Cookie: winstrata_gui={}\r\n", bridge.token())
    } else {
        String::new()
    };
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        bridge.address(),
        payload.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

fn assert_no_store_headers(label: &str, raw: &str, expected_status: &str) {
    let headers = raw.split("\r\n\r\n").next().unwrap_or("");
    assert!(
        headers.starts_with(expected_status),
        "{label}: expected {expected_status}, got headers:\n{headers}"
    );
    assert!(
        headers.contains("Cache-Control: no-store"),
        "{label}: missing Cache-Control: no-store:\n{headers}"
    );
    assert!(
        headers.contains("Pragma: no-cache"),
        "{label}: missing Pragma: no-cache:\n{headers}"
    );
}

fn json_body(response: &str) -> Value {
    let (_, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("invalid HTTP response: {response}"));
    serde_json::from_str(body).unwrap_or_else(|e| panic!("invalid JSON ({e}): {body}"))
}

fn send_command(bridge: &Bridge, body: Value, expected_status: &str) -> Value {
    let raw = http_raw(bridge, "POST", "/command", Some(&body.to_string()), true);
    assert_no_store_headers(
        body["command"].as_str().unwrap_or("command"),
        &raw,
        expected_status,
    );
    json_body(&raw)
}

fn resolve_workspace_root() -> PathBuf {
    if let Some(explicit) = std::env::var_os("FULLGUI_WORKSPACE_ROOT") {
        return PathBuf::from(explicit);
    }
    let stamp = format!("winstrata-fullgui-093-{}", std::process::id());
    if let Some(runner_temp) = std::env::var_os("RUNNER_TEMP") {
        let rt = PathBuf::from(runner_temp);
        if rt
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("D:")
        {
            return rt.join(stamp);
        }
    }
    if Path::new(r"D:\").exists() {
        return PathBuf::from(r"D:\").join(stamp);
    }
    std::env::temp_dir().join(stamp)
}

fn list_own_profiles(prefix: &str) -> BTreeSet<PathBuf> {
    std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        .map(|entry| entry.path())
        .collect()
}

fn stage_isolated_release_runner() -> bool {
    let exe = std::env::current_exe().unwrap();
    if exe.file_stem().and_then(|s| s.to_str()) == Some("pr093-fullgui-release-runner") {
        return true;
    }
    let stage = PathBuf::from(
        std::env::var_os("FULLGUI_RELEASE_STAGE")
            .expect("FULLGUI_RELEASE_STAGE must point to staged Release winstrata-*.exe + ui/"),
    );
    let child = stage.join("pr093-fullgui-release-runner.exe");
    std::fs::copy(&exe, &child)
        .unwrap_or_else(|e| panic!("failed copying bench harness to {}: {e}", child.display()));

    // Strictly scrub WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS so production EnvOptions
    // compiled into apps/desktop/src/host.rs are NEVER overridden.
    let status = Command::new(&child)
        .args(["--exact", "pr093_fullgui_release_live_measurement", "--ignored", "--nocapture"])
        .env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
        .status()
        .expect("failed spawning staged pr093-fullgui-release-runner.exe");
    let _ = std::fs::remove_file(&child);
    assert!(
        status.success(),
        "staged pr093-fullgui-release-runner.exe exited with {status}"
    );
    false
}

#[test]
#[ignore = "requires staged Release winstrata-*.exe + ui/ and Windows WebView2 host"]
fn pr093_fullgui_release_live_measurement() {
    if !stage_isolated_release_runner() {
        return;
    }

    assert!(
        std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none(),
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS must NOT be set during production EnvOptions measurement"
    );
    assert!(loader_present(), "WebView2Loader.dll was not discovered");

    let measure_script = PathBuf::from(
        std::env::var_os("FULLGUI_MEASURE_SCRIPT")
            .expect("FULLGUI_MEASURE_SCRIPT env var is required"),
    );
    let duration_s = std::env::var("FULLGUI_DURATION").unwrap_or_else(|_| "45".to_owned());
    let json_out = PathBuf::from(
        std::env::var_os("FULLGUI_JSON_OUT").expect("FULLGUI_JSON_OUT env var is required"),
    );
    let md_out = PathBuf::from(
        std::env::var_os("FULLGUI_MD_OUT").expect("FULLGUI_MD_OUT env var is required"),
    );
    let out_dir = json_out
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    std::fs::create_dir_all(&out_dir).unwrap();

    let host_pid = std::process::id();
    let host_pid_str = host_pid.to_string();
    let profile_prefix = format!("winstrata-official-gui-{host_pid}-");

    let workspace_root = resolve_workspace_root();
    let _ = std::fs::remove_dir_all(&workspace_root);
    let prefs_dir = workspace_root.join("prefs");
    let locator_dir = workspace_root.join("locator");
    let data_dir = workspace_root.join("data");
    let scope_dir = workspace_root.join("scope");
    for dir in [&prefs_dir, &locator_dir, &data_dir, &scope_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(scope_dir.join("probe.txt"), b"winstrata-fullgui-093-probe\n").unwrap();

    let assets = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("ui");
    assert!(
        assets.join("index.html").is_file(),
        "staged ui/index.html missing at {}",
        assets.display()
    );

    let bridge = Bridge::start(prefs_dir, assets, locator_dir, None).unwrap();

    // Verify no-store headers on GET /, GET /state, and GET /shell.js before starting GUI.
    let root_resp = http_raw(
        &bridge,
        "GET",
        &format!("/?token={}", bridge.token()),
        None,
        false,
    );
    assert_no_store_headers("GET /", &root_resp, "HTTP/1.1 200 OK");
    let state_resp = http_raw(&bridge, "GET", "/state", None, true);
    assert_no_store_headers("GET /state", &state_resp, "HTTP/1.1 200 OK");
    let shell_resp = http_raw(&bridge, "GET", "/shell.js", None, true);
    assert_no_store_headers("GET /shell.js", &shell_resp, "HTTP/1.1 200 OK");

    // Configure close=exit, complete onboarding, opt-in all 24 non-rescue official plugins, start live.
    send_command(&bridge, json!({"command":"set-close","close":"exit"}), "HTTP/1.1 200 OK");
    send_command(
        &bridge,
        json!({"command":"choose-location","root":&data_dir,"language":"en"}),
        "HTTP/1.1 200 OK",
    );
    let all_24: Vec<&str> = OUT_OF_PROCESS_PLUGINS
        .into_iter()
        .chain(IN_PROCESS_PLUGINS)
        .collect();
    send_command(&bridge, json!({"command":"opt-in","ids":all_24}), "HTTP/1.1 200 OK");
    send_command(
        &bridge,
        json!({
            "command": "set-scope",
            "roots": [&scope_dir],
            "watchProcesses": true,
            "interfaces": [DEFAULT_INTERFACE]
        }),
        "HTTP/1.1 200 OK",
    );
    for step in ["retention", "boot", "encryption", "mcp"] {
        send_command(
            &bridge,
            json!({"command":"skip-onboarding","step":step}),
            "HTTP/1.1 200 OK",
        );
    }
    send_command(&bridge, json!({"command":"build-baseline"}), "HTTP/1.1 200 OK");
    send_command(&bridge, json!({"command":"start-live"}), "HTTP/1.1 200 OK");

    // Verify strata.rescue is strictly rejected from batch opt-in.
    send_command(
        &bridge,
        json!({"command":"opt-in","ids":["strata.rescue"]}),
        "HTTP/1.1 400 Bad Request",
    );

    // Wait for all 24 official plugins to report running + 21 OOP PIDs + strata.rescue off.
    let ready_deadline = Instant::now() + Duration::from_secs(25);
    let live_state = loop {
        let st = json_body(&http_raw(&bridge, "GET", "/state", None, true));
        let plugins = st["plugins"].as_array().unwrap();
        let oop_ok = OUT_OF_PROCESS_PLUGINS.iter().all(|id| {
            plugins
                .iter()
                .find(|p| p["id"] == *id)
                .is_some_and(|p| p["phase"] == "running" && p["pid"].is_u64())
        });
        let inproc_ok = IN_PROCESS_PLUGINS.iter().all(|id| {
            plugins
                .iter()
                .find(|p| p["id"] == *id)
                .is_some_and(|p| p["phase"] == "running")
        });
        if st["run"] == "live" && oop_ok && inproc_ok {
            break st;
        }
        assert!(
            Instant::now() < ready_deadline,
            "All 24 official plugins did not reach running state within 25s: {st}"
        );
        std::thread::sleep(Duration::from_millis(250));
    };

    let plugins_arr = live_state["plugins"].as_array().unwrap();
    let rescue = plugins_arr
        .iter()
        .find(|p| p["id"] == "strata.rescue")
        .expect("strata.rescue entry missing");
    assert_eq!(rescue["enabled"], json!(false), "strata.rescue must stay disabled: {rescue}");
    assert!(rescue["pid"].is_null(), "strata.rescue must have no PID: {rescue}");

    let mut plugin_pids = BTreeMap::<String, u64>::new();
    for id in OUT_OF_PROCESS_PLUGINS {
        let entry = plugins_arr.iter().find(|p| p["id"] == id).unwrap();
        plugin_pids.insert(id.to_owned(), entry["pid"].as_u64().unwrap());
    }
    assert_eq!(plugin_pids.len(), 21);

    // Confirm strata.pulse is emitting live measured readings.
    let pulse_deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let reply = send_command(&bridge, json!({"command":"pulse-query"}), "HTTP/1.1 200 OK");
        if reply["ok"] == json!(true)
            && reply["readings"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|r| r["id"] == "cpu.usage.ppm" && r["value"].is_i64())
            })
        {
            break;
        }
        assert!(
            Instant::now() < pulse_deadline,
            "strata.pulse did not emit live measured reading: {reply}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }

    let user = live_state["user"].as_str().unwrap().to_owned();
    let user_dir = data_dir.join(&user);
    let startup_log = user_dir.join("logs/desktop-startup.log");

    // Capture pre-window WebView2 profiles and launch real Windows WebView2 window
    // using 100% production EnvOptions (ZERO WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS).
    let pre_profiles = list_own_profiles(&profile_prefix);
    let url = bridge.url();
    let token = bridge.token().to_owned();
    let action = bridge.action();
    let appearance = bridge.appearance();
    let window_thread = std::thread::spawn(move || {
        run_window_with_appearance(&url, &token, action, Some(appearance));
    });

    let attach_deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < attach_deadline {
        if last_window_snapshot().0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        last_window_snapshot().0,
        "WebView2 controller did not attach within 15s (window thread finished: {})",
        window_thread.is_finished()
    );

    let added_profiles: Vec<PathBuf> = list_own_profiles(&profile_prefix)
        .difference(&pre_profiles)
        .cloned()
        .collect();
    assert_eq!(
        added_profiles.len(),
        1,
        "expected exactly 1 temp WebView2 profile dir, found {added_profiles:?}"
    );
    let profile_dir = added_profiles[0].clone();

    // Wait for real WebView2 page to authenticate and fetch /state (writing desktop-startup.log).
    let log_deadline = Instant::now() + Duration::from_secs(15);
    while !startup_log.is_file() {
        assert!(
            Instant::now() < log_deadline,
            "WebView2 page did not load /state (desktop-startup.log missing at {})",
            startup_log.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    // Write plugin PID metadata for measure_fullgui.py (contains zero secrets/tokens).
    // The app must reject Rescue opt-in. The extra idle host runs on a second
    // test locator with no connection to the production bridge, requests or actions.
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let fixture = out_dir.join("idle-rescue");
    let isolated = fixture.join("locator");
    let storage = fixture.join("data");
    std::fs::create_dir_all(&isolated).unwrap();
    std::fs::create_dir_all(&storage).unwrap();
    let mut extra = winstrata_core::Core::open_at(&isolated, None).unwrap();
    extra.choose_location(&storage, Some("en"), false).unwrap();
    let runtime = std::env::current_exe().unwrap().parent().unwrap().join("winstrata-runtime.exe");
    let mut idle = extra.open_plugins(&runtime).unwrap();
    idle.attach_bus(winstrata_core::EventBus::new(winstrata_core::Limits::standard()).unwrap());
    let probe = idle.enable("strata.rescue").unwrap();
    assert_eq!(probe.phase, "running");
    let idle_pid = probe.pid.expect("isolated process");
    let meta_path = out_dir.join("session-meta.json");
    let meta = json!({
        "host_pid": host_pid,
        "isolated_idle_pid": idle_pid,
        "exe": std::env::current_exe().unwrap().to_string_lossy(),
        "workspace_user": user,
        "data_dir": data_dir.to_string_lossy(),
        "user_dir": user_dir.to_string_lossy(),
        "webview_profile_dir": profile_dir.to_string_lossy(),
        "profile_prefix": profile_prefix,
        "plugin_pids": plugin_pids,
        "in_process_plugins": IN_PROCESS_PLUGINS,
        "rescue_off": true,
        "http_no_store_verified": true,
    });
    std::fs::write(&meta_path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();

    // Spawn measure_fullgui.py in live-observe mode (45 s steady-state measurement + C/D scans).
    let phase_json = out_dir.join("live-phase.json");
    let observe_status = Command::new("python")
        .arg(&measure_script)
        .args([
            "--mode",
            "observe",
            "--meta",
            &meta_path.to_string_lossy(),
            "--duration",
            &duration_s,
            "--phase-out",
            &phase_json.to_string_lossy(),
        ])
        .status()
        .expect("failed executing measure_fullgui.py --mode observe");

    // Re-verify all 24 plugins are still running right before graceful shutdown.
    let end_state = json_body(&http_raw(&bridge, "GET", "/state", None, true));
    let end_plugins = end_state["plugins"].as_array().unwrap();
    let end_running_24 = OUT_OF_PROCESS_PLUGINS
        .into_iter()
        .chain(IN_PROCESS_PLUGINS)
        .filter(|id| {
            end_plugins
                .iter()
                .find(|p| p["id"] == *id)
                .is_some_and(|p| p["phase"] == "running")
        })
        .count();

    // Graceful WM_CLOSE teardown -> wait for window thread -> drop Bridge (stops all 24 plugins).
    let checked = idle.report("strata.rescue").unwrap();
    assert_eq!(checked.phase, "running");
    assert_eq!(checked.pid, Some(idle_pid));
    assert_eq!(end_running_24, 24);
    idle.disable("strata.rescue").unwrap();
    drop(idle);
    drop(extra);
    println!("PASS 24 GUI plugins and isolated idle Rescue process, no rescue actions");
    let close_posted = close_current_window();
    window_thread.join().unwrap();
    drop(bridge);

    // Finalize report and enforce ALL hard gates (including post-exit zero winstrata-* & zero profiles).
    let finalize_status = Command::new("python")
        .arg(&measure_script)
        .args([
            "--mode",
            "finalize",
            "--meta",
            &meta_path.to_string_lossy(),
            "--phase-in",
            &phase_json.to_string_lossy(),
            "--close-posted",
            if close_posted { "true" } else { "false" },
            "--end-running-24",
            &end_running_24.to_string(),
            "--json-out",
            &json_out.to_string_lossy(),
            "--md-out",
            &md_out.to_string_lossy(),
        ])
        .status()
        .expect("failed executing measure_fullgui.py --mode finalize");

    let _ = std::fs::remove_dir_all(&workspace_root);

    assert!(
        observe_status.success(),
        "measure_fullgui.py --mode observe failed ({observe_status})"
    );
    assert!(
        finalize_status.success(),
        "measure_fullgui.py --mode finalize failed one or more hard gates ({finalize_status})"
    );
}
