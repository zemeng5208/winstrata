// Isolated GitHub UI fixture only. AG-65 d9f851db15142914d4af39be5236ee97a8eb6ea2.
use std::{env, fs, path::PathBuf};
use winstrata_core::{Batch, CollectionScope, Core, ObjectRecord, Relation};
use serde_json::{Map, Value, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};


fn obj(id: &str, kind: &str, props: Value) -> ObjectRecord {
    let map: Map<String, Value> = props.as_object().cloned().unwrap_or_default();
    ObjectRecord {
        id: Id::new(id).unwrap(),
        kind: Id::new(kind).unwrap(),
        body: map,
    }
}

fn rel(from: &str, kind: &str, to: &str) -> Relation {
    Relation {
        from: Id::new(from).unwrap(),
        kind: Id::new(kind).unwrap(),
        to: Id::new(to).unwrap(),
    }
}

fn obs_event(
    provider: &str,
    seq: u64,
    ev_type: &str,
    subj_kind: &str,
    subj_id: &str,
    t: i64,
) -> Event {
    Event {
        version: Version { major: 1, minor: 0 },
        source: Source {
            device: Id::new("local-host").unwrap(),
            provider: Id::new(provider).unwrap(),
            epoch: Id::new("ep-40").unwrap(),
        },
        sequence: Counter::new(seq).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(t),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(ev_type).unwrap(),
            subject: Some(ObjectRef {
                kind: Id::new(subj_kind).unwrap(),
                id: Id::new(subj_id).unwrap(),
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("ev-{provider}-{seq}")).unwrap(),
            },
            completeness: Completeness::Complete,
        },
    }
}


#[test]
#[ignore]
fn setup_saved_history() {
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let dir=PathBuf::from(env::var_os("RUNNER_TEMP").unwrap());
    #[cfg(windows)]
    let locator=PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
    #[cfg(not(windows))]
    let locator=dir.join("scratch");
    assert!(!locator.join("WinStrata").exists());
    fs::create_dir_all(&locator).unwrap();
    let folder=dir.join("saved-history");
    let scope=dir.join("view-scope");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(&scope).unwrap();
    let mut core=Core::open_at(&locator,None).unwrap();
    core.choose_location(&folder,Some("en"),false).unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope{roots:vec![scope],..Default::default()}).unwrap();
    for step in ["retention","boot"]{core.skip_onboarding(step).unwrap();}
    core.enable_onboarding_encryption(&env::var("HISTORY_SECRET").unwrap(),0).unwrap();
    for step in ["mcp","baseline"]{core.skip_onboarding(step).unwrap();}
    core.begin_live().unwrap();
    core.pause_monitoring().unwrap();
    core.resume_monitoring().unwrap();
    core.stop_monitoring().unwrap();
    let mut store=core.open_hybrid().unwrap();
    let mut batch=Batch::new();
    for i in 0..56 {
        let name=match i {0=>"Aurora Studio".into(),1=>"Harbor Viewer".into(),2=>format!("Harbor.{}", "long-identifier".repeat(14)),_=>format!("Workspace {i:02}")};
        batch.put_object(obj(&format!("app.{i:03}"),"application",json!({
            "name":name,"source":"strata.apps","evidence":format!("installation-{i}"),"confidence":"observed","counter":9007199254740993_u64
        }))).unwrap();
    }
    batch.put_object(obj("hidden","application",json!({"name":"not-authorized-076","path":dir.join("hidden.bin")}))).unwrap();
    batch.put_relation(rel("app.000","launches","app.001")).unwrap();
    batch.put_relation(rel("app.001","uses","app.002")).unwrap();
    batch.put_relation(rel("app.000","hidden","hidden")).unwrap();
    for n in 1..=67 {
        batch.append_event(obs_event("strata.trust",9_007_199_254_740_992 + n,
            if n==67 {"trust.confirmed"} else {"trust.checked"}, "application","app.000",
            1_700_000_000_000_000_000+n as i64)).unwrap();
    }
    batch.append_event(obs_event("strata.trust",1,"conflicting","application","app.004",1001)).unwrap();
    let mut other=obs_event("strata.trust",1,"foreign","application","app.004",1101);
    other.source.device=Id::new("second-host").unwrap();
    batch.append_event(other).unwrap();
    store.commit(batch).unwrap();
}
