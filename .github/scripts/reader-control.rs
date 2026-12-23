// Windows benchmark, platform isolation standard reviewed at 15d74ebe4ee47640aa2958a78652fd80ecf677cd.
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
    let mut template: Option<Vec<String>> = None;
    let mut observed = 0u64;
    let pulse_pid = host.report("strata.pulse").unwrap().pid.unwrap();
    let mut frame_ids = std::collections::BTreeMap::new();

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
        let mut previous = 0u64;
        let mut ticks = 0;
        let mut pages = 0;
        let mut module_count = 0;
        let mut last_page = String::new();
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
                    let payload=serde_json::json!({"op":"trace","paths":[allowed]}).to_string();
                    let requests = std::thread::scope(|threads|{
                        let tickets:Vec<_>=(0..width).map(|_|threads.spawn(||{
                            if phase=="pick" { inbox.register_programs(source_pid,consumer).unwrap() }
                            else { inbox.register_dependencies(source_pid,consumer,&payload).unwrap() }
                        })).collect();
                        tickets.into_iter().map(|h|h.join().unwrap()).collect::<Vec<_>>()
                    });
                    let mut receipt = None;
                    let mut rows_template=None;
                    for (idx, req) in requests.into_iter().enumerate() {
                        if phase=="pick" {
                            let choice=host.deliver_programs(req).unwrap();
                            assert_eq!(choice.requests,width);
                            assert_eq!(choice.paths.len(),1);
                            assert_eq!(PathBuf::from(&choice.paths[0]).canonicalize().unwrap(),allowed.canonicalize().unwrap());
                            assert_eq!(choice.source_pid,source_pid);
                            assert_eq!(choice.dependency_pid,consumer);
                            let id=(choice.sequence.parse::<u64>().unwrap(),choice.sampled_ns.parse::<u64>().unwrap());
                            assert_eq!(*receipt.get_or_insert(id),id);
                            assert!(!choice.partial);
                            delivered+=1;
                            continue;
                        }
                        let raw=host.deliver_dependencies(req).unwrap();
                        let first:serde_json::Value=serde_json::from_str(&raw).unwrap();
                        let id=(first["processSequence"].as_str().unwrap().parse::<u64>().unwrap(),first["sampledNs"].as_str().unwrap().parse::<u64>().unwrap());
                        assert_eq!(*receipt.get_or_insert(id),id);
                        let sample=first["sample"].as_str().unwrap();
                        if idx==0 { assert_ne!(last_page,sample);last_page=sample.into(); } else { assert_eq!(sample,last_page); }
                        let reader=first["reader"].as_u64().map(|r|u8::try_from(r).unwrap());
                        if width==1 { assert!(reader.is_none()); } else {
                            assert_eq!(reader,Some((idx+1) as u8));assert_eq!(first["requests"],width);
                        }
                        assert_eq!(first["partial"],false);
                        let mut out=Vec::new();
                        let mut page=first.clone();
                        loop {
                            assert_eq!(page["sample"],first["sample"]);
                            assert_eq!(page["reader"],first["reader"]);
                            assert_eq!(page["processSequence"],first["processSequence"]);
                            assert_eq!(page["sampledNs"],first["sampledNs"]);
                            out.extend(page["rows"].as_array().unwrap().iter().cloned());
                            pages+=1;
                            let Some(next)=page["next"].as_u64() else { break };
                            assert!(next>0 && next<512 && next as usize==out.len());
                            let mut request=serde_json::json!({"op":"page","paths":[allowed],"sample":sample,"offset":next});
                            if let Some(n)=reader { request["reader"]=serde_json::json!(n); }
                            let data=host.shared_dependencies(source_pid,consumer,&request.to_string()).unwrap();
                            page=serde_json::from_str(&data).unwrap();
                        }
                        assert_eq!(out.len(),first["total"]);
                        let mut selected=out.iter().filter(|r|r["kind"]=="process").map(|r|r["pid"].as_u64().unwrap() as u32).collect::<Vec<_>>();
                        selected.sort_unstable();
                        assert_eq!(selected,expected);
                        let mut libs=out.iter().filter(|r|r["kind"]=="module").map(|r|r["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
                        libs.sort();
                        assert!(!libs.is_empty());
                        assert_eq!(template.get_or_insert_with(||libs.clone()),&libs);
                        assert_eq!(rows_template.get_or_insert_with(||out.clone()),&out);
                        module_count+=libs.len();
                        host.release_dependency_reader(source_pid,consumer,sample,reader).unwrap();
                        delivered+=1;
                    }
                    times.push(start.elapsed().as_micros());
                    let (seq,at)=receipt.unwrap();
                    assert!(seq>observed&&at>previous);
                    observed=seq;
                    previous=at;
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
            if phase!="pick" {
                assert!(pages>=delivered);
                assert_eq!(module_count,delivered*template.as_ref().unwrap().len());
            }
            let mut d=times.clone();
            d.sort_unstable();
            let median=(d[d.len()/2-1]+d[d.len()/2])/2;
            let p95=d[(95*d.len()).div_ceil(100)-1];
            let selected=if phase=="pick" {delivered}else{delivered*4};
            println!("U04_GROUP phase={phase} width={width} observations={batches} requests={delivered} pages={pages} modules={module_count} selected={selected} excluded={delivered} median_us={median} p95_us={p95} max_us={} times={times:?}",d.last().unwrap());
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
