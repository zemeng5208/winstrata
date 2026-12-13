//! 目录选择只返回用户在系统对话框中选中的路径，不修改工作区或监控范围。

use std::cell::Cell;
use std::ffi::{OsString, c_void};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::Shell::{
    FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_NOTESTFILECREATE,
    FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, SIGDN_FILESYSPATH,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, PostMessageW};
use windows_sys::core::GUID;

use super::CURRENT_HWND;

pub(super) const PICK_FOLDER: u32 = 0x8002;
const CANCELLED: i32 = 0x800704C7_u32 as i32; // HRESULT_FROM_WIN32(ERROR_CANCELLED)
const IID_FILE_DIALOG: GUID = GUID::from_u128(0x42f85136_db7e_439c_85f1_e4075d135fc8);
type Selection = io::Result<Option<PathBuf>>;

struct Request {
    window: isize,
    token: String,
    reply: Option<Sender<Selection>>,
}

static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
thread_local! {
    // 仅窗口的 STA 线程在 Show 的嵌套消息循环内使用此借用指针。
    static OPEN_DIALOG: Cell<*mut c_void> = const { Cell::new(null_mut()) };
}

fn available(window: isize) -> bool {
    let hwnd = window as HWND;
    window != 0
        && CURRENT_HWND.load(Ordering::Acquire) == window
        && unsafe {
            IsWindowVisible(hwnd) != 0 && IsWindowEnabled(hwnd) != 0 && IsIconic(hwnd) == 0
        }
}

pub(crate) fn pick_folder(token: &str, stop: &AtomicBool) -> Selection {
    let window = CURRENT_HWND.load(Ordering::Acquire);
    if stop.load(Ordering::Acquire) || !available(window) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let (reply, receiver) = mpsc::channel();
    {
        let mut slot = REQUEST
            .lock()
            .map_err(|_| io::Error::other("picker unavailable"))?;
        if slot.is_some() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        *slot = Some(Request {
            window,
            token: token.to_owned(),
            reply: Some(reply),
        });
    }
    // 消息不带请求指针或路径。窗口再次校验实例和令牌，等待期间不持锁。
    let result = if unsafe { PostMessageW(window as HWND, PICK_FOLDER, 0, 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        loop {
            if stop.load(Ordering::Acquire) || CURRENT_HWND.load(Ordering::Acquire) != window {
                break Ok(None);
            }
            match receiver.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => break result,
                Err(RecvTimeoutError::Disconnected) => break Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    };
    if let Ok(mut slot) = REQUEST.lock() {
        slot.take();
    }
    result
}

pub(super) fn dispatch(hwnd: HWND, token: &str) {
    let (reply, authorized) = {
        let Ok(mut slot) = REQUEST.lock() else { return };
        let Some(request) = slot.as_mut() else { return };
        if request.window != hwnd as isize {
            return;
        }
        let Some(reply) = request.reply.take() else {
            return;
        };
        (reply, request.token == token)
    };
    let result = if !authorized || !available(hwnd as isize) {
        Err(io::ErrorKind::PermissionDenied.into())
    } else {
        show(hwnd)
    };
    let _ = reply.send(result);
}

pub(super) fn cancel(hwnd: HWND) {
    if let Ok(mut slot) = REQUEST.lock()
        && let Some(request) = slot.as_mut()
        && request.window == hwnd as isize
    {
        request.reply.take();
    }
    let dialog = OPEN_DIALOG.replace(null_mut());
    if !dialog.is_null() {
        // SAFETY: 仅在下方 Show 尚未返回时，调用同一 STA 的 IFileDialog::Close。
        unsafe {
            let table = *(dialog as *const *const usize);
            let close: unsafe extern "system" fn(*mut c_void, i32) -> i32 =
                std::mem::transmute(*table.add(23));
            close(dialog, CANCELLED);
        }
    }
}

struct Interface(*mut c_void);

impl Drop for Interface {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: COM 返回的每个接口各持一次引用，IUnknown::Release 为槽 2。
            unsafe {
                let table = *(self.0 as *const *const usize);
                let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*table.add(2));
                release(self.0);
            }
        }
    }
}

fn check(status: i32) -> io::Result<()> {
    if status < 0 {
        Err(io::Error::from_raw_os_error(status))
    } else {
        Ok(())
    }
}

fn show(hwnd: HWND) -> Selection {
    // SAFETY: Windows SDK ShObjIdl_core.h 的 IFileDialog / IShellItem 槽位。
    // 仅在宿主初始化的 STA 中执行。接口保持到调用结束，路径由 COM 分配。
    unsafe {
        let mut dialog = Interface(null_mut());
        check(CoCreateInstance(
            &FileOpenDialog,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_FILE_DIALOG,
            &mut dialog.0,
        ))?;
        let table = *(dialog.0 as *const *const usize);
        let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
            std::mem::transmute(*table.add(10));
        let set_options: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
            std::mem::transmute(*table.add(9));
        let show: unsafe extern "system" fn(*mut c_void, HWND) -> i32 =
            std::mem::transmute(*table.add(3));
        let result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(*table.add(20));
        let mut flags = 0;
        check(get_options(dialog.0, &mut flags))?;
        flags |= FOS_PICKFOLDERS
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT
            | FOS_NOTESTFILECREATE;
        check(set_options(dialog.0, flags))?;
        OPEN_DIALOG.set(dialog.0);
        let status = show(dialog.0, hwnd);
        let cancelled = OPEN_DIALOG.replace(null_mut()).is_null();
        if cancelled || status == CANCELLED || !available(hwnd as isize) {
            return Ok(None);
        }
        check(status)?;
        let mut item = Interface(null_mut());
        check(result(dialog.0, &mut item.0))?;
        let table = *(item.0 as *const *const usize);
        let display_name: unsafe extern "system" fn(*mut c_void, i32, *mut *mut u16) -> i32 =
            std::mem::transmute(*table.add(5));
        let mut raw = null_mut();
        check(display_name(item.0, SIGDN_FILESYSPATH, &mut raw))?;
        if raw.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut len = 0;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(raw, len)));
        CoTaskMemFree(raw.cast());
        if !path.is_absolute() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(path))
    }
}

#[test]
fn no_folder_picker_without_a_native_window() {
    let error = pick_folder("test", &AtomicBool::new(false)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}
