//! 用真实 Windows 桌面、令牌和进程句柄检查隔离与回收。

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{LocalFree, WAIT_OBJECT_0};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetTokenInformation, GetUserObjectSecurity, SECURITY_ATTRIBUTES,
    TOKEN_GROUPS, TOKEN_QUERY, TokenCapabilities, TokenIsAppContainer,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CREATEWINDOW, GetThreadDesktop,
    GetUserObjectInformationW, HDESK, UOI_NAME,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateEventW, CreateProcessW, EVENT_MODIFY_STATE, GetCurrentThreadId,
    GetExitCodeProcess, OpenEventW, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOW, SetEvent,
    TerminateProcess, WaitForSingleObject,
};

fn check(ok: i32) {
    assert_ne!(ok, 0, "{}", io::Error::last_os_error());
}

// 只有在指定桌面完成整套断言的子测试才会发信号，避免测试重命名使 --exact 空跑。
pub(super) fn signal_restricted_host() {
    let mut name = [0u16; 256];
    let mut bytes = 0;
    check(unsafe {
        GetUserObjectInformationW(
            GetThreadDesktop(GetCurrentThreadId()),
            UOI_NAME,
            name.as_mut_ptr().cast(),
            size_of_val(&name) as u32,
            &mut bytes,
        )
    });
    if name.starts_with(&"WinStrataTest-".encode_utf16().collect::<Vec<_>>()) {
        let raw = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
        assert!(!raw.is_null(), "{}", io::Error::last_os_error());
        let signal = unsafe { OwnedHandle::from_raw_handle(raw) };
        check(unsafe { SetEvent(signal.as_raw_handle()) });
    }
}

pub(super) fn host_security() -> Vec<u8> {
    // 借用当前线程的桌面，不关闭它。两次查询之间不改变安全描述符。
    let desk = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
    assert!(!desk.is_null());
    let mut bytes = 0;
    let info = DACL_SECURITY_INFORMATION;
    unsafe { GetUserObjectSecurity(desk, &info, null_mut(), 0, &mut bytes) };
    assert!(bytes > 0);
    let mut descriptor = vec![0u8; bytes as usize];
    check(unsafe {
        GetUserObjectSecurity(
            desk,
            &info,
            descriptor.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
        )
    });
    descriptor
}

pub(super) fn check_container(pid: u32) -> OwnedHandle {
    // 只查询运行中的真实 Node PID。保留句柄到禁用后，避免 PID 被重用。
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    assert!(!raw.is_null(), "{}", io::Error::last_os_error());
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut raw = null_mut();
    check(unsafe { OpenProcessToken(process.as_raw_handle(), TOKEN_QUERY, &mut raw) });
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut container = 0u32;
    let mut groups = TOKEN_GROUPS::default();
    let mut bytes = 0;
    // 若能力多于一个，固定缓冲不足也会触发失败。
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&mut container as *mut u32).cast(),
            size_of_val(&container) as u32,
            &mut bytes,
        )
    });
    assert_eq!(container, 1);
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenCapabilities,
            (&mut groups as *mut TOKEN_GROUPS).cast(),
            size_of_val(&groups) as u32,
            &mut bytes,
        )
    });
    assert_eq!(groups.GroupCount, 0);
    process
}

pub(super) fn check_exited(process: &OwnedHandle) {
    assert_eq!(
        unsafe { WaitForSingleObject(process.as_raw_handle(), 1000) },
        WAIT_OBJECT_0
    );
}

struct TestDesktop(HDESK);

impl Drop for TestDesktop {
    fn drop(&mut self) {
        unsafe { CloseDesktop(self.0) };
    }
}

pub(super) fn run_restricted(user: &str) {
    // 只在新桌面上复现 ERR-028 的受限 AC 权限，不更改当前桌面或窗口站。
    let sddl: Vec<u16> = format!("O:{user}D:P(A;;GA;;;{user})(A;;CCDTCRRC;;;AC)\0")
        .encode_utf16()
        .collect();
    let mut sd = null_mut();
    check(unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            null_mut(),
        )
    });
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let mut name: Vec<u16> = format!(
        "WinStrataTest-{}-{}\0",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
    .encode_utf16()
    .collect();
    let raw = unsafe {
        CreateDesktopW(
            name.as_ptr(),
            null(),
            null(),
            0,
            DESKTOP_CREATEWINDOW,
            &attrs,
        )
    };
    let err = io::Error::last_os_error();
    unsafe { LocalFree(sd) };
    assert!(!raw.is_null(), "{err}");
    let _desk = TestDesktop(raw);
    let signal = unsafe { CreateEventW(null(), 1, 0, name.as_ptr()) };
    assert!(!signal.is_null(), "{}", io::Error::last_os_error());
    let signal = unsafe { OwnedHandle::from_raw_handle(signal) };
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: name.as_mut_ptr(),
        ..Default::default()
    };
    let mut info = PROCESS_INFORMATION::default();
    let exe: Vec<_> = std::env::current_exe()
        .unwrap()
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // 精确执行已有的 JS/TS 断言，不会再次调用本测试或继承宿主的桌面句柄。
    let mut args: Vec<_> =
        "test --exact windows_node_plugins_start_together_and_enforce_isolation\0"
            .encode_utf16()
            .collect();
    check(unsafe {
        CreateProcessW(
            exe.as_ptr(),
            args.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NO_WINDOW,
            null(),
            null(),
            &startup,
            &mut info,
        )
    });
    let host = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
    let _thread = unsafe { OwnedHandle::from_raw_handle(info.hThread) };
    if unsafe { WaitForSingleObject(host.as_raw_handle(), 30_000) } != WAIT_OBJECT_0 {
        unsafe { TerminateProcess(host.as_raw_handle(), 1) };
        panic!("受限桌面测试宿主超时");
    }
    let mut status = 0;
    check(unsafe { GetExitCodeProcess(host.as_raw_handle(), &mut status) });
    assert_eq!(status, 0, "受限桌面测试宿主退出码 {status:#x}");
    assert_eq!(
        unsafe { WaitForSingleObject(signal.as_raw_handle(), 0) },
        WAIT_OBJECT_0
    );
}
