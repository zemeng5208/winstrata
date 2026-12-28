//! 跨平台网络拓扑上下文与私有文件访问入口。

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod backend;

#[cfg(windows)]
#[path = "windows.rs"]
mod backend;

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("strata-net only supports Windows and Linux development hosts");

use std::io;
use std::net::IpAddr;
use std::path::Path;

pub use backend::collect_snapshot;

/// 同一状态目录只允许运行一个 Net 写进程。锁文件不含数据，跨实例复用。
pub struct CounterWriter {
    _lock: std::fs::File,
}

pub fn claim_counters(state: &Path) -> io::Result<CounterWriter> {
    let path = state.join("stats.lock");
    let lock = match backend::open_private(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => backend::create_private(&path)?,
        Err(error) => return Err(error),
    };
    if lock.metadata()?.len() != 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected counter lock contents"));
    }
    lock.try_lock().map_err(io::Error::from)?;
    Ok(CounterWriter { _lock: lock })
}

pub(crate) fn read_private(path: &Path) -> io::Result<Option<Vec<u8>>> {
    use std::io::Read;

    const LIMIT: u64 = 4096;
    let file = match backend::open_private(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT as usize {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "net file too large"));
    }
    Ok(Some(bytes))
}

pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let current = read_private(path)?;
    replace_private(path, current.as_deref(), bytes)
}

// 先同步同目录中的私有新文件。原文件缺失、变化或不再私有时保留旧内容并报错。
pub(crate) fn replace_private(path: &Path, previous: Option<&[u8]>, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let temporary = path.with_file_name(format!(
        ".net-{}-{}-{}.tmp",
        std::process::id(),
        crate::now_unix_ns(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = backend::create_private(&temporary)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if read_private(path)?.as_deref() != previous {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "net file changed"));
        }
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetInterface {
    pub index: u32,
    pub name: String,
    pub kind: &'static str,
    pub admin_up: bool,
    pub operational: Option<bool>,
    pub mac: Option<String>,
    pub mac_kind: &'static str,
    pub ips: Vec<IpAddr>,
    pub gateways: Vec<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetRoute {
    pub destination: IpAddr,
    pub prefix_len: u8,
    pub gateway: Option<IpAddr>,
    pub if_index: u32,
    pub metric: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetNeighbor {
    pub ip: IpAddr,
    pub mac: String,
    pub mac_kind: &'static str,
    pub state: &'static str,
    pub if_index: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyStatus {
    pub state: &'static str,
    pub enabled: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirewallStatus {
    pub state: &'static str,
    pub enabled_profiles: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformNetSnapshot {
    pub privilege: &'static str,
    pub interfaces: Vec<NetInterface>,
    pub routes: Vec<NetRoute>,
    pub dns_servers: Vec<IpAddr>,
    pub neighbors: Vec<NetNeighbor>,
    pub proxy: ProxyStatus,
    pub firewall: FirewallStatus,
    pub gaps: Vec<&'static str>,
}

pub fn format_and_classify_mac(raw: &[u8]) -> (Option<String>, &'static str) {
    if raw.len() != 6 || raw.iter().all(|byte| *byte == 0) {
        return (None, "none");
    }
    let formatted = format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5]
    );
    let kind = if raw[0] & 0x01 != 0 {
        "multicast"
    } else if raw[0] & 0x02 != 0 {
        "unicast-local"
    } else {
        "unicast-global"
    };
    (Some(formatted), kind)
}

pub fn ipv4_mask_prefix(mask: u32) -> u8 {
    mask.to_be().leading_ones() as u8
}

pub fn read_bounded(path: &Path, limit: usize) -> io::Result<String> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(limit as u64).read_to_string(&mut text)?;
    Ok(text)
}
