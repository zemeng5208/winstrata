//! 平台隔离入口（AG-65）：Windows 只读更新观测与 Linux 只读技术储备分离。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{CacheLocation, UpdateItem};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[derive(Clone, Debug, Default)]
pub struct OsUpdateSnapshot {
    pub source: &'static str,
    pub items: Vec<UpdateItem>,
    pub reboot_pending: bool,
    pub reboot_reasons: Vec<String>,
    pub caches: Vec<CacheLocation>,
    pub partial: bool,
}

pub fn capture_os_updates(include_os: bool, extra_cache_dirs: &[PathBuf]) -> OsUpdateSnapshot {
    imp::capture_os_updates(include_os, extra_cache_dirs)
}

pub fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}
