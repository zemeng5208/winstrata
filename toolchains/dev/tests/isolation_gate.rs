use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use winstrata_dev::isolation::{
    MAX_RUNTIME_ARTIFACT_BYTES, TargetPlatform, audit_catalog_and_governance, audit_deliverable,
    check_target_dependency_tree,
};

struct TempStage(PathBuf);

impl TempStage {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("ws-iso050-{}-{n}", process::id()));
            match fs::create_dir(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("mkdir: {e}"),
            }
        };
        Self(path)
    }
}

impl Drop for TempStage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn target_dependency_trees_are_strictly_isolated_between_windows_and_linux() {
    let root = workspace_root();
    let win = check_target_dependency_tree(&root, TargetPlatform::WindowsX64).unwrap();
    let lin = check_target_dependency_tree(&root, TargetPlatform::LinuxX64).unwrap();
    assert!(win > 0);
    assert!(lin > 0);
}

#[test]
fn all_25_builtin_plugins_and_65_bilingual_governance_rules_reconcile() {
    let root = workspace_root();
    let (plugins, rules) = audit_catalog_and_governance(&root).unwrap();
    assert_eq!(plugins, 25);
    assert_eq!(rules, 65);
}

#[test]
fn deliverable_audit_blocks_non_runtime_docs_foreign_binaries_and_oversize_packages() {
    // 1. Clean Windows staged deliverable passes
    let clean_win = TempStage::new();
    fs::write(clean_win.0.join("winstrata-desktop.exe"), b"MZ\x90\x00dummy-pe").unwrap();
    fs::create_dir_all(clean_win.0.join("ui")).unwrap();
    fs::write(clean_win.0.join("ui").join("index.html"), b"<!doctype html>").unwrap();
    let audit =
        audit_deliverable(&clean_win.0, TargetPlatform::WindowsX64, MAX_RUNTIME_ARTIFACT_BYTES)
            .unwrap();
    assert_eq!(audit.file_count, 2);

    // 2. Non-runtime engineering docs are rejected (AG-65 / OI-061)
    let bad_docs = TempStage::new();
    fs::create_dir_all(bad_docs.0.join("docs").join("standards")).unwrap();
    fs::write(
        bad_docs
            .0
            .join("docs")
            .join("standards")
            .join("PLATFORM_ISOLATION.md"),
        b"# doc",
    )
    .unwrap();
    let err =
        audit_deliverable(&bad_docs.0, TargetPlatform::WindowsX64, MAX_RUNTIME_ARTIFACT_BYTES)
            .unwrap_err();
    assert!(err.contains("non_runtime_doc_bundled"), "{err}");

    // 3. Foreign ELF / .so shim in Windows deliverable is rejected
    let bad_elf = TempStage::new();
    fs::write(bad_elf.0.join("libwinstrata_shim.so"), b"\x7fELF\x02\x01").unwrap();
    let err =
        audit_deliverable(&bad_elf.0, TargetPlatform::WindowsX64, MAX_RUNTIME_ARTIFACT_BYTES)
            .unwrap_err();
    assert!(err.contains("foreign_binary_or_asset"), "{err}");

    // 4. Foreign MZ / .exe in Linux deliverable is rejected
    let bad_pe = TempStage::new();
    fs::write(bad_pe.0.join("winstrata-desktop.exe"), b"MZ\x90\x00").unwrap();
    let err = audit_deliverable(&bad_pe.0, TargetPlatform::LinuxX64, MAX_RUNTIME_ARTIFACT_BYTES)
        .unwrap_err();
    assert!(err.contains("foreign_binary_or_asset"), "{err}");

    // 5. Oversized deliverable fails closed
    let err = audit_deliverable(&clean_win.0, TargetPlatform::WindowsX64, 4).unwrap_err();
    assert!(err.contains("artifact_size_exceeded"), "{err}");
}
