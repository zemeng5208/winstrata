#[test]
fn probe_rejected_checkpoint() {
    let root = scratch();
    let locator = root.join("locator");
    let data = root.join("data");
    fs::create_dir(&locator).unwrap();
    fs::create_dir(&data).unwrap();
    let mut core = Core::open_at(&locator, None).unwrap();
    core.select_directory(&data).unwrap();
    let mut host = core.open_plugins(collector()).unwrap();
    let state = data.join(core.current_user()).join("plugins/state/strata.process");
    // 让首次计数发布失败，采样线程退出，命令管道仍可应答。
    fs::create_dir(state.join("samples.tmp")).unwrap();
    let before = host.enable("strata.process").unwrap();
    wait_until(Duration::from_secs(8), || state.join("sample-error.txt").is_file());
    let after = host.pause("strata.process").unwrap();
    println!("NEGATIVE_PAUSE phase={} file_published={}", after.phase, state.join("samples").is_file());
    assert_eq!(before.phase, "running");
    assert_eq!(after.phase, "paused");
    assert!(host.disable("strata.process").unwrap().pid.is_none());
    assert!(!state.join("samples").exists());
    drop(host);
    drop(core);
    fs::remove_dir_all(root).unwrap();
}
