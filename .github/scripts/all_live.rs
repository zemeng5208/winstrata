// Windows benchmark, platform isolation standard reviewed at d9f851db15142914d4af39be5236ee97a8eb6ea2.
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
    use winstrata_core::{HistoryStep, ObjectRecord, SearchQuery};
    // 先准备固定数据集，测量只在 25 个运行状态均确认后开始。
    {
        let mut store=core.open_hybrid().unwrap();
        for block in 0..25 {
            let mut batch=Batch::new();
            for n in block*4000..block*4000+4000 {
                let key=format!("entry.{n:05}");
                batch.put_object(ObjectRecord{id:id(&key),kind:id("software"),body:serde_json::json!({"name":format!("Demo {n:05}"),"source":"strata.apps"}).as_object().unwrap().clone()}).unwrap();
            }
            store.commit(batch).unwrap();
        }
        for block in 0..3 {
            let mut batch=Batch::new();
            for n in (block*4000+1)..=(block*4000+4000).min(10043) {
                batch.append_event(observation(n,if n==1 {"discovered"} else {"updated"},Some("entry.99999"),(10043-n) as i64)).unwrap();
            }
            store.commit(batch).unwrap();
        }
    }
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
    let phases = ["idle", "history"];
    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    for phase in phases {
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
                if phase=="idle" {return;}
                let wait=std::time::Instant::now();
                while !marker.join("history.ready").exists(){
                    assert!(wait.elapsed()<Duration::from_secs(12));
                    std::thread::sleep(Duration::from_millis(20));
                }
                let begin=std::time::Instant::now();
                let mut page=core.open_history(SearchQuery{limit:100,..Default::default()}).unwrap();
                println!("U03_PAGES opened_us={} commit={}",begin.elapsed().as_micros(),page.commit);
                let token=page.snapshot.clone();
                let mut elapsed=Vec::new();
                let mut count=0;
                loop {
                    for hit in &page.result.hits {
                        assert_eq!(hit.id,format!("entry.{count:05}"));
                        assert_eq!(hit.event_count,if count==99999 {10043} else {0});
                        count+=1;
                    }
                    let Some(key)=page.next else{break};
                    let t=std::time::Instant::now();
                    page=core.history_page(&token,HistoryStep::Next(key)).unwrap();
                    elapsed.push(t.elapsed().as_micros());
                }
                assert_eq!(count,100000);
                fn report(name:&str,mut a:Vec<u128>){
                    a.sort_unstable();
                    let n=a.len();
                    println!("U03_PAGES {name} calls={n} median_us={} p95_us={} max_us={} sum_us={}",a[n/2],a[(n*95).div_ceil(100)-1],a[n-1],a.iter().sum::<u128>());
                }
                report("objects",elapsed);
                let now=std::time::Instant::now();
                let detail=core.history_detail(&token,"entry.99999").unwrap();
                assert_eq!(detail.profile.recent_events.last().unwrap().event_type,"discovered");
                println!("U03_PAGES detail_us={}",now.elapsed().as_micros());
                let mut step=HistoryStep::First;
                let mut elapsed=Vec::new();
                let mut n=0;
                loop {
                    let now=std::time::Instant::now();
                    let page=core.history_events(&token,"entry.99999",step).unwrap();
                    elapsed.push(now.elapsed().as_micros());
                    for row in page.events {
                        assert_eq!(row.time.unix_ns.get(),n);
                        assert_eq!(row.sequence.get(),10043-n as u64);
                        n+=1;
                    }
                    let Some(key)=page.next else{break};
                    step=HistoryStep::Next(key);
                }
                assert_eq!(n,10043);
                report("events",elapsed);
                assert!(core.close_history(&token));
                let now=std::time::Instant::now();
                let proof=core.open_history(SearchQuery{text:"discovered".to_owned(),..Default::default()}).unwrap();
                assert_eq!(proof.result.hits.len(),1);
                assert_eq!(proof.result.hits[0].id,"entry.99999");
                assert!(core.close_history(&proof.snapshot));
                println!("U03_PAGES refreshed_text_us={} full_us={} verified 100000 objects and 10043 events",now.elapsed().as_micros(),begin.elapsed().as_micros());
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

use winstrata_core::Batch;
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
