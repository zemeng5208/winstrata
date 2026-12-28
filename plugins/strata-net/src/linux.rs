#![allow(unsafe_code)]

//! Linux 开发阶段技术储备：只读网络接口、路由、ARP、DNS、代理/防火墙视图及私有文件写入。

use std::collections::BTreeMap;
use std::ffi::CStr;
use std::fs::OpenOptions;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::ptr;

use super::{
    FirewallStatus, NetInterface, NetNeighbor, NetRoute, PlatformNetSnapshot, ProxyStatus,
    format_and_classify_mac, read_bounded,
};

pub fn collect_snapshot() -> PlatformNetSnapshot {
    let mut gaps = Vec::new();
    let privilege = if unsafe { libc::geteuid() } == 0 {
        "root"
    } else {
        "unprivileged"
    };
    let dns_servers = read_resolv_conf();
    let routes = read_linux_routes(&mut gaps);
    let interfaces = read_linux_interfaces(&dns_servers, &routes);
    let neighbors = read_linux_arp(&mut gaps);
    let proxy = read_linux_proxy(&mut gaps);
    let firewall = read_linux_firewall(&mut gaps);

    PlatformNetSnapshot {
        privilege,
        interfaces,
        routes,
        dns_servers,
        neighbors,
        proxy,
        firewall,
        gaps,
    }
}

pub(super) fn open_private(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::MetadataExt;

    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    // SAFETY: geteuid 不接受指针，不保留调用方资源。
    let user = unsafe { libc::geteuid() };
    if !meta.is_file() || meta.nlink() != 1 || meta.uid() != user || meta.mode() & 0o077 != 0 {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "net file is not private"));
    }
    Ok(file)
}

pub(super) fn create_private(path: &Path) -> io::Result<std::fs::File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

fn read_resolv_conf() -> Vec<IpAddr> {
    let Ok(text) = read_bounded(Path::new("/etc/resolv.conf"), 32 * 1024) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if let Some(rest) = trimmed.strip_prefix("nameserver")
            && let Ok(ip) = rest.trim().parse::<IpAddr>()
            && !out.contains(&ip)
        {
            out.push(ip);
        }
    }
    out
}

fn read_linux_routes(gaps: &mut Vec<&'static str>) -> Vec<NetRoute> {
    let Ok(text) = read_bounded(Path::new("/proc/net/route"), 128 * 1024) else {
        gaps.push("routes_unavailable");
        return Vec::new();
    };
    let mut routes = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 8 {
            continue;
        }
        let Ok(dest_le) = u32::from_str_radix(cols[1], 16) else {
            continue;
        };
        let Ok(gw_le) = u32::from_str_radix(cols[2], 16) else {
            continue;
        };
        let Ok(mask_le) = u32::from_str_radix(cols[7], 16) else {
            continue;
        };
        let metric = cols[6].parse::<u32>().unwrap_or(0);
        let if_index = if_nametoindex(cols[0]);
        let dest = Ipv4Addr::from(u32::from_be(dest_le));
        let mask = u32::from_be(mask_le);
        let gw = Ipv4Addr::from(u32::from_be(gw_le));
        routes.push(NetRoute {
            destination: IpAddr::V4(dest),
            prefix_len: mask.leading_ones() as u8,
            gateway: (!gw.is_unspecified()).then_some(IpAddr::V4(gw)),
            if_index,
            metric,
        });
    }
    routes
}

fn read_linux_interfaces(dns: &[IpAddr], routes: &[NetRoute]) -> Vec<NetInterface> {
    let mut map: BTreeMap<String, NetInterface> = BTreeMap::new();
    let mut head: *mut libc::ifaddrs = ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut head) } == 0 && !head.is_null() {
        let mut cursor = head;
        while !cursor.is_null() {
            let ifa = unsafe { &*cursor };
            if !ifa.ifa_name.is_null() {
                let name = unsafe { CStr::from_ptr(ifa.ifa_name) }
                    .to_string_lossy()
                    .into_owned();
                let flags = ifa.ifa_flags;
                let admin_up = (flags & (libc::IFF_UP as u32)) != 0;
                let running = (flags & (libc::IFF_RUNNING as u32)) != 0;
                let index = if_nametoindex(&name);
                let kind = classify_linux_if(&name, flags);
                let entry = map.entry(name.clone()).or_insert_with(|| {
                    let mac_bytes = read_sysfs_mac(&name);
                    let (mac, mac_kind) = format_and_classify_mac(&mac_bytes);
                    let gateways = routes
                        .iter()
                        .filter(|r| r.if_index == index)
                        .filter_map(|r| r.gateway)
                        .collect();
                    NetInterface {
                        index,
                        name,
                        kind,
                        admin_up,
                        operational: Some(running),
                        mac,
                        mac_kind,
                        ips: Vec::new(),
                        gateways,
                        dns_servers: dns.to_vec(),
                    }
                });
                if !ifa.ifa_addr.is_null() {
                    let family = unsafe { (*ifa.ifa_addr).sa_family } as i32;
                    if family == libc::AF_INET {
                        let sin = unsafe { &*(ifa.ifa_addr.cast::<libc::sockaddr_in>()) };
                        let ip = IpAddr::V4(Ipv4Addr::from(sin.sin_addr.s_addr.to_ne_bytes()));
                        if !entry.ips.contains(&ip) {
                            entry.ips.push(ip);
                        }
                    } else if family == libc::AF_INET6 {
                        let sin6 = unsafe { &*(ifa.ifa_addr.cast::<libc::sockaddr_in6>()) };
                        let ip = IpAddr::V6(Ipv6Addr::from(sin6.sin6_addr.s6_addr));
                        if !entry.ips.contains(&ip) {
                            entry.ips.push(ip);
                        }
                    }
                }
            }
            cursor = ifa.ifa_next;
        }
        unsafe { libc::freeifaddrs(head) };
    }
    map.into_values().collect()
}

fn read_linux_arp(gaps: &mut Vec<&'static str>) -> Vec<NetNeighbor> {
    let Ok(text) = read_bounded(Path::new("/proc/net/arp"), 64 * 1024) else {
        gaps.push("arp_unavailable");
        return Vec::new();
    };
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 6 {
            continue;
        }
        let Ok(ip) = cols[0].parse::<IpAddr>() else {
            continue;
        };
        let mac_bytes = parse_mac_hex(cols[3]);
        let (Some(mac), mac_kind) = format_and_classify_mac(&mac_bytes) else {
            continue;
        };
        let flags = u32::from_str_radix(cols[2].trim_start_matches("0x"), 16).unwrap_or(0);
        let state = if flags & 0x04 != 0 {
            "static"
        } else if flags & 0x02 != 0 {
            "dynamic"
        } else {
            "incomplete"
        };
        out.push(NetNeighbor {
            ip,
            mac,
            mac_kind,
            state,
            if_index: if_nametoindex(cols[5]),
        });
    }
    out
}

fn read_linux_proxy(_gaps: &mut Vec<&'static str>) -> ProxyStatus {
    // 进程运行在已清理环境中，不从桌面会话私有目录猜测代理配置。
    ProxyStatus {
        state: "unsupported_clean_env",
        enabled: None,
    }
}

fn read_linux_firewall(_gaps: &mut Vec<&'static str>) -> FirewallStatus {
    if Path::new("/sys/module/nf_tables").exists() {
        return FirewallStatus {
            state: "nftables_present",
            enabled_profiles: 1,
        };
    }
    if let Ok(tables) = read_bounded(Path::new("/proc/net/ip_tables_names"), 8192)
        && !tables.trim().is_empty()
    {
        return FirewallStatus {
            state: "iptables_present",
            enabled_profiles: 1,
        };
    }
    FirewallStatus {
        state: "unknown_unprivileged",
        enabled_profiles: 0,
    }
}

fn classify_linux_if(name: &str, flags: u32) -> &'static str {
    if (flags & (libc::IFF_LOOPBACK as u32)) != 0 || name == "lo" {
        "loopback"
    } else if Path::new(&format!("/sys/class/net/{name}/tun_flags")).exists()
        || name.starts_with("tun")
        || name.starts_with("wg")
    {
        "vpn"
    } else if Path::new(&format!("/sys/class/net/{name}/bridge")).exists()
        || name.starts_with("br")
        || name.starts_with("docker")
    {
        "bridge"
    } else if Path::new(&format!("/sys/class/net/{name}/wireless")).exists()
        || name.starts_with("wl")
    {
        "wireless"
    } else {
        "ethernet"
    }
}

fn read_sysfs_mac(name: &str) -> Vec<u8> {
    let path = format!("/sys/class/net/{name}/address");
    let Ok(text) = read_bounded(Path::new(&path), 64) else {
        return Vec::new();
    };
    parse_mac_hex(text.trim())
}

fn parse_mac_hex(text: &str) -> Vec<u8> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 6 {
        return Vec::new();
    }
    parts
        .iter()
        .filter_map(|part| u8::from_str_radix(part, 16).ok())
        .collect()
}

fn if_nametoindex(name: &str) -> u32 {
    let Ok(cname) = std::ffi::CString::new(name) else {
        return 0;
    };
    unsafe { libc::if_nametoindex(cname.as_ptr()) }
}
