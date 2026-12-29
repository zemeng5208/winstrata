include!("official_gui.rs");

#[cfg(windows)]
#[test]
fn quit_while_attaching() {
    use std::time::{Duration, Instant};
    use winstrata_desktop::{close_current_window, last_window_snapshot, loader_present};
    assert!(loader_present());
    let profiles = || {
        let prefix = format!("winstrata-official-gui-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir()).unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| entry.path())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let existing = profiles();
    for delay in [1200, 0, 55, 120, 0, 80, 150, 65] {
        let root = scratch("cancel-attach");
        let locator = root.join("locator");
        std::fs::create_dir_all(&locator).unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
        let bridge = Bridge::start(root.join("prefs"), assets, locator, None).unwrap();
        let result = http(
            &bridge, "POST", "/command", Some(r#"{"command":"set-close","close":"exit"}"#), true,
        );
        assert!(result.contains("200"), "{result}");
        let started = Instant::now();
        let thread = WindowThreadGuard::spawn(&bridge);
        while profiles() == existing && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(profiles().difference(&existing).count(), 1);
        std::thread::sleep(Duration::from_millis(delay));
        let attached = last_window_snapshot().0;
        let close = Instant::now();
        assert!(close_current_window());
        thread.join().unwrap();
        eprintln!("EARLY_EXIT delay_ms={delay} attached={attached} close_ms={}",close.elapsed().as_millis());
        assert_eq!(profiles(), existing, "profile left after close during attachment");
        assert!(!last_window_snapshot().0);
        drop(bridge);
        std::fs::remove_dir_all(root).unwrap();
    }
}
