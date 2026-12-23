//! 内置进程采集器与宿主间的按次模块投影。宿主核验授权，消息本身不授予权限。
use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MAX_TRANSFER: usize = 384 * 1023;
pub const MAX_SELECTED: usize = 64;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub caller: String,
    pub paths: Vec<PathBuf>,
    pub siblings: bool,
    #[cfg(windows)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<(usize, PathBuf)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Image {
    /// 下标指向宿主核验过的有序选择，不转交原始进程路径或命令行。
    pub app: usize,
    pub pid: u32,
    pub start_unix_ns: Option<i64>,
    pub partial: bool,
    pub modules: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub sequence: u64,
    pub sampled_unix_ns: i64,
    pub evidence: String,
    pub processes: Vec<Image>,
    pub modules: Vec<String>,
    pub services: Vec<(u32, String)>,
    pub processes_truncated: bool,
    pub services_truncated: bool,
    pub services_unavailable: bool,
}

impl Sample {
    /// 只接受选定程序使用的模块和同一批 PID 的服务。每条路径只传一次。
    pub fn valid_for(&self, selected: usize) -> bool {
        if !(1..=8).contains(&selected) || self.sequence == 0 || self.sampled_unix_ns <= 0
            || !matches!(self.evidence.as_str(), "procfs" | "toolhelp")
            || self.processes.len() > MAX_SELECTED || self.modules.len() > MAX_SELECTED * 64
            || self.services.len() > 1024
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        let mut used = vec![false; self.modules.len()];
        for row in &self.processes {
            if row.app >= selected || row.pid == 0 || !seen.insert(row.pid) || row.modules.len() > 64
                || row.start_unix_ns.is_none() && !row.partial
            {
                return false;
            }
            for &i in &row.modules {
                let Some(item) = used.get_mut(i) else { return false };
                *item = true;
            }
        }
        used.iter().all(|v| *v) && self.modules.iter().all(|s| {
            !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control)
        }) && self.services.iter().all(|(pid, name)| {
            seen.contains(pid) && !name.is_empty() && name.len() <= 240
                && !name.chars().any(char::is_control)
        })
    }
}
