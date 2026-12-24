//! Linux 只读技术储备（AG-65）：诚实标注 Windows 专用安全源不受支持，保留真实只读权限/证书/TPM/SecureBoot 观测。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::model::{SecurityItem, sanitize};
use crate::platform::OsSecuritySnapshot;

pub fn capture_security(include_os: bool, audit_paths: &[PathBuf]) -> OsSecuritySnapshot {
    let elevated = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|txt| {
            txt.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(2))
                .map(|euid| euid == "0")
        });

    let mut snap = OsSecuritySnapshot {
        source: "linux_reserve",
        elevated: elevated == Some(true),
        items: Vec::new(),
        partial: elevated.is_none(),
    };

    if include_os {
        snap.items.push(SecurityItem {
            kind: "posture".to_owned(),
            id: "elevation".to_owned(),
            title: "Process Elevation".to_owned(),
            state: match elevated { Some(true) => "elevated", Some(false) => "ordinary", None => "inaccessible" }.to_owned(),
            detail: "procfs_euid".to_owned(),
        });
        for (id, title) in [
            ("defender-rtp", "Windows Defender Real-Time Protection"),
            ("firewall-public", "Windows Firewall (public)"),
            ("uac-enable-lua", "UAC EnableLUA"),
            ("bitlocker", "BitLocker Boot Volume Status"),
        ] {
            snap.items.push(SecurityItem {
                kind: "posture".to_owned(),
                id: id.to_owned(),
                title: title.to_owned(),
                state: "unsupported".to_owned(),
                detail: "windows_only".to_owned(),
            });
        }
        let tpm = match (Path::new("/dev/tpmrm0").try_exists(), Path::new("/dev/tpm0").try_exists()) {
            (Ok(true), _) | (_, Ok(true)) => "present",
            (Ok(false), Ok(false)) => "absent",
            _ => { snap.partial = true; "inaccessible" }
        };
        snap.items.push(SecurityItem {
            kind: "posture".to_owned(),
            id: "tpm".to_owned(),
            title: "Trusted Platform Module (TPM)".to_owned(),
            state: tpm.to_owned(),
            detail: "dev_tpm".to_owned(),
        });
        let mut cert_count = 0;
        let mut complete = true;
        if let Ok(entries) = fs::read_dir("/etc/ssl/certs") {
            for entry in entries {
                if entry.is_err() || cert_count >= 512 {
                    complete = false;
                    break;
                }
                cert_count += 1;
            }
        } else {
            complete = false;
        }
        snap.partial |= !complete;
        snap.items.push(SecurityItem {
            kind: "cert".to_owned(),
            id: "store-linux-certs".to_owned(),
            title: "System SSL Certificates".to_owned(),
            state: if cert_count > 0 { "present" } else if complete { "absent" } else { "inaccessible" }.to_owned(),
            detail: format!("count={cert_count}{}", if complete { "" } else { " partial" }),
        });
    }

    for path in audit_paths {
        let pstr = sanitize(&path.to_string_lossy(), 120);
        let id = format!(
            "acl-{}",
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("target")
                .to_ascii_lowercase()
        );
        match fs::symlink_metadata(path) {
            Ok(meta) => {
                let mode = meta.mode() & 0o7777;
                let ro = (mode & 0o222) == 0;
                snap.items.push(SecurityItem {
                    kind: "acl".to_owned(),
                    id: sanitize(&id, 48),
                    title: pstr,
                    state: if ro { "readonly" } else { "writable" }.to_owned(),
                    detail: format!("mode=0o{mode:04o} uid={}", meta.uid()),
                });
            }
            Err(_) => {
                snap.items.push(SecurityItem {
                    kind: "acl".to_owned(),
                    id: sanitize(&id, 48),
                    title: pstr,
                    state: "inaccessible".to_owned(),
                    detail: "metadata_unavailable".to_owned(),
                });
            }
        }
    }

    snap
}
