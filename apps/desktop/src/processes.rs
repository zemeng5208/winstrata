//! 只读全机进程与软件分组实时快照采集器（Plan 063 + Plan 065 开发者与安全审计增强）。
//!
//! 仅在收到桌面桥接 `process-query` 请求时按需采集，不引入后台常驻线程，不落盘，不申请管理员权限。
//! Windows 使用已锁定的 `windows-sys` Toolhelp + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
//! `K32GetProcessMemoryInfo` / `GetProcessTimes` / `GetProcessIoCounters` / `GetProcessHandleCount` /
//! `ProcessIdToSessionId` / `IsWow64Process` / `OpenProcessToken` (`TokenElevation` / `TokenIntegrityLevel`)；
//! Linux 保留等价 `/proc` 只读技术储备，双平台共享统一的分组聚合与安全审计标记结构。

use std::collections::{BTreeMap, HashMap};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

const MAX_PROCESSES: usize = 160;
const MAX_GROUPS: usize = 80;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    pub parent_name: Option<String>,
    pub name: String,
    pub category: &'static str,
    pub cpu_pct: Option<f64>,
    pub kernel_cpu_ms: Option<u64>,
    pub user_cpu_ms: Option<u64>,
    pub memory_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub peak_memory_bytes: Option<u64>,
    pub page_faults: Option<u32>,
    pub threads: u32,
    pub handles: Option<u32>,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
    pub read_bps: Option<u64>,
    pub write_bps: Option<u64>,
    pub io_ops: Option<u64>,
    pub session_id: Option<u32>,
    pub arch: &'static str,
    pub elevated: Option<bool>,
    pub integrity: &'static str,
    pub started_unix_sec: Option<u64>,
    pub uptime_sec: Option<u64>,
    pub path: Option<String>,
    pub path_zone: &'static str,
    pub audit_flags: Vec<&'static str>,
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
    pub kernel_cpu_ms: u64,
    pub user_cpu_ms: u64,
    pub memory_bytes: u64,
    pub private_bytes: u64,
    pub peak_memory_bytes: u64,
    pub threads: u64,
    pub handles: u64,
    pub read_bps: u64,
    pub write_bps: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub total_io_ops: u64,
    pub elevated_count: usize,
    pub flagged_count: usize,
    pub path_zone: &'static str,
    pub arch_summary: &'static str,
    pub audit_flags: Vec<&'static str>,
    pub oldest_uptime_sec: Option<u64>,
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
    pub elevated_count: usize,
    pub flagged_count: usize,
    pub wow64_count: usize,
    pub session0_count: usize,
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
    peak_memory_bytes: Option<u64>,
    page_faults: Option<u32>,
    cpu_time_100ns: Option<u64>,
    kernel_cpu_ms: Option<u64>,
    user_cpu_ms: Option<u64>,
    creation_key: u64,
    started_unix_sec: Option<u64>,
    read_bytes: Option<u64>,
    write_bytes: Option<u64>,
    io_ops: Option<u64>,
    session_id: Option<u32>,
    arch: &'static str,
    elevated: Option<bool>,
    integrity: &'static str,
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
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let elapsed = self.last_at.map(|prev| now.saturating_duration_since(prev));
        let elapsed_secs = elapsed.map(|d| d.as_secs_f64()).filter(|&s| s >= 0.05);
        let logical_cpus = logical_cpu_count().max(1);
        let raw_rows = collect_raw_processes();

        let pid_names: HashMap<u32, String> = raw_rows
            .iter()
            .map(|r| (r.pid, r.name.clone()))
            .collect();

        let mut next_prev = HashMap::with_capacity(raw_rows.len());
        let mut total_threads: u64 = 0;
        let mut total_handles: u64 = 0;
        let mut total_memory_bytes: u64 = 0;
        let mut restricted_count: usize = 0;
        let mut elevated_count: usize = 0;
        let mut flagged_count: usize = 0;
        let mut wow64_count: usize = 0;
        let mut session0_count: usize = 0;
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
            if row.elevated == Some(true) || matches!(row.integrity, "high" | "system") {
                elevated_count = elevated_count.saturating_add(1);
            }
            if row.arch == "wow64-x86" {
                wow64_count = wow64_count.saturating_add(1);
            }
            if row.session_id == Some(0) {
                session0_count = session0_count.saturating_add(1);
            }

            let prev = self
                .previous
                .get(&row.pid)
                .filter(|p| p.creation_key == row.creation_key);

            let cpu_pct = match (
                elapsed_secs,
                row.cpu_time_100ns,
                prev.and_then(|p| p.cpu_time_100ns),
            ) {
                (Some(dt), Some(curr), Some(old)) if curr >= old => {
                    let delta_secs = (curr - old) as f64 / 10_000_000.0;
                    let pct =
                        ((delta_secs / (dt * logical_cpus as f64)) * 100.0).clamp(0.0, 100.0);
                    let rounded = (pct * 10.0).round() / 10.0;
                    cpu_sum += rounded;
                    any_cpu = true;
                    Some(rounded)
                }
                _ => None,
            };

            let read_bps = match (
                elapsed_secs,
                row.read_bytes,
                prev.and_then(|p| p.read_bytes),
            ) {
                (Some(dt), Some(curr), Some(old)) if curr >= old => {
                    Some(((curr - old) as f64 / dt).round() as u64)
                }
                _ => None,
            };

            let write_bps = match (
                elapsed_secs,
                row.write_bytes,
                prev.and_then(|p| p.write_bytes),
            ) {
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
            let path_zone = classify_path_zone(row.path.as_deref());
            let uptime_sec = row
                .started_unix_sec
                .filter(|&s| s > 0 && now_unix >= s)
                .map(|s| now_unix - s);
            let parent_name = (row.parent_pid != 0 && row.parent_pid != row.pid)
                .then(|| pid_names.get(&row.parent_pid).cloned())
                .flatten();

            let audit_flags = compute_audit_flags(
                path_zone,
                row.elevated,
                row.integrity,
                row.session_id,
                row.arch,
                row.handles,
                row.memory_bytes,
                row.access,
            );
            if audit_flags.iter().any(|f| {
                matches!(
                    *f,
                    "temp_or_downloads_exec" | "session0_non_system_path" | "high_handles"
                )
            }) {
                flagged_count = flagged_count.saturating_add(1);
            }

            entries.push(ProcessEntry {
                pid: row.pid,
                parent_pid: row.parent_pid,
                parent_name,
                name: row.name,
                category,
                cpu_pct,
                kernel_cpu_ms: row.kernel_cpu_ms,
                user_cpu_ms: row.user_cpu_ms,
                memory_bytes: row.memory_bytes,
                private_bytes: row.private_bytes,
                peak_memory_bytes: row.peak_memory_bytes,
                page_faults: row.page_faults,
                threads: row.threads,
                handles: row.handles,
                read_bytes: row.read_bytes,
                write_bytes: row.write_bytes,
                read_bps,
                write_bps,
                io_ops: row.io_ops,
                session_id: row.session_id,
                arch: row.arch,
                elevated: row.elevated,
                integrity: row.integrity,
                started_unix_sec: row.started_unix_sec,
                uptime_sec,
                path: row.path,
                path_zone,
                audit_flags,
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
            elevated_count,
            flagged_count,
            wow64_count,
            session0_count,
            groups,
            processes: entries,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_audit_flags(
    path_zone: &'static str,
    elevated: Option<bool>,
    integrity: &'static str,
    session_id: Option<u32>,
    arch: &'static str,
    handles: Option<u32>,
    memory_bytes: Option<u64>,
    access: &'static str,
) -> Vec<&'static str> {
    let mut flags = Vec::new();
    if path_zone == "appdata_temp" {
        flags.push("temp_or_downloads_exec");
    }
    if elevated == Some(true) || matches!(integrity, "high" | "system") {
        flags.push("elevated");
    }
    if session_id == Some(0) && matches!(path_zone, "appdata_temp" | "user_profile" | "other") {
        flags.push("session0_non_system_path");
    }
    if arch == "wow64-x86" {
        flags.push("wow64_32bit");
    }
    if handles.is_some_and(|h| h >= 2000) {
        flags.push("high_handles");
    }
    if memory_bytes.is_some_and(|m| m >= 1024 * 1024 * 1024) {
        flags.push("high_memory");
    }
    if access == "restricted" {
        flags.push("restricted_handle");
    }
    flags
}

fn classify_path_zone(path: Option<&str>) -> &'static str {
    let Some(raw) = path else {
        return "unknown";
    };
    let lower = raw.replace('/', "\\").to_ascii_lowercase();
    if lower.contains("\\appdata\\local\\temp\\")
        || lower.contains("\\temp\\")
        || lower.contains("\\downloads\\")
        || lower.contains("\\users\\public\\")
        || lower.starts_with("/tmp/")
        || lower.starts_with("/dev/shm/")
    {
        return "appdata_temp";
    }
    if lower.contains("\\windows\\system32\\")
        || lower.contains("\\windows\\syswow64\\")
        || lower.contains("\\windows\\winsxs\\")
        || lower.starts_with("/usr/bin/")
        || lower.starts_with("/usr/sbin/")
        || lower.starts_with("/bin/")
        || lower.starts_with("/sbin/")
    {
        return "system32";
    }
    if lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\") {
        return "program_files";
    }
    if lower.contains("\\windows\\") {
        return "windows_other";
    }
    if lower.contains("\\users\\") || lower.starts_with("/home/") {
        return "user_profile";
    }
    "other"
}

fn aggregate_groups(entries: &[ProcessEntry]) -> Vec<SoftwareGroup> {
    struct Acc {
        name: String,
        category: &'static str,
        count: usize,
        cpu_sum: f64,
        has_cpu: bool,
        kernel_cpu_ms: u64,
        user_cpu_ms: u64,
        memory_bytes: u64,
        private_bytes: u64,
        peak_memory_bytes: u64,
        threads: u64,
        handles: u64,
        read_bps: u64,
        write_bps: u64,
        read_bytes: u64,
        write_bytes: u64,
        total_io_ops: u64,
        elevated_count: usize,
        flagged_count: usize,
        path_zone: &'static str,
        has_x64: bool,
        has_wow64: bool,
        audit_flags: Vec<&'static str>,
        oldest_uptime_sec: Option<u64>,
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
            kernel_cpu_ms: 0,
            user_cpu_ms: 0,
            memory_bytes: 0,
            private_bytes: 0,
            peak_memory_bytes: 0,
            threads: 0,
            handles: 0,
            read_bps: 0,
            write_bps: 0,
            read_bytes: 0,
            write_bytes: 0,
            total_io_ops: 0,
            elevated_count: 0,
            flagged_count: 0,
            path_zone: entry.path_zone,
            has_x64: false,
            has_wow64: false,
            audit_flags: Vec::new(),
            oldest_uptime_sec: None,
            sample_path: entry.path.clone(),
            pids: Vec::new(),
        });
        acc.count += 1;
        if let Some(cpu) = entry.cpu_pct {
            acc.cpu_sum += cpu;
            acc.has_cpu = true;
        }
        acc.kernel_cpu_ms = acc
            .kernel_cpu_ms
            .saturating_add(entry.kernel_cpu_ms.unwrap_or(0));
        acc.user_cpu_ms = acc
            .user_cpu_ms
            .saturating_add(entry.user_cpu_ms.unwrap_or(0));
        acc.memory_bytes = acc
            .memory_bytes
            .saturating_add(entry.memory_bytes.unwrap_or(0));
        acc.private_bytes = acc
            .private_bytes
            .saturating_add(entry.private_bytes.unwrap_or(0));
        acc.peak_memory_bytes = acc
            .peak_memory_bytes
            .max(entry.peak_memory_bytes.unwrap_or(0));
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
        acc.total_io_ops = acc.total_io_ops.saturating_add(entry.io_ops.unwrap_or(0));
        if entry.elevated == Some(true) || matches!(entry.integrity, "high" | "system") {
            acc.elevated_count += 1;
        }
        if entry.audit_flags.iter().any(|f| {
            matches!(
                *f,
                "temp_or_downloads_exec" | "session0_non_system_path" | "high_handles"
            )
        }) {
            acc.flagged_count += 1;
        }
        if acc.path_zone == "unknown" && entry.path_zone != "unknown" {
            acc.path_zone = entry.path_zone;
        }
        match entry.arch {
            "x64" | "x86_64" => acc.has_x64 = true,
            "wow64-x86" => acc.has_wow64 = true,
            _ => {}
        }
        for &flag in &entry.audit_flags {
            if !acc.audit_flags.contains(&flag) {
                acc.audit_flags.push(flag);
            }
        }
        if let Some(up) = entry.uptime_sec {
            acc.oldest_uptime_sec = Some(acc.oldest_uptime_sec.map_or(up, |cur| cur.max(up)));
        }
        if acc.sample_path.is_none() && entry.path.is_some() {
            acc.sample_path = entry.path.clone();
        }
        if acc.pids.len() < 32 {
            acc.pids.push(entry.pid);
        }
    }

    let mut groups: Vec<SoftwareGroup> = map
        .into_iter()
        .map(|(key, acc)| {
            let arch_summary = match (acc.has_x64, acc.has_wow64) {
                (true, true) => "mixed",
                (true, false) => "x64",
                (false, true) => "wow64-x86",
                (false, false) => "unknown",
            };
            SoftwareGroup {
                key,
                name: acc.name,
                category: acc.category,
                count: acc.count,
                cpu_pct: acc
                    .has_cpu
                    .then_some(((acc.cpu_sum.min(100.0)) * 10.0).round() / 10.0),
                kernel_cpu_ms: acc.kernel_cpu_ms,
                user_cpu_ms: acc.user_cpu_ms,
                memory_bytes: acc.memory_bytes,
                private_bytes: acc.private_bytes,
                peak_memory_bytes: acc.peak_memory_bytes,
                threads: acc.threads,
                handles: acc.handles,
                read_bps: acc.read_bps,
                write_bps: acc.write_bps,
                read_bytes: acc.read_bytes,
                write_bytes: acc.write_bytes,
                total_io_ops: acc.total_io_ops,
                elevated_count: acc.elevated_count,
                flagged_count: acc.flagged_count,
                path_zone: acc.path_zone,
                arch_summary,
                audit_flags: acc.audit_flags,
                oldest_uptime_sec: acc.oldest_uptime_sec,
                sample_path: acc.sample_path,
                pids: acc.pids,
            }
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
fn query_token_security(
    process_handle: windows_sys::Win32::Foundation::HANDLE,
) -> (Option<bool>, &'static str, Option<u32>) {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_ELEVATION,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenElevation, TokenIntegrityLevel, TokenSessionId,
    };
    use windows_sys::Win32::System::Threading::OpenProcessToken;

    let mut token: HANDLE = std::ptr::null_mut();
    if unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) } == 0
        || token.is_null()
    {
        return (None, "restricted", None);
    }

    let mut elev: TOKEN_ELEVATION = unsafe { zeroed() };
    let mut ret_len = 0u32;
    let elevated = if unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
    } != 0
    {
        Some(elev.TokenIsElevated != 0)
    } else {
        None
    };

    let mut sid_val = 0u32;
    let mut sid_len = 0u32;
    let session_id = if unsafe {
        GetTokenInformation(
            token,
            TokenSessionId,
            (&mut sid_val as *mut u32).cast(),
            size_of::<u32>() as u32,
            &mut sid_len,
        )
    } != 0
    {
        Some(sid_val)
    } else {
        None
    };

    let mut buf = [0u8; 256];
    let mut il_len = 0u32;
    let integrity = if unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut il_len,
        )
    } != 0
        && (il_len as usize) >= size_of::<TOKEN_MANDATORY_LABEL>()
    {
        // SAFETY: buffer is aligned enough for pointer read via read_unaligned.
        let label = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()) };
        let sid = label.Label.Sid;
        if sid.is_null() {
            "unknown"
        } else {
            let count_ptr = unsafe { GetSidSubAuthorityCount(sid) };
            if count_ptr.is_null() {
                "unknown"
            } else {
                let count = unsafe { *count_ptr };
                if count == 0 {
                    "unknown"
                } else {
                    let rid_ptr = unsafe { GetSidSubAuthority(sid, u32::from(count - 1)) };
                    if rid_ptr.is_null() {
                        "unknown"
                    } else {
                        let rid = unsafe { *rid_ptr };
                        if rid >= 0x4000 {
                            "system"
                        } else if rid >= 0x3000 {
                            "high"
                        } else if rid >= 0x2000 {
                            "medium"
                        } else if rid >= 0x1000 {
                            "low"
                        } else {
                            "untrusted"
                        }
                    }
                }
            }
        }
    } else {
        "unknown"
    };

    unsafe { CloseHandle(token) };
    (elevated, integrity, session_id)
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
        GetProcessHandleCount, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS, IsWow64Process,
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    const WINDOWS_EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;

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
        let mut peak_memory_bytes = None;
        let mut page_faults = None;
        let mut cpu_time_100ns = None;
        let mut kernel_cpu_ms = None;
        let mut user_cpu_ms = None;
        let mut creation_key = 0u64;
        let mut started_unix_sec = None;
        let mut read_bytes = None;
        let mut write_bytes = None;
        let mut io_ops = None;
        let mut session_id = None;
        let mut arch = "unknown";
        let mut elevated = None;
        let mut integrity = "restricted";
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
                    peak_memory_bytes = Some(mem.PeakWorkingSetSize as u64);
                    page_faults = Some(mem.PageFaultCount);
                }

                let mut create: FILETIME = unsafe { zeroed() };
                let mut exit: FILETIME = unsafe { zeroed() };
                let mut kernel: FILETIME = unsafe { zeroed() };
                let mut user: FILETIME = unsafe { zeroed() };
                if unsafe { GetProcessTimes(handle, &mut create, &mut exit, &mut kernel, &mut user) }
                    != 0
                {
                    creation_key = filetime_u64(create);
                    if creation_key > WINDOWS_EPOCH_DIFF_100NS {
                        started_unix_sec =
                            Some((creation_key - WINDOWS_EPOCH_DIFF_100NS) / 10_000_000);
                    }
                    let k = filetime_u64(kernel);
                    let u = filetime_u64(user);
                    kernel_cpu_ms = Some(k / 10_000);
                    user_cpu_ms = Some(u / 10_000);
                    cpu_time_100ns = Some(k.saturating_add(u));
                }

                let mut io: IO_COUNTERS = unsafe { zeroed() };
                if unsafe { GetProcessIoCounters(handle, &mut io) } != 0 {
                    read_bytes = Some(io.ReadTransferCount);
                    write_bytes = Some(io.WriteTransferCount);
                    io_ops = Some(
                        io.ReadOperationCount
                            .saturating_add(io.WriteOperationCount)
                            .saturating_add(io.OtherOperationCount),
                    );
                }

                let mut hcount = 0u32;
                if unsafe { GetProcessHandleCount(handle, &mut hcount) } != 0 {
                    handles = Some(hcount);
                }

                let mut wow64 = 0i32;
                if unsafe { IsWow64Process(handle, &mut wow64) } != 0 {
                    arch = if wow64 != 0 { "wow64-x86" } else { "x64" };
                }

                let (el, il, sid) = query_token_security(handle);
                elevated = el;
                integrity = il;
                session_id = sid;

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
                peak_memory_bytes,
                page_faults,
                cpu_time_100ns,
                kernel_cpu_ms,
                user_cpu_ms,
                creation_key,
                started_unix_sec,
                read_bytes,
                write_bytes,
                io_ops,
                session_id,
                arch,
                elevated,
                integrity,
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
        let session_id = rest[3].parse::<u32>().ok();
        let utime = rest[11].parse::<u64>().unwrap_or(0);
        let stime = rest[12].parse::<u64>().unwrap_or(0);
        let threads = rest[17].parse::<u32>().unwrap_or(1);
        let start_ticks = rest[19].parse::<u64>().unwrap_or(0);
        let user_cpu_ms = Some(utime.saturating_mul(1000) / ticks_per_sec);
        let kernel_cpu_ms = Some(stime.saturating_mul(1000) / ticks_per_sec);
        let cpu_time_100ns = Some(
            utime
                .saturating_add(stime)
                .saturating_mul(10_000_000)
                / ticks_per_sec,
        );

        let mut memory_bytes = None;
        let mut peak_memory_bytes = None;
        let mut elevated = None;
        let mut integrity = "medium";
        if let Ok(status) = fs::read_to_string(proc_dir.join("status")) {
            for line in status.lines() {
                if let Some(val) = line.strip_prefix("VmRSS:") {
                    if let Some(kib) = val.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        memory_bytes = Some(kib.saturating_mul(1024));
                    }
                } else if let Some(val) = line.strip_prefix("VmHWM:") {
                    if let Some(kib) = val.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        peak_memory_bytes = Some(kib.saturating_mul(1024));
                    }
                } else if let Some(val) = line.strip_prefix("Uid:") {
                    if let Some(euid) = val.split_whitespace().nth(1).and_then(|s| s.parse::<u32>().ok()) {
                        elevated = Some(euid == 0);
                        integrity = if euid == 0 { "system" } else { "medium" };
                    }
                }
            }
        }

        let mut read_bytes = None;
        let mut write_bytes = None;
        let mut io_ops = None;
        if let Ok(io_text) = fs::read_to_string(proc_dir.join("io")) {
            let mut syscr = 0u64;
            let mut syscw = 0u64;
            for line in io_text.lines() {
                if let Some(v) = line.strip_prefix("read_bytes:") {
                    read_bytes = v.trim().parse::<u64>().ok();
                } else if let Some(v) = line.strip_prefix("write_bytes:") {
                    write_bytes = v.trim().parse::<u64>().ok();
                } else if let Some(v) = line.strip_prefix("syscr:") {
                    syscr = v.trim().parse::<u64>().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("syscw:") {
                    syscw = v.trim().parse::<u64>().unwrap_or(0);
                }
            }
            if syscr > 0 || syscw > 0 {
                io_ops = Some(syscr.saturating_add(syscw));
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
            peak_memory_bytes,
            page_faults: None,
            cpu_time_100ns,
            kernel_cpu_ms,
            user_cpu_ms,
            creation_key: start_ticks,
            started_unix_sec: None,
            read_bytes,
            write_bytes,
            io_ops,
            session_id,
            arch: "x86_64",
            elevated,
            integrity,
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
