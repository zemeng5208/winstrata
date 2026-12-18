//! Linux 只读技术储备（AG-65）：支持双平台 CI 验证，不构成正式 Linux 产品承诺。

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::model::{ArtifactRecord, RegistryAppEntry, sanitize};
use crate::platform::{FileMetrics, system_time_ns};

const MAX_DESKTOP_FILES: usize = 256;

pub fn source_label() -> &'static str {
    "linux_procfs+fs"
}

pub fn file_metrics(path: &Path) -> io::Result<FileMetrics> {
    let meta = fs::symlink_metadata(path)?;
    let is_symlink = meta.file_type().is_symlink();
    let mtime_ns = meta.modified().map(system_time_ns).unwrap_or(0);
    if is_symlink || !meta.is_file() {
        return Ok(FileMetrics {
            logical: 0,
            actual: 0,
            mtime_ns,
            file_id: (meta.dev(), u128::from(meta.ino())),
            links: u32::try_from(meta.nlink()).unwrap_or(u32::MAX).max(1),
            is_reparse_or_symlink: is_symlink,
            is_file: meta.is_file(),
            is_dir: meta.is_dir(),
        });
    }

    let logical = meta.len();
    let actual = meta.blocks().saturating_mul(512);
    let file_id = (meta.dev(), u128::from(meta.ino()));
    let links = u32::try_from(meta.nlink()).unwrap_or(u32::MAX).max(1);

    Ok(FileMetrics {
        logical,
        actual,
        mtime_ns,
        file_id,
        links,
        is_reparse_or_symlink: false,
        is_file: true,
        is_dir: false,
    })
}

pub fn running_file_sizes(path: &Path) -> io::Result<(u64, Option<u64>)> {
    let file = file_metrics(path)?;
    if !file.is_file || file.is_reparse_or_symlink {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok((file.logical, Some(file.actual)))
}

fn xdg_applications_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir).join("applications"));
    }
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|home| PathBuf::from(home).join(".local/share/applications"))
}

pub fn os_installed_apps() -> (Vec<RegistryAppEntry>, bool) {
    let Some(dir) = xdg_applications_dir() else {
        return (Vec::new(), false);
    };
    let Ok(read_dir) = fs::read_dir(&dir) else {
        return (Vec::new(), false);
    };
    let mut out = Vec::new();
    let mut partial = false;
    for entry in read_dir.flatten() {
        if out.len() >= MAX_DESKTOP_FILES {
            partial = true;
            break;
        }
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let mut in_entry = false;
        let mut name = String::new();
        let mut exec = String::new();
        let mut work_dir = String::new();
        let mut version = String::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_entry = trimmed == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            if let Some(val) = trimmed.strip_prefix("Name=") {
                if name.is_empty() {
                    name = val.trim().to_owned();
                }
            } else if let Some(val) = trimmed.strip_prefix("Exec=") {
                exec = val.trim().to_owned();
            } else if let Some(val) = trimmed.strip_prefix("Path=") {
                work_dir = val.trim().to_owned();
            } else if let Some(val) = trimmed.strip_prefix("Version=") {
                version = val.trim().to_owned();
            }
        }
        if name.is_empty() {
            continue;
        }
        let location = if !work_dir.is_empty() {
            work_dir
        } else {
            exec.split_whitespace()
                .next()
                .and_then(|bin| Path::new(bin).parent())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        out.push(RegistryAppEntry {
            key_id: sanitize(&path.to_string_lossy(), 160),
            name: sanitize(&name, 120),
            version: sanitize(&version, 64),
            publisher: String::new(),
            install_location: sanitize(&location, 260),
            uninstall_string: String::new(),
            display_icon: sanitize(&exec, 260),
            installer_kind: "portable".to_owned(),
            install_date: String::new(),
            system_component: false,
            estimated_kb: 0,
        });
    }
    (out, partial)
}

pub fn shell_integration_hints(_install_roots: &[String]) -> Vec<ArtifactRecord> {
    Vec::new()
}

pub fn is_executable_file(path: &Path) -> bool {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.is_file() && (meta.mode() & 0o111) != 0 {
            return true;
        }
    }
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "sh" | "py" | "appimage"))
}

pub fn is_system_path(path: &str) -> bool {
    path.starts_with("/usr/")
        || path.starts_with("/bin/")
        || path.starts_with("/sbin/")
        || path.starts_with("/lib/")
}
