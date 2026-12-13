use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, json};
use winstrata_core::{
    Batch, CollectionScope, ComponentKind, Core, ObjectRecord, SignedUpdateEnvelope,
    sha256_reader, sign_update_envelope,
};
use winstrata_protocols::{Id, PluginVersion, Version};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-upd-{}-{serial}", process::id()));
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

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = sha256_reader(bytes).unwrap();
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[test]
fn signed_updates_pinning_transactional_rollback_and_driver_restart_prompt() {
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

    // Seed user history record that MUST survive update & rollback intact
    let mut hybrid = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    let mut body = Map::new();
    body.insert("name".into(), json!("UserPreservedData"));
    batch
        .put_object(ObjectRecord {
            id: Id::new("user.kept-record").unwrap(),
            kind: Id::new("note").unwrap(),
            body,
        })
        .unwrap();
    hybrid.commit(batch).unwrap();
    drop(hybrid);
    let settings_before = core.settings().unwrap();

    let key = b"winstrata-local-signing-key-044!";
    let payload = b"signed-component-binary-v1.1.0";
    let mut env = SignedUpdateEnvelope {
        component_id: "winstrata.core".into(),
        kind: ComponentKind::Core,
        target_version: PluginVersion {
            major: 1,
            minor: 1,
            patch: 0,
        },
        min_protocol: Version { major: 1, minor: 0 },
        payload_sha256: hex_sha256(payload),
        signature_hex: String::new(),
        requires_driver_restart: false,
    };
    env.signature_hex = sign_update_envelope(&env, key).unwrap();

    // Tampered payload rejected
    assert_eq!(
        core.apply_signed_update(&env, b"tampered-bytes", key, |_| Ok(()))
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    // Wrong key / forged signature rejected
    assert_eq!(
        core.apply_signed_update(&env, payload, b"wrong-signing-key-00000000000000", |_| Ok(()))
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );

    // Pin blocks update until unpinned
    core.pin_component(
        "winstrata.core",
        PluginVersion {
            major: 1,
            minor: 0,
            patch: 0,
        },
    )
    .unwrap();
    assert_eq!(
        core.apply_signed_update(&env, payload, key, |_| Ok(()))
            .unwrap_err()
            .kind(),
        ErrorKind::PermissionDenied
    );
    core.unpin_component("winstrata.core").unwrap();

    // Simulated apply failure triggers automatic transactional rollback preserving version, settings & history
    let failed = core
        .apply_signed_update(&env, payload, key, |_| {
            Err(io::Error::other("simulated disk write failure"))
        })
        .unwrap();
    assert!(failed.rolled_back);
    assert_eq!(
        failed.active_version,
        PluginVersion {
            major: 1,
            minor: 0,
            patch: 0
        }
    );

    // Clean apply succeeds, then manual rollback restores 1.0.0 with settings & history intact
    let applied = core
        .apply_signed_update(&env, payload, key, |_| Ok(()))
        .unwrap();
    assert!(!applied.rolled_back);
    assert_eq!(applied.active_version, env.target_version);

    let rolled = core.rollback_component("winstrata.core").unwrap();
    assert!(rolled.rolled_back);
    assert_eq!(
        rolled.active_version,
        PluginVersion {
            major: 1,
            minor: 0,
            patch: 0
        }
    );
    assert_eq!(core.settings().unwrap(), settings_before);
    let hybrid_after = core.open_hybrid().unwrap();
    assert!(
        hybrid_after
            .get_object(&Id::new("user.kept-record").unwrap())
            .unwrap()
            .is_some()
    );
    drop(hybrid_after);

    // Driver update emits explicit restart prompt without silent reboot
    let drv_payload = b"signed-driver-net-v1.0.1";
    let mut drv_env = SignedUpdateEnvelope {
        component_id: "winstrata.driver.net".into(),
        kind: ComponentKind::Driver,
        target_version: PluginVersion {
            major: 1,
            minor: 0,
            patch: 1,
        },
        min_protocol: Version { major: 1, minor: 0 },
        payload_sha256: hex_sha256(drv_payload),
        signature_hex: String::new(),
        requires_driver_restart: true,
    };
    drv_env.signature_hex = sign_update_envelope(&drv_env, key).unwrap();
    let drv_out = core
        .apply_signed_update(&drv_env, drv_payload, key, |_| Ok(()))
        .unwrap();
    assert!(!drv_out.rolled_back);
    assert!(drv_out.pending_restart);
    assert!(drv_out.restart_prompt.contains("Restart"));
}
