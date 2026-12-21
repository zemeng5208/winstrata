use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use winstrata_core::{Core, EventBus, Limits, PluginHost};
use winstrata_protocols::Id;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("winstrata-pulse-{}-{serial}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create Pulse test directory: {e}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn collector() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_winstrata-strata-pulse"))
}

fn live_samples(host: &mut PluginHost) -> u64 {
    let status = host
        .call("strata.pulse", "pulse.observe", "status")
        .unwrap();
    status
        .split_whitespace()
        .next()
        .unwrap()
        .strip_prefix("samples=")
        .unwrap()
        .parse()
        .unwrap()
}

fn live_frame(host: &mut PluginHost) -> (u64, i64, String, Vec<serde_json::Value>) {
    let raw = host.call("strata.pulse", "pulse.observe", "live-v1").unwrap();
    assert!(raw.len() <= 1024);
    let frame: (u64, i64, String, Vec<serde_json::Value>) = serde_json::from_str(&raw).unwrap();
    assert!(frame.0 > 0 && frame.1 > 0);
    assert!(!frame.3.is_empty() && frame.3.len() <= 8);
    assert!(frame.3.iter().all(|row| row.as_array().unwrap().len() == 6));
    assert!(frame.3.iter().any(|row| row[0] == "memory.total.bytes"));
    assert!(frame.3.iter().all(|row| !row[0].as_str().unwrap().starts_with("process.")));
    frame
}

fn samples(state: &Path) -> u64 {
    fs::read_to_string(state.join("samples"))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

#[track_caller]
fn wait_until(deadline: Duration, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < deadline,
            "timed out waiting for a pulse sample"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn settle(state: &Path, stable_for: Duration) -> u64 {
    let start = Instant::now();
    let mut last = samples(state);
    let mut since = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(40));
        let now = samples(state);
        if now != last {
            last = now;
            since = Instant::now();
        } else if since.elapsed() >= stable_for {
            return last;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "sample count did not settle"
        );
    }
}

fn latest(state: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(state.join("latest.json")).unwrap()).unwrap()
}

fn reading<'a>(document: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    document["readings"]
        .as_array()
        .expect("readings")
        .iter()
        .find(|reading| reading["id"] == id)
        .unwrap_or_else(|| panic!("missing reading {id}"))
}

fn history(state: &Path) -> Vec<serde_json::Value> {
    let text = fs::read_to_string(state.join("history.jsonl")).unwrap_or_default();
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str(line).expect("history line"))
        .collect()
}

#[cfg(windows)]
fn check_counter_history(store: &winstrata_core::Hybrid, document: &serde_json::Value) {
    let time = document["unix_ns"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    // 只有明确配有这些计数器的客户端才要求全部实测。无 GPU 的主机仍校验来源与缺失记录。
    let require = std::env::var_os("WINSTRATA_REQUIRE_PULSE_GPU").is_some_and(|v| v == "1");
    for (id, source, min, max) in [
        ("gpu.usage.ppm", "pdh.gpu.engine", 0, 1_000_000),
        ("gpu.vram.used.bytes", "pdh.gpu.adapter", 0, i64::MAX),
        ("gpu.vram.total.bytes", "d3dkmt.segment", 0, i64::MAX),
        (
            "sensor.temperature.max.millic",
            "pdh.thermal",
            -100_000,
            250_000,
        ),
        ("cpu.temperature.millic", "pdh.thermal", -100_000, 250_000),
    ] {
        let item = reading(document, id);
        assert!(
            item["source"] == source
                || (id == "gpu.usage.ppm" && item["source"] == "pdh.gpu.engine.partial"),
            "{item}"
        );
        assert_ne!(item["reason"], "reader_absent");
        if require && id.starts_with("gpu.") {
            assert_eq!(item["status"], "measured", "{item}");
        }
        let series = Id::new(format!("pulse.{id}")).unwrap();
        let points = store.metrics(&series, 0, i64::MAX).unwrap();
        let at_time = points.iter().find(|p| p.unix_ns == time).map(|p| p.value);
        assert_eq!(at_time, item["value"].as_i64(), "{item}");
        if let Some(value) = at_time {
            assert!((min..=max).contains(&value), "{item}");
        }
    }
}

#[test]
fn counters_history_and_unsupported_readings_survive_pause_and_disable() {
    let scratch = Scratch::new();
    let locator = scratch.0.join("locator");
    let data = scratch.0.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let mut host = core.open_plugins(collector()).unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    let state = data
        .join(core.current_user())
        .join("plugins")
        .join("state")
        .join("strata.pulse");

    let before = host.report("strata.pulse").unwrap();
    assert_eq!(before.kind, "builtin");
    assert!(!before.enabled);
    assert_eq!(before.phase, "disabled");
    assert_eq!(before.availability, "ready");
    assert_eq!(
        host.uninstall("strata.pulse").unwrap_err().code(),
        "builtin_retained"
    );

    let running = host.enable("strata.pulse").unwrap();
    assert!(running.enabled);
    assert_eq!(running.phase, "running");
    #[cfg(windows)]
    let process = {
        // SAFETY: 只观察宿主刚启动的子进程，保留对象句柄防止 PID 复用影响退出判定。
        let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, running.pid.unwrap()) };
        assert!(!raw.is_null());
        // SAFETY: OpenProcess 返回一个调用方独占的句柄。
        unsafe { OwnedHandle::from_raw_handle(raw) }
    };
    let status = host
        .call("strata.pulse", "pulse.observe", "status")
        .unwrap();
    assert!(status.starts_with("samples="), "{status}");

    wait_until(Duration::from_secs(8), || {
        if samples(&state) < 2 {
            return false;
        }
        let document = latest(&state);
        reading(&document, "memory.total.bytes")["status"] == "measured"
            && reading(&document, "cpu.usage.ppm")["status"] == "measured"
    });

    let document = latest(&state);
    assert_eq!(document["store"], "committed");
    let total = reading(&document, "memory.total.bytes")["value"]
        .as_i64()
        .expect("memory total");
    let available = reading(&document, "memory.available.bytes")["value"]
        .as_i64()
        .expect("memory available");
    let used = reading(&document, "memory.used.bytes")["value"]
        .as_i64()
        .expect("memory used");
    assert!(total > 0);
    assert!(available >= 0);
    assert!(available <= total);
    assert_eq!(used, total - available);
    let cpu = reading(&document, "cpu.usage.ppm")["value"]
        .as_i64()
        .expect("cpu");
    assert!((0..=1_000_000).contains(&cpu));
    let count = reading(&document, "process.count")["value"]
        .as_i64()
        .expect("process count");
    assert!(count >= 1);

    for item in document["readings"].as_array().unwrap() {
        match item["status"].as_str() {
            Some("measured") => assert!(item["value"].is_i64(), "{item}"),
            Some("baseline" | "unsupported" | "failed") => {
                assert!(item.get("value").is_none(), "{item}");
                assert!(item["reason"].is_string(), "{item}");
            }
            other => panic!("unexpected status {other:?} in {item}"),
        }
    }
    let gpu = reading(&document, "gpu.usage.ppm");
    if gpu["status"] == "unsupported" {
        assert!(gpu.get("value").is_none());
        assert!(gpu["reason"].as_str().is_some());
    }

    let lines = history(&state);
    assert!(lines.len() >= 2);
    let first_cpu = reading(&lines[0], "cpu.usage.ppm");
    #[cfg(windows)]
    if gpu["status"] == "measured" {
        let first = reading(&lines[0], "gpu.usage.ppm");
        assert_eq!(first["status"], "baseline");
        assert!(first.get("value").is_none());
    }
    assert_eq!(first_cpu["status"], "baseline");
    assert!(first_cpu.get("value").is_none());
    let peaks: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(state.join("peaks.json")).unwrap()).unwrap();
    assert!(peaks["pulse.memory.total.bytes"].as_i64().unwrap() > 0);

    #[cfg(windows)]
    if std::env::var_os("WINSTRATA_REQUIRE_PULSE_GPU").is_some_and(|v| v == "1") {
        wait_until(Duration::from_secs(10), || samples(&state) >= 12);
    }
    let (original, _, mode, _) = live_frame(&mut host);
    assert_eq!(mode, "saved");
    let before_pause = live_samples(&mut host);
    assert!(before_pause >= original);
    host.pause("strata.pulse").unwrap();
    let at_ack = samples(&state);
    assert!(
        at_ack >= before_pause,
        "pause must drain before acknowledging"
    );
    assert_eq!(host.report("strata.pulse").unwrap().phase, "paused");
    assert!(host.call("strata.pulse", "pulse.observe", "live-v1").is_err());
    let paused = settle(&state, Duration::from_millis(450));
    assert_eq!(at_ack, paused);
    thread::sleep(Duration::from_millis(450));
    assert_eq!(samples(&state), paused);

    let store = core.open_hybrid().unwrap();
    #[cfg(windows)]
    check_counter_history(&store, &document);
    let series = Id::new("pulse.memory.total.bytes").unwrap();
    let points = store.metrics(&series, 0, i64::MAX).unwrap();
    assert!(points.iter().any(|point| point.value == total));
    assert!(points.iter().all(|point| point.value > 0));
    if gpu["status"] == "unsupported" {
        let gpu_series = Id::new("pulse.gpu.usage.ppm").unwrap();
        assert!(store.metrics(&gpu_series, 0, i64::MAX).unwrap().is_empty());
    }
    drop(store);

    host.resume("strata.pulse").unwrap();
    wait_until(Duration::from_secs(3), || samples(&state) > paused);
    assert!(live_frame(&mut host).0 > paused);
    let last_commit = samples(&state);
    wait_until(Duration::from_secs(3), || {
        live_samples(&mut host) > last_commit
    });
    let live = live_samples(&mut host);
    host.disable("strata.pulse").unwrap();
    let frozen = samples(&state);
    assert!(frozen >= live, "disable must drain a partial batch");
    #[cfg(windows)]
    // SAFETY: 仅等待上面持有的子进程句柄。释放标记和实际退出必须同时成立。
    assert_eq!(
        unsafe { WaitForSingleObject(process.as_raw_handle(), 1000) },
        windows_sys::Win32::Foundation::WAIT_OBJECT_0
    );
    assert_eq!(host.report("strata.pulse").unwrap().phase, "disabled");
    assert!(host.report("strata.pulse").unwrap().pid.is_none());
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(samples(&state), frozen);

    let rows = history(&state);
    assert_eq!(rows.len() as u64, frozen);
    assert_eq!(rows.last(), Some(&latest(&state)));
    let mut expected = std::collections::BTreeMap::<String, Vec<(i64, i64)>>::new();
    let mut peaks = std::collections::BTreeMap::<String, i64>::new();
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["sample"], (i + 1) as u64);
        let time = row["unix_ns"].as_str().unwrap().parse::<i64>().unwrap();
        for reading in row["readings"].as_array().unwrap() {
            if reading["status"] != "measured" {
                continue;
            }
            let value = reading["value"].as_i64().unwrap();
            let name = format!("pulse.{}", reading["id"].as_str().unwrap());
            expected
                .entry(name.clone())
                .or_default()
                .push((time, value));
            let peak = peaks.entry(name).or_insert(value);
            *peak = (*peak).max(value);
        }
        assert_eq!(row["peaks"], serde_json::json!(peaks));
    }
    let reopened = core.open_hybrid().unwrap();
    for (name, mut wanted) in expected {
        wanted.sort_unstable();
        let actual: Vec<_> = reopened
            .metrics(&Id::new(name.clone()).unwrap(), 0, i64::MAX)
            .unwrap()
            .into_iter()
            .map(|point| (point.unix_ns, point.value))
            .collect();
        assert_eq!(actual, wanted, "{name}");
    }
}

#[test]
fn protected_workspace_keeps_pulse_live_without_plaintext_history() {
    let scratch = Scratch::new();
    let locator = scratch.0.join("locator");
    let data = scratch.0.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    core.enable_encryption("pulse history test", 0).unwrap();
    let state = data
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let mut host = core.open_plugins(collector()).unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    for start in 1..=2 {
        host.enable("strata.pulse").unwrap();
        let mut previous = None;
        wait_until(Duration::from_secs(8), || {
            let count = live_samples(&mut host);
            if previous != Some(count) {
                eprintln!("protected start {start}, live samples {count}");
                previous = Some(count);
            }
            count >= 9
        });
        let readings = host
            .call("strata.pulse", "pulse.observe", "summary")
            .unwrap();
        assert!(readings.contains("memory.total.bytes"));
        let (sequence, _, current_mode, _) = live_frame(&mut host);
        assert!(sequence >= 9);
        assert_eq!(current_mode, "live_only");
        let mode = host
            .call("strata.pulse", "pulse.observe", "storage")
            .unwrap();
        host.disable("strata.pulse").unwrap();
        for name in [
            "history.jsonl",
            "history.prev.jsonl",
            "latest.json",
            "peaks.json",
            "samples",
            "latest.json.tmp",
            "peaks.json.tmp",
            "samples.tmp",
        ] {
            assert!(!state.join(name).exists(), "unexpected private file {name}");
        }
        assert_eq!(mode, "live_only");
        assert_eq!(core.open_hybrid().unwrap().commits(), 0);
    }
}

#[test]
fn a_failed_history_append_reports_a_gap_and_keeps_sampling() {
    let scratch = Scratch::new();
    let locator = scratch.0.join("locator");
    let data = scratch.0.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let state = data
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let mut host = core.open_plugins(collector()).unwrap();
    let blocked = state.join("history.jsonl");
    fs::create_dir_all(&blocked).unwrap();
    host.enable("strata.pulse").unwrap();
    let mode = |host: &mut PluginHost| {
        host.call("strata.pulse", "pulse.observe", "storage")
            .unwrap()
    };
    let series = Id::new("pulse.memory.total.bytes").unwrap();
    // 两秒到期可能先提交不足八帧。以已提交的指标确定受阻的历史范围。
    let mut lost = 0;
    wait_until(Duration::from_secs(10), || {
        if mode(&mut host) != "failed" || live_samples(&mut host) < 8 {
            return false;
        }
        lost = core
            .open_hybrid()
            .unwrap()
            .metrics(&series, 0, i64::MAX)
            .unwrap()
            .len() as u64;
        lost >= 8
    });
    assert!(lost >= 8);
    let before_recovery = live_samples(&mut host);
    assert!(before_recovery >= lost);
    fs::remove_dir(&blocked).unwrap();
    wait_until(Duration::from_secs(10), || {
        mode(&mut host) == "gap" && live_samples(&mut host) > before_recovery
    });
    assert!(live_samples(&mut host) > before_recovery);
    host.disable("strata.pulse").unwrap();
    let rows = history(&state);
    assert!(!rows.is_empty());
    let first = rows[0]["sample"].as_u64().unwrap();
    assert!(first > lost);
    for (offset, row) in rows.iter().enumerate() {
        assert_eq!(row["sample"], first + offset as u64);
    }
    assert_eq!(rows.last().unwrap()["sample"], samples(&state));
    let points = core
        .open_hybrid()
        .unwrap()
        .metrics(&series, 0, i64::MAX)
        .unwrap();
    assert_eq!(points.len() as u64, samples(&state));
}

#[cfg(target_os = "linux")]
#[test]
fn sparse_sensor_history_matches_live_sources_and_reopened_points() {
    let scratch = Scratch::new();
    let locator = scratch.0.join("locator");
    let data = scratch.0.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let state = data
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let mut host = core.open_plugins(collector()).unwrap();
    host.enable("strata.pulse").unwrap();
    let temperatures = ["cpu.temperature.millic", "sensor.temperature.max.millic"];
    let mut retained = Vec::<serde_json::Value>::new();
    wait_until(Duration::from_secs(8), || {
        if live_samples(&mut host) < 9 {
            return false;
        }
        let summary = host
            .call("strata.pulse", "pulse.observe", "summary")
            .unwrap();
        assert!(summary.len() <= 1024);
        retained = serde_json::from_str(&summary).unwrap();
        temperatures.iter().all(|id| {
            retained
                .iter()
                .any(|row| row[0] == *id && row[1] != "measured")
        })
    });
    // 第二轮扫描要跨过十秒的采集间隔。只在提交水位变化时读取历史。
    let sensor_frames = |rows: &[serde_json::Value]| {
        rows.iter()
            .filter(|row| {
                row["readings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["id"] == temperatures[1])
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let mut last = 0;
    wait_until(Duration::from_secs(16), || {
        let published = samples(&state);
        if published == last {
            return false;
        }
        last = published;
        sensor_frames(&history(&state)).len() >= 2
    });
    host.disable("strata.pulse").unwrap();
    let rows = history(&state);
    let scans = sensor_frames(&rows);
    assert_eq!(scans.len(), 2);
    assert_eq!(rows.len() as u64, samples(&state));
    assert!(rows.len() > scans.len());
    for id in temperatures {
        let first = reading(&scans[0], id);
        let live = retained.iter().find(|r| r[0] == id).unwrap();
        assert_eq!(live[4], first["source"]);
        if first["status"] == "measured" {
            assert_eq!(live[1], "cached");
            assert_eq!(live[2], first["value"]);
            assert_eq!(live[5], scans[0]["unix_ns"]);
        } else {
            assert_eq!(live[1], first["status"]);
            assert!(live[2].is_null());
            assert_eq!(live[5], first["reason"]);
        }
    }
    let store = core.open_hybrid().unwrap();
    for id in [
        temperatures[0],
        temperatures[1],
        "battery.capacity.percent",
        "battery.power.microwatts",
    ] {
        let mut expected = Vec::new();
        for row in &rows {
            let fields = row["readings"].as_array().unwrap();
            let values: Vec<_> = fields.iter().filter(|r| r["id"] == id).collect();
            let scanned = scans.iter().any(|s| s["sample"] == row["sample"]);
            assert_eq!(values.len(), usize::from(scanned), "{id}");
            if let Some(item) = values.first() {
                assert_ne!(item["status"], "cached");
                if item["status"] == "measured" {
                    let time = row["unix_ns"].as_str().unwrap().parse::<i64>().unwrap();
                    expected.push((time, item["value"].as_i64().unwrap()));
                } else {
                    assert!(item.get("value").is_none());
                }
            }
        }
        expected.sort_unstable();
        let series = Id::new(format!("pulse.{id}")).unwrap();
        let actual: Vec<_> = store
            .metrics(&series, 0, i64::MAX)
            .unwrap()
            .into_iter()
            .map(|p| (p.unix_ns, p.value))
            .collect();
        assert_eq!(actual, expected, "{id}");
    }
}

fn protected_session(scratch: &Scratch) -> (Core, PluginHost, PathBuf) {
    for dir in ["locator", "data", "scope"] {
        fs::create_dir(scratch.0.join(dir)).unwrap();
    }
    let mut core = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    core.choose_location(&scratch.0.join("data"), Some("en"), false)
        .unwrap();
    core.opt_in(&["strata.pulse".into()]).unwrap();
    let scope = winstrata_core::CollectionScope {
        roots: vec![scratch.0.join("scope")],
        ..Default::default()
    };
    core.set_collection_scope(scope.clone()).unwrap();
    core.enable_encryption("protected test workspace", 0)
        .unwrap();
    core.build_baseline().unwrap();
    let state = scratch
        .0
        .join("data")
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let mut host = core.open_plugins(collector()).unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(scope).unwrap();
    host.enable("strata.pulse").unwrap();
    (core, host, state)
}

fn totals(core: &mut Core) -> Vec<(i64, i64)> {
    core.open_hybrid()
        .unwrap()
        .metrics(&Id::new("pulse.memory.total.bytes").unwrap(), 0, i64::MAX)
        .unwrap()
        .into_iter()
        .map(|p| (p.unix_ns, p.value))
        .collect()
}

#[test]
fn protected_archive_is_explicit_bounded_and_readable_after_unlock() {
    let scratch = Scratch::new();
    let (mut core, mut host, state) = protected_session(&scratch);
    let legacy = [
        "history.jsonl",
        "history.prev.jsonl",
        "peaks.json",
        "latest.json",
        "samples",
    ];
    for name in legacy {
        fs::write(state.join(name), b"preserve the old bytes").unwrap();
    }
    assert!(
        host.call("strata.pulse", "pulse.observe", "archive-v1/begin")
            .is_err()
    );
    wait_until(Duration::from_secs(8), || live_samples(&mut host) >= 2);
    assert!(totals(&mut core).is_empty());
    assert!(host.set_pulse_archive(true).unwrap().active);
    wait_until(Duration::from_secs(8), || {
        host.pulse_archive_status().unwrap().points > 0
    });
    let first = host.pulse_archive_status().unwrap();
    assert!(first.frames > 0 && first.frames <= 8 && !first.failed);
    assert!(
        host.call("strata.pulse", "pulse.observe", "archive-v1/take/0")
            .is_err()
    );
    host.pause("strata.pulse").unwrap();
    let paused = totals(&mut core);
    assert!(paused.len() >= 2);
    assert!(paused.iter().all(|&(ns, value)| ns > 0 && value > 0));
    assert!(host.set_pulse_archive(true).is_err());
    host.resume("strata.pulse").unwrap();
    let before = live_samples(&mut host);
    wait_until(Duration::from_secs(8), || {
        live_samples(&mut host) >= before + 2
    });
    let saved = host.set_pulse_archive(false).unwrap();
    assert!(
        !saved.active && !saved.failed && saved.first_unsaved_ns.is_none(),
        "{saved:?}"
    );
    let expected = totals(&mut core);
    assert!(expected.len() > paused.len());
    assert!(saved.points >= expected.len() as u64);
    let count = live_samples(&mut host);
    wait_until(Duration::from_secs(8), || {
        live_samples(&mut host) >= count + 9
    });
    assert_eq!(totals(&mut core), expected);
    host.disable("strata.pulse").unwrap();
    for name in legacy {
        assert_eq!(
            fs::read(state.join(name)).unwrap(),
            b"preserve the old bytes"
        );
        assert!(!state.join(format!("{name}.tmp")).exists());
    }
    // 指标段中不应直接出现可读的序列标识。
    let segments = scratch
        .0
        .join("data")
        .join(core.current_user())
        .join("data/metrics");
    let mut files = 0;
    for item in fs::read_dir(segments).unwrap() {
        let bytes = fs::read(item.unwrap().path()).unwrap();
        files += 1;
        assert!(!bytes.windows(b"pulse.".len()).any(|text| text == b"pulse."));
    }
    assert!(files > 0);
    drop(host);
    drop(core);
    let mut reopened = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    assert!(reopened.open_hybrid().is_err());
    assert!(reopened.unlock("a different password").is_err());
    reopened.unlock("protected test workspace").unwrap();
    assert_eq!(totals(&mut reopened), expected);
}

#[test]
fn sealed_stop_drains_without_a_poll_and_revocation_stops_archiving() {
    let scratch = Scratch::new();
    let (mut core, mut host, state) = protected_session(&scratch);
    host.set_pulse_archive(true).unwrap();
    let before = live_samples(&mut host);
    wait_until(Duration::from_secs(8), || {
        live_samples(&mut host) >= before + 2
    });
    host.stop("strata.pulse").unwrap();
    assert!(totals(&mut core).len() >= 2);
    host.start("strata.pulse").unwrap();
    assert!(host.pulse_archive_status().is_none());
    core.lock().unwrap();
    assert!(host.set_pulse_archive(true).is_err());
    drop(host);
    core.unlock("protected test workspace").unwrap();
    let scope = core.onboarding().unwrap().scope;
    let mut host = core.open_plugins(collector()).unwrap();
    host.set_collection_scope(scope).unwrap();
    host.start("strata.pulse").unwrap();
    host.set_pulse_archive(true).unwrap();
    host.revoke("strata.pulse", "storage.private").unwrap();
    assert!(!host.pulse_archive_status().unwrap().active);
    assert!(host.set_pulse_archive(true).is_err());
    let initial = totals(&mut core);
    let before = live_samples(&mut host);
    wait_until(Duration::from_secs(8), || {
        live_samples(&mut host) >= before + 9
    });
    assert_eq!(totals(&mut core), initial);
    assert!(!state.join("history.jsonl").exists());
}

#[test]
fn missing_vault_never_falls_back_and_the_first_gap_survives_reopen() {
    let scratch = Scratch::new();
    let (core, mut host, state) = protected_session(&scratch);
    let user = scratch.0.join("data").join(core.current_user());
    let vault = user.join("vault.wsv");
    let offline = user.join("vault.offline");
    host.set_pulse_archive(true).unwrap();
    fs::rename(&vault, &offline).unwrap();
    wait_until(Duration::from_secs(8), || {
        host.pulse_archive_status().unwrap().failed
    });
    let first = host
        .pulse_archive_status()
        .unwrap()
        .first_unsaved_ns
        .unwrap();
    assert!(!state.join("history.jsonl").exists());
    assert!(!state.join("latest.json").exists());
    fs::rename(&offline, &vault).unwrap();
    wait_until(Duration::from_secs(8), || {
        host.pulse_archive_status().unwrap().points > 0
    });
    let saved = host.set_pulse_archive(false).unwrap();
    assert!(!saved.failed);
    assert_eq!(saved.first_unsaved_ns, Some(first.clone()));
    host.disable("strata.pulse").unwrap();
    drop(host);
    drop(core);
    let mut reopened = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    reopened.unlock("protected test workspace").unwrap();
    let events = reopened
        .open_hybrid()
        .unwrap()
        .all_events_in_time(0, i64::MAX, 100)
        .unwrap();
    let lost: Vec<_> = events
        .iter()
        .filter(|e| {
            e.source.provider.as_str() == "strata.pulse"
                && matches!(
                    e.record,
                    winstrata_protocols::Record::Gap {
                        reason: winstrata_protocols::GapReason::Lost,
                        ..
                    }
                )
        })
        .collect();
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].time.unix_ns.get().to_string(), first);
    assert!(!totals(&mut reopened).is_empty());
    assert!(!state.join("history.jsonl").exists());
}

#[test]
fn sustained_loss_stops_automatic_writes_until_the_user_retries() {
    let scratch = Scratch::new();
    let (mut core, mut host, state) = protected_session(&scratch);
    let user = scratch.0.join("data").join(core.current_user());
    let vault = user.join("vault.wsv");
    let offline = user.join("vault.offline");
    host.set_pulse_archive(true).unwrap();
    fs::rename(&vault, &offline).unwrap();
    wait_until(Duration::from_secs(8), || {
        !host.pulse_archive_status().unwrap().active
    });
    let stopped = host.pulse_archive_status().unwrap();
    assert!(stopped.failed && stopped.first_unsaved_ns.is_some());
    fs::rename(&offline, &vault).unwrap();
    let before = live_samples(&mut host);
    wait_until(Duration::from_secs(8), || {
        live_samples(&mut host) >= before + 9
    });
    assert!(totals(&mut core).is_empty());
    assert!(!state.join("history.jsonl").exists());
    let retry = host.set_pulse_archive(true).unwrap();
    assert!(retry.active);
    assert_eq!(retry.first_unsaved_ns, stopped.first_unsaved_ns);
    wait_until(Duration::from_secs(8), || {
        host.pulse_archive_status().unwrap().points > 0
    });
    let saved = host.set_pulse_archive(false).unwrap();
    assert!(!saved.failed && !saved.active);
    assert!(!totals(&mut core).is_empty());
    let gaps = core
        .open_hybrid()
        .unwrap()
        .all_events_in_time(0, i64::MAX, 100)
        .unwrap()
        .into_iter()
        .filter(|e| e.source.provider.as_str() == "strata.pulse")
        .collect::<Vec<_>>();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        Some(gaps[0].time.unix_ns.get().to_string()),
        stopped.first_unsaved_ns
    );
    host.disable("strata.pulse").unwrap();
}
