//! Linux 只读技术储备（AG-65）：诚实标注 Windows Update 源不受支持，保留待重启与缓存统计路径供双平台 CI。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::model::{CacheLocation, MAX_CACHE_DEPTH, MAX_CACHE_FILES, sanitize};
use crate::platform::OsUpdateSnapshot;

fn measure_cache_dir(label: &str, path: &Path) -> CacheLocation {
    let path_str = sanitize(&path.to_string_lossy(), 200);
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return CacheLocation {
                label: sanitize(label, 48),
                path: path_str,
                status: "missing".to_owned(),
                logical: 0,
                actual: 0,
                files: 0,
                inaccessible: 0,
            };
        }
        Err(_) => {
            return CacheLocation {
                label: sanitize(label, 48),
                path: path_str,
                status: "inaccessible".to_owned(),
                logical: 0,
                actual: 0,
                files: 0,
                inaccessible: 1,
            };
        }
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return CacheLocation {
            label: sanitize(label, 48),
            path: path_str,
            status: "inaccessible".to_owned(),
            logical: 0,
            actual: 0,
            files: 0,
            inaccessible: 1,
        };
    }
    let mut logical = 0u64;
    let mut actual = 0u64;
    let mut files = 0u32;
    let mut inaccessible = 0u32;
    walk_cache(
        path,
        0,
        &mut logical,
        &mut actual,
        &mut files,
        &mut inaccessible,
    );
    CacheLocation {
        label: sanitize(label, 48),
        path: path_str,
        status: "ok".to_owned(),
        logical,
        actual,
        files,
        inaccessible,
    }
}

fn walk_cache(
    dir: &Path,
    depth: usize,
    logical: &mut u64,
    actual: &mut u64,
    files: &mut u32,
    inaccessible: &mut u32,
) {
    if depth > MAX_CACHE_DEPTH || (*files as usize) >= MAX_CACHE_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        *inaccessible = inaccessible.saturating_add(1);
        return;
    };
    for entry in entries.flatten() {
        if (*files as usize) >= MAX_CACHE_FILES {
            return;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            *inaccessible = inaccessible.saturating_add(1);
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_cache(&path, depth + 1, logical, actual, files, inaccessible);
        } else if meta.is_file() {
            *logical = logical.saturating_add(meta.len());
            *actual = actual.saturating_add(meta.blocks().saturating_mul(512));
            *files = files.saturating_add(1);
        }
    }
}

pub fn capture_os_updates(include_os: bool, extra_cache_dirs: &[PathBuf]) -> OsUpdateSnapshot {
    let mut snap = OsUpdateSnapshot {
        source: "linux_reserve",
        ..Default::default()
    };
    if include_os {
        if Path::new("/var/run/reboot-required").exists() {
            snap.reboot_pending = true;
            snap.reboot_reasons.push("linux_reboot_required".to_owned());
        }
        snap.caches.push(CacheLocation {
            label: "wu_download".to_owned(),
            path: "windows_only".to_owned(),
            status: "unsupported".to_owned(),
            logical: 0,
            actual: 0,
            files: 0,
            inaccessible: 0,
        });
    }
    for (idx, dir) in extra_cache_dirs.iter().enumerate() {
        snap.caches
            .push(measure_cache_dir(&format!("authorized_{idx}"), dir));
    }
    snap
}
