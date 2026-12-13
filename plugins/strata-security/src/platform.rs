//! 平台隔离入口（AG-65）：Windows 只读安全姿态观测与 Linux 只读技术储备分离。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::SecurityItem;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[derive(Clone, Debug, Default)]
pub struct OsSecuritySnapshot {
    pub source: &'static str,
    pub elevated: bool,
    pub items: Vec<SecurityItem>,
    pub partial: bool,
}

pub fn capture_security(include_os: bool, audit_paths: &[PathBuf]) -> OsSecuritySnapshot {
    imp::capture_security(include_os, audit_paths)
}

pub fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}
