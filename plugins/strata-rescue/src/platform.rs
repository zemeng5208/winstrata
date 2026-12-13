//! `strata.rescue`（计划 047）受隔离的目标进程终止原语。
//!
//! 仅在宿主与插件双重校验会话有效、目标非系统/非宿主 PID 后执行。

#[cfg(windows)]
pub fn terminate_pid(pid: u32) -> Result<(), (&'static str, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

    // SAFETY: OpenProcess/TerminateProcess/CloseHandle are standard Win32 calls;
    // the returned handle is checked for null and always closed before returning.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            let err = GetLastError();
            return Err((
                "unavailable",
                format!("OpenProcess failed for pid {pid} (win32={err})"),
            ));
        }
        let ok = TerminateProcess(handle, 1);
        let err = if ok == 0 { GetLastError() } else { 0 };
        CloseHandle(handle);
        if ok == 0 {
            return Err((
                "unavailable",
                format!("TerminateProcess failed for pid {pid} (win32={err})"),
            ));
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn terminate_pid(pid: u32) -> Result<(), (&'static str, String)> {
    let raw = i32::try_from(pid).map_err(|_| ("protected_target", "invalid pid".into()))?;
    // SAFETY: kill with SIGTERM on a validated non-system positive PID.
    let rc = unsafe { libc::kill(raw, libc::SIGTERM) };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        return Err(("unavailable", format!("kill({pid}, SIGTERM) failed: {err}")));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn terminate_pid(_pid: u32) -> Result<(), (&'static str, String)> {
    Err(("unsupported", "process termination unsupported on this OS".into()))
}
