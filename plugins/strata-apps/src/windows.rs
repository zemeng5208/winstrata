//! Windows 10/11 x64 只读软件清单、注册表卸载项、Shell 关联与精确磁盘占用（硬链接/稀疏文件）采集。

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GetLastError, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, GetCompressedFileSizeW, GetFileInformationByHandle, INVALID_FILE_SIZE,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};

use crate::model::{ArtifactRecord, RegistryAppEntry, sanitize};
use crate::platform::{FileMetrics, normalize_cmp, system_time_ns};

const MAX_REG_KEYS: usize = 512;
const MAX_MSIX_KEYS: usize = 128;
const MAX_SHELL_KEYS: usize = 128;

pub fn source_label() -> &'static str {
    "windows_registry+fs+proc"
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

fn open_attributes(path: &Path) -> io::Result<fs::File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

// 只对已经打开的普通文件查询分配空间，不能用文件长度填补查询失败。
pub fn running_file_sizes(path: &Path) -> io::Result<(u64, Option<u64>)> {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_STANDARD_INFO, FileStandardInfo, GetFileInformationByHandleEx,
    };
    let file = open_attributes(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: 查询期间文件句柄有效，缓冲区与 FileStandardInfo 要求的结构和长度一致。
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle() as HANDLE,
            FileStandardInfo,
            (&mut info as *mut FILE_STANDARD_INFO).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Ok((meta.len(), None));
    }
    let length = u64::try_from(info.EndOfFile).map_err(|_| io::ErrorKind::InvalidData)?;
    Ok((length, u64::try_from(info.AllocationSize).ok()))
}

pub fn file_metrics(path: &Path) -> io::Result<FileMetrics> {
    let meta = fs::symlink_metadata(path)?;
    let attrs = meta.file_attributes();
    let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || meta.file_type().is_symlink();
    let mtime_ns = meta.modified().map(system_time_ns).unwrap_or(0);
    if is_reparse || !meta.is_file() {
        return Ok(FileMetrics {
            logical: 0,
            actual: 0,
            mtime_ns,
            file_id: (0, 0),
            links: 1,
            is_reparse_or_symlink: is_reparse,
            is_file: meta.is_file(),
            is_dir: meta.is_dir(),
        });
    }

    let mut logical = meta.len();
    let mut file_id = (0u64, 0u128);
    let mut links = 1u32;

    if let Ok(file) = open_attributes(path) {
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as HANDLE, &mut info) };
        if ok != 0 {
            logical = (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow);
            let idx = (u128::from(info.nFileIndexHigh) << 32) | u128::from(info.nFileIndexLow);
            file_id = (u64::from(info.dwVolumeSerialNumber), idx);
            links = info.nNumberOfLinks.max(1);
        }
    }

    let wide = wide_path_null(path);
    let mut high = 0u32;
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    let actual = if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != ERROR_SUCCESS {
        logical
    } else {
        (u64::from(high) << 32) | u64::from(low)
    };

    Ok(FileMetrics {
        logical,
        actual,
        mtime_ns,
        file_id,
        links,
        is_reparse_or_symlink: false,
        is_file: true,
        is_dir: false,
    })
}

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

fn infer_installer_kind(
    windows_installer: Option<u32>,
    uninstall: &str,
    install_loc: &str,
) -> String {
    let lower_u = uninstall.to_ascii_lowercase();
    let lower_l = install_loc.to_ascii_lowercase();
    if windows_installer == Some(1) || lower_u.contains("msiexec") {
        "msi".to_owned()
    } else if lower_l.contains("\\windowsapps\\") {
        "msix".to_owned()
    } else if lower_u.contains(".ps1") || lower_u.contains(".bat") || lower_u.contains(".cmd") {
        "scripted".to_owned()
    } else if lower_u.contains(".exe") {
        "exe".to_owned()
    } else {
        "unknown".to_owned()
    }
}

fn scan_uninstall_hive(
    root: HKEY,
    hive_name: &str,
    subkey: &str,
    out: &mut Vec<RegistryAppEntry>,
    partial: &mut bool,
) {
    let Some(parent) = open_key(root, subkey) else {
        return;
    };
    let mut index = 0u32;
    let mut name_buf = vec![0u16; 256];
    loop {
        if out.len() >= MAX_REG_KEYS {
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
        index = index.saturating_add(1);
        let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let full_sub = format!("{subkey}\\{sub_name}");
        let Some(child) = open_key(root, &full_sub) else {
            continue;
        };
        let Some(display_name) = read_reg_string(child.0, "DisplayName") else {
            continue;
        };
        let version = read_reg_string(child.0, "DisplayVersion").unwrap_or_default();
        let publisher = read_reg_string(child.0, "Publisher").unwrap_or_default();
        let install_location = read_reg_string(child.0, "InstallLocation").unwrap_or_default();
        let uninstall_string = read_reg_string(child.0, "UninstallString")
            .or_else(|| read_reg_string(child.0, "QuietUninstallString"))
            .unwrap_or_default();
        let display_icon = read_reg_string(child.0, "DisplayIcon").unwrap_or_default();
        let install_date = read_reg_string(child.0, "InstallDate").unwrap_or_default();
        let win_inst = read_reg_dword(child.0, "WindowsInstaller");
        let sys_comp = read_reg_dword(child.0, "SystemComponent") == Some(1);
        let estimated_kb = u64::from(read_reg_dword(child.0, "EstimatedSize").unwrap_or(0));
        let installer_kind = infer_installer_kind(win_inst, &uninstall_string, &install_location);
        out.push(RegistryAppEntry {
            key_id: sanitize(&format!("{hive_name}\\{sub_name}"), 160),
            name: sanitize(&display_name, 120),
            version: sanitize(&version, 64),
            publisher: sanitize(&publisher, 96),
            install_location: sanitize(&install_location, 260),
            uninstall_string: sanitize(&uninstall_string, 260),
            display_icon: sanitize(&display_icon, 260),
            installer_kind,
            install_date: sanitize(&install_date, 32),
            system_component: sys_comp,
            estimated_kb,
        });
    }
}

fn scan_msix_packages(out: &mut Vec<RegistryAppEntry>, partial: &mut bool) {
    let subkey = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    let Some(parent) = open_key(HKEY_CURRENT_USER, subkey) else {
        return;
    };
    let mut index = 0u32;
    let mut name_buf = vec![0u16; 256];
    let mut seen = 0usize;
    loop {
        if seen >= MAX_MSIX_KEYS || out.len() >= MAX_REG_KEYS {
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
        index = index.saturating_add(1);
        let pkg = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let Some(child) = open_key(HKEY_CURRENT_USER, &format!("{subkey}\\{pkg}")) else {
            continue;
        };
        let root_folder = read_reg_string(child.0, "PackageRootFolder").unwrap_or_default();
        if root_folder.is_empty() {
            continue;
        }
        let display = read_reg_string(child.0, "DisplayName")
            .filter(|v| !v.starts_with("@{"))
            .unwrap_or_else(|| pkg.split('_').next().unwrap_or(&pkg).to_owned());
        let ver = pkg.split('_').nth(1).unwrap_or("").to_owned();
        seen += 1;
        out.push(RegistryAppEntry {
            key_id: sanitize(&format!("MSIX\\{pkg}"), 160),
            name: sanitize(&display, 120),
            version: sanitize(&ver, 64),
            publisher: String::new(),
            install_location: sanitize(&root_folder, 260),
            uninstall_string: String::new(),
            display_icon: String::new(),
            installer_kind: "msix".to_owned(),
            install_date: String::new(),
            system_component: root_folder.to_ascii_lowercase().contains("\\systemapps\\"),
            estimated_kb: 0,
        });
    }
}

pub fn os_installed_apps() -> (Vec<RegistryAppEntry>, bool) {
    let mut entries = Vec::new();
    let mut partial = false;
    scan_uninstall_hive(
        HKEY_CURRENT_USER,
        "HKCU\\Uninstall",
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut entries,
        &mut partial,
    );
    scan_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        "HKLM\\Uninstall",
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut entries,
        &mut partial,
    );
    scan_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        "HKLM\\WOW6432\\Uninstall",
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut entries,
        &mut partial,
    );
    scan_msix_packages(&mut entries, &mut partial);
    (entries, partial)
}

pub fn shell_integration_hints(install_roots: &[String]) -> Vec<ArtifactRecord> {
    if install_roots.is_empty() {
        return Vec::new();
    }
    let normalized_roots: Vec<String> = install_roots
        .iter()
        .map(|r| normalize_cmp(r))
        .filter(|r| r.len() >= 4)
        .collect();
    if normalized_roots.is_empty() {
        return Vec::new();
    }
    let Some(classes) = open_key(HKEY_CURRENT_USER, r"Software\Classes") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut index = 0u32;
    let mut name_buf = vec![0u16; 160];
    while index < MAX_SHELL_KEYS as u32 && out.len() < 32 {
        let mut name_len = name_buf.len() as u32;
        let status = unsafe {
            RegEnumKeyExW(
                classes.0,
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
        let prog_id = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let cmd_path = format!(r"Software\Classes\{prog_id}\shell\open\command");
        let Some(cmd_key) = open_key(HKEY_CURRENT_USER, &cmd_path) else {
            continue;
        };
        let Some(cmd_val) = read_reg_string(cmd_key.0, "") else {
            continue;
        };
        let cmd_norm = normalize_cmp(&cmd_val);
        if normalized_roots.iter().any(|root| cmd_norm.contains(root)) {
            out.push(ArtifactRecord {
                kind: "shell".to_owned(),
                location: sanitize(&format!("HKCU\\Software\\Classes\\{prog_id}"), 120),
                ownership: "dedicated".to_owned(),
                confidence: "high".to_owned(),
                detail: sanitize(&cmd_val, 140),
            });
        }
    }
    out
}

pub fn is_executable_file(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "exe" | "msi" | "msix" | "bat" | "cmd" | "ps1" | "com"
            )
        })
}

pub fn is_system_path(path: &str) -> bool {
    let norm = normalize_cmp(path);
    norm.starts_with(r"c:\windows\")
        || norm.contains(r"\windows\system32")
        || norm.contains(r"\windows\syswow64")
        || norm.contains(r"\windows\systemapps")
}
