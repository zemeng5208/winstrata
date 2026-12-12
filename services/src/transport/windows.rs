use std::ffi::c_void;
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER,
    ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, RevertToSelf, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY,
    TOKEN_USER, TokenElevation, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IMPERSONATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, ImpersonateNamedPipeClient, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
    WaitForSingleObject,
};
use winstrata_kernel::DriverHost;

use super::{Endpoint, Privilege};
use crate::session::Session;

const GENERIC_READ_WRITE: u32 =
    windows_sys::Win32::Foundation::GENERIC_READ | windows_sys::Win32::Foundation::GENERIC_WRITE;
const CLIENT_PIPE_FLAGS: u32 =
    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IMPERSONATION;

pub(crate) struct Connection(OwnedHandle);

impl Connection {
    pub(crate) fn server_pid(&self) -> Option<u32> {
        use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
        let mut pid = 0;
        // SAFETY: 管道由当前连接持有，输出在本次调用中有效。
        let ok = unsafe { GetNamedPipeServerProcessId(self.0.as_raw_handle(), &mut pid) };
        (ok != 0 && pid != 0).then_some(pid)
    }
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        transfer(
            self.0.as_raw_handle(),
            buf.as_mut_ptr(),
            buf.len(),
            false,
            None,
        )
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        transfer(
            self.0.as_raw_handle(),
            buf.as_ptr() as *mut u8,
            buf.len(),
            true,
            None,
        )
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct LocalBlock(*mut c_void);

// 安全描述符只被移动到接受线程，不在线程之间共享。
unsafe impl Send for LocalBlock {}

impl Drop for LocalBlock {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // 指针来自要求 LocalFree 的 Windows 分配。
            unsafe { LocalFree(self.0) };
        }
    }
}

struct Event(HANDLE);

impl Event {
    fn new() -> io::Result<Self> {
        let handle = unsafe { CreateEventW(null(), 1, 0, null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub(super) fn current_user() -> io::Result<String> {
    let token = process_token(TOKEN_QUERY)?;
    token_sid(&token)
}

pub(super) fn current_privilege() -> io::Result<Privilege> {
    let token = process_token(TOKEN_QUERY)?;
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut bytes = 0;
    unsafe {
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut bytes,
        ))?;
    }
    Ok(if elevation.TokenIsElevated == 0 {
        Privilege::WindowsOrdinary
    } else {
        Privilege::WindowsElevated
    })
}

pub(super) fn unique_endpoint() -> io::Result<Endpoint> {
    Ok(Endpoint {
        address: format!(r"\\.\pipe\{}", super::next_name("winstrata")),
        owned_file: None,
        owned_dir: None,
    })
}

pub(super) fn user_endpoint() -> io::Result<Endpoint> {
    Ok(Endpoint {
        address: format!(r"\\.\pipe\WinStrata-{}", current_user()?),
        owned_file: None,
        owned_dir: None,
    })
}

pub(super) fn connect(address: &str, gui: bool) -> io::Result<Connection> {
    let name = wide(address)?;
    // 未安装服务时，界面每次刷新仅允许短暂的实例切换等待。
    let deadline = std::time::Instant::now()
        + if gui {
            std::time::Duration::from_millis(80)
        } else {
            super::IO_TIMEOUT
        };
    loop {
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                CLIENT_PIPE_FLAGS,
                null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
            return Ok(Connection(unsafe { OwnedHandle::from_raw_handle(handle) }));
        }
        let error = unsafe { GetLastError() };
        let retryable = error == ERROR_FILE_NOT_FOUND || error == ERROR_PIPE_BUSY;
        // 上一个实例关闭后，新实例可能还没创建完成。
        if !retryable || std::time::Instant::now() >= deadline {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub(super) fn serve<H>(
    address: &str,
    session: Session<H>,
    stop: Arc<AtomicBool>,
) -> io::Result<JoinHandle<()>>
where
    H: DriverHost + Send + 'static,
{
    let descriptor = user_descriptor()?;
    let name = address.to_owned();
    // 返回前创建实例，避免客户端在监听线程启动前连接。
    let first = create_pipe(&name, descriptor.0)?;
    Ok(thread::spawn(move || {
        accept_loop(&name, &descriptor, Some(first), session, &stop)
    }))
}

fn accept_loop<H>(
    name: &str,
    descriptor: &LocalBlock,
    mut ready: Option<OwnedHandle>,
    mut session: Session<H>,
    stop: &AtomicBool,
) where
    H: DriverHost,
{
    while !stop.load(Ordering::Acquire) {
        let pipe = match ready.take() {
            Some(pipe) => pipe,
            None => match create_pipe(name, descriptor.0) {
                Ok(pipe) => pipe,
                Err(_) => {
                    session.record_fault();
                    break;
                }
            },
        };
        // 等待期间保留同一个实例。超时只检查停止标志，不关闭管道。
        match connect_pipe(pipe.as_raw_handle(), stop) {
            Err(error) if error.kind() == ErrorKind::Interrupted => break,
            Err(error)
                if matches!(
                    error.raw_os_error().map(|v| v as u32),
                    Some(ERROR_NO_DATA | ERROR_BROKEN_PIPE)
                ) =>
            {
                session.record_fault();
                continue;
            }
            Err(_) => {
                session.record_fault();
                break;
            }
            Ok(()) if stop.load(Ordering::Acquire) => break,
            Ok(()) => match peer_user(pipe.as_raw_handle()) {
                Ok(peer) => super::conversation(Connection(pipe), &mut session, &peer, stop),
                Err(_) => session.record_fault(),
            },
        }
    }
}

fn create_pipe(name: &str, descriptor: *mut c_void) -> io::Result<OwnedHandle> {
    let name = wide(name)?;
    let security = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            16 * 1024,
            16 * 1024,
            2_000,
            &security,
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn connect_pipe(handle: HANDLE, stop: &AtomicBool) -> io::Result<()> {
    let event = Event::new()?;
    let mut overlapped = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let immediate = unsafe { ConnectNamedPipe(handle, &mut overlapped) };
    if immediate != 0 {
        return Ok(());
    }
    let error = unsafe { GetLastError() };
    if error == ERROR_PIPE_CONNECTED {
        return Ok(());
    }
    if error != ERROR_IO_PENDING {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    loop {
        if stop.load(Ordering::Acquire) {
            cancel_overlapped(handle, &overlapped);
            return Err(io::Error::new(
                ErrorKind::Interrupted,
                "service stopped while waiting for a client",
            ));
        }
        let waited = unsafe { WaitForSingleObject(event.0, 200) };
        if waited == WAIT_TIMEOUT {
            continue;
        }
        if waited != WAIT_OBJECT_0 {
            let error = io::Error::last_os_error();
            cancel_overlapped(handle, &overlapped);
            return Err(error);
        }
        let mut transferred = 0u32;
        let ok = unsafe { GetOverlappedResult(handle, &overlapped, &mut transferred, 0) };
        if ok == 0 {
            return Err(io::Error::from_raw_os_error(
                unsafe { GetLastError() } as i32
            ));
        }
        return Ok(());
    }
}

fn cancel_overlapped(handle: HANDLE, overlapped: &OVERLAPPED) {
    unsafe { CancelIoEx(handle, overlapped) };
    let mut ignored = 0;
    unsafe { GetOverlappedResult(handle, overlapped, &mut ignored, 1) };
}

impl Read for super::FrameIo<'_> {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        transfer(
            self.stream.0.as_raw_handle(),
            data.as_mut_ptr(),
            data.len(),
            false,
            Some((self.stop, self.deadline)),
        )
    }
}
impl Write for super::FrameIo<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        transfer(
            self.stream.0.as_raw_handle(),
            data.as_ptr().cast_mut(),
            data.len(),
            true,
            Some((self.stop, self.deadline)),
        )
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn transfer(
    handle: HANDLE,
    bytes: *mut u8,
    len: usize,
    write: bool,
    window: Option<(&AtomicBool, std::time::Instant)>,
) -> io::Result<usize> {
    if let Some((stop, deadline)) = window {
        super::wait_ms(Some(stop), deadline)?;
    }
    if len == 0 {
        return Ok(0);
    }
    let event = Event::new()?;
    let mut overlapped = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let mut transferred = 0u32;
    // 调用方的缓冲和栈上的 OVERLAPPED 在操作完成前保持有效。
    let immediate = unsafe {
        if write {
            WriteFile(
                handle,
                bytes.cast_const(),
                len as u32,
                &mut transferred,
                &mut overlapped,
            )
        } else {
            ReadFile(handle, bytes, len as u32, &mut transferred, &mut overlapped)
        }
    };
    if immediate != 0 {
        return Ok(transferred as usize);
    }
    let error = unsafe { GetLastError() };
    if error == ERROR_BROKEN_PIPE || (!write && error == ERROR_NO_DATA) {
        return Ok(0);
    }
    if error != ERROR_IO_PENDING {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    finish_overlapped(handle, &overlapped, event.0, window)
}

fn finish_overlapped(
    handle: HANDLE,
    overlapped: &OVERLAPPED,
    event: HANDLE,
    window: Option<(&AtomicBool, std::time::Instant)>,
) -> io::Result<usize> {
    let stop = window.map(|w| w.0);
    let deadline = window
        .map(|w| w.1)
        .unwrap_or_else(|| std::time::Instant::now() + super::IO_TIMEOUT);
    loop {
        // OVERLAPPED 和缓冲在栈上，任何提前退出都必须先等待取消完成。
        let ms = super::wait_ms(stop, deadline)
            .inspect_err(|_| cancel_overlapped(handle, overlapped))?;
        match unsafe { WaitForSingleObject(event, ms) } {
            WAIT_TIMEOUT => continue,
            WAIT_OBJECT_0 => break,
            _ => {
                let error = io::Error::last_os_error();
                cancel_overlapped(handle, overlapped);
                return Err(error);
            }
        }
    }
    let mut transferred = 0u32;
    let ok = unsafe { GetOverlappedResult(handle, overlapped, &mut transferred, 0) };
    if ok == 0 {
        let error = unsafe { GetLastError() };
        if error == ERROR_BROKEN_PIPE || error == ERROR_NO_DATA {
            return Ok(0);
        }
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    Ok(transferred as usize)
}

fn peer_user(pipe: HANDLE) -> io::Result<String> {
    if unsafe { ImpersonateNamedPipeClient(pipe) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _revert = RevertOnDrop;
    let mut raw = null_mut();
    unsafe {
        check(OpenThreadToken(
            GetCurrentThread(),
            TOKEN_QUERY,
            1,
            &mut raw,
        ))?;
    }
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    token_sid(&token)
}

struct RevertOnDrop;

impl Drop for RevertOnDrop {
    fn drop(&mut self) {
        unsafe { RevertToSelf() };
    }
}

fn process_token(access: u32) -> io::Result<OwnedHandle> {
    let mut raw = null_mut();
    unsafe { check(OpenProcessToken(GetCurrentProcess(), access, &mut raw))? };
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn token_sid(token: &OwnedHandle) -> io::Result<String> {
    let mut bytes = 0u32;
    let first =
        unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut bytes) };
    if first != 0 || unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
    unsafe {
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
        ))?;
        // SID 位于本次查询缓冲内，复制成字符串后才释放缓冲。
        let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        sid_text(sid)
    }
}

fn sid_text(sid: *mut c_void) -> io::Result<String> {
    let mut raw = null_mut();
    unsafe { check(ConvertSidToStringSidW(sid, &mut raw))? };
    let _allocation = LocalBlock(raw.cast());
    let mut len = 0usize;
    unsafe {
        while *raw.add(len) != 0 {
            len += 1;
        }
        String::from_utf16(std::slice::from_raw_parts(raw, len))
            .map_err(|_| io::Error::other("invalid SID text"))
    }
}

fn user_descriptor() -> io::Result<LocalBlock> {
    let sddl = wide(&format!("D:P(A;;GA;;;{})", current_user()?))?;
    let mut raw = null_mut();
    unsafe {
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut raw,
            null_mut(),
        ))?;
    }
    Ok(LocalBlock(raw))
}

fn wide(value: &str) -> io::Result<Vec<u16>> {
    if value.contains('\0') {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "Windows string contains NUL",
        ));
    }
    Ok(value.encode_utf16().chain([0]).collect())
}

fn check(ok: i32) -> io::Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
