// Windows benchmark, platform isolation standard reviewed at b44e97a5a47dec607960abe317da074742950cfb.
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
    use winstrata_core::{Batch, Point, HistoryStep};
    core.choose_location(&root.join("data"), Some("en"), false).unwrap();
    core.opt_in(&["strata.pulse".to_owned()]).unwrap();
    let target = CollectionScope {
        roots: vec![scope.clone()],
        interfaces: vec!["Loopback Pseudo-Interface 1".into()],
        ..Default::default()
    };
    core.set_collection_scope(target.clone()).unwrap();
    for step in ["retention", "boot"] { core.skip_onboarding(step).unwrap(); }
    let password = std::env::var("MEASURE_SECRET").unwrap();
    core.enable_onboarding_encryption(&password, 0).unwrap();
    core.skip_onboarding("mcp").unwrap();
    core.skip_onboarding("baseline").unwrap();
    let series = Id::new("pulse.memory.total.bytes").unwrap();
    let wanted = {
        let mut store = core.open_hybrid().unwrap();
        let mut seed = Batch::new();
        for part in (0..97).rev() {
            let points = (part*104..(part*104+104).min(10043)).map(|i| Point {
                unix_ns: i/3, value: 9_007_199_254_740_992+i%5
            }).collect::<Vec<_>>();
            if !points.is_empty(){seed.append_metrics(series.clone(),points).unwrap();}
        }
        store.commit(seed).unwrap();
        store.metrics(&series,0,10043).unwrap()
    };
    assert_eq!(wanted.len(),10043);
    let mut host = core
        .open_plugins(&PathBuf::from(std::env::var_os("PERF_RUNTIME").unwrap()))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(target).unwrap();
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
    let phases = ["live_only", "encrypted", "history", "live_after"];
    let mut points=0;
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    for phase in phases {
        if phase == "encrypted" {
            let receipt = host.set_pulse_archive(true).unwrap();
            assert!(receipt.active && !receipt.failed);
        }
        if phase=="live_after" {
            let started=std::time::Instant::now();
            let receipt=host.set_pulse_archive(false).unwrap();
            assert!(!receipt.active && !receipt.failed && receipt.points>0 && receipt.first_unsaved_ns.is_none());
            points=receipt.points;
            println!("U03_ARCHIVE drained_us={} receipt={receipt:?}",started.elapsed().as_micros());
        }
        let mut live_checks=0;
        let initial = status(&mut host);
        let mut child = Command::new("python")
            .arg(std::env::var_os("PERF_SCRIPT").unwrap())
            .arg(phase)
            .arg(&scope)
            .args(&pids)
            .spawn()
            .unwrap();
        std::thread::scope(|threads| {
            let reader=threads.spawn(|| {
                if phase!="history" {return;}
                let wait=std::time::Instant::now();
                while !marker.join("history.ready").exists(){
                    assert!(wait.elapsed()<Duration::from_secs(12));
                    std::thread::sleep(Duration::from_millis(20));
                }
                let begin=std::time::Instant::now();
                let mut page=core.open_pulse_history("memory.total.bytes",Some(0),Some(10043),100).unwrap();
                let token=page.snapshot.clone();
                let mut read=Vec::new();
                let mut elapsed=Vec::new();
                println!("U03_PAGES opened_us={} commit={}",begin.elapsed().as_micros(),page.commit);
                loop {
                    read.extend(page.points.into_iter().rev());
                    let Some(key)=page.previous else { break };
                    let t=std::time::Instant::now();
                    page=core.pulse_history_page(&token, HistoryStep::Previous(key)).unwrap();
                    elapsed.push(t.elapsed().as_micros());
                }
                read.reverse();
                assert_eq!(read,wanted);
                assert!(core.close_history(&token));
                fn report(name:&str,mut a:Vec<u128>){
                    a.sort_unstable();
                    let n=a.len();
                    println!("U03_PAGES {name} calls={n} median_us={} p95_us={} max_us={} sum_us={}",a[n/2],a[(n*95).div_ceil(100)-1],a[n-1],a.iter().sum::<u128>());
                }
                report("backwards",elapsed);
                let a=core.open_pulse_history("memory.total.bytes", Some(0), Some(10043),100).unwrap();
                let token=a.snapshot;
                let mut page=core.pulse_history_page(&token,HistoryStep::First).unwrap();
                let mut read=Vec::new();
                let mut elapsed=Vec::new();
                loop {
                    read.extend(page.points);
                    let Some(key)=page.next else { break };
                    let t=std::time::Instant::now();
                    page=core.pulse_history_page(&token, HistoryStep::Next(key)).unwrap();
                    elapsed.push(t.elapsed().as_micros());
                }
                assert_eq!(read,wanted);
                assert!(core.close_history(&token));
                report("forwards",elapsed);
                println!("U03_PAGES full_us={} verified 10043 exact large values each direction",begin.elapsed().as_micros());
            });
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
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick_start.elapsed()));
        }
            assert!(reader.is_finished(),"workload did not fit inside the measurement window");
            reader.join().unwrap();
        });
        assert!(live_checks>=60);
        println!("U03_LIVE {phase} {live_checks} rounds x 25 running");
        let final_count = status(&mut host);
        let counts: Vec<_> = final_count
            .iter()
            .zip(initial)
            .map(|(end, start)| end - start)
            .collect();
        assert!(counts.iter().all(|count| *count > 0));
        println!("U03_COUNTERS {phase} {counts:?}");
        let receipt=host.pulse_archive_status();
        println!("U03_ARCHIVE {phase} {receipt:?}");
        if phase=="live_only" {assert!(receipt.is_none())} else {
            let status = receipt.unwrap();
            assert!(!status.failed && status.first_unsaved_ns.is_none() && status.points>0);
            if phase=="live_after" {assert!(!status.active);assert_eq!(status.points,points);}
        }
    }

    let state = root
        .join("data")
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let start=std::time::Instant::now();
    host.disable("strata.pulse").unwrap();
    let pulse_us=start.elapsed().as_micros();
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    for name in ["history.jsonl","latest.json","samples","peaks.json","history.prev.jsonl"] {assert!(!state.join(name).exists());}
    for item in OFFICIAL.iter().rev().filter(|item| item.id != "strata.pulse") {
        host.disable(item.id).unwrap();
    }
    drop(host);
    let all_us=start.elapsed().as_micros();
    drop(core);
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    assert!(core.open_hybrid().is_err());
    core.unlock(&password).unwrap();
    let store = core.open_hybrid().unwrap();
    assert_eq!(store.metrics(&series,0,10043).unwrap(),wanted);
    let mut got=0;
    for name in [
    "cpu.usage.ppm",
    "cpu.logical",
    "cpu.frequency.min.khz",
    "cpu.frequency.max.khz",
    "cpu.temperature.millic",
    "memory.total.bytes",
    "memory.available.bytes",
    "memory.used.bytes",
    "memory.swap.total.bytes",
    "load.1m.milli",
    "gpu.usage.ppm",
    "gpu.vram.total.bytes",
    "gpu.vram.used.bytes",
    "battery.capacity.percent",
    "battery.power.microwatts",
    "sensor.temperature.max.millic",
    "rapl.energy.uj",
    "perf.cycles",
    "perf.instructions",
    "perf.cpus",
    "process.count",
] {
        let id=Id::new(format!("pulse.{name}")).unwrap();
        let real=store.metrics(&id,10044,i64::MAX).unwrap();
        got+=real.len() as u64;
        let mut page=core.open_pulse_history(name,Some(10044),None,100).unwrap();
        let token=page.snapshot.clone();
        let mut read=Vec::new();
        loop {
            read.extend(page.points.into_iter().rev());
            let Some(key)=page.previous else {break};
            page=core.pulse_history_page(&token, HistoryStep::Previous(key)).unwrap();
        }
        read.reverse();
        assert_eq!(read,real);
        assert!(core.close_history(&token));
    }
    assert_eq!(got,points);
    println!("U03_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual points via 21 series, locked, decrypted and reopened");
    drop(store);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}
