#![forbid(unsafe_code)]

//! 纯报文头协议与加密边界分类。
//!
//! 仅根据链路帧、IP/传输层头以及应用层报文前导特征分类，
//! 从不把端口号当作协议或加密依据。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncryptionState {
    Encrypted,
    Plaintext,
    Unclassified,
    Unknown,
}

impl EncryptionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Encrypted => "encrypted",
            Self::Plaintext => "plaintext",
            Self::Unclassified => "unclassified",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacketSummary {
    pub transport: &'static str,
    pub protocol: &'static str,
    pub encryption: EncryptionState,
    pub basis: &'static str,
}

pub fn classify_frame(link_type: u16, frame: &[u8]) -> PacketSummary {
    let ip_slice = match link_type {
        1 => strip_ethernet(frame),
        101 | 228 | 229 => Some(frame),
        _ => None,
    };
    let Some(ip) = ip_slice else {
        return PacketSummary {
            transport: "unknown",
            protocol: "unknown",
            encryption: EncryptionState::Unknown,
            basis: "unsupported-link-type",
        };
    };
    classify_ip(ip)
}

fn strip_ethernet(frame: &[u8]) -> Option<&[u8]> {
    if frame.len() < 14 {
        return None;
    }
    let ethertype = u16::from_be_bytes([frame[12], frame[13]]);
    if ethertype == 0x8100 || ethertype == 0x88A8 {
        if frame.len() < 18 {
            return None;
        }
        let inner = u16::from_be_bytes([frame[16], frame[17]]);
        if matches!(inner, 0x0800 | 0x86DD) {
            return Some(&frame[18..]);
        }
        return None;
    }
    if matches!(ethertype, 0x0800 | 0x86DD) {
        Some(&frame[14..])
    } else {
        None
    }
}

pub fn classify_ip(ip: &[u8]) -> PacketSummary {
    let Some(&first) = ip.first() else {
        return PacketSummary {
            transport: "unknown",
            protocol: "unknown",
            encryption: EncryptionState::Unknown,
            basis: "empty-packet",
        };
    };
    let (proto, payload) = match first >> 4 {
        4 => {
            if ip.len() < 20 {
                return truncated();
            }
            let ihl = usize::from(first & 0x0F) * 4;
            if ihl < 20 || ip.len() < ihl {
                return truncated();
            }
            let total = usize::from(u16::from_be_bytes([ip[2], ip[3]])).min(ip.len());
            if total < ihl {
                return truncated();
            }
            (ip[9], &ip[ihl..total])
        }
        6 => {
            if ip.len() < 40 {
                return truncated();
            }
            let payload_len = usize::from(u16::from_be_bytes([ip[4], ip[5]]));
            let end = (40 + payload_len).min(ip.len());
            (ip[6], &ip[40..end])
        }
        _ => {
            return PacketSummary {
                transport: "unknown",
                protocol: "unknown",
                encryption: EncryptionState::Unknown,
                basis: "non-ip-packet",
            };
        }
    };

    match proto {
        1 => PacketSummary {
            transport: "icmp",
            protocol: "icmp",
            encryption: EncryptionState::Plaintext,
            basis: "icmp-header",
        },
        58 => PacketSummary {
            transport: "icmpv6",
            protocol: "icmpv6",
            encryption: EncryptionState::Plaintext,
            basis: "icmpv6-header",
        },
        6 => classify_tcp(payload),
        17 => classify_udp(payload),
        _ => PacketSummary {
            transport: "other",
            protocol: "other",
            encryption: EncryptionState::Unknown,
            basis: "unsupported-ip-protocol",
        },
    }
}

fn classify_tcp(segment: &[u8]) -> PacketSummary {
    if segment.len() < 20 {
        return truncated();
    }
    let data_offset = usize::from(segment[12] >> 4) * 4;
    if data_offset < 20 || segment.len() < data_offset {
        return truncated();
    }
    let app = &segment[data_offset..];
    if app.is_empty() {
        return PacketSummary {
            transport: "tcp",
            protocol: "tcp",
            encryption: EncryptionState::Unknown,
            basis: "no-payload",
        };
    }
    if looks_like_tls(app) {
        return PacketSummary {
            transport: "tcp",
            protocol: "tls",
            encryption: EncryptionState::Encrypted,
            basis: "tls-record-header",
        };
    }
    if looks_like_http(app) {
        return PacketSummary {
            transport: "tcp",
            protocol: "http",
            encryption: EncryptionState::Plaintext,
            basis: "http-method-banner",
        };
    }
    PacketSummary {
        transport: "tcp",
        protocol: "plain",
        encryption: EncryptionState::Unclassified,
        basis: "payload-unmatched",
    }
}

fn classify_udp(datagram: &[u8]) -> PacketSummary {
    if datagram.len() < 8 {
        return truncated();
    }
    let app = &datagram[8..];
    if app.is_empty() {
        return PacketSummary {
            transport: "udp",
            protocol: "udp",
            encryption: EncryptionState::Unknown,
            basis: "no-payload",
        };
    }
    if looks_like_quic(app) {
        return PacketSummary {
            transport: "udp",
            protocol: "quic",
            encryption: EncryptionState::Encrypted,
            basis: "quic-long-header",
        };
    }
    if looks_like_dns(app) {
        return PacketSummary {
            transport: "udp",
            protocol: "dns",
            encryption: EncryptionState::Plaintext,
            basis: "dns-wire-header",
        };
    }
    PacketSummary {
        transport: "udp",
        protocol: "plain",
        encryption: EncryptionState::Unclassified,
        basis: "payload-unmatched",
    }
}

fn looks_like_tls(payload: &[u8]) -> bool {
    if payload.len() < 5 {
        return false;
    }
    let content_type = payload[0];
    let major = payload[1];
    let minor = payload[2];
    let len = usize::from(u16::from_be_bytes([payload[3], payload[4]]));
    matches!(content_type, 0x14..=0x17)
        && major == 0x03
        && minor <= 0x04
        && (1..=16_384).contains(&len)
}

fn looks_like_quic(payload: &[u8]) -> bool {
    if payload.len() < 6 {
        return false;
    }
    // QUIC 长包头：Header Form=1 且 Fixed Bit=1，接着 4 字节版本号（v1=1、v2=0x6b3343cf 或草案版）。
    if (payload[0] & 0xC0) != 0xC0 {
        return false;
    }
    let version = u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]);
    version == 0x0000_0001 || version == 0x6b33_43cf || (version & 0xff00_0000) == 0xff00_0000
}

fn looks_like_http(payload: &[u8]) -> bool {
    const PREFIXES: &[&[u8]] = &[
        b"GET ",
        b"POST ",
        b"HEAD ",
        b"PUT ",
        b"DELETE ",
        b"OPTIONS ",
        b"PATCH ",
        b"CONNECT ",
        b"HTTP/1.",
        b"PRI * HTTP/2.0",
    ];
    PREFIXES.iter().any(|prefix| payload.starts_with(prefix))
}

fn looks_like_dns(payload: &[u8]) -> bool {
    if payload.len() < 13 {
        return false;
    }
    let flags = u16::from_be_bytes([payload[2], payload[3]]);
    let opcode = (flags >> 11) & 0x0F;
    let qdcount = u16::from_be_bytes([payload[4], payload[5]]);
    if opcode > 2 || !(1..=16).contains(&qdcount) {
        return false;
    }
    // 校验第一个问题名是否满足有效 DNS 标签长度，防止随机 UDP 噪声误判。
    let mut pos = 12usize;
    let mut labels = 0usize;
    while pos < payload.len() {
        let len = usize::from(payload[pos]);
        if len == 0 {
            return labels > 0 && pos + 5 <= payload.len();
        }
        if (len & 0xC0) == 0xC0 {
            return pos + 1 < payload.len();
        }
        if len > 63 || pos + 1 + len >= payload.len() {
            return false;
        }
        labels += 1;
        pos += 1 + len;
    }
    false
}

fn truncated() -> PacketSummary {
    PacketSummary {
        transport: "unknown",
        protocol: "truncated",
        encryption: EncryptionState::Unknown,
        basis: "truncated-header",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ipv4_tcp(src_port: u16, dst_port: u16, app: &[u8]) -> Vec<u8> {
        let total_len = (20 + 20 + app.len()) as u16;
        let mut pkt = vec![0u8; 40 + app.len()];
        pkt[0] = 0x45;
        pkt[2..4].copy_from_slice(&total_len.to_be_bytes());
        pkt[9] = 6;
        pkt[12..16].copy_from_slice(&[127, 0, 0, 1]);
        pkt[16..20].copy_from_slice(&[127, 0, 0, 1]);
        pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
        pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
        pkt[32] = 0x50;
        pkt[40..].copy_from_slice(app);
        pkt
    }

    fn ipv4_udp(src_port: u16, dst_port: u16, app: &[u8]) -> Vec<u8> {
        let total_len = (20 + 8 + app.len()) as u16;
        let udp_len = (8 + app.len()) as u16;
        let mut pkt = vec![0u8; 28 + app.len()];
        pkt[0] = 0x45;
        pkt[2..4].copy_from_slice(&total_len.to_be_bytes());
        pkt[9] = 17;
        pkt[12..16].copy_from_slice(&[127, 0, 0, 1]);
        pkt[16..20].copy_from_slice(&[127, 0, 0, 1]);
        pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
        pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
        pkt[24..26].copy_from_slice(&udp_len.to_be_bytes());
        pkt[28..].copy_from_slice(app);
        pkt
    }

    #[test]
    fn port_numbers_never_override_wire_headers() {
        let tls_on_8080 = ipv4_tcp(50000, 8080, &[0x16, 0x03, 0x01, 0x00, 0x05, 0x01]);
        let tls_summary = classify_frame(101, &tls_on_8080);
        assert_eq!(tls_summary.protocol, "tls");
        assert_eq!(tls_summary.encryption, EncryptionState::Encrypted);
        assert_eq!(tls_summary.basis, "tls-record-header");

        let plain_on_443 = ipv4_tcp(50001, 443, b"GET /health HTTP/1.1\r\n");
        let http_summary = classify_frame(101, &plain_on_443);
        assert_eq!(http_summary.protocol, "http");
        assert_eq!(http_summary.encryption, EncryptionState::Plaintext);

        let quic = ipv4_udp(50002, 8443, &[0xC3, 0x00, 0x00, 0x00, 0x01, 0x08, 0xaa]);
        let quic_summary = classify_frame(101, &quic);
        assert_eq!(quic_summary.protocol, "quic");
        assert_eq!(quic_summary.encryption, EncryptionState::Encrypted);
        assert_eq!(quic_summary.basis, "quic-long-header");

        let mut dns_query = vec![0x12, 0x34, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        dns_query.extend_from_slice(&[7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 0, 0, 1, 0, 1]);
        let mut eth = vec![0u8; 14];
        eth[12..14].copy_from_slice(&0x0800u16.to_be_bytes());
        eth.extend_from_slice(&ipv4_udp(50003, 5353, &dns_query));
        let dns_summary = classify_frame(1, &eth);
        assert_eq!(dns_summary.protocol, "dns");
        assert_eq!(dns_summary.encryption, EncryptionState::Plaintext);
        assert_eq!(dns_summary.basis, "dns-wire-header");
    }
}
