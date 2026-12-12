//! Authenticode 使用本机目录库与证书缓存。所有校验绑定到已打开的成员文件。
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Cryptography::Catalog::*;
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW,
};
use windows_sys::Win32::Security::WinTrust::*;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

fn status(code: i32) -> &'static str {
    match code {
        0 => "verified",
        TRUST_E_BAD_DIGEST => "bad_digest",
        CERT_E_REVOKED | CRYPT_E_REVOKED => "revoked",
        CERT_E_EXPIRED => "expired",
        CERT_E_UNTRUSTEDROOT | TRUST_E_EXPLICIT_DISTRUST | TRUST_E_SUBJECT_NOT_TRUSTED => {
            "untrusted"
        }
        TRUST_E_NOSIGNATURE => "unsigned",
        TRUST_E_ACTION_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN | TRUST_E_SUBJECT_FORM_UNKNOWN => {
            "unsupported"
        }
        _ => "verification_failed",
    }
}

struct TrustState(WINTRUST_DATA);
impl TrustState {
    fn call(&mut self) -> i32 {
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // 联合体及其缓冲区由调用者持有，直到 CLOSE 完成。禁止 UI 和联网取证。
        unsafe {
            WinVerifyTrust(
                INVALID_HANDLE_VALUE,
                &mut action,
                (&mut self.0 as *mut WINTRUST_DATA).cast(),
            )
        }
    }
}
impl Drop for TrustState {
    fn drop(&mut self) {
        self.0.dwStateAction = WTD_STATEACTION_CLOSE;
        self.call();
    }
}

fn verify(choice: u32, subject: WINTRUST_DATA_0, source: &str) -> (i32, Value) {
    let mut state = TrustState(WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        dwUnionChoice: choice,
        Anonymous: subject,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
        ..Default::default()
    });
    let code = state.call();
    let (names, chain_count) = chain(&state);
    drop(state);
    let mut result = status(code);
    let revocation = if code == 0 {
        let mut cached = TrustState(WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            dwUnionChoice: choice,
            Anonymous: subject,
            dwStateAction: WTD_STATEACTION_VERIFY,
            fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
            ..Default::default()
        });
        let rc = cached.call();
        let label = match rc {
            0 => "checked_from_cache",
            CERT_E_REVOKED | CRYPT_E_REVOKED => {
                result = "revoked";
                "revoked"
            }
            _ => "unavailable",
        };
        json!({"status":label,"os_code":rc as u32})
    } else {
        json!({"status":"not_checked"})
    };
    (
        code,
        json!({"source":source,"status":result,"os_code":code as u32,"publisher":names.first().cloned().flatten(),
        "chain":names,"chain_count":chain_count,"revocation":revocation}),
    )
}

fn chain(state: &TrustState) -> (Vec<Option<String>>, u32) {
    let mut names = Vec::new();
    if state.0.hWVTStateData.is_null() {
        return (names, 0);
    }
    // 提供程序指针与证书均借自 WinTrust，必须在关闭状态前完成读取。
    unsafe {
        let data = WTHelperProvDataFromStateData(state.0.hWVTStateData);
        if data.is_null() {
            return (names, 0);
        }
        let signer = WTHelperGetProvSignerFromChain(data, 0, 0, 0);
        if signer.is_null() {
            return (names, 0);
        }
        let count = (*signer).csCertChain;
        for idx in 0..count.min(32) {
            let cert = WTHelperGetProvCertFromChain(signer, idx);
            let name = cert.as_ref().and_then(|cert| {
                if cert.pCert.is_null() {
                    return None;
                }
                let n = CertGetNameStringW(
                    cert.pCert,
                    CERT_NAME_SIMPLE_DISPLAY_TYPE,
                    0,
                    null(),
                    null_mut(),
                    0,
                );
                if !(2..=1024).contains(&n) {
                    return None;
                }
                let mut buf = vec![0u16; n as usize];
                let used = CertGetNameStringW(
                    cert.pCert,
                    CERT_NAME_SIMPLE_DISPLAY_TYPE,
                    0,
                    null(),
                    buf.as_mut_ptr(),
                    n,
                );
                (used == n).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
            });
            names.push(name);
        }
        (names, count)
    }
}

struct Admin(isize);
impl Drop for Admin {
    fn drop(&mut self) {
        unsafe { CryptCATAdminReleaseContext(self.0, 0) };
    }
}
struct Catalog<'a> {
    admin: &'a Admin,
    handle: isize,
}
impl Drop for Catalog<'_> {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe { CryptCATAdminReleaseCatalogContext(self.admin.0, self.handle, 0) };
        }
    }
}

fn catalog(file: &mut File, path: &[u16], algorithm: &str) -> io::Result<Option<Value>> {
    let mut handle = 0;
    let algorithm = wide(OsStr::new(algorithm));
    // 目录上下文与哈希都局限于这一次本地枚举。
    if unsafe { CryptCATAdminAcquireContext2(&mut handle, null(), algorithm.as_ptr(), null(), 0) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    let admin = Admin(handle);
    file.rewind()?;
    let mut n = 0;
    let raw = file.as_raw_handle();
    unsafe { CryptCATAdminCalcHashFromFileHandle2(admin.0, raw, &mut n, null_mut(), 0) };
    if n == 0 || n > 128 {
        return Err(io::Error::last_os_error());
    }
    let mut hash = vec![0u8; n as usize];
    if unsafe { CryptCATAdminCalcHashFromFileHandle2(admin.0, raw, &mut n, hash.as_mut_ptr(), 0) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    let tag = wide(OsStr::new(
        &crate::inspect::hex(&hash[..n as usize]).to_uppercase(),
    ));
    let mut entry = Catalog {
        admin: &admin,
        handle: 0,
    };
    let mut last = None;
    loop {
        let previous = if entry.handle == 0 {
            null_mut()
        } else {
            &mut entry.handle
        };
        // 继续枚举时系统接收上一个上下文。当提前返回时由 Catalog 释放当前项。
        entry.handle =
            unsafe { CryptCATAdminEnumCatalogFromHash(admin.0, hash.as_ptr(), n, 0, previous) };
        if entry.handle == 0 {
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
                return Ok(last);
            }
            return Err(err);
        }
        let mut info = CATALOG_INFO {
            cbStruct: size_of::<CATALOG_INFO>() as u32,
            ..Default::default()
        };
        if unsafe { CryptCATCatalogInfoFromContext(entry.handle, &mut info, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut member = WINTRUST_CATALOG_INFO {
            cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
            pcwszCatalogFilePath: info.wszCatalogFile.as_ptr(),
            pcwszMemberTag: tag.as_ptr(),
            pcwszMemberFilePath: path.as_ptr(),
            hMemberFile: raw,
            pbCalculatedFileHash: hash.as_mut_ptr(),
            cbCalculatedFileHash: n,
            hCatAdmin: admin.0,
            ..Default::default()
        };
        let (_, mut verdict) = verify(
            WTD_CHOICE_CATALOG,
            WINTRUST_DATA_0 {
                pCatalog: &mut member,
            },
            "catalog",
        );
        if verdict["status"] == "verified" {
            return Ok(Some(verdict));
        }
        if verdict["status"] == "unsigned" {
            verdict["status"] = json!("catalog_unverified");
        }
        last = Some(verdict);
    }
}

pub(crate) fn signature(path: &Path, file: &mut File) -> Value {
    let name = wide(path.as_os_str());
    if file.rewind().is_err() {
        return json!({"status":"unavailable","source":"unavailable"});
    }
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: name.as_ptr(),
        hFile: file.as_raw_handle(),
        ..Default::default()
    };
    let (code, mut embedded) = verify(
        WTD_CHOICE_FILE,
        WINTRUST_DATA_0 { pFile: &mut info },
        "embedded",
    );
    if code != TRUST_E_NOSIGNATURE && embedded["status"] != "unsupported" {
        return embedded;
    }
    let mut failed = None;
    let mut lookup_error = None;
    for algorithm in ["SHA256", "SHA1"] {
        match catalog(file, &name, algorithm) {
            Ok(Some(result)) if result["status"] == "verified" => return result,
            Ok(Some(result)) => failed = Some(result),
            Ok(None) => {}
            Err(err) => lookup_error = Some(err.raw_os_error()),
        }
    }
    if let Some(result) = failed {
        return result;
    }
    if let Some(error) = lookup_error {
        embedded["status"] = json!("unavailable");
        embedded["source"] = json!("catalog");
        embedded["catalog_error"] = json!(error);
    } else {
        embedded["source"] = json!(if code == TRUST_E_NOSIGNATURE {
            "none"
        } else {
            "unavailable"
        });
    }
    embedded
}

pub(crate) fn zone(path: &Path, base: &File) -> Value {
    let mut name = path.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    let stream = match File::open(&name) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return json!({"status":"absent"}),
        Err(_) => return json!({"status":"unavailable"}),
    };
    let id = winstrata_core::file_identity(base);
    if id.is_err() || winstrata_core::file_identity(&stream).ok() != id.ok() {
        return json!({"status":"unavailable"});
    }
    let mut bytes = Vec::new();
    if stream.take(16385).read_to_end(&mut bytes).is_err() || bytes.len() > 16384 {
        return json!({"status":"unavailable"});
    }
    let text = if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let (pairs, remainder) = rest.as_chunks::<2>();
        if !remainder.is_empty() {
            return json!({"status":"unavailable"});
        }
        char::decode_utf16(pairs.iter().copied().map(u16::from_le_bytes))
            .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let mut section = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[ZoneTransfer]");
        } else if section
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("ZoneId")
            && let Ok(id @ 0..=4) = value.trim().parse::<u8>()
        {
            return json!({"status":"observed","zone_id":id});
        }
    }
    json!({"status":"unavailable"})
}
