//! 平台隔离入口（AG-65）：Windows 原生实现与 Linux 只读技术储备分文件编译。

use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{ArtifactRecord, RegistryAppEntry};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[derive(Clone, Debug)]
pub struct FileMetrics {
    pub logical: u64,
    pub actual: u64,
    pub mtime_ns: u64,
    pub file_id: (u64, u128),
    pub links: u32,
    pub is_reparse_or_symlink: bool,
    pub is_file: bool,
    pub is_dir: bool,
}

pub fn source_label() -> &'static str {
    imp::source_label()
}

pub fn file_metrics(path: &Path) -> io::Result<FileMetrics> {
    imp::file_metrics(path)
}

/// 共享视图只显示当前文件可核验的长度和分配空间。文件系统不提供时保留未知。
pub fn running_file_sizes(path: &Path) -> io::Result<(u64, Option<u64>)> {
    imp::running_file_sizes(path)
}

pub fn os_installed_apps() -> (Vec<RegistryAppEntry>, bool) {
    imp::os_installed_apps()
}

pub fn shell_integration_hints(install_roots: &[String]) -> Vec<ArtifactRecord> {
    imp::shell_integration_hints(install_roots)
}

pub fn is_executable_file(path: &Path) -> bool {
    imp::is_executable_file(path)
}

pub fn is_system_path(path: &str) -> bool {
    imp::is_system_path(path)
}

pub fn env_path_entries() -> Vec<String> {
    match std::env::var_os("PATH") {
        Some(raw) => std::env::split_paths(&raw)
            .map(|p| p.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .take(128)
            .collect(),
        None => Vec::new(),
    }
}

pub fn normalize_cmp(path: &str) -> String {
    #[cfg(windows)]
    {
        let stripped = path.strip_prefix(r"\\?\").unwrap_or(path);
        let replaced = stripped.replace('/', "\\").to_ascii_lowercase();
        if replaced.len() > 3 {
            replaced.trim_end_matches('\\').to_owned()
        } else {
            replaced
        }
    }
    #[cfg(not(windows))]
    {
        if path.len() > 1 {
            path.trim_end_matches('/').to_owned()
        } else {
            path.to_owned()
        }
    }
}

pub fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

pub fn system_time_ns(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}
