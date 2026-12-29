//! Windows 通过服务控制管理器读取服务和驱动的当前状态。
//!
//! 采样只打开管理器并查询配置。它不创建、不启动、不停止、不删除服务，也不加载驱动。

use std::io::{self, ErrorKind};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ACCESS_DENIED, ERROR_MORE_DATA, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Registry::{
    RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceConfigW,
    QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_DRIVER, SERVICE_QUERY_CONFIG, SERVICE_STATE_ALL,
    SERVICE_WIN32,
};

use super::{clean_name, clean_path, Coverage, Fact, Kind, RunState, ServiceSnapshot, StartType};

const MAX_EACH: usize = 1024;
// EnumServicesStatusExW 和 QueryServiceConfigW 分别限定为 256 KiB 和 8 KiB。
const FIRST_PAGE: usize = 64 * 1024;
const ENUM_CAP: usize = 256 * 1024;
const CONFIG_WORDS: usize = 8192 / size_of::<u64>();
type ConfigBuffer = [u64; CONFIG_WORDS];

struct Manager(SC_HANDLE);

impl Drop for Manager {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

struct Service(SC_HANDLE);

impl Drop for Service {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

pub(super) fn capture() -> io::Result<ServiceSnapshot> {
    static N:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let n=N.fetch_add(1,std::sync::atomic::Ordering::Relaxed)+1;
    let now=std::time::Instant::now();
    // 受限令牌读不到机器身份时，仍要打开服务控制管理器。
    // 身份拒绝不能盖住管理器的拒绝访问，否则权限缺口不会被记下来。
    let (device, boot, identity_denied) = match machine_identity() {
        Ok((device, boot)) => (device, boot, false),
        Err(error) if access_denied(&error) => (String::new(), "boot:unavailable".to_owned(), true),
        Err(error) => return Err(error),
    };
    let mut snapshot = ServiceSnapshot {
        device,
        boot,
        sampled_unix_ns: 0,
        facts: Vec::new(),
        coverage: Coverage::Complete,
        truncated: false,
        permission_denied: false,
        services_unreadable: false,
        driver_permission_denied: false,
        source_failure: None,
        evidence: "scm",
    };
    let handle = unsafe {
        OpenSCManagerW(
            null(),
            null(),
            SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
        )
    };
    if handle.is_null() {
        let error = unsafe { GetLastError() };
        if error == ERROR_ACCESS_DENIED {
            snapshot.permission_denied = true;
        } else if identity_denied {
            snapshot.source_failure = Some("identity:5".to_owned());
        } else {
            snapshot.source_failure = Some(format!("scm:{error}"));
        }
        snapshot.sampled_unix_ns = super::unix_now()?;
        return Ok(snapshot);
    }
    let manager = Manager(handle);
    if n<=5 {eprintln!("WS_SCAN manager {n} {}",now.elapsed().as_micros());}
    match read_kind(manager.0, SERVICE_WIN32, FIRST_PAGE) {
        Ok(rows) => {
                if n<=5 {eprintln!("WS_SCAN enumsvc {n} {}",now.elapsed().as_micros());}
                push_all(&mut snapshot, manager.0, Kind::Service, rows);
                if n<=5 {eprintln!("WS_SCAN configsvc {n} {}",now.elapsed().as_micros());}
            }
        Err(EnumError::Buffer) => snapshot.source_failure = Some("scm:buffer".to_owned()),
        Err(EnumError::Code(code)) => snapshot.source_failure = Some(format!("scm:{code}")),
    }
    if snapshot.source_failure.is_none() {
        match read_kind(manager.0, SERVICE_DRIVER, FIRST_PAGE) {
            Ok(rows) => {
                if n<=5 {eprintln!("WS_SCAN enumdrv {n} {}",now.elapsed().as_micros());}
                push_all(&mut snapshot, manager.0, Kind::Driver, rows);
                if n<=5 {eprintln!("WS_SCAN configdrv {n} {}",now.elapsed().as_micros());}
            }
            Err(EnumError::Buffer) => snapshot.source_failure = Some("scm:buffer".to_owned()),
            Err(EnumError::Code(code)) => snapshot.source_failure = Some(format!("scm:{code}")),
        }
    }
    if snapshot.source_failure.is_some() {
        snapshot.facts.clear();
    } else if identity_denied {
        snapshot.source_failure = Some("identity:5".to_owned());
    }
    snapshot.sampled_unix_ns = super::unix_now()?;
    if n<=5 {eprintln!("WS_SCAN services {n} {}", now.elapsed().as_micros());}
    Ok(snapshot)
}

enum EnumError {
    Code(u32),
    Buffer,
}

// 两类清单各读取一次。只为会交付的行查询配置，同一轮复用对齐缓冲区。
fn push_all(snapshot: &mut ServiceSnapshot, manager: SC_HANDLE, kind: Kind, rows: Vec<RawEntry>) {
    snapshot.truncated |= rows.len() > MAX_EACH;
    let mut config: ConfigBuffer = [0; CONFIG_WORDS];
    snapshot.facts.extend(rows.into_iter().take(MAX_EACH)
        .map(|row| with_config(manager, kind, row, &mut config)));
}

// 沿用 kernel/src/system/windows.rs 的增长策略。needed 只包括未返回的条目。
// 本次从头重读，不能把剩余长度当作整张表的大小。
fn retry_capacity(current: usize, needed: usize) -> Result<usize, EnumError> {
    if needed == 0 || needed > ENUM_CAP || current >= ENUM_CAP {
        return Err(EnumError::Buffer);
    }
    Ok((current * 2).max(needed).min(ENUM_CAP))
}

fn read_kind(manager: SC_HANDLE, service_type: u32, initial: usize) -> Result<Vec<RawEntry>, EnumError> {
    let mut buffer = vec![0u64; initial.div_ceil(8)];
    loop {
        let mut needed = 0u32;
        let mut returned = 0u32;
        let mut resume = 0u32;
        let ok = unsafe {
            EnumServicesStatusExW(
                manager,
                SC_ENUM_PROCESS_INFO,
                service_type,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr() as *mut u8,
                (buffer.len() * 8) as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                null(),
            )
        };
        if ok != 0 {
            return parse_entries(&buffer, returned);
        }
        let error = unsafe { GetLastError() };
        if error != ERROR_MORE_DATA {
            return Err(EnumError::Code(error));
        }
        let next = retry_capacity(buffer.len() * 8, needed as usize)?;
        buffer.resize(next.div_ceil(8), 0);
    }
}

struct RawEntry {
    name: String,
    state: u32,
    pid: u32,
    win32_exit: u32,
    service_exit: u32,
}

fn parse_entries(buffer: &[u64], returned: u32) -> Result<Vec<RawEntry>, EnumError> {
    let count = returned as usize;
    let entry_size =
        std::mem::size_of::<windows_sys::Win32::System::Services::ENUM_SERVICE_STATUS_PROCESSW>();
    if count > 0 && count.saturating_mul(entry_size) > buffer.len() * 8 {
        return Err(EnumError::Buffer);
    }
    let mut entries = Vec::with_capacity(count);
    if count == 0 {
        return Ok(entries);
    }
    let raw = unsafe {
        std::slice::from_raw_parts(
            buffer.as_ptr()
                as *const windows_sys::Win32::System::Services::ENUM_SERVICE_STATUS_PROCESSW,
            count,
        )
    };
    for entry in raw {
        let Some(name) = wide_ptr(entry.lpServiceName).and_then(|name| clean_name(&name)) else {
            continue;
        };
        let status = entry.ServiceStatusProcess;
        entries.push(RawEntry {
            name,
            state: status.dwCurrentState,
            pid: status.dwProcessId,
            win32_exit: status.dwWin32ExitCode,
            service_exit: status.dwServiceSpecificExitCode,
        });
    }
    Ok(entries)
}

fn with_config(manager: SC_HANDLE, kind: Kind, entry: RawEntry, config: &mut ConfigBuffer) -> Fact {
    let mut fact = Fact {
        name: entry.name,
        kind,
        state: run_state(entry.state),
        start_type: StartType::Unknown,
        binary: None,
        pid: (entry.pid != 0).then_some(entry.pid),
        win32_exit: entry.win32_exit,
        service_exit: entry.service_exit,
        config_error: None,
    };
    let wide_name = wide(&fact.name);
    let opened = unsafe { OpenServiceW(manager, wide_name.as_ptr(), SERVICE_QUERY_CONFIG) };
    if opened.is_null() {
        fact.config_error = Some(unsafe { GetLastError() } as i32);
        return fact;
    }
    let service = Service(opened);
    match query_config(service.0, config) {
        Ok((start, binary)) => {
            fact.start_type = start;
            fact.binary = binary;
        }
        Err(code) => fact.config_error = Some(code),
    }
    fact
}

fn query_config(service: SC_HANDLE, buffer: &mut ConfigBuffer) -> Result<(StartType, Option<String>), i32> {
    let mut needed = 0u32;
    // SAFETY: 同步调用持有服务句柄和对齐的最大输出区。失败时不读取上次内容。
    let ok = unsafe {
        QueryServiceConfigW(
            service,
            buffer.as_mut_ptr().cast(),
            std::mem::size_of_val(buffer) as u32,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(unsafe { GetLastError() } as i32);
    }
    // SAFETY: 成功返回的结构在缓冲区开头，所有字符串都在复用前拷贝。
    let configured = unsafe { &*buffer.as_ptr().cast::<QUERY_SERVICE_CONFIGW>() };
    let path = wide_ptr(configured.lpBinaryPathName).and_then(|text| clean_path(&text));
    Ok((start_type(configured.dwStartType), path))
}

fn run_state(value: u32) -> RunState {
    match value {
        1 => RunState::Stopped,
        2 => RunState::StartPending,
        3 => RunState::StopPending,
        4 => RunState::Running,
        5 => RunState::ContinuePending,
        6 => RunState::PausePending,
        7 => RunState::Paused,
        _ => RunState::Unknown,
    }
}

fn start_type(value: u32) -> StartType {
    match value {
        0 => StartType::Boot,
        1 => StartType::System,
        2 => StartType::Auto,
        3 => StartType::Demand,
        4 => StartType::Disabled,
        _ => StartType::Unknown,
    }
}

fn machine_identity() -> io::Result<(String, String)> {
    let device = registry_sz("SOFTWARE\\Microsoft\\Cryptography\0", "MachineGuid\0")?;
    let boot = registry_dword(
        "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\\PrefetchParameters\0",
        "BootId\0",
    )?;
    Ok((device, format!("boot:{boot}")))
}

fn access_denied(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32)
}

fn registry_dword(subkey: &str, value: &str) -> io::Result<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(subkey).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(data)
}

fn registry_sz(subkey: &str, value: &str) -> io::Result<String> {
    let mut size = 0u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(subkey).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if size < 2 || size > 1024 {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "machine id has an unexpected size",
        ));
    }
    let mut buffer = vec![0u16; size as usize / 2];
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(subkey).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let chars = (size as usize / 2).min(buffer.len());
    wide_slice(&buffer[..chars])
        .filter(|text| !text.is_empty())
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "machine id is empty"))
}

fn wide(value: &str) -> Vec<u16> {
    // OpenServiceW 和注册表读取都要求以 0 结尾。服务名本身没有这个终止符。
    value.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_grows_for_a_remaining_count_and_stops_at_the_api_limit() {
        use super::{ENUM_CAP, FIRST_PAGE, retry_capacity};
        assert_eq!(retry_capacity(16_384, 18_950).ok(), Some(32_768));
        assert_eq!(retry_capacity(FIRST_PAGE, 15_942).ok(), Some(2 * FIRST_PAGE));
        assert_eq!(retry_capacity(FIRST_PAGE, 200_000).ok(), Some(200_000));
        assert_eq!(retry_capacity(200_000, 8).ok(), Some(ENUM_CAP));
        assert!(retry_capacity(ENUM_CAP, 8).is_err());
        assert!(retry_capacity(FIRST_PAGE, 0).is_err());
        assert!(retry_capacity(FIRST_PAGE, ENUM_CAP + 1).is_err());
    }

    #[test]
    fn small_scm_reads_include_the_stable_services_and_drivers() {
        use super::*;
        use std::collections::BTreeSet;
        // SAFETY: 只枚举当前机器，成功返回的句柄交给 Manager 关闭。
        let handle = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE) };
        assert!(!handle.is_null());
        let manager = Manager(handle);
        for kind in [SERVICE_WIN32, SERVICE_DRIVER] {
            let list = |size| {
                let entries = read_kind(manager.0, kind, size).unwrap_or_else(|_| panic!("SCM read {size}"));
                entries.into_iter().map(|row| row.name).collect::<BTreeSet<_>>()
            };
            // 机器上可能同时安装或移除服务。前后都在的项不得因扩容而丢失。
            let before = list(ENUM_CAP);
            let small = list(16 * 1024);
            let after = list(ENUM_CAP);
            assert!(!before.is_disjoint(&after));
            assert!(before.intersection(&after).all(|name| small.contains(name)));
        }
    }

    #[test]
    fn a_service_name_passed_to_the_manager_is_null_terminated() {
        let encoded = super::wide("WinStrata022Probe");
        assert_eq!(encoded.last().copied(), Some(0));
        assert!(encoded[..encoded.len() - 1].iter().all(|unit| *unit != 0));
    }
}

fn wide_ptr(value: *const u16) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let mut len = 0usize;
    unsafe {
        while *value.add(len) != 0 {
            len += 1;
            if len > 1024 {
                return None;
            }
        }
        wide_slice(std::slice::from_raw_parts(value, len))
    }
}

fn wide_slice(value: &[u16]) -> Option<String> {
    let end = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    Some(String::from_utf16_lossy(&value[..end])).filter(|text| !text.is_empty())
}
