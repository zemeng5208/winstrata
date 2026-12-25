// Windows benchmark for Plan 091 shared disk previews, AG-65 PLATFORM_ISOLATION.md reviewed at 827a5b54d6ced8cf466211c4e6ab376ac5ab2799.
use std::{fs, path::PathBuf, process::Command, time::Duration};
use winstrata_core::{CollectionScope, Core, EventBus, Limits, OFFICIAL};
use winstrata_protocols::Id;

#[test]
#[ignore = "requires all release binaries and isolated benchmark host"]
fn all_live() {
    let root = std::env::temp_dir().join(format!("all-live-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scope = root.join("scope");
    for d in ["scope", "state", "data"] {
        fs::create_dir(root.join(d)).unwrap();
    }
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    core.choose_location(&root.join("data"), Some("en"), false).unwrap();
    let ids = OFFICIAL
        .iter()
        .filter(|item| item.id != "strata.rescue")
        .map(|x| x.id.to_string())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 24);
    core.opt_in(&ids).unwrap();
    let target = CollectionScope {
        watch_processes: true,
        software: vec!["view-probe".into()],
        roots: vec![scope.clone()],
        interfaces: vec!["Loopback Pseudo-Interface 1".into()],
        ..Default::default()
    };
    core.set_collection_scope(target.clone()).unwrap();
    core.build_baseline().unwrap();
    let original = PathBuf::from(std::env::var_os("PERF_PROBE").unwrap());
    let allowed = scope.join("view-probe.exe");
    let other = root.join("view-probe.exe");
    fs::copy(&original, &allowed).unwrap();
    fs::copy(&original, &other).unwrap();
    let mut fixtures = Vec::new();
    let mut expected = Vec::new();
    for i in 0..5 {
        let probe = Command::new(if i == 4 { &other } else { &allowed })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        if i < 4 {
            expected.push(probe.id());
        }
        fixtures.push(probe);
    }
    expected.sort_unstable();
    let mut host = core
        .open_plugins(&PathBuf::from(std::env::var_os("PERF_RUNTIME").unwrap()))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(target).unwrap();
    host.set_trace_scope(std::slice::from_ref(&scope)).unwrap();
    assert_eq!(OFFICIAL.len(), 25);
    let mut pids = vec![];
    for item in OFFICIAL {
        let r = if matches!(item.id, "strata.process" | "strata.apps") {
            let report = host.monitor_candidate(item.id).unwrap();
            if !report.enabled {
                host.set_monitor_enabled(&report, true).unwrap();
            }
            host.start_activity_view(item.id)
        } else {
            host.enable(item.id)
        }
        .unwrap_or_else(|e| panic!("{}: {:?}", item.id, e));
        println!("{} {} {:?} {}", item.id, r.phase, r.pid, r.availability);
        assert_eq!(r.phase, "running");
        if let Some(pid) = r.pid {
            pids.push(pid.to_string());
        }
    }
    pids.sort();
    pids.dedup();
    assert_eq!(pids.len(), 22);

    // Public PluginHost::call("strata.disk", "disk.observe", "preview-v1") must always be rejected.
    let public_err = host
        .call("strata.disk", "disk.observe", "preview-v1")
        .unwrap_err();
    assert_eq!(public_err.code(), "invalid_input");

    let status = |host: &mut winstrata_core::PluginHost| {
        ["process", "startup", "services", "pulse"].map(|name| {
            let text = host
                .call(
                    &format!("strata.{name}"),
                    &format!("{name}.observe"),
                    "status",
                )
                .unwrap();
            text.split_whitespace()
                .next()
                .unwrap()
                .strip_prefix("samples=")
                .unwrap()
                .parse::<u64>()
                .unwrap()
        })
    };
    let source_pid = host.report("strata.process").unwrap().pid.unwrap();
    let apps_pid = host.report("strata.apps").unwrap().pid.unwrap();
    let disk_pid = host.report("strata.disk").unwrap().pid.unwrap();
    let pulse_pid = host.report("strata.pulse").unwrap().pid.unwrap();
    let inbox = host.activity_requests();
    let phases = ["regular", "one", "two", "six", "six2", "two2", "one2", "burst", "frame"];
    let mut checks: std::collections::BTreeMap<u64, i64> = std::collections::BTreeMap::new();
    let mut frame_ids = std::collections::BTreeMap::new();
    let mut prev_disk_seq = 0u64;

    let user_dir = root.join("data").join(core.current_user());
    let protected = user_dir.join("plugins/state/strata.process");
    let private = user_dir.join("plugins/state");
    let storage_alerts_path = user_dir.join("storage-alerts.json");
    let storage_alerts_baseline = fs::read(&storage_alerts_path).ok();
    let initial_files = || {
        let mut files = Vec::new();
        for id in [
            "strata.apps",
            "strata.dependency",
            "strata.health",
            "strata.budget",
            "strata.disk",
        ] {
            let dir = private.join(id);
            if !dir.exists() {
                continue;
            }
            for f in fs::read_dir(dir).unwrap() {
                let p = f.unwrap().path();
                if p.is_file() {
                    files.push((p.clone(), fs::read(p).unwrap()));
                }
            }
        }
        files.sort();
        files
    };
    let baseline = initial_files();
    let check_private = || {
        for f in ["tree.json", "events.jsonl", "samples", "released"] {
            assert!(!protected.join(f).exists(), "leaked {f}");
        }
        assert_eq!(
            fs::read(&storage_alerts_path).ok(),
            storage_alerts_baseline,
            "storage-alerts.json was modified"
        );
    };
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    let series = Id::new("pulse.memory.total.bytes").unwrap();
    for phase in phases {
        let first = core.open_hybrid().unwrap().metrics(&series, 0, i64::MAX).unwrap().len();
        let phase_start_disk_seq = prev_disk_seq;
        let mut live_checks = 0;
        let initial = status(&mut host);
        let mut child = Command::new("python")
            .arg(std::env::var_os("PERF_SCRIPT").unwrap())
            .arg(phase)
            .arg(&scope)
            .args(&pids)
            .spawn()
            .unwrap();
        let mut times = Vec::new();
        let mut ticks = 0;
        let mut codes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let key = marker.join(format!("{phase}.ready"));
        let width: usize = match phase {
            "one" | "one2" => 1,
            "two" | "two2" => 2,
            "six" | "six2" | "burst" => 6,
            _ => 0,
        };
        let spacing = if matches!(phase, "burst") { 1 } else { width };
        let mut delivered = 0usize;
        loop {
            let tick = std::time::Instant::now();
            host.reap_activity_providers().unwrap();
            for item in OFFICIAL {
                let r = host.report(item.id).unwrap();
                assert!(r.enabled && r.phase == "running", "{} {}", item.id, r.phase);
                *codes.entry(item.id).or_default() += 1;
            }
            assert_eq!(host.report("strata.process").unwrap().pid, Some(source_pid));
            assert_eq!(host.report("strata.apps").unwrap().pid, Some(apps_pid));
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            live_checks += 1;
            check_private();
            if key.exists() {
                ticks += 1;
                if width > 0 && ticks <= 48 && (ticks - 1) % spacing == 0 {
                    assert_eq!(host.report("strata.disk").unwrap().pid, Some(disk_pid));
                    assert_eq!(host.report("strata.pulse").unwrap().pid, Some(pulse_pid));
                    let start = std::time::Instant::now();
                    let tickets = std::thread::scope(|s| {
                        let readers = (0..width)
                            .map(|_| s.spawn(|| inbox.register_disk(disk_pid, pulse_pid).unwrap()))
                            .collect::<Vec<_>>();
                        readers.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
                    });
                    let mut results = Vec::new();
                    for ticket in tickets {
                        results.push(host.deliver_disk(ticket).unwrap());
                    }
                    times.push(start.elapsed().as_micros());
                    let result = &results[0];
                    assert_eq!(result.requests, width);
                    assert!(results.iter().all(|r| std::sync::Arc::ptr_eq(r, result)));
                    assert_eq!((result.source_pid, result.pulse_pid), (disk_pid, pulse_pid));

                    let disk_seq = result.disk_sequence.parse::<u64>().unwrap();
                    assert_eq!(disk_seq, prev_disk_seq + 1, "expected exactly one underlying disk evaluation per batch");
                    prev_disk_seq = disk_seq;

                    let disk_at = result.disk_sampled_ns.parse::<i64>().unwrap();
                    let pulse_seq = result.pulse_sequence.parse::<u64>().unwrap();
                    let pulse_at = result.pulse_sampled_ns.parse::<i64>().unwrap();
                    let checked_at = result.checked_ns.parse::<i64>().unwrap();
                    assert!(disk_at > 0 && pulse_seq > 0 && pulse_at > 0);
                    assert!(checked_at >= pulse_at && checked_at >= disk_at);

                    assert_eq!(result.pulse.measured + result.pulse.cached + result.pulse.unavailable, 8);
                    assert!(result.pulse.cached <= 2);
                    assert_eq!(result.pulse.storage, "saved");

                    assert!(result.disk.drives <= 64 && result.disk.volumes <= 64);
                    let vol_total = result.disk.vol_total_bytes.parse::<u64>().unwrap();
                    let vol_free = result.disk.vol_free_bytes.parse::<u64>().unwrap();
                    assert!(vol_free <= vol_total);
                    let _ = result.disk.ws_logical_bytes.parse::<u64>().unwrap();
                    let _ = result.disk.hybrid_bytes.parse::<u64>().unwrap();
                    assert!(!result.disk.vault_locked);
                    match result.disk.os_write.state.as_str() {
                        "ok" => {
                            let v = result.disk.os_write.value.as_deref().unwrap();
                            let _ = v.parse::<u64>().unwrap();
                        }
                        "inaccessible" | "unsupported" => {
                            assert!(result.disk.os_write.value.is_none());
                        }
                        other => panic!("unexpected os_write state: {other}"),
                    }
                    match result.disk.smart_write.state.as_str() {
                        "ok" => {
                            let v = result.disk.smart_write.value.as_deref().unwrap();
                            let _ = v.parse::<u64>().unwrap();
                        }
                        "cached" => {
                            assert!(result.disk.smart_cached);
                            let v = result.disk.smart_write.value.as_deref().unwrap();
                            let _ = v.parse::<u64>().unwrap();
                        }
                        "inaccessible" | "unsupported" => {
                            assert!(result.disk.smart_write.value.is_none());
                        }
                        other => panic!("unexpected smart_write state: {other}"),
                    }

                    let _ = result.storage.capture_usage_bytes.parse::<u64>().unwrap();
                    assert!(result.storage.capture_armed_bytes.parse::<u64>().unwrap() >= 1);
                    let _ = result.storage.logs_usage_bytes.parse::<u64>().unwrap();
                    assert!(result.storage.logs_armed_bytes.parse::<u64>().unwrap() >= 1);
                    assert_eq!(
                        result.storage.pending,
                        result.storage.capture_pending || result.storage.logs_pending
                    );
                    assert!(!result.storage.has_proposal);

                    if let Some((prior, _)) = checks.last_key_value() {
                        assert!(pulse_seq >= *prior);
                    }
                    if let Some(previous) = checks.insert(pulse_seq, pulse_at) {
                        assert_eq!(previous, pulse_at);
                    }
                    delivered += results.len();
                }
                if matches!(phase, "legacy" | "frame") && times.len() < 48 {
                    assert_eq!(host.report("strata.pulse").unwrap().pid, Some(pulse_pid));
                    let start = std::time::Instant::now();
                    let (rows, mode) = if phase == "legacy" {
                        let raw = host.call("strata.pulse", "pulse.observe", "summary").unwrap();
                        let mode = host.call("strata.pulse", "pulse.observe", "storage").unwrap();
                        (serde_json::from_str::<Vec<serde_json::Value>>(&raw).unwrap(), mode)
                    } else {
                        let raw = host.call("strata.pulse", "pulse.observe", "live-v1").unwrap();
                        assert!(raw.len() <= 1024);
                        let (seq, at, mode, rows): (u64, i64, String, Vec<serde_json::Value>) =
                            serde_json::from_str(&raw).unwrap();
                        assert!(at > 0 && seq > 0);
                        if let Some((prev, _)) = frame_ids.last_key_value() {
                            assert!(seq > *prev);
                        }
                        let total = rows
                            .iter()
                            .find(|r| r[0] == "memory.total.bytes")
                            .unwrap()[2]
                            .as_i64()
                            .unwrap();
                        assert!(total > 0);
                        assert_eq!(frame_ids.insert(seq, (at, total)), None);
                        (rows, mode)
                    };
                    times.push(start.elapsed().as_micros());
                    assert!(rows.len() <= 8 && rows.iter().any(|r| r[0] == "memory.total.bytes" && r[2].as_i64().unwrap() > 0));
                    assert_eq!(mode, "saved");
                    for r in rows {
                        assert!(r.as_array().is_some_and(|row| row.len() == 6));
                        assert!(!r[0].as_str().unwrap().starts_with("process."));
                        if r[1] == "cached" {
                            assert!(r[0].as_str().unwrap().contains("temperature"));
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick.elapsed()));
        }
        assert_eq!(codes.len(), 25);
        assert!(codes.values().all(|count| *count >= 60));
        if width > 0 {
            let batches = 48 / spacing;
            assert_eq!(times.len(), batches);
            assert_eq!(delivered, width * batches);
            assert_eq!(
                prev_disk_seq - phase_start_disk_seq,
                batches as u64,
                "underlying disk evaluations for phase {phase}"
            );
            assert_eq!(initial_files(), baseline);
            assert_eq!(fs::read(&storage_alerts_path).ok(), storage_alerts_baseline);
            let budget_raw = host.call("strata.disk", "disk.budget", "{}").unwrap();
            let budget_json: serde_json::Value = serde_json::from_str(&budget_raw).unwrap();
            assert_eq!(budget_json["self_plugin_written_bytes"], 0);
            assert_eq!(budget_json["budget_lost"], 0);
            assert_eq!(budget_json["metrics_committed"], 0);
            assert_eq!(budget_json["warnings_raised"], 0);
            let mut d = times.clone();
            d.sort_unstable();
            let median = (d[d.len() / 2 - 1] + d[d.len() / 2]) / 2;
            let p95 = d[(95 * d.len()).div_ceil(100) - 1];
            println!(
                "U04_PREVIEW phase={phase} width={width} observations={batches} requests={delivered} disk_evals={} smart_queries={} smart_cache_hits={} self_written=0 median_us={median} p95_us={p95} max_us={} times={times:?}",
                prev_disk_seq - phase_start_disk_seq,
                budget_json["smart_queries"],
                budget_json["smart_cache_hits"],
                d.last().unwrap()
            );
        }
        if matches!(phase, "legacy" | "frame") {
            assert_eq!(times.len(), 48);
            times.sort_unstable();
            let calls = times.len() * if phase == "legacy" { 2 } else { 1 };
            println!(
                "U04_FRAMES phase={phase} requests=48 calls={calls} median_us={} p95_us={} max_us={}",
                (times[23] + times[24]) / 2,
                times[45],
                times[47]
            );
        }
        println!("U04_ROUNDS {phase} ticks={ticks} reports={codes:?}");
        assert!(live_checks >= 60);
        println!("U04_LIVE {phase} {live_checks} rounds x 25 running");
        let final_count = status(&mut host);
        let counts: Vec<_> = final_count
            .iter()
            .zip(initial)
            .map(|(end, start)| end - start)
            .collect();
        assert!(counts.iter().all(|count| *count > 0));
        println!("U04_COUNTERS {phase} {counts:?}");
        let found = core.open_hybrid().unwrap().metrics(&series, 0, i64::MAX).unwrap().len();
        assert!(found > first);
        println!("U04_POINTS {phase} new_memory_points={}", found - first);
    }

    // Total underlying disk evaluations across one(48)+two(24)+six(8)+six2(8)+two2(24)+one2(48)+burst(48) == 208.
    assert_eq!(prev_disk_seq, 208);
    check_private();
    for mut probe in fixtures {
        drop(probe.stdin.take());
        assert!(probe.wait().unwrap().success());
    }
    let state = user_dir.join("plugins/state/strata.pulse");
    let start = std::time::Instant::now();
    host.disable("strata.pulse").unwrap();
    let pulse_us = start.elapsed().as_micros();
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    for item in OFFICIAL.iter().rev().filter(|item| item.id != "strata.pulse") {
        host.disable(item.id).unwrap();
    }
    drop(host);
    check_private();
    let all_us = start.elapsed().as_micros();
    drop(core);
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    assert_eq!(core.onboarding().unwrap().opted_in, ids);
    let logged = core.open_hybrid().unwrap().metrics(&series, 0, i64::MAX).unwrap();
    let got = logged.len();
    assert!(got > 1);
    assert_eq!(frame_ids.len(), 48);
    assert!(!checks.is_empty());
    for time in checks.values() {
        assert_eq!(
            logged.iter().filter(|p| p.unix_ns == *time).count(),
            1,
            "expected exactly one reopened memory point for disk-preview pulse timestamp {time}"
        );
    }
    println!(
        "U04_PROVEN {} identified disk-preview pulse frames match reopened memory readings, 208 underlying disk evaluations across 576 delivered requests, zero disk writes",
        checks.len()
    );
    for (time, value) in frame_ids.values() {
        assert_eq!(
            logged.iter().filter(|p| p.unix_ns == *time && p.value == *value).count(),
            1
        );
    }
    println!("U04_MATCHED 48 real frames match reopened memory points exactly once");
    println!("U04_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual memory points and reopened settings");
}
