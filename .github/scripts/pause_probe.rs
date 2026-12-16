#[test]
fn held_checkpoint() {
    let state = std::env::temp_dir().join(format!("ws-held-pause-{}", std::process::id()));
    fs::create_dir(&state).unwrap();
    let session = Session::start(&state, false).unwrap();
    let t = Instant::now();
    while !state.join("second-ready").is_file() {
        assert!(t.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(2));
    }
    let read = || fs::read_to_string(state.join("samples")).unwrap().parse::<u64>().unwrap();
    let before = read();
    let t = Instant::now();
    assert!(session.control.set_paused(true));
    let pause = t.elapsed();
    let reported = session.shared.samples.load(Ordering::Acquire);
    let disk = read();
    thread::sleep(Duration::from_millis(450));
    let stable = read();
    thread::sleep(Duration::from_millis(450));
    let later = read();
    println!("PROCESS_PAUSE before={before} live={reported} at_reply={disk} after_450={stable} after_900={later} latency={pause:?}");
    session.release().unwrap();
    fs::remove_dir_all(&state).unwrap();
    assert_eq!((before, reported, later), (1, 2, 2));
    assert_eq!((disk, stable), (2, 2));
}
