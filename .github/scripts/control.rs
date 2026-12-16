// Windows benchmark, platform isolation standard reviewed at 914247bb8afdc1077c5e293bba1d3691fa63dcc3.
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
    let ids = OFFICIAL.iter().filter(|item| item.id!="strata.rescue").map(|x|x.id.to_string()).collect::<Vec<_>>();
    assert_eq!(ids.len(),24);
    core.opt_in(&ids).unwrap();
    let target = CollectionScope {
        roots: vec![scope.clone()],
        interfaces: vec!["Loopback Pseudo-Interface 1".into()],
        ..Default::default()
    };
    core.set_collection_scope(target.clone()).unwrap();
    core.build_baseline().unwrap();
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
    let phases = ["regular", "saving"];
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    let series=Id::new("pulse.memory.total.bytes").unwrap();
    for phase in phases {
        let first=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap().len();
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
                if phase!="saving" {return;}
                let wait=std::time::Instant::now();
                while !marker.join("saving.ready").exists(){
                    assert!(wait.elapsed()<Duration::from_secs(12));
                    std::thread::sleep(Duration::from_millis(20));
                }
                let mut times=Vec::new();
                let begin=std::time::Instant::now();
                for n in 0..240 {
                    let next=Duration::from_millis(n*200);
                    std::thread::sleep(next.saturating_sub(begin.elapsed()));
                    let t=std::time::Instant::now();
                    assert_eq!(core.opt_in(&ids).unwrap().opted_in,ids);
                    times.push(t.elapsed().as_micros());
                    assert_eq!(core.onboarding().unwrap().opted_in,ids);
                }
                times.sort();
                println!("U03_SAVE n={} median_us={} p95_us={} max_us={} total_us={}",times.len(),(times[119]+times[120])/2,times[227],times[239],begin.elapsed().as_micros());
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
        let found=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap().len();
        assert!(found>first);
        println!("U03_POINTS {phase} new_memory_points={}",found-first);
    }

    // Functional checks outside both timed windows. Every measurement above requires 25 running.
    for (index, name) in ["process", "startup", "services"].into_iter().enumerate() {
        let id = format!("strata.{name}");
        let pid = host.report(&id).unwrap().pid.unwrap();
        let file = root.join("data").join(core.current_user()).join("plugins/state").join(&id).join("samples");
        let persisted = || fs::read_to_string(&file).unwrap().parse::<u64>().unwrap();
        let start=std::time::Instant::now();
        let paused = host.pause(&id).unwrap();
        let elapsed=start.elapsed();
        assert_eq!(paused.phase, "paused");
        assert_eq!(paused.pid, Some(pid));
        let confirmed = status(&mut host)[index];
        assert_eq!(persisted(),confirmed);
        assert!(confirmed>0);
        for _ in 0..2 {
            std::thread::sleep(Duration::from_millis(450));
            assert_eq!(persisted(),confirmed);
            assert_eq!(status(&mut host)[index],confirmed);
        }
        for item in OFFICIAL.iter().filter(|item| item.id != id) {
            let peer=host.report(item.id).unwrap();
            assert!(peer.enabled && peer.phase=="running");
        }
        let resumed = host.resume(&id).unwrap();
        assert_eq!(resumed.phase,"running");
        assert_eq!(resumed.pid,Some(pid));
        let start=std::time::Instant::now();
        while status(&mut host)[index] <= confirmed {
            assert!(start.elapsed()<Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("SAMPLER_CONFIRM {id} ack_us={} count={confirmed} stable_ms=900 resumed same_pid=1 others=24",elapsed.as_micros());
    }

    let state = root
        .join("data")
        .join(core.current_user())
        .join("plugins/state/strata.pulse");
    let start=std::time::Instant::now();
    host.disable("strata.pulse").unwrap();
    let pulse_us=start.elapsed().as_micros();
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    for item in OFFICIAL.iter().rev().filter(|item| item.id != "strata.pulse") {
        host.disable(item.id).unwrap();
    }
    drop(host);
    let all_us=start.elapsed().as_micros();
    drop(core);
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    assert_eq!(core.onboarding().unwrap().opted_in,ids);
    let got=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap().len();
    assert!(got>1);
    println!("U03_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual memory points and reopened settings");
}
