//! 预算只读取自身。桌面首次读取状态时另做一次进程树快照。

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessResources {
    pub cpu_us: Option<u64>,
    #[serde(rename = "rssKiB")]
    pub rss_kib: Option<u64>,
    #[serde(rename = "peakRssKiB")]
    pub peak_rss_kib: Option<u64>,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
}

impl ProcessResources {
    pub fn current() -> Self {
        let (rss_kib, peak_rss_kib) = memory_kib();
        let (read_bytes, write_bytes) = io_bytes();
        let cpu_us = process_cpu().and_then(|(ticks, hz)| {
            let us = (u128::from(ticks) * 1_000_000).checked_div(u128::from(hz))?;
            u64::try_from(us).ok()
        });
        Self {
            cpu_us,
            rss_kib,
            peak_rss_kib,
            read_bytes,
            write_bytes,
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn process_cpu() -> Option<(u64, u64)> {
    // 启动常短于一个调度节拍，使用进程 CPU 时钟保留短样本精度。
    let mut stamp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: 时钟仅覆盖当前进程，内核写入一个有效的 timespec。
    if unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut stamp) } != 0 {
        return None;
    }
    let ns = u64::try_from(stamp.tv_sec)
        .ok()?
        .checked_mul(1_000_000_000)?
        .checked_add(u64::try_from(stamp.tv_nsec).ok()?)?;
    Some((ns, 1_000_000_000))
}

#[cfg(target_os = "linux")]
fn counters(path: &str, first: &str, second: &str) -> (Option<u64>, Option<u64>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (None, None);
    };
    let read = |key: &str| {
        let value = text.lines().find_map(|line| line.strip_prefix(key))?;
        value.split_whitespace().next()?.parse().ok()
    };
    (read(first), read(second))
}

#[cfg(target_os = "linux")]
pub(crate) fn memory_kib() -> (Option<u64>, Option<u64>) {
    counters("/proc/self/status", "VmRSS:", "VmHWM:")
}

#[cfg(target_os = "linux")]
fn io_bytes() -> (Option<u64>, Option<u64>) {
    counters("/proc/self/io", "rchar:", "wchar:")
}

#[cfg(windows)]
fn io_bytes() -> (Option<u64>, Option<u64>) {
    // SAFETY: 当前进程伪句柄无需关闭。
    io_bytes_of(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() })
}

#[cfg(windows)]
fn io_bytes_of(handle: windows_sys::Win32::Foundation::HANDLE) -> (Option<u64>, Option<u64>) {
    use windows_sys::Win32::System::Threading::{GetProcessIoCounters, IO_COUNTERS};

    let mut counters = IO_COUNTERS::default();
    // SAFETY: 仅查询传入的进程句柄，输出结构体由调用方持有。
    if unsafe { GetProcessIoCounters(handle, &mut counters) } == 0 {
        return (None, None);
    }
    (
        Some(counters.ReadTransferCount),
        Some(counters.WriteTransferCount),
    )
}

#[cfg(target_os = "windows")]
pub(crate) fn process_cpu() -> Option<(u64, u64)> {
    // SAFETY: 当前进程伪句柄无需关闭。
    process_cpu_of(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() })
}

#[cfg(windows)]
fn process_cpu_of(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<(u64, u64)> {
    use windows_sys::Win32::System::Threading::GetProcessTimes;

    let mut created = zero_filetime();
    let mut exited = zero_filetime();
    let mut kernel = zero_filetime();
    let mut user = zero_filetime();
    // SAFETY: 调用方持有有效进程句柄，四个输出参数在调用期间独占可写。
    let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    let ticks = filetime_u64(kernel).saturating_add(filetime_u64(user));
    Some((ticks, 10_000_000))
}

#[cfg(target_os = "windows")]
pub(crate) fn memory_kib() -> (Option<u64>, Option<u64>) {
    // SAFETY: 当前进程伪句柄无需关闭。
    memory_kib_of(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() })
}

#[cfg(windows)]
fn memory_kib_of(handle: windows_sys::Win32::Foundation::HANDLE) -> (Option<u64>, Option<u64>) {
    use std::mem::size_of;

    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };

    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: 结构体大小与 cb 一致，输出位于当前栈帧。
    let ok = unsafe { GetProcessMemoryInfo(handle, &mut counters, counters.cb) };
    if ok == 0 {
        return (None, None);
    }
    (
        u64::try_from(counters.WorkingSetSize / 1024).ok(),
        u64::try_from(counters.PeakWorkingSetSize / 1024).ok(),
    )
}

#[cfg(target_os = "windows")]
fn zero_filetime() -> windows_sys::Win32::Foundation::FILETIME {
    windows_sys::Win32::Foundation::FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }
}

#[cfg(target_os = "windows")]
fn filetime_u64(value: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)
}

#[path = "startup_tree.rs"]
mod tree;
pub use tree::StartupFootprint;
