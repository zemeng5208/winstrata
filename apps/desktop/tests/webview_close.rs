#![cfg(windows)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use winstrata_desktop::{
    Bridge, ClosePreference, Preferences, close_current_window, last_window_snapshot, loader_present,
};

#[path = "support/window_thread.rs"]
mod window_thread;

use window_thread::WindowThreadGuard;

fn profiles() -> BTreeSet<PathBuf> {
    let prefix = format!("winstrata-official-gui-{}-", std::process::id());
    std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .map(|entry| entry.path())
        .collect()
}

#[test]
fn quitting_during_webview_creation_leaves_no_owned_directory() {
    assert!(loader_present(), "WebView2Loader.dll was not discovered");
    let existing = profiles();
    let mut interrupted = 0;
    // 独立进程，避免在原有冷启动断言前复用已加载的环境。55 ms 在两台原版宿主上均复现残留。
    for delay_ms in [0, 55, 120] {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "winstrata-early-exit-{}-{nonce}", std::process::id()
        ));
        std::fs::create_dir(&root).unwrap();
        let prefs = root.join("prefs");
        let locator = root.join("locator");
        std::fs::create_dir(&locator).unwrap();
        let mut preferences = Preferences::default();
        preferences.close = Some(ClosePreference::Exit);
        preferences.save(&prefs).unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/ui/dist");
        let bridge = Bridge::start(prefs, assets, locator, None).unwrap();
        let started = Instant::now();
        let thread = WindowThreadGuard::spawn(&bridge);
        while profiles() == existing && started.elapsed() < Duration::from_secs(10) {
            assert!(!thread.is_finished(), "window exited before profile creation");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(profiles().difference(&existing).count(), 1);
        std::thread::sleep(Duration::from_millis(delay_ms));
        let attached = last_window_snapshot().0;
        let closing = Instant::now();
        assert!(close_current_window());
        thread.join().unwrap();
        eprintln!(
            "EARLY_EXIT delay_ms={delay_ms} attached={attached} close_ms={}",
            closing.elapsed().as_millis()
        );
        if !attached {
            interrupted += 1;
        }
        assert!(!last_window_snapshot().0);
        assert_eq!(profiles(), existing, "profile retained at {delay_ms} ms");
        drop(bridge);
        std::fs::remove_dir_all(root).unwrap();
    }
    assert!(interrupted > 0, "no close was requested before attachment");
}
