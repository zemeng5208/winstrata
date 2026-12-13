use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use winstrata_core::{
    CollectionScope, CompositeComponents, Core, MarketPackage, MarketSource, PackageDependency,
    PackageTier, ScriptComponent,
};
use winstrata_protocols::PluginVersion;

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-mkt-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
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

fn sample_pkg(id: &str, patch: u16, cap: &str) -> MarketPackage {
    MarketPackage {
        id: id.into(),
        name: format!("Community {id}"),
        version: PluginVersion {
            major: 1,
            minor: 0,
            patch,
        },
        tier: PackageTier::Community,
        source_id: "local-community".into(),
        license: "MIT".into(),
        description: "Composite community extension".into(),
        sha256: "deadbeef".into(),
        signed: false,
        delisted: false,
        rescue: false,
        permissions: vec!["history.read".into(), "storage.private".into()],
        capabilities: vec![cap.into()],
        dependencies: vec![PackageDependency {
            id: "strata.apps".into(),
            min_version: PluginVersion {
                major: 1,
                minor: 0,
                patch: 0,
            },
            exact: false,
        }],
        components: CompositeComponents {
            plugins: vec!["worker.py".into()],
            scripts: vec![ScriptComponent {
                id: "analyze-disk".into(),
                language: "python".into(),
                active: true, // MUST be forced false on install!
            }],
            rules: vec!["rule-1".into()],
            widgets: vec!["widget-1".into()],
            docs: vec!["README.md".into()],
        },
        warnings: Vec::new(),
        bundled_files: vec!["manifest.json".into(), "worker.py".into()],
    }
}

#[test]
fn unified_market_composite_packages_conflicts_warnings_and_consent() {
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

    // Add local community index source
    core.market_add_source(MarketSource {
        id: "local-community".into(),
        name: "Local Community Index".into(),
        kind: "community".into(),
        location: "file:///local/index.json".into(),
        enabled: true,
        verified: false,
    })
    .unwrap();

    // Reject reserved official ID spoofing & monitoring data bundling
    let mut spoof = sample_pkg("strata.pulse", 0, "custom.cap");
    spoof.bundled_files.push("vault.wsv".into());
    let bad = core.market_submit_package(spoof, true).unwrap();
    assert!(!bad.ok);
    assert!(bad.errors.iter().any(|e| e.contains("reserved official")));
    assert!(bad.errors.iter().any(|e| e.contains("forbidden")));

    // Reject publishing without explicit user confirmation
    let pkg = sample_pkg("comm.disk-helper", 0, "comm.disk.view");
    let unconfirmed = core.market_submit_package(pkg.clone(), false).unwrap_err();
    assert_eq!(unconfirmed.kind(), std::io::ErrorKind::PermissionDenied);

    // Explicit confirmation publishes and records unsigned warning
    let report = core.market_submit_package(pkg, true).unwrap();
    assert!(report.ok);
    assert!(report.warnings.iter().any(|w| w.contains("unsigned")));

    // Install composite package: bundled scripts MUST start inactive
    let installed = core.market_install("comm.disk-helper").unwrap();
    assert!(!installed.enabled);
    assert!(!installed.package.components.scripts[0].active);
    core.market_set_enabled("comm.disk-helper", true).unwrap();

    // Conflicting capability provider is rejected
    let conflict = sample_pkg("comm.rival", 0, "comm.disk.view");
    let conflict_rep = core.market_submit_package(conflict, true).unwrap();
    assert!(!conflict_rep.ok);
    assert!(conflict_rep.errors.iter().any(|e| e.contains("capability conflict")));

    // Newer version shows up in market updates view
    let v2 = sample_pkg("comm.disk-helper", 1, "comm.disk.view");
    assert!(core.market_submit_package(v2, true).unwrap().ok);
    let view = core.market_view().unwrap();
    assert_eq!(view.official_count, 25);
    assert_eq!(view.updates.len(), 1);
    assert_eq!(view.updates[0].0, "comm.disk-helper");

    // Permission revocation moves grant to pending
    core.market_revoke_permission("comm.disk-helper", "history.read")
        .unwrap();
    let view2 = core.market_view().unwrap();
    assert!(
        view2.installed[0]
            .pending_permissions
            .contains(&"history.read".to_owned())
    );

    // Built-in cannot be uninstalled; community package can be uninstalled
    assert_eq!(
        core.market_uninstall("strata.pulse").unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    core.market_uninstall("comm.disk-helper").unwrap();
    assert!(core.market_view().unwrap().installed.is_empty());
}
