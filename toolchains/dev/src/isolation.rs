//! 计划 050（`OI-061`、`AG-65`、`REQ-30.02`）：机器可验证的目标平台依赖隔离、交付产物审计与 25 插件 / 65 规则对账门禁。

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;

pub const MAX_RUNTIME_ARTIFACT_BYTES: u64 = 250 * 1024 * 1024; // 250 MiB (ACCEPTANCE.md §10)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    WindowsX64,
    LinuxX64,
}

impl TargetPlatform {
    pub const fn triple(self) -> &'static str {
        match self {
            Self::WindowsX64 => "x86_64-pc-windows-msvc",
            Self::LinuxX64 => "x86_64-unknown-linux-gnu",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeliverableAudit {
    pub file_count: usize,
    pub total_bytes: u64,
}

/// 通过 `cargo tree --locked --target <triple> -e normal` 验证目标生产依赖树零异构污染。
pub fn check_target_dependency_tree(root: &Path, target: TargetPlatform) -> Result<usize, String> {
    let output = Command::new("cargo")
        .current_dir(root)
        .args([
            "tree",
            "--locked",
            "--workspace",
            "--target",
            target.triple(),
            "-e",
            "normal",
            "--prefix",
            "none",
        ])
        .output()
        .map_err(|e| format!("failed to run cargo tree for {}: {e}", target.triple()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "cargo tree failed for {}: {}",
            target.triple(),
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut crates = BTreeSet::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(crate_name) = trimmed.split_whitespace().next() {
            crates.insert(crate_name.to_owned());
        }
    }

    match target {
        TargetPlatform::WindowsX64 => {
            for forbidden in ["libc", "openssl", "openssl-sys"] {
                if crates.contains(forbidden) {
                    return Err(format!(
                        "platform_isolation_violation: Windows normal dependency tree contains forbidden crate `{forbidden}`"
                    ));
                }
            }
        }
        TargetPlatform::LinuxX64 => {
            for forbidden in ["windows-sys", "windows-targets", "windows-link"] {
                if crates.contains(forbidden) {
                    return Err(format!(
                        "platform_isolation_violation: Linux normal dependency tree contains forbidden crate `{forbidden}`"
                    ));
                }
            }
        }
    }

    Ok(crates.len())
}

/// 扫描暂存交付目录：禁止携带 `docs/`、`AGENTS.md`、`PLATFORM_ISOLATION.md`、异构平台二进制/脚本，并检查总大小上限。
pub fn audit_deliverable(
    dir: &Path,
    target: TargetPlatform,
    max_bytes: u64,
) -> Result<DeliverableAudit, String> {
    if !dir.is_dir() {
        return Err(format!("deliverable path is not a directory: {}", dir.display()));
    }
    let mut file_count = 0usize;
    let mut total_bytes = 0u64;
    walk_deliverable(dir, dir, target, &mut file_count, &mut total_bytes)?;
    if total_bytes > max_bytes {
        return Err(format!(
            "artifact_size_exceeded: {total_bytes} bytes exceeds limit {max_bytes}"
        ));
    }
    Ok(DeliverableAudit {
        file_count,
        total_bytes,
    })
}

fn walk_deliverable(
    base: &Path,
    current: &Path,
    target: TargetPlatform,
    file_count: &mut usize,
    total_bytes: &mut u64,
) -> Result<(), String> {
    let entries = fs::read_dir(current)
        .map_err(|e| format!("read_dir {} failed: {e}", current.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("symlink_metadata {} failed: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "deliverable_symlink_forbidden: {}",
                path.display()
            ));
        }

        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let rel_lower = rel.to_ascii_lowercase();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        // 1. Non-runtime engineering docs MUST NEVER be shipped in any runtime deliverable (AG-65)
        if rel_lower == "docs"
            || rel_lower.starts_with("docs/")
            || file_name == "agents.md"
            || file_name == "platform_isolation.md"
        {
            return Err(format!(
                "non_runtime_doc_bundled: engineering doc `{rel}` must not be shipped in runtime deliverables"
            ));
        }

        if meta.is_dir() {
            walk_deliverable(base, &path, target, file_count, total_bytes)?;
            continue;
        }
        if !meta.is_file() {
            continue;
        }

        *file_count += 1;
        *total_bytes = total_bytes.saturating_add(meta.len());

        // 2. Check magic bytes + file extensions for cross-platform binary contamination
        let mut magic = [0u8; 4];
        let magic_len = File::open(&path)
            .and_then(|mut f| f.read(&mut magic))
            .unwrap_or(0);
        let is_elf = magic_len >= 4 && magic == [0x7f, b'E', b'L', b'F'];
        let is_mz = magic_len >= 2 && magic[0] == b'M' && magic[1] == b'Z';

        match target {
            TargetPlatform::WindowsX64 => {
                if is_elf
                    || file_name.ends_with(".so")
                    || file_name.contains(".so.")
                    || file_name.contains("libwinstrata_shim")
                    || file_name.ends_with(".service")
                    || file_name.ends_with(".sh")
                {
                    return Err(format!(
                        "foreign_binary_or_asset: Linux artifact `{rel}` found in Windows deliverable"
                    ));
                }
            }
            TargetPlatform::LinuxX64 => {
                if is_mz
                    || file_name.ends_with(".exe")
                    || file_name.ends_with(".dll")
                    || file_name.ends_with(".sys")
                    || file_name.ends_with(".inf")
                    || file_name.ends_with(".cat")
                    || file_name.ends_with(".ps1")
                {
                    return Err(format!(
                        "foreign_binary_or_asset: Windows artifact `{rel}` found in Linux deliverable"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// 核验 25 个官方内置插件实现齐备且 65 条双语治理规则（`AG-01`..`AG-65`）完整索引。
pub fn audit_catalog_and_governance(root: &Path) -> Result<(usize, usize), String> {
    let cargo_toml = fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("read Cargo.toml failed: {e}"))?;
    let expected_plugins = [
        "strata-apps",
        "strata-budget",
        "strata-dependency",
        "strata-disk",
        "strata-env",
        "strata-filter",
        "strata-health",
        "strata-mcp",
        "strata-net",
        "strata-process",
        "strata-pulse",
        "strata-registry",
        "strata-rescue",
        "strata-rules",
        "strata-script",
        "strata-security",
        "strata-services",
        "strata-snapshot",
        "strata-startup",
        "strata-storage",
        "strata-tag",
        "strata-timeline",
        "strata-trace",
        "strata-trust",
        "strata-update",
    ];
    for plugin in expected_plugins {
        let member = format!("\"plugins/{plugin}\"");
        if !cargo_toml.contains(&member) {
            return Err(format!("missing workspace plugin member: {member}"));
        }
        let crate_dir = root.join("plugins").join(plugin).join("Cargo.toml");
        if !crate_dir.is_file() {
            return Err(format!("missing plugin crate manifest: {}", crate_dir.display()));
        }
    }

    for doc in ["AGENTS.md", "docs/zh-CN/AGENTS.md"] {
        let text = fs::read_to_string(root.join(doc))
            .map_err(|e| format!("read {doc} failed: {e}"))?;
        for n in 1..=65 {
            let token = format!("| AG-{n:02} |");
            if !text.contains(&token) {
                return Err(format!("missing rule {token} in {doc}"));
            }
        }
    }

    Ok((expected_plugins.len(), 65))
}

/// 执行完整的计划 050（`OI-061`）自动化隔离与治理对账检查。
pub fn run_isolation_gate(root: &Path) -> Result<(), String> {
    let win_crates = check_target_dependency_tree(root, TargetPlatform::WindowsX64)?;
    let lin_crates = check_target_dependency_tree(root, TargetPlatform::LinuxX64)?;
    let (plugins, rules) = audit_catalog_and_governance(root)?;
    println!(
        "Isolation gate passed: windows_crates={win_crates}, linux_crates={lin_crates}, builtin_plugins={plugins}/25, governance_rules={rules}/65"
    );
    Ok(())
}
