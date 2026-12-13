//! Windows 10/11 x64 只读安全姿态、Defender、防火墙、UAC、提权、Secure Boot、TPM、BitLocker、证书与权限观测。

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SYSTEM,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::model::{MAX_ITEMS, SecurityItem, sanitize};
use crate::platform::OsSecuritySnapshot;

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }
}

fn wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn open_key(root: HKEY, subkey: &str) -> Option<RegKey> {
    let wide = wide_null(subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(root, wide.as_ptr(), 0, KEY_READ, &mut handle) };
    if status == ERROR_SUCCESS && !handle.is_null() {
        Some(RegKey(handle))
    } else {
        None
    }
}

fn read_dword(key: HKEY, name: &str) -> Option<u32> {
    let wide_name = wide_null(name);
    let mut ty = 0u32;
    let mut val = 0u32;
    let mut bytes = std::mem::size_of::<u32>() as u32;
    let st = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            (&mut val as *mut u32).cast::<u8>(),
            &mut bytes,
        )
    };
    if st == ERROR_SUCCESS && ty == REG_DWORD && bytes == 4 {
        Some(val)
    } else {
        None
    }
}

fn read_string(key: HKEY, name: &str) -> Option<String> {
    let wide_name = wide_null(name);
    let mut ty = 0u32;
    let mut bytes = 0u32;
    let st = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    if st != ERROR_SUCCESS || bytes == 0 || bytes > 2048 || (ty != REG_SZ && ty != REG_EXPAND_SZ) {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let st = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr().cast::<u8>(),
            &mut bytes,
        )
    };
    if st != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).trim().to_owned())
}

fn is_elevated() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if ok == 0 || token.is_null() {
        return false;
    }
    let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut ret_len = 0u32;
    let res = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
    };
    unsafe {
        CloseHandle(token);
    }
    res != 0 && elev.TokenIsElevated != 0
}

fn enum_cert_store(
    root: HKEY,
    store_label: &str,
    subkey: &str,
    items: &mut Vec<SecurityItem>,
    partial: &mut bool,
) {
    let Some(key) = open_key(root, subkey) else {
        items.push(SecurityItem {
            kind: "cert".to_owned(),
            id: format!("store-{store_label}"),
            title: format!("Certificate store {store_label}"),
            state: "inaccessible".to_owned(),
            detail: "registry_key_unavailable".to_owned(),
        });
        return;
    };
    let mut idx = 0u32;
    let mut buf = vec![0u16; 128];
    let mut total = 0u32;
    let mut sample_thumbprints = Vec::new();
    while idx < 512 {
        let mut len = buf.len() as u32;
        let st = unsafe {
            RegEnumKeyExW(
                key.0,
                idx,
                buf.as_mut_ptr(),
                &mut len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st != ERROR_SUCCESS {
            break;
        }
        idx += 1;
        total += 1;
        if sample_thumbprints.len() < 4 {
            sample_thumbprints.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
    }
    if idx >= 512 {
        *partial = true;
    }
    items.push(SecurityItem {
        kind: "cert".to_owned(),
        id: format!("store-{store_label}"),
        title: format!("Certificate store {store_label}"),
        state: if total > 0 { "present" } else { "absent" }.to_owned(),
        detail: sanitize(
            &format!("count={total} sample={}", sample_thumbprints.join(",")),
            96,
        ),
    });
}

fn push_posture(items: &mut Vec<SecurityItem>, id: &str, title: &str, state: &str, detail: &str) {
    if items.len() < MAX_ITEMS {
        items.push(SecurityItem {
            kind: "posture".to_owned(),
            id: sanitize(id, 48),
            title: sanitize(title, 64),
            state: sanitize(state, 24),
            detail: sanitize(detail, 96),
        });
    }
}

fn push_policy(items: &mut Vec<SecurityItem>, id: &str, title: &str, state: &str, detail: &str) {
    if items.len() < MAX_ITEMS {
        items.push(SecurityItem {
            kind: "policy".to_owned(),
            id: sanitize(id, 48),
            title: sanitize(title, 64),
            state: sanitize(state, 24),
            detail: sanitize(detail, 96),
        });
    }
}

pub fn capture_security(include_os: bool, audit_paths: &[PathBuf]) -> OsSecuritySnapshot {
    let elevated = is_elevated();
    let mut snap = OsSecuritySnapshot {
        source: "windows_security_reg+token+fs",
        elevated,
        items: Vec::new(),
        partial: false,
    };

    if include_os {
        // 1. 当前进程提权状态
        push_posture(
            &mut snap.items,
            "elevation",
            "Process Elevation",
            if elevated { "elevated" } else { "ordinary" },
            "TokenElevation",
        );

        // 2. Windows Defender 实时保护与防篡改
        let rtp_state = open_key(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows Defender\Real-Time Protection",
        )
        .map(|k| match read_dword(k.0, "DisableRealtimeMonitoring") {
            Some(1) => ("disabled", "DisableRealtimeMonitoring=1"),
            Some(0) | None => ("enabled", "DisableRealtimeMonitoring=0/absent"),
            _ => ("restricted", "unrecognized_dword"),
        })
        .unwrap_or(("inaccessible", "key_denied_or_absent"));
        push_posture(
            &mut snap.items,
            "defender-rtp",
            "Windows Defender Real-Time Protection",
            rtp_state.0,
            rtp_state.1,
        );

        let tamper_state = open_key(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows Defender\Features",
        )
        .and_then(|k| read_dword(k.0, "TamperProtection"))
        .map(|v| if v == 5 { "enabled" } else { "disabled" })
        .unwrap_or("inaccessible");
        push_posture(
            &mut snap.items,
            "defender-tamper",
            "Defender Tamper Protection",
            tamper_state,
            "Defender\\Features\\TamperProtection",
        );

        // 3. Windows 防火墙三配置档
        for (prof, sub) in [
            ("domain", r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile"),
            ("private", r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile"),
            ("public", r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile"),
        ] {
            let st = open_key(HKEY_LOCAL_MACHINE, sub)
                .and_then(|k| read_dword(k.0, "EnableFirewall"))
                .map(|v| if v != 0 { "enabled" } else { "disabled" })
                .unwrap_or("inaccessible");
            push_posture(
                &mut snap.items,
                &format!("firewall-{prof}"),
                &format!("Windows Firewall ({prof})"),
                st,
                "EnableFirewall",
            );
        }

        // 4. UAC 与组/安全策略
        if let Some(sys_pol) = open_key(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
        ) {
            let lua = read_dword(sys_pol.0, "EnableLUA");
            let consent = read_dword(sys_pol.0, "ConsentPromptBehaviorAdmin");
            push_policy(
                &mut snap.items,
                "uac-enable-lua",
                "UAC EnableLUA",
                match lua {
                    Some(1) => "enabled",
                    Some(0) => "disabled",
                    _ => "inaccessible",
                },
                &format!("consent_admin={consent:?}"),
            );
        }
        if let Some(lsa) = open_key(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Lsa") {
            let ppl = read_dword(lsa.0, "RunAsPPL");
            let lm = read_dword(lsa.0, "LmCompatibilityLevel");
            push_policy(
                &mut snap.items,
                "lsa-protection",
                "LSA Protection & Auth Level",
                match ppl {
                    Some(1) | Some(2) => "enabled",
                    Some(0) => "disabled",
                    _ => "absent",
                },
                &format!("RunAsPPL={ppl:?} LmCompat={lm:?}"),
            );
        }

        // 5. Secure Boot / TPM / BitLocker（无提权时诚实报告 inaccessible）
        let sb_state = open_key(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\SecureBoot\State",
        )
        .and_then(|k| read_dword(k.0, "UEFISecureBootEnabled"))
        .map(|v| if v == 1 { "enabled" } else { "disabled" })
        .unwrap_or("inaccessible");
        push_posture(
            &mut snap.items,
            "secure-boot",
            "UEFI Secure Boot",
            sb_state,
            "Control\\SecureBoot\\State",
        );

        let tpm_info = open_key(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Services\TPM")
            .and_then(|k| read_dword(k.0, "Start"))
            .map(|start| {
                let ver = open_key(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Tpm")
                    .and_then(|tk| read_string(tk.0, "SpecVersion"))
                    .unwrap_or_else(|| "unknown".to_owned());
                ("present", format!("service_start={start} spec={ver}"))
            })
            .unwrap_or(("absent", "tpm_service_absent".to_owned()));
        push_posture(
            &mut snap.items,
            "tpm",
            "Trusted Platform Module (TPM)",
            tpm_info.0,
            &tpm_info.1,
        );

        let bl_state = open_key(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\BitLockerStatus",
        )
        .and_then(|k| read_dword(k.0, "BootStatus"))
        .map(|v| {
            if v != 0 {
                ("enabled", format!("BootStatus={v}"))
            } else {
                ("disabled", "BootStatus=0".to_owned())
            }
        })
        .unwrap_or(("inaccessible", "requires_elevated_fve_or_absent".to_owned()));
        push_posture(
            &mut snap.items,
            "bitlocker",
            "BitLocker Boot Volume Status",
            bl_state.0,
            &bl_state.1,
        );

        // 6. 系统与用户受信任根/中间证书库（只读指纹计数）
        enum_cert_store(
            HKEY_LOCAL_MACHINE,
            "hklm-root",
            r"SOFTWARE\Microsoft\SystemCertificates\ROOT\Certificates",
            &mut snap.items,
            &mut snap.partial,
        );
        enum_cert_store(
            HKEY_LOCAL_MACHINE,
            "hklm-ca",
            r"SOFTWARE\Microsoft\SystemCertificates\CA\Certificates",
            &mut snap.items,
            &mut snap.partial,
        );
        enum_cert_store(
            HKEY_CURRENT_USER,
            "hkcu-root",
            r"SOFTWARE\Microsoft\SystemCertificates\ROOT\Certificates",
            &mut snap.items,
            &mut snap.partial,
        );
    }

    // 7. 已授权目标路径的只读属性/权限观测
    for path in audit_paths {
        let pstr = sanitize(&path.to_string_lossy(), 120);
        let id = format!(
            "acl-{}",
            path.file_name()
                .and_then(OsStr::to_str)
                .unwrap_or("target")
                .to_ascii_lowercase()
        );
        match fs::symlink_metadata(path) {
            Ok(meta) => {
                let attrs = meta.file_attributes();
                let ro = (attrs & FILE_ATTRIBUTE_READONLY) != 0;
                let hidden = (attrs & FILE_ATTRIBUTE_HIDDEN) != 0;
                let sys = (attrs & FILE_ATTRIBUTE_SYSTEM) != 0;
                let rep = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
                snap.items.push(SecurityItem {
                    kind: "acl".to_owned(),
                    id: sanitize(&id, 48),
                    title: pstr,
                    state: if rep {
                        "restricted"
                    } else if ro {
                        "readonly"
                    } else {
                        "writable"
                    }
                    .to_owned(),
                    detail: format!("attrs=0x{attrs:x} ro={ro} hid={hidden} sys={sys}"),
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
