use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::thread;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SERVICE_DOES_NOT_EXIST,
    ERROR_SERVICE_MARKED_FOR_DELETE, GetLastError, LocalFree,
};
use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;
use windows_sys::Win32::Security::{
    CreateRestrictedToken, DISABLE_MAX_PRIVILEGE, ImpersonateLoggedOnUser, RevertToSelf,
    SID_AND_ATTRIBUTES, TOKEN_DUPLICATE, TOKEN_QUERY,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, CreateServiceW, DeleteService, EnumServicesStatusExW, OpenSCManagerW,
    OpenServiceW, SC_ENUM_PROCESS_INFO, SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_DEMAND_START, SERVICE_DRIVER, SERVICE_ERROR_IGNORE,
    SERVICE_KERNEL_DRIVER, SERVICE_START, SERVICE_STATE_ALL, StartServiceW,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const SERVICE_DELETE: u32 = 0x0001_0000;

fn check(ok: i32) -> io::Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

struct LocalBlock(*mut c_void);

impl Drop for LocalBlock {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0) };
        }
    }
}

struct Manager(windows_sys::Win32::System::Services::SC_HANDLE);

impl Drop for Manager {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

fn open_manager(access: u32) -> io::Result<Manager> {
    let handle = unsafe { OpenSCManagerW(null(), null(), access) };
    if handle.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Manager(handle))
    }
}

// 仅持有本次成功创建的条目。重名直接失败，绝不接管已有服务。
struct Probe {
    handle: windows_sys::Win32::System::Services::SC_HANDLE,
    deleted: bool,
}

impl Probe {
    fn remove(&mut self) -> io::Result<()> {
        check(unsafe { DeleteService(self.handle) })?;
        self.deleted = true;
        Ok(())
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if !self.deleted {
            let _ = self.remove();
        }
        unsafe { CloseServiceHandle(self.handle) };
    }
}

unsafe fn create_probe(
    manager: windows_sys::Win32::System::Services::SC_HANDLE,
    name: &[u16],
    path: &[u16],
) -> windows_sys::Win32::System::Services::SC_HANDLE {
    unsafe {
        CreateServiceW(
            manager,
            name.as_ptr(),
            name.as_ptr(),
            SERVICE_START | SERVICE_DELETE,
            SERVICE_KERNEL_DRIVER,
            SERVICE_DEMAND_START,
            SERVICE_ERROR_IGNORE,
            path.as_ptr(),
            null(),
            null_mut(),
            null(),
            null(),
            null(),
        )
    }
}

#[test]
fn service_control_manager_lists_existing_driver_services() {
    let manager = open_manager(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)
        .expect("opening SCM for enumeration");
    let mut needed = 0u32;
    let mut returned = 0u32;
    let mut buffer = crate::windows_buffer::Buffer::new(64 * 1024);
    loop {
        let mut resume = 0u32;
        let ok = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_DRIVER,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                null(),
            )
        };
        if ok != 0 {
            break;
        }
        let error = unsafe { GetLastError() };
        if error != windows_sys::Win32::Foundation::ERROR_MORE_DATA {
            panic!("EnumServicesStatusExW failed: {error}");
        }
        let next = (buffer.len() * 2).max(needed as usize);
        assert!(next <= 1024 * 1024, "driver service list exceeds 1 MiB");
        buffer = crate::windows_buffer::Buffer::new(next);
    }
    assert!(returned > 0, "Windows reported no driver services");
}

#[test]
fn service_control_manager_refuses_to_start_a_missing_kernel_image_and_the_entry_is_removed() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let id = format!("WinStrata008MissingImage-{}-{nonce}", std::process::id());
    let image = format!(r"C:\Windows\Temp\{id}\missing.sys");
    assert!(
        !Path::new(&image).try_exists().unwrap(),
        "probe image must not exist"
    );
    let manager = open_manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)
        .expect("opening SCM to create a probe service");
    let name = wide(&id);
    let handle = unsafe { create_probe(manager.0, &name, &wide(&image)) };
    assert!(
        !handle.is_null(),
        "cannot create private probe: {}",
        io::Error::last_os_error()
    );
    let mut service = Probe {
        handle,
        deleted: false,
    };
    assert!(
        !Path::new(&image).try_exists().unwrap(),
        "probe image must still be absent"
    );
    let started = unsafe { StartServiceW(service.handle, 0, null()) };
    let start_error = unsafe { GetLastError() };
    service.remove().expect("DeleteService failed");
    drop(service);
    assert_eq!(started, 0, "a missing kernel image must not start");
    assert!(
        start_error == ERROR_FILE_NOT_FOUND || start_error == ERROR_PATH_NOT_FOUND,
        "missing image returned Win32 error {start_error}"
    );
    // DeleteService 只标记删除。句柄关闭后，SCM 还要等失败的启动和并发枚举结束才去掉条目。
    // 等待期间如果还能打开，必须立刻关掉，不能把句柄留住。最多等 2 秒，消失后的错误仍必须是不存在。
    assert_probe_removed(manager.0, &name);
}

fn assert_probe_removed(manager: windows_sys::Win32::System::Services::SC_HANDLE, name: &[u16]) {
    let mut gone_error = 0;
    for attempt in 0..40 {
        let gone = unsafe { OpenServiceW(manager, name.as_ptr(), SERVICE_START) };
        if gone.is_null() {
            gone_error = unsafe { GetLastError() };
            if gone_error == ERROR_SERVICE_DOES_NOT_EXIST {
                break;
            }
            if gone_error != ERROR_SERVICE_MARKED_FOR_DELETE {
                panic!("OpenServiceW failed with Win32 error {gone_error}");
            }
        } else {
            unsafe { CloseServiceHandle(gone) };
        }
        if attempt == 39 {
            panic!("probe service still exists");
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(gone_error, ERROR_SERVICE_DOES_NOT_EXIST);
}

#[test]
fn restricted_token_cannot_create_a_driver_service() {
    let unrestricted = open_manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)
        .expect("the test process cannot open SCM; restricted-token denial was not compared");
    drop(unrestricted);
    let sid = restricting_sid();
    let wide_sid = wide(&sid);
    let mut raw_sid = null_mut();
    unsafe { check(ConvertStringSidToSidW(wide_sid.as_ptr(), &mut raw_sid)).unwrap() };
    let _sid = LocalBlock(raw_sid);
    let mut parent = null_mut();
    unsafe {
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_DUPLICATE,
            &mut parent,
        ))
        .unwrap();
    }
    let parent = unsafe { OwnedHandle::from_raw_handle(parent) };
    let limiting = SID_AND_ATTRIBUTES {
        Sid: raw_sid,
        Attributes: 0,
    };
    let mut restricted = null_mut();
    unsafe {
        check(CreateRestrictedToken(
            parent.as_raw_handle(),
            DISABLE_MAX_PRIVILEGE,
            0,
            null(),
            0,
            null(),
            1,
            &limiting,
            &mut restricted,
        ))
        .unwrap();
    }
    let token = unsafe { OwnedHandle::from_raw_handle(restricted) };
    let error = thread::spawn(move || {
        unsafe { check(ImpersonateLoggedOnUser(token.as_raw_handle())).unwrap() };
        let handle = unsafe {
            OpenSCManagerW(
                null(),
                null(),
                SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE,
            )
        };
        let error = unsafe { GetLastError() };
        unsafe { check(RevertToSelf()).unwrap() };
        if !handle.is_null() {
            unsafe { CloseServiceHandle(handle) };
            None
        } else {
            Some(error)
        }
    })
    .join()
    .unwrap();
    assert_eq!(error, Some(ERROR_ACCESS_DENIED));
}

fn restricting_sid() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "S-1-9-{}-{}-{}",
        std::process::id(),
        (nanos as u32),
        ((nanos >> 32) as u32)
    )
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
