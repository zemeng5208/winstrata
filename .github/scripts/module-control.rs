// Windows benchmark, platform isolation standard reviewed at 912e4091b3ed75a8d037e77b069198542519a30a.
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
    let mut sequence = 0u64;
    let inbox = host.activity_requests();
    let phases = ["regular", "direct", "modules", "modules2", "direct2", "legacy", "frame", "mix", "mix2"];
    let consumer = host.report("strata.dependency").unwrap().pid.unwrap();
    let mut template: Option<Vec<String>> = None;
    let mut observed = 0u64;
    let pulse_pid = host.report("strata.pulse").unwrap().pid.unwrap();
    let mut frame_ids = std::collections::BTreeMap::new();
    let size = fs::metadata(&allowed).unwrap().len().to_string();
    let protected = root.join("data").join(core.current_user()).join("plugins/state/strata.process");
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
        let mut partial = 0;
        let mut gap = 0u64;
        let mut previous = 0u64;
        let mut ticks = 0;
        let mut pages = 0;
        let mut module_count = 0;
        let mut times_first = Vec::new();
        let mut stages = Vec::new();
        let mut last_page = String::new();
        let mut codes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let key = marker.join(format!("{phase}.ready"));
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
                if matches!(phase,"direct"|"direct2"|"modules"|"modules2"|"mix"|"mix2") && times.len() < 48 {
                    assert_eq!(host.report("strata.dependency").unwrap().pid, Some(consumer));
                    let shared = phase.starts_with("modules") || phase=="mix" && times.len()%2==1 || phase=="mix2" && times.len()%2==0;
                    let read = |h: &mut winstrata_core::PluginHost, v: serde_json::Value| -> serde_json::Value {
                        let request = v.to_string();
                        let result = if shared {
                            h.shared_dependencies(source_pid, consumer, &request)
                        } else {
                            h.call("strata.dependency","dependency.inspect",&request)
                        }.unwrap();
                        assert!(result.len() <= 1024);
                        serde_json::from_str(&result).unwrap()
                    };
                    let start = std::time::Instant::now();
                    let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
                    let first = read(&mut host,serde_json::json!({"op":"trace","paths":[allowed]}));
                    times_first.push(start.elapsed().as_micros());
                    assert_ne!(first["sample"],last_page);
                    last_page=first["sample"].as_str().unwrap().to_owned();
                    let at = first["sampledNs"].as_str().unwrap().parse::<u64>().unwrap();
                    assert!(at > previous);
                    previous=at;
                    if shared {
                        let seq = first["processSequence"].as_str().unwrap().parse::<u64>().unwrap();
                        assert!(seq>observed);
                        observed = seq;
                    } else {
                        assert!(first.get("processSequence").is_none());
                    }
                    if first["partial"]==true { partial+=1; }
                    let mut rows=Vec::new();
                    let mut page=first.clone();
                    loop {
                        assert_eq!(page["sample"],first["sample"]);
                        assert_eq!(page["processSequence"],first["processSequence"]);
                        assert_eq!(page["sampledNs"],first["sampledNs"]);
                        pages+=1;
                        rows.extend(page["rows"].as_array().unwrap().iter().cloned());
                        let Some(next)=page["next"].as_u64() else { break };
                        assert!(next>0 && next<512 && next as usize==rows.len());
                        page=read(&mut host,serde_json::json!({"op":"page","paths":[allowed],"sample":last_page,"offset":next}));
                    }
                    times.push(start.elapsed().as_micros());
                    let to_frame=(u128::from(at).saturating_sub(before))/1000;
                    stages.push((to_frame,times_first.last().copied().unwrap().saturating_sub(to_frame),times.last().copied().unwrap(),if shared {observed} else {0}));
                    assert_eq!(first["total"],rows.len());
                    let mut subset:Vec<_>=rows.iter().filter(|r|r["kind"]=="process").map(|r|r["pid"].as_u64().unwrap() as u32).collect();
                    subset.sort_unstable();
                    assert_eq!(subset, expected);
                    let mut libs=rows.iter().filter(|r|r["kind"]=="module").map(|r|r["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
                    libs.sort();
                    assert!(!libs.is_empty());
                    assert_eq!(template.get_or_insert_with(||libs.clone()),&libs);
                    module_count+=libs.len();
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
                if matches!(phase, "shared" | "readers") && times.len()<48 {
                    let start=std::time::Instant::now();
                    let view = if phase == "readers" {
                        let tickets: Vec<_> = std::thread::scope(|threads| {
                            let joins: Vec<_> = (0..6).map(|_| {
                                threads.spawn(|| inbox.register(source_pid,apps_pid).unwrap())
                            }).collect();
                            joins.into_iter().map(|j| j.join().unwrap()).collect()
                        });
                        let mut deliveries = tickets.into_iter().map(|t|host.deliver_activity(t).unwrap());
                        let first = deliveries.next().unwrap();
                        assert_eq!(first.requests,6);
                        for other in deliveries {
                            assert!(std::sync::Arc::ptr_eq(&first, &other));
                        }
                        assert_eq!(std::sync::Arc::strong_count(&first),1);
                        first
                    } else {
                        let first = host.shared_activity().unwrap();
                        assert_eq!(first.requests,1);
                        std::sync::Arc::new(first)
                    };
                    times.push(start.elapsed().as_micros());
                    let seq = view.sequence.parse::<u64>().unwrap();
                    assert!(seq>sequence);
                    // 间隔内按 200 ms 正常采样。未请求的样本不计作缺口。
                    let at = view.sampled_ns.parse::<u64>().unwrap();
                    assert!(at>previous);
                    if previous>0 { gap=gap.max((at-previous)/1_000_000); }
                    previous=at;
                    sequence=seq;
                    assert_eq!((view.source_pid,view.apps_pid),(source_pid,apps_pid));
                    assert_eq!(view.programs.len(),1);
                    let app=&view.programs[0];
                    assert_eq!(app.name,"view-probe");
                    assert_eq!(app.logical_bytes,size);
                    let mut ids=app.processes.iter().map(|p|p.pid).collect::<Vec<_>>();
                    ids.sort_unstable();
                    assert_eq!(ids,expected);
                    if view.partial { partial+=1; }
                }
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick.elapsed()));
        }
        assert_eq!(codes.len(),25);
        assert!(codes.values().all(|count| *count>=60));
        if matches!(phase, "shared" | "readers") {
            assert_eq!(partial,0);
            if phase=="readers" { println!("U04_READERS subscribers=288 batches=48 authorized_deliveries=1152 excluded=288 outstanding=0"); }
            assert_eq!(times.len(),48);
            times.sort_unstable();
            println!("U04_ACTIVITY phase={phase} reads=48 authorized=192 excluded=48 images=48 partial={partial} median_us={} p95_us={} max_us={} max_observed_spacing_ms={gap} last_seq={sequence} active_providers=2", (times[23]+times[24])/2, times[45], times[47]);
        }
        if matches!(phase,"direct"|"direct2"|"modules"|"modules2"|"mix"|"mix2") {
            assert_eq!(times.len(),48);
            assert_eq!(times_first.len(),48);
            assert_eq!(stages.len(),48);
            println!("U04_STAGES {} {}",phase,serde_json::to_string(&stages).unwrap());
            assert!(pages>=48);
            assert_eq!(partial,0);
            times.sort_unstable();
            times_first.sort_unstable();
            let source=stages.iter().filter(|r|r.3>0).count();
            if phase.starts_with("mix") {
                assert_eq!(source,24);
                println!("U04_PAIRS phase={phase} direct=24 shared=24 pages={pages} real_pids=192 excluded=48 modules={module_count} partial={partial}");
            } else {
            assert_eq!(source,if phase.starts_with("modules"){48}else{0});
            println!("U04_DEPENDENCY phase={phase} requests=48 pages={pages} real_pids=192 excluded=48 modules={module_count} partial={partial} shared_source={source} first_median_us={} median_us={} p95_us={} max_us={} last_shared_sequence={observed}",(times_first[23]+times_first[24])/2,(times[23]+times[24])/2,times[45],times[47]);
            }
            if stages[47].3>0 { host.release_shared_dependencies(source_pid,consumer,&last_page).unwrap(); }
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
    assert!(last.sequence.parse::<u64>().unwrap()>sequence);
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
