use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Value, json};
use winstrata_core::{file_identity, sha256_reader};

#[derive(Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Stamp {
    volume: u64,
    file_id: String,
    bytes: u64,
    changed: String,
    modified: String,
}

#[derive(Clone)]
pub(crate) struct Cached {
    stamp: Stamp,
    digest: String,
}

#[derive(Debug)]
pub(crate) struct Failure(pub &'static str);

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        let code = match error.kind() {
            io::ErrorKind::NotFound => "missing",
            io::ErrorKind::PermissionDenied => "permission_denied",
            _ => "unavailable",
        };
        Self(code)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut text, "{byte:02x}").expect("string");
    }
    text
}

pub(crate) fn open(path: &Path) -> Result<File, Failure> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        options
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() || resolved(&file)? != path {
        return Err(Failure("changed_during_inspection"));
    }
    Ok(file)
}

#[cfg(target_os = "linux")]
fn resolved(file: &File) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;
    std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

#[cfg(windows)]
fn resolved(file: &File) -> io::Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut name = vec![0u16; 32768];
    // 只使用实际文件句柄返回的最终路径，拒绝父目录在授权后被替换的情况。
    let n = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            name.as_mut_ptr(),
            name.len() as u32,
            0,
        )
    } as usize;
    if n == 0 || n >= name.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(OsString::from_wide(&name[..n])))
}

fn stamp(file: &File) -> io::Result<Stamp> {
    let ((volume, id), _) = file_identity(file)?;
    let meta = file.metadata()?;
    #[cfg(windows)]
    let (changed, modified) = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_BASIC_INFO, FileBasicInfo, GetFileInformationByHandleEx,
        };
        let mut info = FILE_BASIC_INFO::default();
        // 两个时间戳均从已固定的同一文件取得，不以路径的最后写入时间作为唯一标识。
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileBasicInfo,
                (&mut info as *mut FILE_BASIC_INFO).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        (info.ChangeTime.to_string(), info.LastWriteTime.to_string())
    };
    #[cfg(target_os = "linux")]
    let (changed, modified) = {
        use std::os::unix::fs::MetadataExt;
        (
            format!("{}:{}", meta.ctime(), meta.ctime_nsec()),
            format!("{}:{}", meta.mtime(), meta.mtime_nsec()),
        )
    };
    Ok(Stamp {
        volume,
        file_id: format!("{id:032x}"),
        bytes: meta.len(),
        changed,
        modified,
    })
}

struct Cancellable<'a> {
    file: &'a mut File,
    stop: &'a AtomicBool,
}

impl Read for Cancellable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Acquire) {
            return Err(io::Error::other("inspection cancelled"));
        }
        self.file.read(buf)
    }
}

pub(crate) fn inspect(
    path: &Path,
    mut file: File,
    cached: Option<Cached>,
    stop: &AtomicBool,
) -> Result<(Value, Cached), Failure> {
    let stamp_before = stamp(&file)?;
    let matching = cached.filter(|c| c.stamp == stamp_before && c.stamp.changed != "0");
    let reused = matching.is_some();
    let digest = match matching {
        Some(c) => c.digest,
        None => hex(&sha256_reader(Cancellable {
            file: &mut file,
            stop,
        })?),
    };
    if stop.load(Ordering::Acquire) {
        return Err(Failure("cancelled"));
    }
    #[cfg(windows)]
    let (signature, origin) = (
        crate::windows::signature(path, &mut file),
        crate::windows::zone(path, &file),
    );
    #[cfg(target_os = "linux")]
    let (signature, origin) = (
        json!({"source":"unavailable","status":"unsupported","publisher":null,"chain":[],"revocation":{"status":"unavailable"}}),
        json!({"status":"unsupported"}),
    );
    if stop.load(Ordering::Acquire) {
        return Err(Failure("cancelled"));
    }
    // 同时比较持有对象与当前路径。变更中的证据不会进入缓存或历史。
    if stamp(&file)? != stamp_before
        || open(path).and_then(|f| Ok(stamp(&f)?)).ok().as_ref() != Some(&stamp_before)
    {
        return Err(Failure("changed_during_inspection"));
    }
    let observed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Failure("unavailable"))?
        .as_nanos()
        .to_string();
    let result = json!({"state":"complete","identity":stamp_before,"sha256":digest,"hash_reused":reused,
        "signature":signature,"zone":origin,"observed_unix_ns":observed});
    Ok((
        result,
        Cached {
            stamp: stamp_before,
            digest,
        },
    ))
}
