//! 启动项解析结果仅属于当前采样线程。每轮重新枚举并以读权限打开，未能确认身份时走原读取路径。

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO,
    FILE_NOTIFY_CHANGE_ATTRIBUTES,
    FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SECURITY, FILE_NOTIFY_CHANGE_SIZE, FileBasicInfo,
    FileIdInfo, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
    GetFileInformationByHandleEx,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

struct Watch {
    root: PathBuf,
    handle: HANDLE,
}

impl Watch {
    fn new(root: &Path, recursive: bool) -> Option<Self> {
        let mut path: Vec<u16> = root.as_os_str().encode_wide().collect();
        if path.contains(&0) {
            return None;
        }
        path.push(0);
        let mask = FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SECURITY
            | FILE_NOTIFY_CHANGE_CREATION
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_FILE_NAME;
        // SAFETY: 路径以 NUL 结尾，系统不保留缓冲。只有本对象负责关闭成功的通知句柄。
        let handle = unsafe { FindFirstChangeNotificationW(path.as_ptr(), recursive.into(), mask) };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return None;
        }
        Some(Self { root: root.to_owned(), handle })
    }

    fn changed(&self) -> Option<bool> {
        // SAFETY: 此处通知仍由当前线程持有，零等待，不阻塞采样。
        match unsafe { WaitForSingleObject(self.handle, 0) } {
            WAIT_TIMEOUT => Some(false),
            WAIT_OBJECT_0 => {
                // SAFETY: 只在收到本句柄的通知后重新布防。
                (unsafe { FindNextChangeNotification(self.handle) } != 0).then_some(true)
            }
            _ => None,
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: 不与其他线程共享，且未发起异步等待。
        unsafe { FindCloseChangeNotification(self.handle) };
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    volume: u64,
    id: [u8; 16],
    change: i64,
    modified: i64,
    len: u64,
}

fn stamp(file: &File, len: u64) -> Option<Stamp> {
    let mut id = FILE_ID_INFO::default();
    let mut basic = FILE_BASIC_INFO::default();
    let handle = file.as_raw_handle();
    // SAFETY: 两个输出缓冲均为对应的信息类，长度与类型一致，文件在调用期间保持打开。
    let ok = unsafe {
        GetFileInformationByHandleEx(
            handle, FileIdInfo, (&mut id as *mut FILE_ID_INFO).cast(), size_of::<FILE_ID_INFO>() as u32,
        ) != 0 && GetFileInformationByHandleEx(
            handle, FileBasicInfo, (&mut basic as *mut FILE_BASIC_INFO).cast(), size_of::<FILE_BASIC_INFO>() as u32,
        ) != 0
    };
    if !ok || basic.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || basic.ChangeTime <= 0 || basic.LastWriteTime <= 0
        || id.FileId.Identifier == [0; 16] || id.VolumeSerialNumber == 0
    {
        return None;
    }
    Some(Stamp {
        volume: id.VolumeSerialNumber,
        id: id.FileId.Identifier,
        change: basic.ChangeTime,
        modified: basic.LastWriteTime,
        len,
    })
}

pub(super) struct Cache<T> {
    watch: Option<Watch>,
    rows: BTreeMap<PathBuf, (Stamp, T, usize)>,
    bytes: usize,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self { watch: None, rows: BTreeMap::new(), bytes: 0 }
    }
}

impl<T: Clone> Cache<T> {
    pub(super) fn begin(&mut self, root: &Path, recursive: bool) {
        if let Some(watch) = &self.watch
            && watch.root == root
            && let Some(changed) = watch.changed()
        {
            if changed {
                self.clear();
            }
            return;
        }
        self.clear();
        self.watch = Watch::new(root, recursive);
    }

    fn clear(&mut self) {
        self.rows.clear();
        self.bytes = 0;
    }

    // 一个条目被占用或缺少可靠标识时，只撤销这一个，避免其余可读任务每次都重新解析。
    fn discard(&mut self, path: &Path) {
        if let Some((_, _, bytes)) = self.rows.remove(path) {
            self.bytes -= bytes;
        }
    }

    fn stable(&mut self) -> bool {
        match self.watch.as_ref().and_then(Watch::changed) {
            Some(false) => true,
            Some(true) => {
                self.clear();
                false
            }
            None => {
                self.watch = None;
                self.clear();
                false
            }
        }
    }

    fn read(
        &mut self,
        path: &Path,
        file: &File,
        len: u64,
        parse: impl FnOnce() -> io::Result<Option<T>>,
        payload_bytes: impl FnOnce(&T) -> usize,
    ) -> io::Result<Option<T>> {
        if self.watch.is_none() {
            return parse();
        }
        let Some(before) = stamp(file, len) else {
            self.discard(path);
            return parse();
        };
        if self.stable() && let Some((old, value, _)) = self.rows.get(path) {
            if *old == before {
                return Ok(Some(value.clone()));
            }
            self.discard(path);
        }
        let Some(value) = parse()? else { return Ok(None) };
        // 三个范围独立限额。超限仍正常解析和交付，绝不以缓存空间限制事实或历史。
        let bytes = size_of::<(PathBuf, Stamp, T, usize)>() + path.as_os_str().len() + payload_bytes(&value);
        if self.rows.len() < 1024 && self.bytes.saturating_add(bytes) <= 512 * 1024
            && file.metadata().ok().and_then(|meta| stamp(file, meta.len())) == Some(before)
            && self.stable()
        {
            self.bytes += bytes;
            self.rows.insert(path.to_owned(), (before, value.clone(), bytes));
        }
        Ok(Some(value))
    }
}

/// 每次以当前权限打开同一普通文件，用同一把句柄验证身份和解析内容。
pub(super) fn read<T: Clone>(
    path: &Path,
    mut cache: Option<&mut Cache<T>>,
    parse: impl FnOnce(&File) -> io::Result<Option<T>>,
    payload_bytes: impl FnOnce(&T) -> usize,
) -> io::Result<Option<T>> {
    let result = (|| {
        // 一个条目排队后可能被替换。保留原任务读取的重解析点保护。
        let now=std::time::Instant::now();
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        super::windows::TIME_OPEN.fetch_add(now.elapsed().as_micros() as u64,std::sync::atomic::Ordering::Relaxed);
        let now=std::time::Instant::now();
        let meta = file.metadata()?;
        super::windows::TIME_METADATA.fetch_add(now.elapsed().as_micros() as u64,std::sync::atomic::Ordering::Relaxed);
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(cache) = cache.as_deref_mut() {
            cache.read(path, &file, meta.len(), || parse(&file), payload_bytes)
        } else {
            let now=std::time::Instant::now();
            let val=parse(&file);
            super::windows::TIME_PARSE.fetch_add(now.elapsed().as_micros() as u64,std::sync::atomic::Ordering::Relaxed);
            val
        }
    })();
    if result.is_err() && let Some(cache) = cache {
        cache.discard(path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::fs;
    use std::io::{Read, Write};

    #[test]
    fn only_stable_readable_files_reuse_the_parse() {
        let root = std::env::temp_dir().join(format!("ws-startup-parse-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("item");
        fs::write(&path, "old").unwrap();
        let time = fs::metadata(&path).unwrap().modified().unwrap();
        let calls = Cell::new(0);
        let parse = |mut file: &File| -> io::Result<Option<String>> {
            calls.set(calls.get() + 1);
            let mut value = String::new();
            file.read_to_string(&mut value)?;
            Ok(Some(value))
        };
        let mut cache = Cache::default();
        let observe = |cache: &mut Cache<String>| {
            cache.begin(&root, true);
            read(&path, Some(cache), parse, String::len)
        };
        assert_eq!(observe(&mut cache).unwrap().as_deref(), Some("old"));
        assert_eq!(observe(&mut cache).unwrap().as_deref(), Some("old"));
        assert_eq!(calls.get(), 1);
        // 等长改写并还原修改时间，不能只靠文件长度或 mtime。
        {
            let mut writer = File::create(&path).unwrap();
            writer.write_all(b"new").unwrap();
            writer.set_modified(time).unwrap();
        }
        assert_eq!(observe(&mut cache).unwrap().as_deref(), Some("new"));
        assert_eq!(calls.get(), 2);
        let locked = OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(observe(&mut cache).is_err());
        assert!(cache.rows.is_empty());
        drop(locked);
        assert_eq!(observe(&mut cache).unwrap().as_deref(), Some("new"));
        assert_eq!(calls.get(), 3);
        fs::remove_file(&path).unwrap();
        assert_eq!(observe(&mut cache).unwrap_err().kind(), io::ErrorKind::NotFound);
        fs::write(&path, "end").unwrap();
        assert_eq!(observe(&mut cache).unwrap().as_deref(), Some("end"));
        drop(cache);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&root).unwrap();
    }

    #[test]
    fn one_locked_entry_keeps_unrelated_parses_and_releases_its_budget() {
        let root = std::env::temp_dir().join(format!("ws-startup-share-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let first = root.join("first");
        let second = root.join("second");
        fs::write(&first, "one").unwrap();
        fs::write(&second, "two").unwrap();
        let mut cache = Cache::default();
        cache.begin(&root, false);
        let parse = |mut file: &File| -> io::Result<Option<String>> {
            let mut s = String::new();
            file.read_to_string(&mut s)?;
            Ok(Some(s))
        };
        read(&first, Some(&mut cache), parse, String::len).unwrap();
        let initial = cache.bytes;
        assert!(initial > 0);
        read(&second, Some(&mut cache), parse, String::len).unwrap();
        assert!(cache.bytes > initial);
        let other = OpenOptions::new().read(true).share_mode(0).open(&second).unwrap();
        assert!(read(&second, Some(&mut cache), parse, String::len).is_err());
        assert_eq!(cache.bytes, initial);
        assert_eq!(read(&first, Some(&mut cache), |_| panic!("unexpected read"), String::len)
            .unwrap().as_deref(), Some("one"));
        drop(other);
        assert_eq!(read(&second, Some(&mut cache), parse, String::len).unwrap().as_deref(), Some("two"));
        drop(cache);
        fs::remove_file(first).unwrap();
        fs::remove_file(second).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn unavailable_notifications_and_full_caches_keep_reading() {
        let root = std::env::temp_dir().join(format!("ws-startup-limit-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("entry");
        fs::write(&path, "content").unwrap();
        let mut cache = Cache::<String>::default();
        cache.begin(&root.join("missing"), false);
        assert!(cache.watch.is_none());
        let parse = |_: &File| Ok(Some("value".to_string()));
        assert_eq!(read(&path, Some(&mut cache), parse, String::len).unwrap().as_deref(), Some("value"));
        assert!(cache.rows.is_empty());
        cache.begin(&root, false);
        assert!(cache.watch.is_some());
        let large = "a".repeat(512 * 1024);
        assert_eq!(read(&path, Some(&mut cache), |_| Ok(Some(large.clone())), String::len).unwrap(), Some(large));
        assert!(cache.rows.is_empty());
        assert_eq!(cache.bytes, 0);
        assert!(read(&path, Some(&mut cache), |_| Ok(None), String::len).unwrap().is_none());
        assert!(cache.rows.is_empty());
        assert_eq!(read(&path, Some(&mut cache), parse, String::len).unwrap().as_deref(), Some("value"));
        cache.begin(&root.join("missing"), true);
        assert!(cache.rows.is_empty());
        assert_eq!(cache.bytes, 0);
        drop(cache);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&root).unwrap();
    }
}
