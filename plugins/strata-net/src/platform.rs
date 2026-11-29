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

pub use backend::{collect_snapshot, write_private};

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
