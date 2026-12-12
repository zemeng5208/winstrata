//! 仅供 SCM 启动的独立服务进程。此入口不安装服务，也不改启动策略或用户权限。
use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    ERROR_CALL_NOT_IMPLEMENTED, ERROR_GEN_FAILURE, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Services::*;
use winstrata_service::{Endpoint, Service};

static STOP: AtomicBool = AtomicBool::new(false);
static WORKER: OnceLock<thread::Thread> = OnceLock::new();

pub fn dispatch() -> io::Result<()> {
    let mut name: Vec<u16> = "WinStrata\0".encode_utf16().collect();
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(run),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    // SAFETY: 名字与带空项的表均存活至调度器返回。
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

unsafe extern "system" fn control(code: u32) {
    if matches!(code, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN) {
        STOP.store(true, Ordering::Release);
        if let Some(worker) = WORKER.get() {
            worker.unpark();
        }
    }
}

unsafe extern "system" fn run(_: u32, _: *mut *mut u16) {
    // SAFETY: 本进程仅服务于一个名称，回调不借用 SCM 指针。
    let handle =
        unsafe { RegisterServiceCtrlHandlerW(windows_sys::w!("WinStrata"), Some(control)) };
    if handle.is_null() {
        return;
    }
    let result = std::panic::catch_unwind(|| serve(handle));
    let code = match result {
        Ok(Ok(())) => ERROR_SUCCESS,
        Ok(Err(e)) => e
            .raw_os_error()
            .filter(|n| *n > 0)
            .map_or(ERROR_GEN_FAILURE, |n| n as u32),
        Err(_) => ERROR_GEN_FAILURE,
    };
    // 资源释放后只提交一次 STOPPED。此后不再调用 SCM。
    let _ = report(handle, SERVICE_STOPPED, code);
}

fn serve(handle: SERVICE_STATUS_HANDLE) -> io::Result<()> {
    report(handle, SERVICE_START_PENDING, 0)?;
    WORKER
        .set(thread::current())
        .map_err(|_| io::Error::from_raw_os_error(ERROR_CALL_NOT_IMPLEMENTED as i32))?;
    let mut service = Service::listen_catalog(Endpoint::user_default()?)?;
    report(handle, SERVICE_RUNNING, 0)?;
    while !STOP.load(Ordering::Acquire) {
        if service.listener_exited() {
            return Err(io::Error::other("service listener exited"));
        }
        thread::park_timeout(Duration::from_secs(1));
    }
    report(handle, SERVICE_STOP_PENDING, 0)?;
    service.shutdown();
    Ok(())
}

fn report(handle: SERVICE_STATUS_HANDLE, state: u32, code: u32) -> io::Result<()> {
    let pending = matches!(state, SERVICE_START_PENDING | SERVICE_STOP_PENDING);
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
        } else {
            0
        },
        dwWin32ExitCode: code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: u32::from(pending),
        dwWaitHint: if pending { 5000 } else { 0 },
    };
    // SAFETY: 句柄由当前服务注册返回，状态在同步调用期间保持有效。
    if unsafe { SetServiceStatus(handle, &status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
