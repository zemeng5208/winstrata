#[test]
fn fault_exit_077() {
    use std::time::Duration;
    use std::process::Command;
    if let Some(root) = std::env::var_os("WS_TEST_TEMP") {
        let root = PathBuf::from(root);
        let mut core = Core::open_at(&root.join("locator"),None).unwrap();
        core.unlock("sealed-test-077").unwrap();
        let mut writer = core.open_hybrid().unwrap();
        let mut other = core.open_hybrid().unwrap();
        assert_eq!(other.commit(metric_batch(2)).unwrap(), 2);
        fs::write(root.join("armed"), b"armed").unwrap();
        assert_eq!(writer.commit(metric_batch(3)).unwrap(), 3);
        if super::fault_stage("acknowledged") {super::block_for_parent("acknowledged");}
        panic!("did not reach the requested boundary");
    }
    for stage in ["segment-partial", "segment-written", "segment-synced", "journal-partial", "journal-written", "journal-synced","acknowledged"] {
        let temp = Temp::new();
        let mut core = sealed_metric_core(&temp);
        let mut batch = metric_batch(1);
        batch.put_object(object("shared","must-survive")).unwrap();
        assert_eq!(core.open_hybrid().unwrap().commit(batch).unwrap(),1);
        drop(core);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("hybrid::tests::fault_exit_077").arg("--exact").arg("--nocapture")
            .env("WS_TEST_TEMP",&temp.0).env("WS_TEST_POINT",stage)
            .spawn().unwrap();
        let start = Instant::now();
        while fs::read(temp.0.join("ready")).as_deref().ok() != Some(stage.as_bytes()) {
            assert!(start.elapsed() < Duration::from_secs(30),"{stage}");
            assert!(child.try_wait().unwrap().is_none(),"early child exit at {stage}");
            std::thread::sleep(Duration::from_millis(5));
        }
        child.kill().unwrap();
        assert!(!child.wait().unwrap().success());
        let mut core = Core::open_at(&temp.0.join("locator"),None).unwrap();
        assert!(core.open_hybrid().is_err());
        core.unlock("sealed-test-077").unwrap();
        let mut recovered = core.open_hybrid().unwrap();
        let mut actual = metric_values(&recovered);
        println!("U03_ABRUPT {stage} {:?} {:?}",actual,recovered.recovery());
        match stage {
            "journal-synced" | "acknowledged" => assert_eq!(actual,[1,2,3]),
            "journal-written" => assert!(actual==[1,2] || actual==[1,2,3]),
            _ => assert_eq!(actual,[1,2]),
        }
        assert_eq!(recovered.get_object(&id("shared")).unwrap().unwrap().body["token"],"must-survive");
        assert_eq!(recovered.commits(),actual.len() as u64);
        assert_eq!(recovered.commit(metric_batch(4)).unwrap(),actual.len() as u64+1);
        drop(recovered);
        actual.push(4);
        let next=core.open_hybrid().unwrap();
        assert_eq!(metric_values(&next),actual);
        assert_eq!(next.recovery().truncated_bytes,0);
        assert_eq!(next.recovery().rolled_back_commits,0);
    }
}
