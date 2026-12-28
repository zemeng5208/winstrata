//! Windows 通过 Toolhelp、进程查询和服务控制管理器读取一次采样。
//!
//! 服务关联来自 `EnumServicesStatusExW` 的进程号。采样不创建、不启动、不停止服务，
//! 也不加载驱动。

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    ERROR_MORE_DATA, ERROR_NO_MORE_FILES, ERROR_SUCCESS, FILETIME, GetLastError,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
    TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_STATE_ALL, SERVICE_WIN32,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

use super::{
    HostSample, MAX_THREADS, ModuleRow, ProcessRow, ServiceRow, image_text, process_name,
    service_name,
};
use crate::windows_buffer::Buffer;

const WINDOWS_EPOCH_100NS: u64 = 116_444_736_000_000_000;
const SERVICE_BUFFER_CAP: usize = 4 * 1024 * 1024;

static TIMES: [std::sync::atomic::AtomicU64; 8] = [const { std::sync::atomic::AtomicU64::new(0) };8];
fn tick(i:usize,from:std::time::Instant){TIMES[i].fetch_add(from.elapsed().as_nanos() as u64,std::sync::atomic::Ordering::Relaxed);}
pub(super) fn sample() -> io::Result<HostSample> {
    let start=std::time::Instant::now();
    let v=sample_for(None);
    tick(0,start);
    if let Ok(s)=&v {
        TIMES[6].fetch_add(s.processes.len() as u64,std::sync::atomic::Ordering::Relaxed);
        TIMES[7].fetch_add(s.processes.iter().map(|p|p.modules.len() as u64).sum::<u64>(),std::sync::atomic::Ordering::Relaxed);
    }
    static N:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let n=N.fetch_add(1,std::sync::atomic::Ordering::Relaxed)+1;
    if n%250==0 { eprintln!("WS_PROC_PART {} {:?}",n,TIMES.each_ref().map(|a|a.load(std::sync::atomic::Ordering::Relaxed))); }
    v
}

pub(super) fn sample_for(owners: Option<&BTreeSet<u32>>) -> io::Result<HostSample> {
    let device = registry_sz("SOFTWARE\\Microsoft\\Cryptography\0", "MachineGuid\0")?;
    let boot = registry_dword(
        "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\\PrefetchParameters\0",
        "BootId\0",
    )?;
    let processes = read_processes(owners)?;
    let (services, services_unavailable) = if owners.is_none() {
        read_services()
    } else {
        (Vec::new(), true)
    };
    Ok(HostSample {
        device,
        boot: format!("boot:{boot}"),
        precision_ns: None,
        processes,
        services,
        services_unavailable,
        evidence: "toolhelp",
    })
}

fn registry_dword(subkey: &str, value: &str) -> io::Result<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide_literal(subkey).as_ptr(),
            wide_literal(value).as_ptr(),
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
            wide_literal(subkey).as_ptr(),
            wide_literal(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if !(2..=1024).contains(&size) || !size.is_multiple_of(2) {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "machine id has an unexpected size",
        ));
    }
    let mut buffer = vec![0u16; (size as usize) / 2];
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide_literal(subkey).as_ptr(),
            wide_literal(value).as_ptr(),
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
    Ok(wide_slice(&buffer[..chars]))
}

fn wide_literal(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn read_processes(owners: Option<&BTreeSet<u32>>) -> io::Result<Vec<ProcessRow>> {
    let snap = toolhelp(TH32CS_SNAPPROCESS, 0)?;
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    if unsafe { Process32FirstW(snap.as_raw_handle(), &mut entry) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut threads_by_pid = owners.is_none().then(read_threads).unwrap_or_default();
    let mut processes = Vec::new();
    loop {
        let pid = entry.th32ProcessID;
        if pid != 0 {
            let name = wide_slice(&entry.szExeFile);
            let (threads, threads_truncated) =
                limit_threads(threads_by_pid.remove(&pid).unwrap_or_default());
            // 保留完整 PID 顺序，沿用进程上限和去重规则。只为连接所有者打开进程句柄。
            let (image, start_unix_ns) = if owners.is_none_or(|ids| ids.contains(&pid)) {
                query_process(pid)
            } else {
                (None, None)
            };
            let (modules, module_failed, modules_truncated) = if owners.is_none() {
                read_modules(pid, image.as_deref())
            } else {
                (Vec::new(), false, false)
            };
            let limited =
                image.is_none() || start_unix_ns.is_none() || module_failed || threads.is_empty();
            processes.push(ProcessRow {
                pid,
                parent_pid: entry.th32ParentProcessID,
                start_unix_ns,
                name: process_name(&name, pid),
                image,
                threads,
                modules,
                modules_truncated,
                threads_truncated,
                limited,
            });
        }
        if unsafe { Process32NextW(snap.as_raw_handle(), &mut entry) } == 0 {
            // 中途失败的枚举不构成一份完整的进程表，不能让调用方据此推断退出。
            let error = unsafe { GetLastError() };
            if error != ERROR_NO_MORE_FILES {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
            break;
        }
    }
    Ok(processes)
}

fn limit_threads(mut threads: Vec<u32>) -> (Vec<u32>, bool) {
    let truncated = threads.len() > MAX_THREADS;
    threads.truncate(MAX_THREADS);
    (threads, truncated)
}

fn read_threads() -> BTreeMap<u32, Vec<u32>> {
    let t=std::time::Instant::now();
    let out=measured_read_threads();
    tick(1,t);
    out
}
fn measured_read_threads() -> BTreeMap<u32, Vec<u32>> {
    let Ok(snap) = toolhelp(TH32CS_SNAPTHREAD, 0) else {
        return BTreeMap::new();
    };
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    if unsafe { Thread32First(snap.as_raw_handle(), &mut entry) } == 0 {
        return BTreeMap::new();
    }
    let mut threads = BTreeMap::<u32, Vec<u32>>::new();
    loop {
        let ids = threads.entry(entry.th32OwnerProcessID).or_default();
        // 保留额外一个元素作为截断信号。
        if ids.len() <= MAX_THREADS {
            ids.push(entry.th32ThreadID);
        }
        if unsafe { Thread32Next(snap.as_raw_handle(), &mut entry) } == 0 {
            if unsafe { GetLastError() } != ERROR_NO_MORE_FILES {
                return BTreeMap::new();
            }
            break;
        }
    }
    threads
}

fn query_process(pid: u32) -> (Option<String>, Option<i64>) {
    let t=std::time::Instant::now();
    let out=measured_query_process(pid);
    tick(2,t);
    out
}
fn measured_query_process(pid: u32) -> (Option<String>, Option<i64>) {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return (None, None);
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let image = query_image(&handle);
    let start = query_start(&handle);
    (image, start)
}

fn query_image(handle: &OwnedHandle) -> Option<String> {
    let mut buffer = vec![0u16; 1024];
    let mut chars = buffer.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut chars)
    };
    if ok == 0 {
        return None;
    }
    image_text(&wide_slice(&buffer[..chars as usize]))
}

fn query_start(handle: &OwnedHandle) -> Option<i64> {
    let mut created = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut unused = created;
    let ok = unsafe {
        GetProcessTimes(
            handle.as_raw_handle(),
            &mut created,
            &mut unused,
            &mut unused,
            &mut unused,
        )
    };
    if ok == 0 {
        return None;
    }
    let ticks = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
    filetime_to_unix_ns(ticks)
}

fn filetime_to_unix_ns(ticks: u64) -> Option<i64> {
    let since_unix = ticks.checked_sub(WINDOWS_EPOCH_100NS)?;
    since_unix
        .checked_mul(100)
        .and_then(|ns| i64::try_from(ns).ok())
}

fn read_modules(pid: u32, preferred: Option<&str>) -> (Vec<ModuleRow>, bool, bool) {
    let t=std::time::Instant::now();
    let out=measured_read_modules(pid,preferred);
    tick(3,t);
    out
}
fn measured_read_modules(pid: u32, preferred: Option<&str>) -> (Vec<ModuleRow>, bool, bool) {
    let timer=std::time::Instant::now();
    let snap = match toolhelp(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) {
        Ok(snap) => snap,
        Err(_) => match toolhelp(TH32CS_SNAPMODULE, pid) {
            Ok(snap) => snap,
            Err(_) => return (Vec::new(), true, false),
        },
    };
    tick(5,timer);
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    if unsafe { Module32FirstW(snap.as_raw_handle(), &mut entry) } == 0 {
        return (Vec::new(), true, false);
    }
    let mut modules = super::Modules::new(preferred);
    loop {
        let path = wide_slice(&entry.szExePath);
        let name = if path.is_empty() {
            wide_slice(&entry.szModule)
        } else {
            path
        };
        if !name.is_empty() {
            let base = entry.modBaseAddr as u64;
            modules.insert(name, base);
        }
        if unsafe { Module32NextW(snap.as_raw_handle(), &mut entry) } == 0 {
            if unsafe { GetLastError() } != ERROR_NO_MORE_FILES {
                return (Vec::new(), true, false);
            }
            break;
        }
    }
    let (modules, truncated) = modules.finish();
    (modules, false, truncated)
}

fn read_services() -> (Vec<ServiceRow>, bool) {
    let t=std::time::Instant::now();
    let out=measured_read_services();
    tick(4,t);
    out
}
fn measured_read_services() -> (Vec<ServiceRow>, bool) {
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE) };
    if manager.is_null() {
        return (Vec::new(), true);
    }
    let manager = ServiceHandle(manager);
    let mut buffer = Buffer::new(32 * 1024);
    let mut needed = 0u32;
    let mut returned = 0u32;
    loop {
        // 缓冲区扩大后从头枚举。沿用上次的 resume 会跳过尚未消费的条目。
        let mut resume = 0u32;
        let ok = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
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
        if error != ERROR_MORE_DATA
            || needed == 0
            || needed as usize > SERVICE_BUFFER_CAP
            || buffer.len() >= SERVICE_BUFFER_CAP
        {
            return (Vec::new(), true);
        }
        // needed 表示剩余条目的字节数。从头重试时必须严格增长，否则可能反复缩放。
        let next = (buffer.len() * 2)
            .max(needed as usize)
            .min(SERVICE_BUFFER_CAP);
        buffer = Buffer::new(next);
    }
    type Entry = windows_sys::Win32::System::Services::ENUM_SERVICE_STATUS_PROCESSW;
    // SAFETY: 仅解析成功枚举的 Win32 整数和指针字段，先校验整个数组。
    let Ok(entries) = (unsafe { buffer.rows::<Entry>(0, returned as usize) }) else {
        return (Vec::new(), true);
    };
    let mut services = Vec::new();
    let mut unavailable = false;
    for entry in entries {
        let pid = entry.ServiceStatusProcess.dwProcessId;
        if pid == 0 {
            continue;
        }
        let Ok(name) = buffer.wide(entry.lpServiceName, 256) else {
            unavailable = true;
            continue;
        };
        if let Some(name) = service_name(&name) {
            services.push(ServiceRow { name, pid });
        }
    }
    (services, unavailable)
}

struct ServiceHandle(SC_HANDLE);

impl Drop for ServiceHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

fn toolhelp(flags: u32, pid: u32) -> io::Result<OwnedHandle> {
    let handle = unsafe { CreateToolhelp32Snapshot(flags, pid) };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

fn wide_slice(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_projection_skips_details_and_preserves_current_owner() {
        let pid = std::process::id();
        let ids = BTreeSet::from([pid]);
        let sample = sample_for(Some(&ids)).unwrap();
        assert!(sample.services_unavailable && sample.services.is_empty());
        assert!(sample.processes.iter().all(|p| p.modules.is_empty() && p.threads.is_empty()));
        assert!(sample.processes.iter().filter(|p| p.pid != pid).all(|p| {
            p.start_unix_ns.is_none() && p.image.is_none()
        }));
        let row = sample.processes.iter().find(|p| p.pid == pid).unwrap();
        assert!(row.start_unix_ns.is_some() && row.image.is_some());
        let full = sample_for(None).unwrap();
        let current = full.processes.iter().find(|p| p.pid == pid).unwrap();
        assert_eq!(row.start_unix_ns, current.start_unix_ns);
        assert_eq!(row.name, current.name);
        assert_eq!(row.image, current.image);
        assert!(!current.threads.is_empty());
    }

    #[test]
    fn filetime_epoch_is_zero_unix_time() {
        assert_eq!(filetime_to_unix_ns(WINDOWS_EPOCH_100NS), Some(0));
        assert_eq!(filetime_to_unix_ns(WINDOWS_EPOCH_100NS + 1), Some(100));
        assert!(filetime_to_unix_ns(WINDOWS_EPOCH_100NS - 1).is_none());
    }
}
