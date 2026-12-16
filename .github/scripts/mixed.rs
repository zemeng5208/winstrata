// Windows benchmark, platform isolation standard reviewed at 4d727addc883a6285b43a51a64e947a89474f87a.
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
    use winstrata_core::ObjectRecord;
    fn id(s:&str)->Id {Id::new(s).unwrap()}
    let mut writer = core.open_hybrid().unwrap();
        for block in 0..25 {
            let mut batch=Batch::new();
            for n in block*4000..block*4000+4000 {
                let key=format!("entry.{n:05}");
                batch.put_object(ObjectRecord{id:id(&key),kind:id("software"),body:serde_json::json!({"name":format!("Demo {n:05}"),"source":"strata.apps"}).as_object().unwrap().clone()}).unwrap();
            }
            writer.commit(batch).unwrap();
        }
    println!("U03_FIXTURE 100000 protected objects and 10043 protected measurements, starting revision {}",writer.commits());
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
    let phases = ["encrypted", "mixed"];
    let mut previous=0u64;
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    for phase in phases {
        if phase == "encrypted" {
            let receipt = host.set_pulse_archive(true).unwrap();
            assert!(receipt.active && !receipt.failed);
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
                if phase!="mixed" {return;}
                let wait=std::time::Instant::now();
                while !marker.join("mixed.ready").exists(){
                    assert!(wait.elapsed()<Duration::from_secs(12));
                    std::thread::sleep(Duration::from_millis(20));
                }
                let began=std::time::Instant::now();
                let mut samples=Vec::new();
                for round in 0..20_i64 {
                    let due=Duration::from_millis(2600*round as u64);
                    if due>began.elapsed(){std::thread::sleep(due.saturating_sub(began.elapsed()));}
                    let mut batch=Batch::new();
                    batch.append_metrics(id("probe.heartbeat"),vec![Point{unix_ns:round,value:round*11}]).unwrap();
                    let start=std::time::Instant::now();
                    let rev=writer.commit(batch).unwrap();
                    let elapsed=start.elapsed().as_micros();
                    println!("U03_OTHER {round} {rev} {elapsed}");
                    samples.push(elapsed);
                }
                samples.sort_unstable();
                println!("U03_MIX other_commit_us n={} median={} p95={} max={} sum={}",samples.len(),samples[10],samples[18],samples[19],samples.iter().sum::<u128>());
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
        let status=receipt.unwrap();
        assert!(status.active && !status.failed && status.first_unsaved_ns.is_none() && status.points>previous);
        previous=status.points;
    }
    let drained=std::time::Instant::now();
    let receipt=host.set_pulse_archive(false).unwrap();
    println!("U03_ARCHIVE drained_us={} receipt={receipt:?}",drained.elapsed().as_micros());
    assert!(!receipt.active && !receipt.failed && receipt.points>=previous && receipt.first_unsaved_ns.is_none());
    let points=receipt.points;
    drop(writer);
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
    let beats=store.metrics(&id("probe.heartbeat"),0,i64::MAX).unwrap();
    assert_eq!(beats,(0..20_i64).map(|n|Point{unix_ns:n,value:n*11}).collect::<Vec<_>>());
    assert!(store.get_object(&id("entry.99999")).unwrap().is_some());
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
    }
    assert_eq!(got,points);
    println!("U03_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual points via 21 series, locked, decrypted and reopened");
    drop(store);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}
