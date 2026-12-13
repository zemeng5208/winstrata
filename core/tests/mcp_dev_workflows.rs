use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use winstrata_core::{CollectionScope, Core};
use winstrata_protocols::PluginVersion;

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-mcpdev-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test dir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(d)).unwrap();
        }
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn external_local_agent_scaffold_edit_build_install_reload_publish_and_credential_isolation() {
    let dir = TestDir::new();
    let mut core = Core::open_at(&dir.0.join("locator"), None).unwrap();
    core.choose_location(&dir.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.0.join("chosen")],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }

    // Remote agent is rejected immediately
    assert_eq!(
        core.mcp_dev_scaffold(
            "192.168.1.99:9000",
            "ext.demo",
            "Demo",
            "native",
            "ext.demo.ping",
            "v1"
        )
        .unwrap_err()
        .kind(),
        ErrorKind::PermissionDenied
    );

    // Leaked external credential in source is strictly blocked (REQ-26.03)
    assert_eq!(
        core.mcp_dev_scaffold(
            "127.0.0.1:4000",
            "ext.leak",
            "Leak",
            "python",
            "ext.leak.run",
            "OPENAI_API_KEY=sk-live-secret123456\n"
        )
        .unwrap_err()
        .kind(),
        ErrorKind::PermissionDenied
    );

    // Local agent scaffolds, builds, tests, installs, edits & hot-reloads into PluginHost
    let build1 = core
        .mcp_dev_scaffold(
            "stdio",
            "ext.sample-helper",
            "Sample Helper",
            "native",
            "ext.sample.query",
            "initial build v1.0.0",
        )
        .unwrap();
    assert!(build1.checks_passed);
    assert_eq!(build1.sha256.len(), 64);

    // Use current test binary as dummy runtime path (install/update validates manifest & package tree)
    let exe = std::env::current_exe().unwrap();
    let mut host = core.open_plugins(&exe).unwrap();
    let v1 = core
        .mcp_dev_install_or_reload("127.0.0.1:51000", "ext.sample-helper", &mut host)
        .unwrap();
    assert_eq!(
        v1,
        PluginVersion {
            major: 1,
            minor: 0,
            patch: 0
        }
    );

    // Edit & bump patch version, then hot-reload into PluginHost
    let build2 = core
        .mcp_dev_edit(
            "stdio",
            "ext.sample-helper",
            "readme.txt",
            "updated build v1.0.1",
            true,
        )
        .unwrap();
    assert!(build2.checks_passed);
    assert_ne!(build1.sha256, build2.sha256);

    let v2 = core
        .mcp_dev_install_or_reload("stdio", "ext.sample-helper", &mut host)
        .unwrap();
    assert_eq!(
        v2,
        PluginVersion {
            major: 1,
            minor: 0,
            patch: 1
        }
    );

    // Publishing without explicit user confirmation MUST fail
    assert_eq!(
        core.mcp_dev_publish("stdio", "ext.sample-helper", "MIT", false)
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );

    // Publishing with explicit confirmation succeeds and appears in local market
    let pub_rep = core
        .mcp_dev_publish("stdio", "ext.sample-helper", "MIT", true)
        .unwrap();
    assert!(pub_rep.ok);
    let view = core.market_view().unwrap();
    assert!(
        view.community
            .iter()
            .any(|p| p.id == "ext.sample-helper" && p.version == v2)
    );
}
