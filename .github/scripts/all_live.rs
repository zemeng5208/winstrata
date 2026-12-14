// Linux benchmark, platform isolation standard reviewed at d9f851db15142914d4af39be5236ee97a8eb6ea2.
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
        interfaces: vec!["lo".into()],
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
    let phases = ["idle"];
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    for phase in phases {
        let mut store = None;
        if phase == "history" {
            let mut hybrid = core.open_hybrid().unwrap();
            let begin = std::time::Instant::now();
            for start in (0..10043).step_by(1000) {
                let mut batch=Batch::new();
                for seq in start+1..=(start+1000).min(10043) {
                    batch.append_event(observation(seq,"test",Some("shared"),(10043-seq) as i64)).unwrap();
                }
                hybrid.commit(batch).unwrap();
                for item in OFFICIAL {assert_eq!(host.report(item.id).unwrap().phase, "running");}
            }
            println!("U03_SEED_US {}",begin.elapsed().as_micros());
            drop(hybrid);
            let begin=std::time::Instant::now();
            store=Some(core.open_hybrid().unwrap());
            println!("U03_REOPEN_US {}",begin.elapsed().as_micros());
        }
        let mut latency=Vec::new();
        let mut append=Vec::new();
        let mut live_checks=0;
        let mut ticks=0;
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
            live_checks+=1;
            let tick_start = std::time::Instant::now();
            if let Some(hybrid)=store.as_mut() {
                if marker.join("history.ready").exists() && ticks<50 {
                    if ticks<20 {
                        let mut batch=Batch::new();
                        batch.append_metrics(id("history.probe"),vec![Point {unix_ns: ticks as i64, value: ticks as i64}]).unwrap();
                        let now=std::time::Instant::now();
                        hybrid.commit(batch).unwrap();
                        append.push(now.elapsed().as_micros() as u64);
                    }
                    for _ in 0..6 {
                        let now=std::time::Instant::now();
                        let page=hybrid.all_events_in_time(0,10043,64).unwrap();
                        latency.push(now.elapsed().as_micros() as u64);
                        assert_eq!(page.len(),64);
                        for (n,e) in page.into_iter().enumerate() {
                            assert_eq!(e.time.unix_ns.get(),n as i64);
                            assert_eq!(e.sequence.get(),10043-n as u64);
                        }
                    }
                    ticks+=1;
                }
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick_start.elapsed()));
        }
        assert!(live_checks>=60);
        println!("U03_LIVE {phase} {live_checks} rounds x 25 running");
        if phase=="history" {
            assert_eq!(latency.len(),300);
            assert_eq!(append.len(),20);
            for (name,mut sample) in [("queries",latency),("append",append)] {
                sample.sort();
                let n=sample.len();
                println!("U03_TIMES_US {name} {n} {} {} {} {}",sample[n/2],sample[n*95/100-1],sample[n-1],sample.iter().sum::<u64>());
            }
            drop(store);
            let check=core.open_hybrid().unwrap();
            assert_eq!(check.metrics(&id("history.probe"),0,10043).unwrap().len(),20);
            let page=check.all_events_in_time(0,10043,4097).unwrap();
            assert_eq!(page.len(),4096);
            for (n,e) in page.into_iter().enumerate(){assert_eq!(e.time.unix_ns.get(),n as i64);}
            println!("U03_REOPEN verified 4096 rows and 20 appends");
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
    let new=std::env::var("ROUND").unwrap().starts_with("new");
    let ns=|r:&serde_json::Value|r["unix_ns"].as_str().unwrap().parse::<i64>().unwrap();
    let mut intervals=rows.windows(2).map(|w| (ns(&w[1])-ns(&w[0]))/1000).collect::<Vec<_>>();
    intervals.sort_unstable();
    let mut scans=Vec::new();
    let mut measured=0;
    for row in &rows {
        let mut fields=0;
        for r in row["readings"].as_array().unwrap() {
            assert_ne!(r["status"],"cached");
            if matches!(r["id"].as_str().unwrap(),"sensor.temperature.max.millic"|"cpu.temperature.millic"|"battery.capacity.percent"|"battery.power.microwatts") {
                fields+=1;
                if r["id"]=="sensor.temperature.max.millic" && r["status"]=="measured" {measured+=1;}
            }
        }
        assert!(fields==4||fields==0);
        if fields==4 {scans.push(ns(row));}
    }
    println!("U03_SENSOR frames={} median_us={} p95_us={} max_us={} scans={} measured_temp={} min_refresh_ms={:?}",rows.len(),intervals[intervals.len()/2],intervals[(intervals.len()*95).div_ceil(100)-1],intervals.last().unwrap(),scans.len(),measured,scans.windows(2).map(|w|(w[1]-w[0])/1_000_000).min());
    if new {
        assert!(scans.len()>=2&&scans.len()<rows.len());
        assert!(scans.windows(2).all(|w| w[1]-w[0]>=9_999_000_000));
    } else {assert_eq!(scans.len(),rows.len());}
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

use winstrata_core::{Batch, Point};
use winstrata_protocols::{Attribution, Completeness, Counter, Event, EventTime, ObjectRef, Record, SignedNanos, Source, Version};
fn id(s:&str)->Id {Id::new(s).unwrap()}
fn source() -> Source {
    Source {
        device: id("device-1"),
        provider: id("provider.events"),
        epoch: id("epoch-1"),
    }
}

fn observation(sequence: u64, event_type: &str, subject: Option<&str>, unix_ns: i64) -> Event {
    Event {
        version: Version::CURRENT,
        source: source(),
        sequence: Counter::new(sequence).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(unix_ns),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: id(event_type),
            subject: subject.map(|value| ObjectRef {
                kind: id("software"),
                id: id(value),
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: id("collector"),
            },
            completeness: Completeness::Complete,
        },
    }
}
