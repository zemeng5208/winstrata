#![allow(unsafe_code)]

use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    GetExtendedTcpTable, GetExtendedUdpTable, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
    IF_TYPE_PPP, IF_TYPE_PROP_VIRTUAL, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL,
    IP_ADAPTER_ADDRESSES_LH, MIB_TCP_STATE_ESTAB, MIB_TCP_STATE_LISTEN, MIB_TCP_STATE_SYN_RCVD,
    MIB_TCP_STATE_SYN_SENT, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_UDP6ROW_OWNER_PID,
    MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::NetworkManagement::Ndis::{
    IfOperStatusDown, IfOperStatusLowerLayerDown, IfOperStatusUp,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, FIONBIO, IN_ADDR, IN_ADDR_0, INVALID_SOCKET, IPPROTO_IP,
    SOCK_RAW, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKET, WSACleanup, WSADATA, WSAEWOULDBLOCK,
    WSAGetLastError, WSAStartup, bind, closesocket, ioctlsocket, recv, socket,
};

use super::{
    CapturedPacket, EndpointTable, Gap, Interface, InterfaceKind, Snapshot, TableEndpoint,
    TcpState, Transport, captured_from_ip, finish, windows_ipv4, windows_port,
};
use crate::windows_buffer::{Buffer, invalid};

pub(crate) struct Capture {
    socket: Option<RawSocket>,
    failure: Option<Gap>,
}

impl Capture {
    pub(crate) fn open() -> Self {
        let startup = match Winsock::start() {
            Ok(startup) => startup,
            Err(error) => {
                return Self {
                    socket: None,
                    failure: Some(access_gap(error)),
                };
            }
        };
        match RawSocket::open(startup) {
            Ok(socket) => Self {
                socket: Some(socket),
                failure: None,
            },
            Err(error) => Self {
                socket: None,
                failure: Some(access_gap(error)),
            },
        }
    }
}

fn access_gap(error: io::Error) -> Gap {
    Gap {
        reason: "capture_inaccessible",
        os_code: error.raw_os_error(),
        count: 1,
    }
}

pub(crate) fn collect(capture: Capture, wait: Duration, limit: usize) -> io::Result<Snapshot> {
    // 连接表和采样互不阻断。未绑定的原始套接字上 recv 返回 WSAEINVAL (10022)，
    // 这个错误只记入采样缺口。
    let snapshot = read_snapshot()?;
    let (packets, failure) = match &capture.socket {
        Some(socket) => match socket.bind_host(&snapshot.interfaces) {
            Ok(()) => match socket.drain(wait, limit) {
                Ok(packets) if packets.is_empty() => (
                    packets,
                    Some(Gap {
                        reason: "capture_no_payload",
                        os_code: None,
                        count: 1,
                    }),
                ),
                Ok(packets) => (packets, None),
                Err(error) => (Vec::new(), Some(access_gap(error))),
            },
            Err(error) => (Vec::new(), Some(access_gap(error))),
        },
        None => (Vec::new(), capture.failure),
    };
    Ok(finish(snapshot, packets, failure))
}

struct Winsock;

impl Winsock {
    fn start() -> io::Result<Self> {
        let mut data = unsafe { std::mem::zeroed::<WSADATA>() };
        let code = unsafe { WSAStartup(0x0202, &mut data) };
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code));
        }
        Ok(Self)
    }
}

impl Drop for Winsock {
    fn drop(&mut self) {
        unsafe { WSACleanup() };
    }
}

struct RawSocket {
    handle: SOCKET,
    _winsock: Winsock,
}

impl RawSocket {
    fn open(winsock: Winsock) -> io::Result<Self> {
        // 不启用混杂模式。Windows 原始套接字也看不到环回，失败时只记录操作系统错误。
        let handle = unsafe { socket(AF_INET as i32, SOCK_RAW, IPPROTO_IP) };
        if handle == INVALID_SOCKET {
            return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
        }
        let socket = Self {
            handle,
            _winsock: winsock,
        };
        let mut enabled = 1u32;
        if unsafe { ioctlsocket(socket.handle, FIONBIO, &mut enabled) } != 0 {
            return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
        }
        Ok(socket)
    }

    fn bind_host(&self, interfaces: &[Interface]) -> io::Result<()> {
        let address = interfaces
            .iter()
            .find_map(|interface| {
                interface
                    .addresses
                    .iter()
                    .find_map(|candidate| match candidate {
                        IpAddr::V4(ip)
                            if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast() =>
                        {
                            Some(*ip)
                        }
                        _ => None,
                    })
            })
            .unwrap_or(Ipv4Addr::UNSPECIFIED);
        let local = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_addr: IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes(address.octets()),
                },
            },
            ..Default::default()
        };
        let code = unsafe {
            bind(
                self.handle,
                (&local as *const SOCKADDR_IN).cast::<SOCKADDR>(),
                std::mem::size_of::<SOCKADDR_IN>() as i32,
            )
        };
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }))
        }
    }

    fn drain(&self, wait: Duration, limit: usize) -> io::Result<Vec<CapturedPacket>> {
        if wait.is_zero() || limit == 0 {
            return Ok(Vec::new());
        }
        let mut packets = Vec::new();
        let deadline = Instant::now() + wait;
        let mut buffer = vec![0u8; 65_536];
        while packets.len() < limit && Instant::now() < deadline {
            let size = unsafe {
                recv(
                    self.handle,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as i32,
                    0,
                )
            };
            if size > 0 {
                if let Some(packet) = captured_from_ip(&buffer[..size as usize]) {
                    packets.push(packet);
                }
                continue;
            }
            let code = unsafe { WSAGetLastError() };
            if code == WSAEWOULDBLOCK {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            if size == 0 {
                break;
            }
            return Err(io::Error::from_raw_os_error(code));
        }
        Ok(packets)
    }
}

impl Drop for RawSocket {
    fn drop(&mut self) {
        unsafe { closesocket(self.handle) };
    }
}

fn read_snapshot() -> io::Result<Snapshot> {
    let mut gaps = Vec::new();
    let interfaces = interfaces()?;
    if interfaces.is_empty() {
        gaps.push(Gap {
            reason: "no_interfaces",
            os_code: None,
            count: 1,
        });
    }
    let mut tables = EndpointTable::default();
    read_tcp(AF_INET as u32, false, &mut tables)?;
    read_tcp(AF_INET6 as u32, true, &mut tables)?;
    read_udp(AF_INET as u32, false, &mut tables)?;
    read_udp(AF_INET6 as u32, true, &mut tables)?;
    let endpoints = tables.materialize(&mut gaps);
    Ok(Snapshot {
        interfaces,
        endpoints,
        packets: Vec::new(),
        gaps,
    })
}

fn read_tcp(family: u32, v6: bool, rows: &mut EndpointTable) -> io::Result<()> {
    let buffer = grow(|pointer, size| unsafe {
        GetExtendedTcpTable(pointer, size, 0, family, TCP_TABLE_OWNER_PID_ALL, 0)
    })?;
    if v6 {
        // SAFETY: API 与行类型按地址族及协议配对，表只包含整数。
        for row in unsafe { table_rows::<MIB_TCP6ROW_OWNER_PID>(&buffer)? } {
            rows.push(TableEndpoint {
                transport: Transport::Tcp,
                local: SocketAddr::new(
                    IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr)),
                    windows_port(row.dwLocalPort),
                ),
                remote: SocketAddr::new(
                    IpAddr::V6(Ipv6Addr::from(row.ucRemoteAddr)),
                    windows_port(row.dwRemotePort),
                ),
                state: Some(windows_state(row.dwState)),
                pid: Some(row.dwOwningPid),
            });
        }
    } else {
        // SAFETY: API 与行类型按地址族及协议配对，表只包含整数。
        for row in unsafe { table_rows::<MIB_TCPROW_OWNER_PID>(&buffer)? } {
            rows.push(TableEndpoint {
                transport: Transport::Tcp,
                local: SocketAddr::new(
                    IpAddr::V4(windows_ipv4(row.dwLocalAddr)),
                    windows_port(row.dwLocalPort),
                ),
                remote: SocketAddr::new(
                    IpAddr::V4(windows_ipv4(row.dwRemoteAddr)),
                    windows_port(row.dwRemotePort),
                ),
                state: Some(windows_state(row.dwState)),
                pid: Some(row.dwOwningPid),
            });
        }
    }
    Ok(())
}

fn read_udp(family: u32, v6: bool, rows: &mut EndpointTable) -> io::Result<()> {
    let buffer = grow(|pointer, size| unsafe {
        GetExtendedUdpTable(pointer, size, 0, family, UDP_TABLE_OWNER_PID, 0)
    })?;
    if v6 {
        // SAFETY: API 与行类型按地址族及协议配对，表只包含整数。
        for row in unsafe { table_rows::<MIB_UDP6ROW_OWNER_PID>(&buffer)? } {
            rows.push(TableEndpoint {
                transport: Transport::Udp,
                local: SocketAddr::new(
                    IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr)),
                    windows_port(row.dwLocalPort),
                ),
                remote: SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
                state: None,
                pid: Some(row.dwOwningPid),
            });
        }
    } else {
        // SAFETY: API 与行类型按地址族及协议配对，表只包含整数。
        for row in unsafe { table_rows::<MIB_UDPROW_OWNER_PID>(&buffer)? } {
            rows.push(TableEndpoint {
                transport: Transport::Udp,
                local: SocketAddr::new(
                    IpAddr::V4(windows_ipv4(row.dwLocalAddr)),
                    windows_port(row.dwLocalPort),
                ),
                remote: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
                state: None,
                pid: Some(row.dwOwningPid),
            });
        }
    }
    Ok(())
}

fn windows_state(value: u32) -> TcpState {
    match value as i32 {
        MIB_TCP_STATE_LISTEN => TcpState::Listen,
        MIB_TCP_STATE_SYN_SENT => TcpState::SynSent,
        MIB_TCP_STATE_SYN_RCVD => TcpState::SynRecv,
        MIB_TCP_STATE_ESTAB => TcpState::Established,
        _ => TcpState::Other,
    }
}

fn interfaces() -> io::Result<Vec<Interface>> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let buffer = grow(|pointer, size| unsafe {
        GetAdaptersAddresses(
            u32::from(AF_UNSPEC),
            flags,
            std::ptr::null(),
            pointer.cast(),
            size,
        )
    })?;
    if buffer.len() == 0 {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    let mut cursor = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    let mut visited = std::collections::BTreeSet::new();
    while !cursor.is_null() {
        if !visited.insert(cursor.addr()) {
            return Err(invalid());
        }
        // SAFETY: 成功的 GetAdaptersAddresses 返回 Win32 数值与指针字段。
        // 每次访问都重新检查所属缓冲区、地址对齐和完整长度。
        let adapter = unsafe { buffer.at(cursor)? };
        let friendly = if adapter.FriendlyName.is_null() {
            String::new()
        } else {
            buffer.wide(adapter.FriendlyName, 256)?
        };
        let name = if usable(&friendly) {
            friendly
        } else if !adapter.AdapterName.is_null() {
            buffer.ascii(adapter.AdapterName, 256)?
        } else {
            String::new()
        };
        if usable(&name) {
            let mut addresses = Vec::new();
            let mut unicast = adapter.FirstUnicastAddress;
            while !unicast.is_null() {
                if !visited.insert(unicast.addr()) {
                    return Err(invalid());
                }
                // SAFETY: 只读取 Win32 单播地址记录，对指针字段单独验证。
                let entry = unsafe { buffer.at(unicast)? };
                if let Some(address) = sockaddr_ip(
                    &buffer,
                    entry.Address.lpSockaddr,
                    entry.Address.iSockaddrLength,
                )? && !addresses.contains(&address)
                {
                    addresses.push(address);
                }
                unicast = entry.Next;
            }
            let operational = operational(adapter.OperStatus);
            found.push(Interface {
                name,
                kind: interface_kind(adapter.IfType),
                admin_up: operational == Some(true),
                operational,
                addresses,
                mac: mac(adapter.PhysicalAddress, adapter.PhysicalAddressLength),
            });
        }
        cursor = adapter.Next;
    }
    Ok(found)
}

fn usable(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

fn sockaddr_ip(
    buffer: &Buffer,
    pointer: *const SOCKADDR,
    length: i32,
) -> io::Result<Option<IpAddr>> {
    if pointer.is_null() || length < 2 {
        return Err(invalid());
    }
    // SAFETY: 地址族是 u16。仅在声明长度与实际可读范围均足够时读对应的整数结构。
    let family = unsafe { *buffer.at(pointer.cast::<u16>())? };
    match family {
        AF_INET if length as usize >= size_of::<SOCKADDR_IN>() => {
            let value = unsafe { buffer.at(pointer.cast::<SOCKADDR_IN>())? };
            Ok(Some(IpAddr::V4(windows_ipv4(unsafe {
                value.sin_addr.S_un.S_addr
            }))))
        }
        AF_INET6 if length as usize >= size_of::<SOCKADDR_IN6>() => {
            let value = unsafe { buffer.at(pointer.cast::<SOCKADDR_IN6>())? };
            Ok(Some(IpAddr::V6(Ipv6Addr::from(unsafe {
                value.sin6_addr.u.Byte
            }))))
        }
        AF_INET | AF_INET6 => Err(invalid()),
        _ => Ok(None),
    }
}

fn mac(bytes: [u8; 8], length: u32) -> Option<[u8; 6]> {
    if length == 6 {
        let mut mac = [0u8; 6];
        mac.copy_from_slice(&bytes[..6]);
        Some(mac)
    } else {
        None
    }
}

fn interface_kind(if_type: u32) -> InterfaceKind {
    match if_type {
        IF_TYPE_SOFTWARE_LOOPBACK => InterfaceKind::Loopback,
        IF_TYPE_ETHERNET_CSMACD => InterfaceKind::Ethernet,
        IF_TYPE_IEEE80211 => InterfaceKind::Wireless,
        IF_TYPE_TUNNEL | IF_TYPE_PPP => InterfaceKind::Tunnel,
        IF_TYPE_PROP_VIRTUAL => InterfaceKind::Virtual,
        other => InterfaceKind::Other(other),
    }
}

fn operational(status: i32) -> Option<bool> {
    if status == IfOperStatusUp {
        Some(true)
    } else if status == IfOperStatusDown || status == IfOperStatusLowerLayerDown {
        Some(false)
    } else {
        None
    }
}

const MAX_TABLE_BYTES: usize = 16 * 1024 * 1024;

fn grow(mut call: impl FnMut(*mut core::ffi::c_void, *mut u32) -> u32) -> io::Result<Buffer> {
    let mut buffer = Buffer::new(0);
    for _ in 0..6 {
        let mut size = buffer.len() as u32;
        let ptr = if size == 0 {
            std::ptr::null_mut()
        } else {
            buffer.as_mut_ptr().cast()
        };
        let code = call(ptr, &mut size);
        let required = size as usize;
        if code == NO_ERROR && required <= buffer.len() {
            return Ok(buffer);
        }
        if !matches!(
            code,
            ERROR_INSUFFICIENT_BUFFER | ERROR_BUFFER_OVERFLOW | NO_ERROR
        ) {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        if required <= buffer.len() || required > MAX_TABLE_BYTES {
            return Err(invalid());
        }
        buffer = Buffer::new(required);
    }
    Err(io::Error::new(
        ErrorKind::InvalidData,
        "network table size did not settle",
    ))
}

/// # Safety
/// R 仅限四个 Win32 owner-pid 行类型，所有字段均为整数或字节数组。
unsafe fn table_rows<R>(buffer: &Buffer) -> io::Result<&[R]> {
    if buffer.len() == 0 {
        return Ok(&[]);
    }
    // SAFETY: 仅用于四种 owner-pid 整数表。首个 DWORD 是行数，所有行均按 4 字节对齐。
    let count = unsafe { *buffer.at(buffer.as_ptr().cast::<u32>())? };
    unsafe { buffer.rows(4, count as usize) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_network_tables_reject_excessive_growth_and_incomplete_rows() {
        let mut calls = 0;
        let result = grow(|_, size| {
            calls += 1;
            unsafe { *size = (MAX_TABLE_BYTES + 1) as u32 };
            ERROR_INSUFFICIENT_BUFFER
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
        let mut small = Buffer::new(5);
        unsafe { small.as_mut_ptr().cast::<u32>().write(1) };
        assert!(unsafe { table_rows::<MIB_TCPROW_OWNER_PID>(&small) }.is_err());
        assert!(sockaddr_ip(&small, small.as_ptr().cast(), 1).is_err());
    }
}
