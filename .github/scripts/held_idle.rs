#[test]
fn held_seed_exercises_the_same_idle_contract() {
    let temp = Scratch::new();
    let (mut core, _, _) = workspace(&temp);
    core.enable_encryption(PASSWORD, 2).unwrap();
    let mut store = core.open_hybrid().unwrap();
    assert!(store.get_object(&id("obj-1")).unwrap().is_none());
    let (dir, _) = core.ready_dir().unwrap();
    let lock = crate::hybrid::writer_lock(&dir).unwrap();
    thread::sleep(Duration::from_millis(1250));
    let held = thread::spawn(move || {
        thread::sleep(Duration::from_millis(950));
        drop(lock);
    });
    assert_eq!(core.commit_hybrid(&mut store, sample_batch(TOKEN, 1)).unwrap(), 1);
    held.join().unwrap();
    assert!(vault::is_locked(&store.get_object(&id("obj-1")).unwrap_err()));

    // 准备数据时的磁盘同步不算用户活动。用真实解锁确定读取窗口的起点。
    core.lock().unwrap();
    assert!(vault::is_locked(&store.get_object(&id("obj-1")).unwrap_err()));
    core.unlock(PASSWORD).unwrap();
    assert_eq!(store.get_object(&id("obj-1")).unwrap().unwrap().body["token"], TOKEN);
    thread::sleep(Duration::from_millis(2_100));
    assert!(vault::is_locked(
        &store.get_object(&id("obj-1")).unwrap_err()
    ));
    let mut next = Batch::new();
    next.put_object(object("obj-2", "token-013-after-autolock"))
        .unwrap();
    assert_eq!(core.commit_hybrid(&mut store, next).unwrap(), 2);
    assert!(vault::is_locked(&store.get_object(&id("obj-2")).unwrap_err()));
    core.unlock(PASSWORD).unwrap();
    assert_eq!(store.get_object(&id("obj-1")).unwrap().unwrap().body["token"], TOKEN);
    assert_eq!(
        store.get_object(&id("obj-2")).unwrap().unwrap().body["token"],
        "token-013-after-autolock"
    );
}
