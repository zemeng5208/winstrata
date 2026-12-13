// Windows benchmark, platform isolation standard reviewed at 05261b9.
use std::{fs, path::PathBuf, process::Command, time::Duration};
use winstrata_core::{Core, OFFICIAL, CollectionScope, EventBus, Limits};

#[test]
#[ignore = "requires all release binaries and isolated benchmark host"]
fn all_live() {
    let root = std::env::temp_dir().join(format!("all-live-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let scope=root.join("scope");
    for d in ["scope","state","data"] { fs::create_dir(root.join(d)).unwrap(); }
    let mut core=Core::open_at(&root.join("state"),None).unwrap();
    core.select_directory(&root.join("data")).unwrap();
    let mut host=core.open_plugins(&PathBuf::from(std::env::var_os("PERF_RUNTIME").unwrap())).unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(CollectionScope{roots:vec![scope.clone()],interfaces:vec!["Loopback Pseudo-Interface 1".into()],..Default::default()}).unwrap();
    host.set_trace_scope(std::slice::from_ref(&scope)).unwrap();
    assert_eq!(OFFICIAL.len(),25);
    let mut pids=vec![];
    for item in OFFICIAL {
        let r=host.enable(item.id).unwrap_or_else(|e|panic!("{}: {:?}",item.id,e));
        println!("{} {} {:?} {}",item.id,r.phase,r.pid,r.availability);
        assert_eq!(r.phase,"running");
        if let Some(pid)=r.pid {pids.push(pid.to_string());}
    }
    pids.sort(); pids.dedup();
    assert_eq!(pids.len(),22);
    let status = |host: &mut winstrata_core::PluginHost| {
        ["process","startup","services"].map(|name| {
            let text = host.call(&format!("strata.{name}"), &format!("{name}.observe"), "status").unwrap();
            text.split_whitespace().next().unwrap().strip_prefix("samples=").unwrap().parse::<u64>().unwrap()
        })
    };
    let phases: &[&str] = if std::env::var("ROUND").unwrap().ends_with('1') {
        &["idle", "light", "heavy"]
    } else {
        &["idle"]
    };
    for phase in phases {
        let initial=status(&mut host);
        let mut child=Command::new("python").arg(std::env::var_os("PERF_SCRIPT").unwrap())
            .arg(phase).arg(&scope).args(&pids).spawn().unwrap();
        loop {
            for item in OFFICIAL {
                let r=host.report(item.id).unwrap();
                assert!(r.enabled && r.phase=="running","{} {}",item.id,r.phase);
            }
            if let Some(status)=child.try_wait().unwrap(){assert!(status.success());break;}
            std::thread::sleep(Duration::from_secs(1));
        }
        let final_count=status(&mut host);
        let counts: Vec<_> = final_count.iter().zip(initial).map(|(end,start)|end-start).collect();
        assert!(counts.iter().all(|count|*count>0));
        println!("U02_COUNTERS {phase} {counts:?}");
    }
    for item in OFFICIAL.iter().rev(){host.disable(item.id).unwrap();}
    drop(host); drop(core);
    fs::remove_dir_all(root).unwrap();
}
