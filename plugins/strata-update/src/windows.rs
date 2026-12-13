//! Windows 10/11 x64 只读更新观测：CBS KB、可选功能、驱动包、WU 错误、待重启与更新缓存占用。
//!
//! 绝不触发 Windows Update 扫描/下载/安装，绝不修改注册表或删除缓存文件。

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GetLastError};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, GetCompressedFileSizeW, INVALID_FILE_SIZE,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};

use crate::model::{
    CacheLocation, MAX_CACHE_DEPTH, MAX_CACHE_FILES, MAX_ITEMS, UpdateItem, sanitize,
};
use crate::platform::OsUpdateSnapshot;

const MAX_CBS_SCAN: u32 = 400;
const MAX_DRIVER_SCAN: u32 = 96;
const STAGE_BUDGET: Duration = Duration::from_millis(350);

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

fn wide_path_null(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn open_hklm(subkey: &str) -> Option<RegKey> {
    let wide = wide_null(subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide.as_ptr(), 0, KEY_READ, &mut handle) };
    if status == ERROR_SUCCESS && !handle.is_null() {
        Some(RegKey(handle))
    } else {
        None
    }
}

fn read_reg_string(key: HKEY, name: &str) -> Option<String> {
    let wide_name = wide_null(name);
    let mut value_type = 0u32;
    let mut bytes = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS || bytes == 0 || bytes > 4096 {
        return None;
    }
    if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let status = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            buf.as_mut_ptr().cast::<u8>(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn read_reg_dword(key: HKEY, name: &str) -> Option<u32> {
    let wide_name = wide_null(name);
    let mut value_type = 0u32;
    let mut data = 0u32;
    let mut bytes = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            (&mut data as *mut u32).cast::<u8>(),
            &mut bytes,
        )
    };
    if status == ERROR_SUCCESS && value_type == REG_DWORD && bytes == 4 {
        Some(data)
    } else {
        None
    }
}

fn has_nonempty_multi_sz(key: HKEY, name: &str) -> bool {
    let wide_name = wide_null(name);
    let mut value_type = 0u32;
    let mut bytes = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    status == ERROR_SUCCESS && value_type == REG_MULTI_SZ && bytes > 4
}

fn extract_kb_token(name: &str) -> Option<String> {
    let upper = name.to_ascii_uppercase();
    let idx = upper.find("KB")?;
    let digits: String = upper[idx + 2..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() >= 6 && digits.len() <= 8 {
        Some(format!("KB{digits}"))
    } else {
        None
    }
}

fn cbs_state_label(code: u32) -> &'static str {
    match code {
        0x70 | 0x50 => "installed",
        0x40 => "staged",
        0x60 => "superseded",
        0x00 => "absent",
        0x20 => "uninstall_pending",
        0x30 => "install_pending",
        _ => "other",
    }
}

fn scan_cbs_packages(items: &mut Vec<UpdateItem>, partial: &mut bool) {
    let subkey = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\Packages";
    let Some(parent) = open_hklm(subkey) else {
        *partial = true;
        return;
    };
    let mut index = 0u32;
    let mut name_buf = vec![0u16; 256];
    let mut seen_kbs = std::collections::HashSet::new();
    let mut feature_count = 0usize;

    let started = Instant::now();
    while index < MAX_CBS_SCAN && items.len() < MAX_ITEMS {
        if started.elapsed() >= STAGE_BUDGET {
            *partial = true;
            break;
        }
        let mut name_len = name_buf.len() as u32;
        let status = unsafe {
            RegEnumKeyExW(
                parent.0,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        index += 1;
        let pkg = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let kb_match = extract_kb_token(&pkg);
        let is_feature = kb_match.is_none()
            && feature_count < 32
            && (pkg.contains("Feature") || pkg.contains("Capability") || pkg.contains("FOD"));
        if kb_match.is_none() && !is_feature {
            continue;
        }
        let state = open_hklm(&format!("{subkey}\\{pkg}"))
            .and_then(|k| read_reg_dword(k.0, "CurrentState"))
            .map(cbs_state_label)
            .unwrap_or("unknown");

        if let Some(kb) = kb_match {
            if seen_kbs.insert(kb.clone()) {
                let ver = pkg.split('~').last().unwrap_or("").to_owned();
                items.push(UpdateItem {
                    kind: "kb".to_owned(),
                    id: kb.clone(),
                    title: sanitize(&kb, 48),
                    state: state.to_owned(),
                    version: sanitize(&ver, 32),
                    detail: sanitize(&pkg, 96),
                });
            }
        } else if is_feature {
            feature_count += 1;
            let short = pkg.split('~').next().unwrap_or(&pkg);
            let ver = pkg.split('~').last().unwrap_or("");
            items.push(UpdateItem {
                kind: "feature".to_owned(),
                id: sanitize(short, 64),
                title: sanitize(short, 64),
                state: state.to_owned(),
                version: sanitize(ver, 32),
                detail: "cbs_feature".to_owned(),
            });
        }
    }
    if index >= MAX_CBS_SCAN {
        *partial = true;
    }
}

fn scan_wu_results_and_errors(items: &mut Vec<UpdateItem>) {
    for stage in ["Detect", "Download", "Install"] {
        let subkey = format!(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\Results\{stage}"
        );
        let Some(key) = open_hklm(&subkey) else {
            continue;
        };
        let last_err = read_reg_dword(key.0, "LastError").unwrap_or(0);
        let last_ok = read_reg_string(key.0, "LastSuccessTime").unwrap_or_default();
        if last_err != 0 && items.len() < MAX_ITEMS {
            items.push(UpdateItem {
                kind: "error".to_owned(),
                id: format!("wu-{}-0x{:08x}", stage.to_ascii_lowercase(), last_err),
                title: format!("WindowsUpdate {stage} error"),
                state: "error".to_owned(),
                version: format!("0x{last_err:08X}"),
                detail: sanitize(&format!("last_ok={last_ok}"), 80),
            });
        }
    }
}

fn scan_driver_packages(items: &mut Vec<UpdateItem>, partial: &mut bool) {
    let subkey = r"SYSTEM\CurrentControlSet\Control\Class";
    let Some(parent) = open_hklm(subkey) else {
        return;
    };
    let mut cls_idx = 0u32;
    let mut cls_buf = vec![0u16; 128];
    let mut drv_count = 0u32;
    let started = Instant::now();
    while cls_idx < 48 && drv_count < MAX_DRIVER_SCAN && items.len() < MAX_ITEMS {
        if started.elapsed() >= STAGE_BUDGET {
            *partial = true;
            break;
        }
        let mut cls_len = cls_buf.len() as u32;
        let st = unsafe {
            RegEnumKeyExW(
                parent.0,
                cls_idx,
                cls_buf.as_mut_ptr(),
                &mut cls_len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st != ERROR_SUCCESS {
            break;
        }
        cls_idx += 1;
        let cls_name = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
        let cls_path = format!("{subkey}\\{cls_name}");
        let Some(cls_key) = open_hklm(&cls_path) else {
            continue;
        };
        let mut inst_idx = 0u32;
        let mut inst_buf = vec![0u16; 64];
        while inst_idx < 16 && drv_count < MAX_DRIVER_SCAN && items.len() < MAX_ITEMS {
            let mut inst_len = inst_buf.len() as u32;
            let ist = unsafe {
                RegEnumKeyExW(
                    cls_key.0,
                    inst_idx,
                    inst_buf.as_mut_ptr(),
                    &mut inst_len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if ist != ERROR_SUCCESS {
                break;
            }
            inst_idx += 1;
            let inst_name = String::from_utf16_lossy(&inst_buf[..inst_len as usize]);
            if !inst_name.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Some(dev_key) = open_hklm(&format!("{cls_path}\\{inst_name}")) else {
                continue;
            };
            let Some(desc) = read_reg_string(dev_key.0, "DriverDesc") else {
                continue;
            };
            let ver = read_reg_string(dev_key.0, "DriverVersion").unwrap_or_default();
            let provider = read_reg_string(dev_key.0, "ProviderName").unwrap_or_default();
            let inf = read_reg_string(dev_key.0, "InfPath").unwrap_or_default();
            drv_count += 1;
            items.push(UpdateItem {
                kind: "driver".to_owned(),
                id: sanitize(&format!("{cls_name}/{inst_name}"), 64),
                title: sanitize(&desc, 64),
                state: "installed".to_owned(),
                version: sanitize(&ver, 32),
                detail: sanitize(&format!("{provider} {inf}"), 80),
            });
        }
    }
    if drv_count >= MAX_DRIVER_SCAN {
        *partial = true;
    }
}

fn check_pending_reboot() -> Vec<String> {
    let mut reasons = Vec::new();
    if open_hklm(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending").is_some() {
        reasons.push("cbs_reboot_pending".to_owned());
    }
    if open_hklm(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired").is_some() {
        reasons.push("wu_reboot_required".to_owned());
    }
    if let Some(sm) = open_hklm(r"SYSTEM\CurrentControlSet\Control\Session Manager") {
        if has_nonempty_multi_sz(sm.0, "PendingFileRenameOperations") {
            reasons.push("pending_file_rename".to_owned());
        }
    }
    reasons
}

pub fn measure_cache_dir(label: &str, path: &Path) -> CacheLocation {
    let path_str = sanitize(&path.to_string_lossy(), 200);
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return CacheLocation {
                label: sanitize(label, 48),
                path: path_str,
                status: "missing".to_owned(),
                logical: 0,
                actual: 0,
                files: 0,
                inaccessible: 0,
            };
        }
        Err(_) => {
            return CacheLocation {
                label: sanitize(label, 48),
                path: path_str,
                status: "inaccessible".to_owned(),
                logical: 0,
                actual: 0,
                files: 0,
                inaccessible: 1,
            };
        }
    };
    if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || !meta.is_dir() {
        return CacheLocation {
            label: sanitize(label, 48),
            path: path_str,
            status: "inaccessible".to_owned(),
            logical: 0,
            actual: 0,
            files: 0,
            inaccessible: 1,
        };
    }
    let mut logical = 0u64;
    let mut actual = 0u64;
    let mut files = 0u32;
    let mut inaccessible = 0u32;
    let deadline = Instant::now() + STAGE_BUDGET;
    walk_cache(
        path,
        0,
        deadline,
        &mut logical,
        &mut actual,
        &mut files,
        &mut inaccessible,
    );
    CacheLocation {
        label: sanitize(label, 48),
        path: path_str,
        status: "ok".to_owned(),
        logical,
        actual,
        files,
        inaccessible,
    }
}

fn walk_cache(
    dir: &Path,
    depth: usize,
    deadline: Instant,
    logical: &mut u64,
    actual: &mut u64,
    files: &mut u32,
    inaccessible: &mut u32,
) {
    if depth > MAX_CACHE_DEPTH
        || (*files as usize) >= MAX_CACHE_FILES
        || Instant::now() >= deadline
    {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        *inaccessible = inaccessible.saturating_add(1);
        return;
    };
    for entry in entries.flatten() {
        if (*files as usize) >= MAX_CACHE_FILES || Instant::now() >= deadline {
            return;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            *inaccessible = inaccessible.saturating_add(1);
            continue;
        };
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_cache(&path, depth + 1, deadline, logical, actual, files, inaccessible);
        } else if meta.is_file() {
            let log = meta.len();
            let wide = wide_path_null(&path);
            let mut high = 0u32;
            let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
            let act = if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != ERROR_SUCCESS {
                log
            } else {
                (u64::from(high) << 32) | u64::from(low)
            };
            *logical = logical.saturating_add(log);
            *actual = actual.saturating_add(act);
            *files = files.saturating_add(1);
        }
    }
}

pub fn capture_os_updates(include_os: bool, extra_cache_dirs: &[PathBuf]) -> OsUpdateSnapshot {
    let mut snap = OsUpdateSnapshot {
        source: "windows_cbs+wu+drivers",
        ..Default::default()
    };
    if include_os {
        scan_cbs_packages(&mut snap.items, &mut snap.partial);
        scan_wu_results_and_errors(&mut snap.items);
        scan_driver_packages(&mut snap.items, &mut snap.partial);
        snap.reboot_reasons = check_pending_reboot();
        snap.reboot_pending = !snap.reboot_reasons.is_empty();

        let sys_root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        snap.caches.push(measure_cache_dir(
            "wu_download",
            &sys_root.join("SoftwareDistribution").join("Download"),
        ));
        snap.caches.push(measure_cache_dir(
            "winsxs_temp",
            &sys_root.join("WinSxS").join("Temp"),
        ));
    }
    for (idx, dir) in extra_cache_dirs.iter().enumerate() {
        snap.caches
            .push(measure_cache_dir(&format!("authorized_{idx}"), dir));
    }
    snap
}
