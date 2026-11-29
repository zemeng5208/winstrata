#![allow(unsafe_code)]

//! Windows 网络拓扑上下文只读采集与当前用户私有 DACL 文件写入。

use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Write};
use std::mem::{MaybeUninit, size_of};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{self, null, null_mut};

use windows_sys::Win32::Foundation::{
    ERROR_BUFFER_OVERFLOW, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, GENERIC_READ,
    GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree, NO_ERROR,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, GetIpForwardTable, GetIpNetTable, IF_TYPE_ETHERNET_CSMACD,
    IF_TYPE_IEEE80211, IF_TYPE_PPP, IF_TYPE_PROP_VIRTUAL, IF_TYPE_SOFTWARE_LOOPBACK,
    IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH, MIB_IPFORWARDROW, MIB_IPFORWARDTABLE, MIB_IPNETROW_LH,
    MIB_IPNETTABLE,
};
use windows_sys::Win32::NetworkManagement::Ndis::{
    IfOperStatusDown, IfOperStatusLowerLayerDown, IfOperStatusUp,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetSecurityDescriptorControl,
    GetSidIdentifierAuthority, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
    INHERITED_ACE, OWNER_SECURITY_INFORMATION, PSID, SE_DACL_PROTECTED, TOKEN_ELEVATION,
    TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
    GetFileInformationByHandle, GetFileType, OPEN_EXISTING,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows_sys::Win32::System::SystemServices::ACCESS_ALLOWED_ACE_TYPE;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::{
    FirewallStatus, NetInterface, NetNeighbor, NetRoute, PlatformNetSnapshot, ProxyStatus,
    format_and_classify_mac, ipv4_mask_prefix,
};

pub fn collect_snapshot() -> PlatformNetSnapshot {
    let mut gaps = Vec::new();
    let privilege = current_privilege();
    let (interfaces, mut dns_servers) = match read_adapters() {
        Ok(result) => result,
        Err(_) => {
            gaps.push("adapters_unavailable");
            (Vec::new(), Vec::new())
        }
    };
    let routes = match read_routes() {
        Ok(routes) => routes,
        Err(_) => {
            gaps.push("routes_unavailable");
            Vec::new()
        }
    };
    let neighbors = match read_neighbors() {
        Ok(neighbors) => neighbors,
        Err(_) => {
            gaps.push("arp_unavailable");
            Vec::new()
        }
    };
    let proxy = read_proxy(&mut gaps);
    let firewall = read_firewall(&mut gaps);
    dns_servers.sort();
    dns_servers.dedup();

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

fn current_privilege() -> &'static str {
    let mut raw = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return "unknown";
    }
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut bytes = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            ptr::addr_of_mut!(elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut bytes,
        )
    };
    if ok == 0 {
        "unknown"
    } else if elevation.TokenIsElevated != 0 {
        "elevated"
    } else {
        "ordinary"
    }
}

fn read_adapters() -> io::Result<(Vec<NetInterface>, Vec<IpAddr>)> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut size = 16 * 1024u32;
    let mut buffer = vec![0u8; size as usize];
    for _ in 0..4 {
        let code = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                flags,
                null(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if code == NO_ERROR {
            break;
        }
        if code == ERROR_BUFFER_OVERFLOW {
            buffer.resize(size as usize, 0);
            continue;
        }
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    if buffer.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut interfaces = Vec::new();
    let mut all_dns = Vec::new();
    let mut cursor = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    let end = unsafe { buffer.as_ptr().add(buffer.len()) };
    while !cursor.is_null() && cursor.cast::<u8>() < end {
        let adapter = unsafe { &*cursor };
        let friendly = wide_to_string(adapter.FriendlyName);
        let name = if friendly.is_empty() {
            ansi_to_string(adapter.AdapterName)
        } else {
            friendly
        };
        let index = unsafe { adapter.Anonymous1.Anonymous.IfIndex };
        let mut ips = Vec::new();
        let mut unicast = adapter.FirstUnicastAddress;
        while !unicast.is_null() {
            let entry = unsafe { &*unicast };
            if let Some(addr) =
                sockaddr_to_ip(entry.Address.lpSockaddr, entry.Address.iSockaddrLength)
                && !ips.contains(&addr)
            {
                ips.push(addr);
            }
            unicast = entry.Next;
        }
        let mut gateways = Vec::new();
        let mut gw = adapter.FirstGatewayAddress;
        while !gw.is_null() {
            let entry = unsafe { &*gw };
            if let Some(addr) =
                sockaddr_to_ip(entry.Address.lpSockaddr, entry.Address.iSockaddrLength)
                && !gateways.contains(&addr)
            {
                gateways.push(addr);
            }
            gw = entry.Next;
        }
        let mut dns_servers = Vec::new();
        let mut dns = adapter.FirstDnsServerAddress;
        while !dns.is_null() {
            let entry = unsafe { &*dns };
            if let Some(addr) =
                sockaddr_to_ip(entry.Address.lpSockaddr, entry.Address.iSockaddrLength)
            {
                if !dns_servers.contains(&addr) {
                    dns_servers.push(addr);
                }
                all_dns.push(addr);
            }
            dns = entry.Next;
        }
        let mac_len = (adapter.PhysicalAddressLength as usize).min(adapter.PhysicalAddress.len());
        let (mac, mac_kind) = format_and_classify_mac(&adapter.PhysicalAddress[..mac_len]);
        let operational = match adapter.OperStatus {
            value if value == IfOperStatusUp => Some(true),
            value if value == IfOperStatusDown || value == IfOperStatusLowerLayerDown => {
                Some(false)
            }
            _ => None,
        };
        let admin_up = operational != Some(false);
        let kind = classify_if_type(adapter.IfType, adapter.TunnelType, &name);
        if !name.is_empty() {
            interfaces.push(NetInterface {
                index,
                name,
                kind,
                admin_up,
                operational,
                mac,
                mac_kind,
                ips,
                gateways,
                dns_servers,
            });
        }
        cursor = adapter.Next;
    }
    Ok((interfaces, all_dns))
}

fn classify_if_type(if_type: u32, tunnel_type: i32, name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if if_type == IF_TYPE_SOFTWARE_LOOPBACK {
        "loopback"
    } else if if_type == IF_TYPE_PPP || lower.contains("vpn") || lower.contains("wireguard") {
        "vpn"
    } else if if_type == IF_TYPE_TUNNEL || tunnel_type > 0 || lower.contains("tun") {
        "tunnel"
    } else if if_type == IF_TYPE_PROP_VIRTUAL || lower.contains("vethernet") {
        "virtual"
    } else if if_type == IF_TYPE_IEEE80211 {
        "wireless"
    } else if if_type == IF_TYPE_ETHERNET_CSMACD {
        "ethernet"
    } else {
        "other"
    }
}

fn read_routes() -> io::Result<Vec<NetRoute>> {
    let mut size = 4096u32;
    let mut buffer = vec![0u8; size as usize];
    for _ in 0..4 {
        let code = unsafe { GetIpForwardTable(buffer.as_mut_ptr().cast(), &mut size, 0) };
        if code == NO_ERROR {
            break;
        }
        if code == ERROR_INSUFFICIENT_BUFFER {
            buffer.resize(size as usize, 0);
            continue;
        }
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    if buffer.len() < size_of::<u32>() {
        return Ok(Vec::new());
    }
    let count = u32::from_ne_bytes(buffer[..4].try_into().expect("4")) as usize;
    let table_ptr = buffer.as_ptr().cast::<MIB_IPFORWARDTABLE>();
    let base = unsafe { ptr::addr_of!((*table_ptr).table).cast::<MIB_IPFORWARDROW>() };
    let header = base as usize - buffer.as_ptr() as usize;
    let max_rows = buffer.len().saturating_sub(header) / size_of::<MIB_IPFORWARDROW>();
    let rows = unsafe { std::slice::from_raw_parts(base, count.min(max_rows)) };
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let dest = Ipv4Addr::from(u32::from_be(row.dwForwardDest));
        let mask = u32::from_be(row.dwForwardMask);
        let hop = Ipv4Addr::from(u32::from_be(row.dwForwardNextHop));
        out.push(NetRoute {
            destination: IpAddr::V4(dest),
            prefix_len: ipv4_mask_prefix(mask),
            gateway: (!hop.is_unspecified()).then_some(IpAddr::V4(hop)),
            if_index: row.dwForwardIfIndex,
            metric: row.dwForwardMetric1,
        });
    }
    Ok(out)
}

fn read_neighbors() -> io::Result<Vec<NetNeighbor>> {
    let mut size = 4096u32;
    let mut buffer = vec![0u8; size as usize];
    for _ in 0..4 {
        let code = unsafe { GetIpNetTable(buffer.as_mut_ptr().cast(), &mut size, 0) };
        if code == NO_ERROR {
            break;
        }
        if code == ERROR_INSUFFICIENT_BUFFER {
            buffer.resize(size as usize, 0);
            continue;
        }
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    if buffer.len() < size_of::<u32>() {
        return Ok(Vec::new());
    }
    let count = u32::from_ne_bytes(buffer[..4].try_into().expect("4")) as usize;
    let table_ptr = buffer.as_ptr().cast::<MIB_IPNETTABLE>();
    let base = unsafe { ptr::addr_of!((*table_ptr).table).cast::<MIB_IPNETROW_LH>() };
    let header = base as usize - buffer.as_ptr() as usize;
    let max_rows = buffer.len().saturating_sub(header) / size_of::<MIB_IPNETROW_LH>();
    let rows = unsafe { std::slice::from_raw_parts(base, count.min(max_rows)) };
    let mut out = Vec::new();
    for row in rows {
        let len = (row.dwPhysAddrLen as usize).min(row.bPhysAddr.len());
        let (Some(mac), mac_kind) = format_and_classify_mac(&row.bPhysAddr[..len]) else {
            continue;
        };
        let state = match unsafe { row.Anonymous.dwType } {
            3 => "dynamic",
            4 => "static",
            2 => "invalid",
            _ => "other",
        };
        if state == "invalid" {
            continue;
        }
        let ip = IpAddr::V4(Ipv4Addr::from(u32::from_be(row.dwAddr)));
        out.push(NetNeighbor {
            ip,
            mac,
            mac_kind,
            state,
            if_index: row.dwIndex,
        });
    }
    Ok(out)
}

fn read_proxy(gaps: &mut Vec<&'static str>) -> ProxyStatus {
    match reg_dword(
        HKEY_CURRENT_USER,
        "Software\\Microsoft\\CurrentVersion\\Internet Settings",
        "ProxyEnable",
    ) {
        Ok(Some(val)) => ProxyStatus {
            state: "observed",
            enabled: Some(val != 0),
        },
        Ok(None) => ProxyStatus {
            state: "absent",
            enabled: Some(false),
        },
        Err(_) => {
            gaps.push("proxy_unreadable");
            ProxyStatus {
                state: "unreadable",
                enabled: None,
            }
        }
    }
}

fn read_firewall(gaps: &mut Vec<&'static str>) -> FirewallStatus {
    let profiles = [
        "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\StandardProfile",
        "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\PublicProfile",
        "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy\\DomainProfile",
    ];
    let mut enabled_profiles = 0u8;
    let mut observed = 0u8;
    for subkey in profiles {
        if let Ok(Some(value)) = reg_dword(HKEY_LOCAL_MACHINE, subkey, "EnableFirewall") {
            observed += 1;
            if value != 0 {
                enabled_profiles += 1;
            }
        }
    }
    if observed == 0 {
        gaps.push("firewall_unreadable");
        FirewallStatus {
            state: "unreadable",
            enabled_profiles: 0,
        }
    } else {
        FirewallStatus {
            state: "observed",
            enabled_profiles,
        }
    }
}

fn reg_dword(root: *mut c_void, subkey: &str, value: &str) -> io::Result<Option<u32>> {
    let subkey_w: Vec<u16> = subkey.encode_utf16().chain([0]).collect();
    let value_w: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let mut out = 0u32;
    let mut size = size_of::<u32>() as u32;
    let code = unsafe {
        RegGetValueW(
            root,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            ptr::addr_of_mut!(out).cast(),
            &mut size,
        )
    };
    if code == NO_ERROR {
        Ok(Some(out))
    } else if code == ERROR_FILE_NOT_FOUND {
        Ok(None)
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

fn sockaddr_to_ip(raw: *const SOCKADDR, len: i32) -> Option<IpAddr> {
    if raw.is_null() || len < size_of::<u16>() as i32 {
        return None;
    }
    let family = unsafe { (*raw).sa_family };
    if family == AF_INET && len >= size_of::<SOCKADDR_IN>() as i32 {
        let addr = unsafe { &*(raw.cast::<SOCKADDR_IN>()) };
        let bytes = unsafe { addr.sin_addr.S_un.S_addr }.to_ne_bytes();
        Some(IpAddr::V4(Ipv4Addr::from(bytes)))
    } else if family == AF_INET6 && len >= size_of::<SOCKADDR_IN6>() as i32 {
        let addr = unsafe { &*(raw.cast::<SOCKADDR_IN6>()) };
        let bytes = unsafe { addr.sin6_addr.u.Byte };
        Some(IpAddr::V6(Ipv6Addr::from(bytes)))
    } else {
        None
    }
}

fn wide_to_string(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *pointer.add(len) != 0 && len < 260 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(pointer, len))
            .trim()
            .to_owned()
    }
}

fn ansi_to_string(pointer: *const u8) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *pointer.add(len) != 0 && len < 260 {
            len += 1;
        }
        String::from_utf8_lossy(std::slice::from_raw_parts(pointer, len))
            .trim()
            .to_owned()
    }
}

struct LocalBlock(*mut c_void);

impl Drop for LocalBlock {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

struct User {
    buffer: Vec<usize>,
}

impl User {
    fn current() -> io::Result<Self> {
        let mut raw = null_mut();
        unsafe { check(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw))? };
        let token = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut bytes = 0;
        let first = unsafe {
            GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut bytes)
        };
        let error = io::Error::last_os_error();
        if first != 0 || error.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER as i32) {
            return Err(error);
        }
        if (bytes as usize) < size_of::<TOKEN_USER>() {
            return Err(io::Error::other("incomplete Windows token information"));
        }
        let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        unsafe {
            check(GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                bytes,
                &mut bytes,
            ))?;
        }
        Ok(Self { buffer })
    }

    fn sid(&self) -> PSID {
        unsafe { (*self.buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    fn text(&self) -> io::Result<String> {
        let mut raw = null_mut();
        unsafe { check(ConvertSidToStringSidW(self.sid(), &mut raw))? };
        let _allocation = LocalBlock(raw.cast());
        let mut len = 0usize;
        unsafe {
            while *raw.add(len) != 0 {
                len += 1;
            }
            String::from_utf16(std::slice::from_raw_parts(raw, len))
                .map_err(|_| io::Error::other("invalid SID text"))
        }
    }

    fn verify(&self, handle: HANDLE) -> io::Result<()> {
        let mut owner = null_mut();
        let mut acl = null_mut();
        let mut descriptor = null_mut();
        let status = unsafe {
            GetSecurityInfo(
                handle,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                &mut acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let _allocation = LocalBlock(descriptor);
        let denied = || {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "storage must be owned by the current user with its private DACL",
            )
        };
        let mut control = 0;
        let mut revision = 0;
        unsafe {
            check(GetSecurityDescriptorControl(
                descriptor,
                &mut control,
                &mut revision,
            ))?;
            if owner.is_null() || EqualSid(owner, self.sid()) == 0 || acl.is_null() {
                return Err(denied());
            }
            let count = (*acl).AceCount;
            if count == 0 || count > 2 {
                return Err(denied());
            }
            let protected = control & SE_DACL_PROTECTED != 0;
            let mut saw_user = false;
            for index in 0..count {
                let mut raw = null_mut();
                check(GetAce(acl, u32::from(index), &mut raw))?;
                let header = &*raw.cast::<windows_sys::Win32::Security::ACE_HEADER>();
                if u32::from(header.AceType) != ACCESS_ALLOWED_ACE_TYPE {
                    return Err(denied());
                }
                let ace = &*raw.cast::<ACCESS_ALLOWED_ACE>();
                let sid = ptr::addr_of!(ace.SidStart).cast_mut().cast();
                let flags = u32::from(header.AceFlags);
                if EqualSid(sid, self.sid()) != 0 {
                    let expected =
                        (protected && flags == 0) || (!protected && flags == INHERITED_ACE);
                    if !expected
                        || ace.Mask != windows_sys::Win32::Storage::FileSystem::FILE_ALL_ACCESS
                    {
                        return Err(denied());
                    }
                    saw_user = true;
                } else if !app_container_package(sid) {
                    return Err(denied());
                }
            }
            if !saw_user {
                return Err(denied());
            }
        }
        Ok(())
    }
}

fn app_container_package(sid: PSID) -> bool {
    unsafe {
        let authority = GetSidIdentifierAuthority(sid);
        if authority.is_null() || (*authority).Value != [0, 0, 0, 0, 0, 15] {
            return false;
        }
        let count = GetSidSubAuthorityCount(sid);
        if count.is_null() || *count < 8 {
            return false;
        }
        let first = GetSidSubAuthority(sid, 0);
        !first.is_null() && *first == 2
    }
}

fn private_descriptor(user: &User) -> io::Result<LocalBlock> {
    let sid = user.text()?;
    let sddl = format!("O:{sid}D:P(A;;FA;;;<sid>)",).replace("<sid>", &sid);
    let wide: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
    let mut raw = null_mut();
    unsafe {
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide.as_ptr(),
            SDDL_REVISION_1,
            &mut raw,
            null_mut(),
        ))?;
    }
    Ok(LocalBlock(raw))
}

pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let user = User::current()?;
    let descriptor = private_descriptor(&user)?;
    match create_new(path, descriptor.0) {
        Ok(mut file) => {
            if let Err(error) = verify_file(&user, &file) {
                drop(file);
                let _ = std::fs::remove_file(path);
                return Err(error);
            }
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let mut file = open_existing(path)?;
            verify_file(&user, &file)?;
            file.set_len(0)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn create_new(path: &Path, descriptor: *mut c_void) -> io::Result<File> {
    let name = wide_path(path)?;
    let attributes = windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
        nLength: size_of::<windows_sys::Win32::Security::SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let raw = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(raw) })
}

fn open_existing(path: &Path) -> io::Result<File> {
    let name = wide_path(path)?;
    let raw = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null_mut(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(raw) })
}

fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Windows path contains NUL",
        ));
    }
    name.push(0);
    Ok(name)
}

fn verify_file(user: &User, file: &File) -> io::Result<()> {
    let mut attempt = 0;
    loop {
        match verify_once(user, file) {
            Ok(()) => return Ok(()),
            Err(error) if matches!(error.raw_os_error(), Some(1305 | 1336)) && attempt < 3 => {
                std::thread::sleep(std::time::Duration::from_millis(1 << attempt));
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

fn verify_once(user: &User, file: &File) -> io::Result<()> {
    let handle = file.as_raw_handle();
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a disk file",
        ));
    }
    let mut info = MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    if unsafe { GetFileInformationByHandle(handle, info.as_mut_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let info = unsafe { info.assume_init() };
    if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || info.nNumberOfLinks != 1
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a regular file with one link",
        ));
    }
    user.verify(handle)
}

fn check(ok: i32) -> io::Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
