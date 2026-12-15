
#[cfg(windows)]
#[test]
fn probe_windows_control_handles() {
    let temp = Temp::new();
    let locator = temp.0.join("locator");
    let root = temp.0.join("source");
    let scope = temp.0.join("scope");
    for d in [&locator,&root,&scope] {fs::create_dir(d).unwrap();}
    let mut core = Core::open_at(&locator, None).unwrap();
    core.choose_location(&root, Some("en"), false).unwrap();
    let mut ids = ["strata.pulse","strata.health","strata.budget","strata.filter","strata.script"].map(String::from).to_vec();
    core.opt_in(&ids).unwrap();
    core.set_collection_scope(crate::CollectionScope{roots:vec![scope],..Default::default()}).unwrap();
    core.build_baseline().unwrap();
    let (dir,_) = core.ready_dir().unwrap();
    let user=root.join(core.current_user());
    let state=user.join("plugins/state/strata.pulse");
    fs::create_dir_all(&state).unwrap();
    crate::files::write_json(&dir, "probe.json", "original").unwrap();
    let five=ids.clone();
    ids.push("strata.net".into());
    for mode in ["none", "strict", "plugin", "private", "descendant", "control", "none"] {
        core.opt_in(&ids).unwrap();
        let pin=match mode {
            "strict"=>Some(Anchor::open(&user).unwrap()),
            "plugin"=>Some(crate::plugin_workspace(&state).unwrap()),
            "private"=>Some(crate::storage::data_dir(&root,core.current_user(),false).unwrap()),
            "descendant"=>Some(Anchor::open(&user.join("plugins")).unwrap()),
            _ =>None,
        };
        use std::os::windows::fs::OpenOptionsExt;
        let file= (mode=="control").then(||fs::File::options().read(true).share_mode(1).open(user.join("onboarding.json")).unwrap());
        let now=Instant::now();
        let write=crate::files::write_json(&dir,"probe.json", mode);
        let switch=core.opt_in(&five).map(|_|());
        println!("ERR131 {mode}: write {write:?} switch {switch:?} {:?}",now.elapsed());
        drop(pin);
        drop(file);
        core.opt_in(&five).unwrap();
    }
    core.opt_in(&ids).unwrap();
    let (ready,wait)=std::sync::mpsc::channel();
    let (done,finish)=std::sync::mpsc::channel();
    let writer=std::thread::spawn(move||{
        super::PluginMetricWriter::new(&state).commit_with_history(metric_batch(1),||{
            ready.send(()).unwrap();
            finish.recv().unwrap();
            Ok(())
        })
    });
    wait.recv().unwrap();
    let now=Instant::now();
    let switch=core.opt_in(&five).map(|_|());
    done.send(()).unwrap();
    println!("ERR131 actual writer {switch:?} {:?} commit {:?}",now.elapsed(), writer.join().unwrap());
    core.opt_in(&five).unwrap();
}
