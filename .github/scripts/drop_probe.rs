
#[test]
fn measure_regular_host_drop() {
    let root = scratch();
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let mut host = core.open_plugins(collector()).unwrap();
    let id = "strata.PLUGIN_ID";
    let state = data.join(core.current_user()).join("plugins/state").join(id);
    host.enable(id).unwrap();
    wait_until(Duration::from_secs(8), || live_samples(&mut host) >= 3);
    let before = live_samples(&mut host);
    let old = samples(&state);
    let started = std::time::Instant::now();
    drop(host);
    let after = samples(&state);
    let joined = state.join("released").is_file();
    println!("HOST_DROP {id} live={before} file_before={old} after={after} joined={joined} time={:?}",started.elapsed());
    assert!(joined && after >= before);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}
