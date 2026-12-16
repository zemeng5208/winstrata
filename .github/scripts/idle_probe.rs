
#[test]
fn probe_auto_lock_after_durable_seed() {
    for delayed in [false, true] {
        let temp = Scratch::new();
        let (mut core, _, _) = workspace(&temp);
        core.enable_encryption(PASSWORD, 2).unwrap();
        let start = std::time::Instant::now();
        let mut store = core.open_hybrid().unwrap();
        let open_elapsed = start.elapsed();
        let held = delayed.then(|| {
            let (dir, _) = core.ready_dir().unwrap();
            let lock = crate::hybrid::writer_lock(&dir).unwrap();
            thread::sleep(Duration::from_millis(1250));
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(950));
                drop(lock);
            })
        });
        let commit_start = std::time::Instant::now();
        let seq = core.commit_hybrid(&mut store, sample_batch(TOKEN, 1)).unwrap();
        let commit_elapsed = commit_start.elapsed();
        let first_read_at = start.elapsed();
        let result = store.get_object(&id("obj-1"));
        println!("IDLE_SEED delayed={delayed} open={open_elapsed:?} commit={commit_elapsed:?} first={first_read_at:?} seq={seq} locked={}", result.as_ref().is_err_and(|e| vault::is_locked(e)));
        if let Some(held) = held {
            held.join().unwrap();
            assert!(vault::is_locked(&result.unwrap_err()));
            core.unlock(PASSWORD).unwrap();
        } else {
            assert_eq!(result.unwrap().unwrap().body["token"], TOKEN);
            core.lock().unwrap();
            assert!(vault::is_locked(&store.get_object(&id("obj-1")).unwrap_err()));
            core.unlock(PASSWORD).unwrap();
        }
        let authorized = std::time::Instant::now();
        assert_eq!(store.get_object(&id("obj-1")).unwrap().unwrap().body["token"], TOKEN);
        let read = authorized.elapsed();
        thread::sleep(Duration::from_millis(2_100));
        assert!(vault::is_locked(&store.get_object(&id("obj-1")).unwrap_err()));
        println!("IDLE_EXPIRES delayed={delayed} authenticated_read={read:?} denied_at={:?}", authorized.elapsed());
    }
}
