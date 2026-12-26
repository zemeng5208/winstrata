//! 只跟随桌面宿主的后代。子进程按创建时间校验归属，服务由已连接的 IPC 提供。
//! 工作集按进程求和，共享页可能重复。这里不累计各进程不同时刻的历史峰值。
use super::ProcessResources;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const MAX_TREE: usize = 512;
const MAX_ROWS: usize = 65_536;

#[derive(Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StartupFootprint {
    tree_processes: Option<u32>,
    tree_gaps: Option<u32>,
    #[serde(rename = "treeRssKiB")]
    tree_rss_kib: Option<u64>,
    tree_cpu_us: Option<u64>,
    tree_read_bytes: Option<u64>,
    tree_write_bytes: Option<u64>,
    #[serde(rename = "serviceRssKiB")]
    service_rss_kib: Option<u64>,
    service_cpu_us: Option<u64>,
}

type Children = BTreeMap<u32, Vec<u32>>;

impl StartupFootprint {
    pub fn measure(host: ProcessResources, server: Option<u32>) -> Self {
        Self::collect(host, server, |_, _, _| {})
    }

    /// 只读枚举当前宿主及其后代，避免为独立页面另做一次进程枚举。
    /// 回调中的创建时间只用于区分同一系统上的进程实例。
    pub fn sample_tree(visit: impl FnMut(u32, u64, ProcessResources)) -> Option<u32> {
        Self::collect(ProcessResources::current(), None, visit).tree_gaps
    }

    fn collect(
        host: ProcessResources,
        server: Option<u32>,
        mut visit: impl FnMut(u32, u64, ProcessResources),
    ) -> Self {
        let root = std::process::id();
        let mut result = Self::default();
        if let Some((_, service)) = server.filter(|p| *p != root).and_then(native::read) {
            result.service_rss_kib = service.rss_kib;
            result.service_cpu_us = service.cpu_us;
        }
        let Some((birth, mut children)) = native::children(root) else {
            return result;
        };
        visit(root, birth, host);
        // 未启动子进程时只需宿主计数，避免构造遍历队列和去重集合。
        let mut seen = BTreeSet::new();
        let mut pending = Vec::new();
        if children.contains_key(&root) {
            seen.insert(root);
            pending.push((root, birth));
        }
        let mut totals = host;
        let mut gaps = 0;
        // 可识别的进程也可能缺少单项计数。每个进程最多记一次，保留其他可核实的总量。
        let mut incomplete = u32::from(
            host.rss_kib.is_none() || host.cpu_us.is_none()
                || host.read_bytes.is_none() || host.write_bytes.is_none(),
        );
        let mut measured = 1;
        while let Some((parent, start)) = pending.pop() {
            for pid in children.remove(&parent).unwrap_or_default() {
                if seen.len() >= MAX_TREE || !seen.insert(pid) {
                    gaps += 1;
                    continue;
                }
                let Some((born, usage)) = native::read(pid).filter(|(t, _)| *t >= start) else {
                    gaps += 1;
                    continue;
                };
                visit(pid, born, usage);
                measured += 1;
                pending.push((pid, born));
                let mut partial = false;
                let mut add = |total: &mut Option<u64>, value: Option<u64>| {
                    let sum = total.and_then(|a| a.checked_add(value?));
                    partial |= value.is_none() || (total.is_some() && sum.is_none());
                    *total = sum;
                };
                add(&mut totals.rss_kib, usage.rss_kib);
                add(&mut totals.cpu_us, usage.cpu_us);
                add(&mut totals.read_bytes, usage.read_bytes);
                add(&mut totals.write_bytes, usage.write_bytes);
                incomplete += u32::from(partial);
            }
        }
        result.tree_processes = Some(measured);
        result.tree_gaps = Some(gaps + incomplete);
        if gaps == 0 {
            result.tree_rss_kib = totals.rss_kib;
            result.tree_cpu_us = totals.cpu_us;
            result.tree_read_bytes = totals.read_bytes;
            result.tree_write_bytes = totals.write_bytes;
        }
        result
    }
}

#[cfg(target_os = "linux")]
mod native {
    use super::super::counters;
    use super::*;
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    fn stat(pid: u32) -> Option<(u32, u64, u64)> {
        let raw = fs::read(format!("/proc/{pid}/stat")).ok()?;
        let tail = raw.rsplit(|b| *b == b')').next()?;
        let mut it = std::str::from_utf8(tail).ok()?.split_whitespace();
        let parent = it.nth(1)?.parse().ok()?;
        let user = it.nth(9)?.parse::<u64>().ok()?;
        let ticks = user.checked_add(it.next()?.parse().ok()?)?;
        let start = it.nth(6)?.parse().ok()?;
        Some((parent, start, ticks))
    }

    // Linux 将子进程挂在实际创建它的线程下。全部线程均无子进程时跳过系统级扫描。
    // 缺少 children、线程同时退出或超过上限时，仍使用受限的 /proc 快照。
    fn no_children() -> Option<bool> {
        let tasks = fs::read_dir("/proc/self/task").ok()?;
        let mut found = false;
        for (i, task) in tasks.enumerate() {
            if i == MAX_TREE {
                return None;
            }
            found = true;
            use std::io::Read;
            let mut file = fs::File::open(task.ok()?.path().join("children")).ok()?;
            if file.read(&mut [0u8; 1]).ok()? != 0 {
                return Some(false);
            }
        }
        Some(found)
    }

    pub(super) fn children(root: u32) -> Option<(u64, Children)> {
        let mut index = Children::new();
        if no_children() == Some(true) {
            return Some((stat(root)?.1, index));
        }
        let uid = fs::metadata("/proc/self").ok()?.uid();
        for (i, entry) in fs::read_dir("/proc").ok()?.take(MAX_ROWS + 1).enumerate() {
            if i == MAX_ROWS {
                return None;
            }
            let entry = entry.ok()?;
            let Some(pid) = entry.file_name().to_str()?.parse::<u32>().ok() else {
                continue;
            };
            if entry.metadata().ok().is_some_and(|m| m.uid() == uid)
                && let Some((parent, _, _)) = stat(pid)
            {
                index.entry(parent).or_default().push(pid);
            }
        }
        Some((stat(root)?.1, index))
    }

    pub(super) fn read(pid: u32) -> Option<(u64, ProcessResources)> {
        let (parent, birth, ticks) = stat(pid)?;
        let (rss_kib, peak_rss_kib) = counters(&format!("/proc/{pid}/status"), "VmRSS:", "VmHWM:");
        let (read_bytes, write_bytes) = counters(&format!("/proc/{pid}/io"), "rchar:", "wchar:");
        let (p, b, _) = stat(pid)?;
        if (parent, birth) != (p, b) {
            return None;
        }
        // SAFETY: 查询系统只读时钟频率。不可用时不推算 CPU 时间。
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        let cpu_us = u64::try_from(hz)
            .ok()
            .and_then(|hz| ticks.checked_mul(1_000_000)?.checked_div(hz));
        Some((
            birth,
            ProcessResources {
                rss_kib,
                peak_rss_kib,
                cpu_us,
                read_bytes,
                write_bytes,
            },
        ))
    }
}

#[cfg(windows)]
mod native {
    use super::super::{filetime_u64, io_bytes_of, memory_kib_of, zero_filetime};
    use super::*;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Threading::*;

    pub(super) fn children(root: u32) -> Option<(u64, Children)> {
        let mut index = Children::new();
        let birth = read(root)?.0;
        // SAFETY: 只请求进程快照。无效句柄不交给 OwnedHandle，遍历期间保持其有效。
        let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            return None;
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: 结构体大小与类型匹配，期间没有并发访问。
        if unsafe { Process32FirstW(handle.as_raw_handle(), &mut entry) } == 0 {
            return None;
        }
        for _ in 0..MAX_ROWS {
            index
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
            if unsafe { Process32NextW(handle.as_raw_handle(), &mut entry) } == 0 {
                return (unsafe { GetLastError() } == ERROR_NO_MORE_FILES)
                    .then_some((birth, index));
            }
        }
        None
    }

    pub(super) fn read(pid: u32) -> Option<(u64, ProcessResources)> {
        // SAFETY: 仅查询资源。句柄有效期覆盖 CPU、内存、I/O 三组读取。
        let raw = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            return None;
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let raw = handle.as_raw_handle();
        let [mut created, mut exit, mut kernel, mut user] = [zero_filetime(); 4];
        if unsafe { GetProcessTimes(raw, &mut created, &mut exit, &mut kernel, &mut user) } == 0
            // 正在运行的进程没有可用的退出时间。直接检查进程句柄的信号。
            || unsafe { WaitForSingleObject(raw, 0) } != windows_sys::Win32::Foundation::WAIT_TIMEOUT
        {
            return None;
        }
        let cpu_us = filetime_u64(kernel)
            .checked_add(filetime_u64(user))
            .map(|t| t / 10);
        let (read_bytes, write_bytes) = io_bytes_of(raw);
        let (rss_kib, peak_rss_kib) = memory_kib_of(raw);
        Some((
            filetime_u64(created),
            ProcessResources {
                rss_kib,
                peak_rss_kib,
                cpu_us,
                read_bytes,
                write_bytes,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn exited_child_without_resident_memory_is_a_gap_until_reaped() {
        use std::process::Command;
        use std::time::{Duration, Instant};

        // 子进程已退出但仍在进程表内，stat 还可读，status 不再提供 VmRSS。
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        let path = format!("/proc/{pid}/status");
        let start = Instant::now();
        let exited = loop {
            if std::fs::read_to_string(&path).unwrap().lines()
                .any(|line| line.starts_with("State:") && line.split_whitespace().nth(1) == Some("Z"))
            {
                break true;
            }
            if start.elapsed() >= Duration::from_secs(1) {
                break false;
            }
            std::thread::yield_now();
        };
        let mut child_memory = None;
        let result = StartupFootprint::collect(ProcessResources::current(), None, |id, _, usage| {
            if id == pid {
                child_memory = Some(usage.rss_kib);
            }
        });
        child.wait().unwrap();
        assert!(exited);
        assert_eq!(child_memory, Some(None));
        assert!(result.tree_processes.unwrap() >= 2);
        assert!(result.tree_rss_kib.is_none());
        assert!(result.tree_gaps.unwrap() >= 1);
    }

    #[test]
    fn a_missing_host_metric_keeps_other_totals_and_reports_one_gap() {
        let mut host = ProcessResources::current();
        host.rss_kib = None;
        host.read_bytes = None;
        let result = StartupFootprint::measure(host, None);
        assert!(result.tree_gaps.unwrap() >= 1);
        assert_eq!(result.tree_rss_kib, None);
        assert_eq!(result.tree_read_bytes, None);
        if result.tree_processes == Some(1) && result.tree_gaps == Some(1) {
            assert_eq!(result.tree_cpu_us, host.cpu_us);
            assert_eq!(result.tree_write_bytes, host.write_bytes);
        }
    }

    #[test]
    fn live_child_is_counted_without_logging_process_identity() {
        use std::process::{Command, Stdio};
        #[cfg(windows)]
        let mut cmd = Command::new("cmd.exe");
        #[cfg(windows)]
        cmd.args(["/d", "/q"]);
        #[cfg(target_os = "linux")]
        let mut cmd = Command::new("cat");
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let host = ProcessResources::current();
        let snapshot = StartupFootprint::measure(host, Some(child.id()));
        drop(child.stdin.take());
        child.wait().unwrap();
        assert!(snapshot.tree_processes.unwrap() >= 2);
        assert!(snapshot.service_cpu_us.is_some());
        assert!(snapshot.service_rss_kib.is_some());
        if snapshot.tree_gaps == Some(0) {
            assert!(snapshot.tree_rss_kib.unwrap() >= host.rss_kib.unwrap());
            assert!(snapshot.tree_cpu_us.unwrap() >= host.cpu_us.unwrap());
        }
    }
}
