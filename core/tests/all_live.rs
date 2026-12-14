// Windows benchmark, platform isolation standard reviewed at 40e042ea2e743472a56bcfd9c4b2ce6a5fc8ceda.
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
    core.select_directory(&root.join("data")).unwrap();
    let mut host = core
        .open_plugins(&PathBuf::from(std::env::var_os("PERF_RUNTIME").unwrap()))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(CollectionScope {
        roots: vec![scope.clone()],
        interfaces: vec!["Loopback Pseudo-Interface 1".into()],
        ..Default::default()
    })
    .unwrap();
    host.set_trace_scope(std::slice::from_ref(&scope)).unwrap();
    assert_eq!(OFFICIAL.len(), 25);
    let mut pids = vec![];
    for item in OFFICIAL {
        let r = host
            .enable(item.id)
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
    let phases: &[&str] = if std::env::var("ROUND").unwrap().ends_with('1') {
        &["idle", "light", "heavy"]
    } else {
        &["idle"]
    };
    for phase in phases {
        let initial = status(&mut host);
        let mut child = Command::new("python")
            .arg(std::env::var_os("PERF_SCRIPT").unwrap())
            .arg(phase)
            .arg(&scope)
            .args(&pids)
            .spawn()
            .unwrap();
        loop {
            for item in OFFICIAL {
                let r = host.report(item.id).unwrap();
                assert!(r.enabled && r.phase == "running", "{} {}", item.id, r.phase);
            }
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let final_count = status(&mut host);
        let counts: Vec<_> = final_count
            .iter()
            .zip(initial)
            .map(|(end, start)| end - start)
            .collect();
        assert!(counts.iter().all(|count| *count > 0));
        println!("U03_COUNTERS {phase} {counts:?}");
    }

    let state = root
        .join("data")
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let samples = || {
        fs::read_to_string(state.join("samples"))
            .unwrap()
            .trim()
            .parse::<u64>()
            .unwrap()
    };
    let start = std::time::Instant::now();
    let (before, live) = loop {
        let live = status(&mut host)[3];
        let before = samples();
        if live > before {
            break (before, live);
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(40));
    };
    let stop = std::time::Instant::now();
    host.disable("strata.pulse").unwrap();
    let pulse_us = stop.elapsed().as_micros();
    let frozen = samples();
    assert!(frozen >= live);
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    for item in OFFICIAL
        .iter()
        .rev()
        .filter(|item| item.id != "strata.pulse")
    {
        host.disable(item.id).unwrap();
    }
    drop(host);
    let all_us = stop.elapsed().as_micros();
    let rows: Vec<serde_json::Value> = fs::read_to_string(state.join("history.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len() as u64, frozen);
    assert_eq!(
        *rows.last().unwrap(),
        serde_json::from_slice::<serde_json::Value>(&fs::read(state.join("latest.json")).unwrap())
            .unwrap()
    );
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
    let count: usize = expected.values().map(Vec::len).sum();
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

    println!("U03_DRAIN {before} {live} {frozen} {pulse_us} {all_us} {count}");
    drop(reopened);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}
