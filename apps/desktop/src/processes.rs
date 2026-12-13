//! 只读全机进程与软件分组实时快照采集器（Plan 063）。
//!
//! 仅在收到桌面桥接 `process-query` 请求时按需采集，不引入后台常驻线程，不落盘，不申请管理员权限。
//! Windows 使用已锁定的 `windows-sys` Toolhelp + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
//! `K32GetProcessMemoryInfo` / `GetProcessTimes` / `GetProcessIoCounters` / `GetProcessHandleCount`；
//! Linux 保留等价 `/proc` 只读技术储备，双平台共享统一的分组聚合与输出结构。

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use serde::Serialize;

const MAX_PROCESSES: usize = 160;
const MAX_GROUPS: usize = 80;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub category: &'static str,
    pub cpu_pct: Option<f64>,
    pub memory_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub threads: u32,
    pub handles: Option<u32>,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
    pub read_bps: Option<u64>,
    pub write_bps: Option<u64>,
    pub path: Option<String>,
    pub access: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftwareGroup {
    pub key: String,
    pub name: String,
    pub category: &'static str,
    pub count: usize,
    pub cpu_pct: Option<f64>,
    pub memory_bytes: u64,
    pub private_bytes: u64,
    pub threads: u64,
    pub handles: u64,
    pub read_bps: u64,
    pub write_bps: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub sample_path: Option<String>,
    pub pids: Vec<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSnapshot {
    pub ok: bool,
    pub platform: &'static str,
    pub logical_cpus: usize,
    pub elapsed_ms: Option<u64>,
    pub total_processes: usize,
    pub total_threads: u64,
    pub total_handles: u64,
    pub total_memory_bytes: u64,
    pub sampled_cpu_pct: Option<f64>,
    pub restricted_count: usize,
    pub groups: Vec<SoftwareGroup>,
    pub processes: Vec<ProcessEntry>,
}

#[derive(Clone, Debug)]
struct RawSample {
    pid: u32,
    parent_pid: u32,
    name: String,
    threads: u32,
    handles: Option<u32>,
    memory_bytes: Option<u64>,
    private_bytes: Option<u64>,
    cpu_time_100ns: Option<u64>,
    creation_key: u64,
    read_bytes: Option<u64>,
    write_bytes: Option<u64>,
    path: Option<String>,
    access: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct PrevCounter {
    creation_key: u64,
    cpu_time_100ns: Option<u64>,
    read_bytes: Option<u64>,
    write_bytes: Option<u64>,
}

#[derive(Default)]
pub struct ProcessSampler {
    last_at: Option<Instant>,
    previous: HashMap<u32, PrevCounter>,
}

impl ProcessSampler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sample(&mut self) -> ProcessSnapshot {
        let now = Instant::now();
        let elapsed = self.last_at.map(|prev| now.saturating_duration_since(prev));
        let elapsed_secs = elapsed.map(|d| d.as_secs_f64()).filter(|&s| s >= 0.05);
        let logical_cpus = logical_cpu_count().max(1);
        let raw_rows = collect_raw_processes();

        let mut next_prev = HashMap::with_capacity(raw_rows.len());
        let mut total_threads: u64 = 0;
        let mut total_handles: u64 = 0;
        let mut total_memory_bytes: u64 = 0;
        let mut restricted_count: usize = 0;
        let mut cpu_sum: f64 = 0.0;
        let mut any_cpu = false;

        let mut entries: Vec<ProcessEntry> = Vec::with_capacity(raw_rows.len());

        for row in raw_rows {
            total_threads = total_threads.saturating_add(u64::from(row.threads));
            if let Some(h) = row.handles {
                total_handles = total_handles.saturating_add(u64::from(h));
            }
            if let Some(mem) = row.memory_bytes {
                total_memory_bytes = total_memory_bytes.saturating_add(mem);
            }
            if row.access == "restricted" {
                restricted_count = restricted_count.saturating_add(1);
            }

            let prev = self
                .previous
                .get(&row.pid)
                .filter(|p| p.creation_key == row.creation_key);

            let cpu_pct = match (elapsed_secs, row.cpu_time_100ns, prev.and_then(|p| p.cpu_time_100ns)) {
                (Some(dt), Some(curr), Some(old)) if curr >= old => {
                    let delta_secs = (curr - old) as f64 / 10_000_000.0;
                    let pct = ((delta_secs / (dt * logical_cpus as f64)) * 100.0).clamp(0.0, 100.0);
                    let rounded = (pct * 10.0).round() / 10.0;
                    cpu_sum += rounded;
                    any_cpu = true;
                    Some(rounded)
                }
                _ => None,
            };

            let read_bps = match (elapsed_secs, row.read_bytes, prev.and_then(|p| p.read_bytes)) {
                (Some(dt), Some(curr), Some(old)) if curr >= old => {
                    Some(((curr - old) as f64 / dt).round() as u64)
                }
                _ => None,
            };

            let write_bps = match (elapsed_secs, row.write_bytes, prev.and_then(|p| p.write_bytes)) {
                (Some(dt), Some(curr), Some(old)) if curr >= old => {
                    Some(((curr - old) as f64 / dt).round() as u64)
                }
                _ => None,
            };

            next_prev.insert(
                row.pid,
                PrevCounter {
                    creation_key: row.creation_key,
                    cpu_time_100ns: row.cpu_time_100ns,
                    read_bytes: row.read_bytes,
                    write_bytes: row.write_bytes,
                },
            );

            let category = classify_process(&row.name, row.path.as_deref());
            entries.push(ProcessEntry {
                pid: row.pid,
                parent_pid: row.parent_pid,
                name: row.name,
                category,
                cpu_pct,
                memory_bytes: row.memory_bytes,
                private_bytes: row.private_bytes,
                threads: row.threads,
                handles: row.handles,
                read_bytes: row.read_bytes,
                write_bytes: row.write_bytes,
                read_bps,
                write_bps,
                path: row.path,
                access: row.access,
            });
        }

        self.last_at = Some(now);
        self.previous = next_prev;

        let total_processes = entries.len();
        let groups = aggregate_groups(&entries);

        entries.sort_by(|a, b| {
            let cpu_cmp = b
                .cpu_pct
                .unwrap_or(-1.0)
                .total_cmp(&a.cpu_pct.unwrap_or(-1.0));
            if cpu_cmp != std::cmp::Ordering::Equal {
                return cpu_cmp;
            }
            let mem_cmp = b
                .memory_bytes
                .unwrap_or(0)
                .cmp(&a.memory_bytes.unwrap_or(0));
            if mem_cmp != std::cmp::Ordering::Equal {
                return mem_cmp;
            }
            a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())
        });
        entries.truncate(MAX_PROCESSES);

        ProcessSnapshot {
            ok: true,
            platform: current_platform(),
            logical_cpus,
            elapsed_ms: elapsed.map(|d| d.as_millis() as u64),
            total_processes,
            total_threads,
            total_handles,
            total_memory_bytes,
            sampled_cpu_pct: any_cpu.then_some(((cpu_sum.min(100.0)) * 10.0).round() / 10.0),
            restricted_count,
            groups,
            processes: entries,
        }
    }
}

fn aggregate_groups(entries: &[ProcessEntry]) -> Vec<SoftwareGroup> {
    struct Acc {
        name: String,
        category: &'static str,
        count: usize,
        cpu_sum: f64,
        has_cpu: bool,
        memory_bytes: u64,
        private_bytes: u64,
        threads: u64,
        handles: u64,
        read_bps: u64,
        write_bps: u64,
        read_bytes: u64,
        write_bytes: u64,
        sample_path: Option<String>,
        pids: Vec<u32>,
    }

    let mut map: BTreeMap<String, Acc> = BTreeMap::new();
    for entry in entries {
        let key = entry.name.to_ascii_lowercase();
        let acc = map.entry(key).or_insert_with(|| Acc {
            name: entry.name.clone(),
            category: entry.category,
            count: 0,
            cpu_sum: 0.0,
            has_cpu: false,
            memory_bytes: 0,
            private_bytes: 0,
            threads: 0,
            handles: 0,
            read_bps: 0,
            write_bps: 0,
            read_bytes: 0,
            write_bytes: 0,
            sample_path: entry.path.clone(),
            pids: Vec::new(),
        });
        acc.count += 1;
        if let Some(cpu) = entry.cpu_pct {
            acc.cpu_sum += cpu;
            acc.has_cpu = true;
        }
        acc.memory_bytes = acc
            .memory_bytes
            .saturating_add(entry.memory_bytes.unwrap_or(0));
        acc.private_bytes = acc
            .private_bytes
            .saturating_add(entry.private_bytes.unwrap_or(0));
        acc.threads = acc.threads.saturating_add(u64::from(entry.threads));
        acc.handles = acc
            .handles
            .saturating_add(u64::from(entry.handles.unwrap_or(0)));
        acc.read_bps = acc.read_bps.saturating_add(entry.read_bps.unwrap_or(0));
        acc.write_bps = acc.write_bps.saturating_add(entry.write_bps.unwrap_or(0));
        acc.read_bytes = acc
            .read_bytes
            .saturating_add(entry.read_bytes.unwrap_or(0));
        acc.write_bytes = acc
            .write_bytes
            .saturating_add(entry.write_bytes.unwrap_or(0));
        if acc.sample_path.is_none() && entry.path.is_some() {
            acc.sample_path = entry.path.clone();
        }
        if acc.pids.len() < 32 {
            acc.pids.push(entry.pid);
        }
    }

    let mut groups: Vec<SoftwareGroup> = map
        .into_iter()
        .map(|(key, acc)| SoftwareGroup {
            key,
            name: acc.name,
            category: acc.category,
            count: acc.count,
            cpu_pct: acc
                .has_cpu
                .then_some(((acc.cpu_sum.min(100.0)) * 10.0).round() / 10.0),
            memory_bytes: acc.memory_bytes,
            private_bytes: acc.private_bytes,
            threads: acc.threads,
            handles: acc.handles,
            read_bps: acc.read_bps,
            write_bps: acc.write_bps,
            read_bytes: acc.read_bytes,
            write_bytes: acc.write_bytes,
            sample_path: acc.sample_path,
            pids: acc.pids,
        })
        .collect();

    groups.sort_by(|a, b| {
        let cpu_cmp = b
            .cpu_pct
            .unwrap_or(-1.0)
            .total_cmp(&a.cpu_pct.unwrap_or(-1.0));
        if cpu_cmp != std::cmp::Ordering::Equal {
            return cpu_cmp;
        }
        let mem_cmp = b.memory_bytes.cmp(&a.memory_bytes);
        if mem_cmp != std::cmp::Ordering::Equal {
            return mem_cmp;
        }
        a.key.cmp(&b.key)
    });
    groups.truncate(MAX_GROUPS);
    groups
}

fn classify_process(name: &str, path: Option<&str>) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("winstrata") {
        return "winstrata";
    }
    if matches!(
        lower.as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "msedgewebview2.exe"
            | "firefox.exe"
            | "brave.exe"
            | "opera.exe"
            | "arc.exe"
            | "chrome"
            | "firefox"
            | "chromium"
    ) {
        return "browser";
    }
    if matches!(
        lower.as_str(),
        "code.exe"
            | "antigravity.exe"
            | "cursor.exe"
            | "node.exe"
            | "python.exe"
            | "python3.exe"
            | "cargo.exe"
            | "rustc.exe"
            | "rust-analyzer.exe"
            | "git.exe"
            | "pwsh.exe"
            | "powershell.exe"
            | "windowsterminal.exe"
            | "conhost.exe"
            | "cmd.exe"
            | "devenv.exe"
            | "idea64.exe"
            | "node"
            | "python3"
            | "cargo"
            | "rustc"
    ) {
        return "dev";
    }
    if matches!(
        lower.as_str(),
        "system"
            | "system idle process"
            | "registry"
            | "memory compression"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "svchost.exe"
            | "dwm.exe"
            | "winlogon.exe"
            | "fontdrvhost.exe"
            | "spoolsv.exe"
            | "searchindexer.exe"
            | "runtimebroker.exe"
            | "explorer.exe"
            | "ctfmon.exe"
            | "taskhostw.exe"
            | "sihost.exe"
            | "wmiprvse.exe"
            | "msmpeng.exe"
            | "securityhealthservice.exe"
            | "systemd"
    ) {
        return "system";
    }
    if let Some(p) = path {
        let lp = p.to_ascii_lowercase();
        if lp.contains("\\windows\\system32\\")
            || lp.contains("\\windows\\syswow64\\")
            || lp.starts_with("/usr/lib/systemd")
            || lp.starts_with("/sbin/")
        {
            return "system";
        }
    }
    "app"
}

fn current_platform() -> &'static str {
    #[cfg(windows)]
    {
        "windows"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        "other"
    }
}

fn logical_cpu_count() -> usize {
    #[cfg(windows)]
    {
        use std::mem::zeroed;
        use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
        let mut info: SYSTEM_INFO = unsafe { zeroed() };
        unsafe { GetSystemInfo(&mut info) };
        (info.dwNumberOfProcessors as usize).max(1)
    }
    #[cfg(not(windows))]
    {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    }
}

#[cfg(windows)]
fn collect_raw_processes() -> Vec<RawSample> {
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessHandleCount, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS, OpenProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

    let mut ok = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while ok {
        let pid = entry.th32ProcessID;
        let parent_pid = entry.th32ParentProcessID;
        let threads = entry.cntThreads;
        let end = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);

        let mut handles = None;
        let mut memory_bytes = None;
        let mut private_bytes = None;
        let mut cpu_time_100ns = None;
        let mut creation_key = 0u64;
        let mut read_bytes = None;
        let mut write_bytes = None;
        let mut path = None;
        let mut access = "restricted";

        if pid != 0 {
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                access = "ok";

                let mut mem: PROCESS_MEMORY_COUNTERS_EX = unsafe { zeroed() };
                mem.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                if unsafe {
                    K32GetProcessMemoryInfo(
                        handle,
                        (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                        mem.cb,
                    )
                } != 0
                {
                    memory_bytes = Some(mem.WorkingSetSize as u64);
                    private_bytes = Some(mem.PrivateUsage as u64);
                }

                let mut create: FILETIME = unsafe { zeroed() };
                let mut exit: FILETIME = unsafe { zeroed() };
                let mut kernel: FILETIME = unsafe { zeroed() };
                let mut user: FILETIME = unsafe { zeroed() };
                if unsafe { GetProcessTimes(handle, &mut create, &mut exit, &mut kernel, &mut user) }
                    != 0
                {
                    creation_key = filetime_u64(create);
                    cpu_time_100ns = Some(filetime_u64(kernel).saturating_add(filetime_u64(user)));
                }

                let mut io: IO_COUNTERS = unsafe { zeroed() };
                if unsafe { GetProcessIoCounters(handle, &mut io) } != 0 {
                    read_bytes = Some(io.ReadTransferCount);
                    write_bytes = Some(io.WriteTransferCount);
                }

                let mut hcount = 0u32;
                if unsafe { GetProcessHandleCount(handle, &mut hcount) } != 0 {
                    handles = Some(hcount);
                }

                let mut buf = [0u16; 520];
                let mut len = buf.len() as u32;
                if unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) } != 0
                    && len > 0
                {
                    path = Some(String::from_utf16_lossy(&buf[..len as usize]));
                }

                unsafe { CloseHandle(handle) };
            }
        }

        if pid != 0 || !name.is_empty() {
            out.push(RawSample {
                pid,
                parent_pid,
                name: if name.is_empty() {
                    format!("PID {pid}")
                } else {
                    name
                },
                threads,
                handles,
                memory_bytes,
                private_bytes,
                cpu_time_100ns,
                creation_key,
                read_bytes,
                write_bytes,
                path,
                access,
            });
        }

        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        ok = unsafe { Process32NextW(snap, &mut entry) } != 0;
        let _ = null_mut::<u8>();
    }

    unsafe { CloseHandle(snap) };
    out
}

#[cfg(windows)]
fn filetime_u64(ft: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

#[cfg(target_os = "linux")]
fn collect_raw_processes() -> Vec<RawSample> {
    use std::fs;

    let ticks_per_sec = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    let Ok(dir) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in dir.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let proc_dir = entry.path();
        let Ok(stat) = fs::read_to_string(proc_dir.join("stat")) else {
            continue;
        };
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
            continue;
        };
        let name = stat[open + 1..close].to_owned();
        let rest: Vec<&str> = stat[close + 2..].split_whitespace().collect();
        if rest.len() < 20 {
            continue;
        }
        let parent_pid = rest[1].parse::<u32>().unwrap_or(0);
        let utime = rest[11].parse::<u64>().unwrap_or(0);
        let stime = rest[12].parse::<u64>().unwrap_or(0);
        let threads = rest[17].parse::<u32>().unwrap_or(1);
        let start_ticks = rest[19].parse::<u64>().unwrap_or(0);
        let cpu_time_100ns = Some(
            utime
                .saturating_add(stime)
                .saturating_mul(10_000_000)
                / ticks_per_sec,
        );

        let mut memory_bytes = None;
        if let Ok(status) = fs::read_to_string(proc_dir.join("status")) {
            for line in status.lines() {
                if let Some(val) = line.strip_prefix("VmRSS:") {
                    if let Some(kib) = val.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        memory_bytes = Some(kib.saturating_mul(1024));
                    }
                    break;
                }
            }
        }

        let mut read_bytes = None;
        let mut write_bytes = None;
        if let Ok(io_text) = fs::read_to_string(proc_dir.join("io")) {
            for line in io_text.lines() {
                if let Some(v) = line.strip_prefix("read_bytes:") {
                    read_bytes = v.trim().parse::<u64>().ok();
                } else if let Some(v) = line.strip_prefix("write_bytes:") {
                    write_bytes = v.trim().parse::<u64>().ok();
                }
            }
        }

        let handles = fs::read_dir(proc_dir.join("fd"))
            .ok()
            .map(|d| d.count() as u32);
        let path = fs::read_link(proc_dir.join("exe"))
            .ok()
            .map(|p| p.to_string_lossy().into_owned());

        out.push(RawSample {
            pid,
            parent_pid,
            name,
            threads,
            handles,
            memory_bytes,
            private_bytes: memory_bytes,
            cpu_time_100ns,
            creation_key: start_ticks,
            read_bytes,
            write_bytes,
            path,
            access: if memory_bytes.is_some() { "ok" } else { "restricted" },
        });
    }
    out
}

#[cfg(not(any(windows, target_os = "linux")))]
fn collect_raw_processes() -> Vec<RawSample> {
    Vec::new()
}
