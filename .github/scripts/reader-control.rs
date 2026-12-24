// Windows benchmark, platform isolation standard reviewed at 5245aa303c5aa96fcdf1b43f91502caf20ef7f4f.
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
            .stdout(std::process::Stdio::null()).spawn().unwrap();
        if i < 4 { expected.push(probe.id()); }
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
            if !report.enabled { host.set_monitor_enabled(&report, true).unwrap(); }
            host.start_activity_view(item.id)
        } else {
            host.enable(item.id)
        }.unwrap_or_else(|e| panic!("{}: {:?}", item.id, e));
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
    let source_pid = host.report("strata.process").unwrap().pid.unwrap();
    let apps_pid = host.report("strata.apps").unwrap().pid.unwrap();

    let inbox = host.activity_requests();
    let phases = ["regular", "one", "two", "six", "six2", "two2", "one2", "burst", "pick", "frame"];
    let consumer = host.report("strata.dependency").unwrap().pid.unwrap();
    let canonical=allowed.canonicalize().unwrap();
    let expected_size=fs::metadata(&allowed).unwrap().len().to_string();
    let mut observed = 0u64;
    let pulse_pid = host.report("strata.pulse").unwrap().pid.unwrap();
    let mut frame_ids = std::collections::BTreeMap::new();

    let protected = root.join("data").join(core.current_user()).join("plugins/state/strata.process");
    let private = root.join("data").join(core.current_user()).join("plugins/state");
    let initial_files=|| {
        let mut files=Vec::new();
        for id in ["strata.apps","strata.dependency"] {
            let dir=private.join(id);
            if !dir.exists(){continue}
            for f in fs::read_dir(dir).unwrap() {
                let p=f.unwrap().path();
                if p.is_file(){files.push((p.clone(),fs::read(p).unwrap()));}
            }
        }
        files.sort();
        files
    };
    let baseline=initial_files();
    let check_private = || {
        for f in ["tree.json", "events.jsonl", "samples", "released"] {
            assert!(!protected.join(f).exists(), "leaked {f}");
        }
    };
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
        let mut times = Vec::new();
        let mut previous = 0u64;
        let mut ticks = 0;
        let mut lists=0usize;
        let mut views=0usize;
        let mut pid_count=0usize;
        let mut codes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let key = marker.join(format!("{phase}.ready"));
        let width:usize=match phase { "one"|"one2"=>1,"two"|"two2"=>2,"six"|"six2"|"burst"|"pick"=>6,_=>0 };
        let spacing=if matches!(phase,"burst"|"pick") {1} else {width};
        let mut delivered=0usize;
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
            live_checks+=1;
            check_private();
            if key.exists() {
                ticks+=1;
                if width>0 && ticks<=48 && (ticks-1)%spacing==0 {
                    assert_eq!(host.report("strata.dependency").unwrap().pid, Some(consumer));
                    let start = std::time::Instant::now();
                    let mut receipts = Vec::new();
                    if phase == "pick" {
                        let tickets = std::thread::scope(|s| {
                            let readers = (0..width/2).map(|_| s.spawn(||
                                inbox.register_program_details(source_pid, consumer, apps_pid).unwrap()
                            )).collect::<Vec<_>>();
                            readers.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
                        });
                        for request in tickets {
                            let (list, apps) = host.deliver_program_details(request).unwrap();
                            receipts.push((Some(list),Some(apps)));
                        }
                    } else {
                        let apps_first = (times.len() + usize::from(phase.ends_with('2'))) % 2 == 0;
                        let tickets = std::thread::scope(|s| {
                            let readers = (0..width).map(|i| {
                                let a = (i % 2 == 0) == apps_first;
                                let intake = &inbox;
                                s.spawn(move || (a, (if a { intake.register(source_pid,apps_pid) }
                                    else { intake.register_programs(source_pid,consumer) }).unwrap()))
                            }).collect::<Vec<_>>();
                            readers.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
                        });
                        for (apps, request) in tickets {
                            if apps {
                                receipts.push((None,Some(host.deliver_activity(request).unwrap())));
                            } else {
                                receipts.push((Some(host.deliver_programs(request).unwrap()),None));
                            }
                        }
                    }
                    let elapsed = start.elapsed().as_micros();
                    let mut identity=None;
                    let mut first_list=None;
                    let mut first_apps=None;
                    for (list,apps) in receipts {
                        if let Some(list) = list {
                            assert_eq!(list.source_pid,source_pid);
                            assert_eq!(list.dependency_pid,consumer);
                            assert_eq!(list.requests,width);
                            assert_eq!(list.paths.len(),1);
                            assert_eq!(PathBuf::from(&list.paths[0]).canonicalize().unwrap(),canonical);
                            if let Some(first)=&first_list { assert!(std::sync::Arc::ptr_eq(first,&list)); }
                            let key=(list.sequence.parse::<u64>().unwrap(),list.sampled_ns.parse::<u64>().unwrap());
                            if let Some(old)=identity {assert_eq!(old,key)}
                            identity=Some(key);
                            first_list=Some(list);
                            lists+=1;
                            delivered+=1;
                        }
                        if let Some(apps) = apps {
                            assert_eq!(apps.source_pid,source_pid);
                            assert_eq!(apps.apps_pid,apps_pid);
                            assert_eq!(apps.requests,width);
                            assert_eq!(apps.programs.len(),1);
                            let item=&apps.programs[0];
                            assert_eq!(PathBuf::from(&item.image).canonicalize().unwrap(),canonical);
                            assert_eq!(item.logical_bytes,expected_size);
                            let mut selected=item.processes.iter().map(|p|p.pid).collect::<Vec<_>>();
                            selected.sort_unstable();
                            assert_eq!(selected,expected);
                            assert!(item.processes.iter().all(|p|p.started_ns.parse::<u64>().unwrap()>0));
                            if let Some(first)=&first_apps { assert!(std::sync::Arc::ptr_eq(first,&apps)); }
                            let key=(apps.sequence.parse::<u64>().unwrap(),apps.sampled_ns.parse::<u64>().unwrap());
                            if let Some(old)=identity {assert_eq!(old,key)}
                            identity=Some(key);
                            first_apps=Some(apps);
                            views+=1;
                            pid_count+=selected.len();
                            delivered+=1;
                        }
                    }
                    if width>1 { assert!(first_list.is_some() && first_apps.is_some()); }
                    let (seq,ns)=identity.unwrap();
                    assert!(seq>observed && ns>previous);
                    observed=seq;
                    previous=ns;
                    times.push(elapsed);
                }
                if matches!(phase,"legacy"|"frame") && times.len() < 48 {
                    assert_eq!(host.report("strata.pulse").unwrap().pid,Some(pulse_pid));
                    let start=std::time::Instant::now();
                    let (rows, mode) = if phase=="legacy" {
                        let raw=host.call("strata.pulse","pulse.observe","summary").unwrap();
                        let mode=host.call("strata.pulse","pulse.observe","storage").unwrap();
                        (serde_json::from_str::<Vec<serde_json::Value>>(&raw).unwrap(),mode)
                    } else {
                        let raw=host.call("strata.pulse","pulse.observe","live-v1").unwrap();
                        assert!(raw.len()<=1024);
                        let (seq,at,mode,rows):(u64,i64,String,Vec<serde_json::Value>)=serde_json::from_str(&raw).unwrap();
                        assert!(at>0&&seq>0);
                        if let Some((prev,_))=frame_ids.last_key_value() {
                            assert!(seq>*prev);
                        }
                        let total=rows.iter().find(|r|r[0]=="memory.total.bytes").unwrap()[2].as_i64().unwrap();
                        assert!(total>0);
                        assert_eq!(frame_ids.insert(seq,(at,total)),None);
                        (rows,mode)
                    };
                    times.push(start.elapsed().as_micros());
                    assert!(rows.len()<=8 && rows.iter().any(|r|r[0]=="memory.total.bytes"&&r[2].as_i64().unwrap()>0));
                    assert_eq!(mode,"saved");
                    for r in rows{
                        assert!(r.as_array().is_some_and(|row|row.len()==6));
                        assert!(!r[0].as_str().unwrap().starts_with("process."));
                        if r[1]=="cached" { assert!(r[0].as_str().unwrap().contains("temperature")); }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick.elapsed()));
        }
        assert_eq!(codes.len(),25);
        assert!(codes.values().all(|count| *count>=60));
        if width>0 {
            let batches=48/spacing;
            assert_eq!(times.len(),batches);
            assert_eq!(delivered,width*batches);
            assert_eq!(lists,delivered/2);
            assert_eq!(views,lists);
            assert_eq!(pid_count,4*views);
            assert_eq!(initial_files(),baseline);
            let mut d=times.clone();
            d.sort_unstable();
            let median=(d[d.len()/2-1]+d[d.len()/2])/2;
            let p95=d[(95*d.len()).div_ceil(100)-1];
            println!("U04_GROUP phase={phase} width={width} observations={batches} requests={delivered} lists={lists} views={views} selected={pid_count} excluded={views} median_us={median} p95_us={p95} max_us={} times={times:?}",d.last().unwrap());
        }
        if matches!(phase,"legacy"|"frame") {
            assert_eq!(times.len(),48);
            times.sort_unstable();
            let calls=times.len()*if phase=="legacy"{2}else{1};
            println!("U04_FRAMES phase={phase} requests=48 calls={calls} median_us={} p95_us={} max_us={}",(times[23]+times[24])/2,times[45],times[47]);
        }
        println!("U04_ROUNDS {phase} ticks={ticks} reports={codes:?}");
        assert!(live_checks>=60);
        println!("U04_LIVE {phase} {live_checks} rounds x 25 running");
        let final_count = status(&mut host);
        let counts: Vec<_> = final_count
            .iter()
            .zip(initial)
            .map(|(end, start)| end - start)
            .collect();
        assert!(counts.iter().all(|count| *count > 0));
        println!("U04_COUNTERS {phase} {counts:?}");
        let found=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap().len();
        assert!(found>first);
        println!("U04_POINTS {phase} new_memory_points={}",found-first);
    }

    check_private();
    for mut probe in fixtures {
        drop(probe.stdin.take());
        assert!(probe.wait().unwrap().success());
    }
    let last = host.shared_activity().unwrap();
    assert!(last.programs.is_empty());
    assert!(last.sequence.parse::<u64>().unwrap()>observed);
    println!("U04_EMPTY after probes exited, no stale process delivered");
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
    check_private();
    let all_us=start.elapsed().as_micros();
    drop(core);
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    assert_eq!(core.onboarding().unwrap().opted_in,ids);
    let got=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap().len();
    assert!(got>1);
    let logged=core.open_hybrid().unwrap().metrics(&series,0,i64::MAX).unwrap();
    assert_eq!(frame_ids.len(),48);
    for (time,value) in frame_ids.values() {
        assert_eq!(logged.iter().filter(|p|p.unix_ns==*time && p.value==*value).count(),1);
    }
    println!("U04_MATCHED 48 real frames match reopened memory points exactly once");
    println!("U04_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual memory points and reopened settings");
}
