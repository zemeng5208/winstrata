//! Linux block-device, mount capacity, sysfs/hwmon temperature, and `/proc/<pid>/io` collector.
//!
//! Direct ATA/NVMe SMART ioctls usually require `CAP_SYS_RAWIO` / root. Where unprivileged
//! sysfs/procfs cannot provide wear or physical SMART flash write counters, those fields are
//! reported honestly as `FieldState::Unsupported` / `FieldState::Inaccessible` (`value: None`)
//! rather than fabricating `0`.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::fs;
use std::mem::MaybeUninit;
use std::path::Path;

use crate::model::{
    FieldState, HealthStatus, MediaKind, MetricVal, PhysicalDriveInfo, PlatformSnapshot,
    ProcessIoSample, SmartTelemetry, VolumeInfo, unsupported_smart,
};

const MAX_DRIVES: usize = 16;
const MAX_PROCESSES: usize = 4_096;

pub fn collect(include_smart: bool) -> PlatformSnapshot {
    let volumes = collect_volumes();
    let drives = collect_block_drives(include_smart);
    let (processes, total_processes_seen, inaccessible_processes) = collect_processes();
    PlatformSnapshot {
        drives,
        volumes,
        processes,
        total_processes_seen,
        inaccessible_processes,
    }
}

pub(super) fn collect_volumes() -> Vec<VolumeInfo> {
    let Ok(text) = fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen_mounts = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(dev) = parts.next() else {
            continue;
        };
        let Some(mount) = parts.next() else {
            continue;
        };
        let Some(fs_type) = parts.next() else {
            continue;
        };
        if !dev.starts_with("/dev/") || seen_mounts.contains_key(mount) {
            continue;
        }
        seen_mounts.insert(mount.to_owned(), ());
        if let Some((total, free, avail)) = statvfs_bytes(mount) {
            out.push(VolumeInfo {
                mount: mount.to_owned(),
                filesystem: fs_type.to_owned(),
                kind: "fixed".to_owned(),
                total_bytes: total,
                free_bytes: free,
                available_bytes: avail,
            });
        }
    }
    out
}

fn statvfs_bytes(mount: &str) -> Option<(u64, u64, u64)> {
    let c_path = CString::new(mount).ok()?;
    let mut st = MaybeUninit::<libc::statvfs>::uninit();
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), st.as_mut_ptr()) };
    if rc != 0 {
        return None;
    }
    let st = unsafe { st.assume_init() };
    let frsize = st.f_frsize as u64;
    let total = (st.f_blocks as u64).saturating_mul(frsize);
    let free = (st.f_bfree as u64).saturating_mul(frsize);
    let avail = (st.f_bavail as u64).saturating_mul(frsize);
    Some((total, free, avail))
}

pub(super) fn collect_block_drives(include_smart: bool) -> Vec<PhysicalDriveInfo> {
    let diskstats = read_diskstats();
    let Ok(entries) = fs::read_dir("/sys/class/block") else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| is_whole_disk_name(name))
        .collect();
    names.sort();
    names.truncate(MAX_DRIVES);

    let mut out = Vec::new();
    for name in names {
        let sys_dir = Path::new("/sys/class/block").join(&name);
        let model = read_trimmed(&sys_dir.join("device/model")).unwrap_or_default();
        let serial = read_trimmed(&sys_dir.join("device/serial")).unwrap_or_default();
        let removable = read_trimmed(&sys_dir.join("removable")).as_deref() == Some("1");
        let rotational = read_trimmed(&sys_dir.join("queue/rotational"));
        let sectors: Option<u64> = read_trimmed(&sys_dir.join("size")).and_then(|s| s.parse().ok());

        let (bus_type, media_kind) = if name.starts_with("nvme") {
            ("nvme".to_owned(), MediaKind::Nvme)
        } else if removable {
            ("usb".to_owned(), MediaKind::Removable)
        } else if rotational.as_deref() == Some("0") {
            ("sata".to_owned(), MediaKind::Ssd)
        } else if rotational.as_deref() == Some("1") {
            ("sata".to_owned(), MediaKind::Hdd)
        } else {
            ("virtual".to_owned(), MediaKind::Unknown)
        };

        let capacity_bytes = sectors
            .map(|s| MetricVal::ok(s.saturating_mul(512)))
            .unwrap_or_else(|| MetricVal::unsupported("sysfs size absent"));

        let (read_bytes, write_bytes, read_ops, write_ops, queue_depth) =
            if let Some(stats) = diskstats.get(&name) {
                (
                    MetricVal::ok(stats.read_sectors.saturating_mul(512)),
                    MetricVal::ok(stats.write_sectors.saturating_mul(512)),
                    MetricVal::ok(stats.read_ios),
                    MetricVal::ok(stats.write_ios),
                    MetricVal::ok(stats.in_flight),
                )
            } else {
                (
                    MetricVal::unsupported("diskstats entry absent"),
                    MetricVal::unsupported("diskstats entry absent"),
                    MetricVal::unsupported("diskstats entry absent"),
                    MetricVal::unsupported("diskstats entry absent"),
                    MetricVal::unsupported("diskstats entry absent"),
                )
            };

        let smart = build_linux_smart(&sys_dir, &bus_type, include_smart);

        out.push(PhysicalDriveInfo {
            device_id: format!("/dev/{name}"),
            model,
            serial,
            bus_type,
            media_kind,
            capacity_bytes,
            os_logical_read_bytes: read_bytes,
            os_logical_write_bytes: write_bytes,
            os_read_ops: read_ops,
            os_write_ops: write_ops,
            queue_depth,
            smart,
        });
    }
    out
}

fn build_linux_smart(sys_dir: &Path, bus_type: &str, include_smart: bool) -> SmartTelemetry {
    let mut smart = if !include_smart {
        unsupported_smart("deferred", HealthStatus::Unknown, None, "smart deferred")
    } else {
        let mut s = unsupported_smart(
            bus_type,
            HealthStatus::Unknown,
            None,
            "unprivileged linux sysfs omits smart wear and raw nvme/ata logs",
        );
        // Check if nvme hwmon temperature is exposed unprivileged via sysfs.
        if let Some(temp_c) = read_sysfs_hwmon_temp(sys_dir) {
            s.temperature_c = MetricVal::ok(temp_c);
            s.health = HealthStatus::Healthy;
        }
        s
    };
    if let Some(state_str) = read_trimmed(&sys_dir.join("device/state")) {
        if state_str != "live" && state_str != "running" {
            smart.health = HealthStatus::Warning;
        } else if matches!(smart.temperature_c.state, FieldState::Ok) {
            smart.health = HealthStatus::Healthy;
        }
    }
    smart
}

fn read_sysfs_hwmon_temp(sys_dir: &Path) -> Option<i16> {
    for rel in ["device/hwmon", "device/device/hwmon"] {
        let hwmon_root = sys_dir.join(rel);
        let Ok(entries) = fs::read_dir(hwmon_root) else {
            continue;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            if let Some(raw) = read_trimmed(&entry.path().join("temp1_input"))
                && let Ok(milli_c) = raw.parse::<i32>()
            {
                return Some((milli_c / 1000) as i16);
            }
        }
    }
    None
}

struct DiskStatRow {
    read_ios: u64,
    read_sectors: u64,
    write_ios: u64,
    write_sectors: u64,
    in_flight: u32,
}

fn read_diskstats() -> BTreeMap<String, DiskStatRow> {
    let mut map = BTreeMap::new();
    let Ok(text) = fs::read_to_string("/proc/diskstats") else {
        return map;
    };
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 12 {
            continue;
        }
        let name = cols[2];
        let Ok(read_ios) = cols[3].parse::<u64>() else {
            continue;
        };
        let Ok(read_sectors) = cols[5].parse::<u64>() else {
            continue;
        };
        let Ok(write_ios) = cols[7].parse::<u64>() else {
            continue;
        };
        let Ok(write_sectors) = cols[9].parse::<u64>() else {
            continue;
        };
        let in_flight = cols[11].parse::<u32>().unwrap_or(0);
        map.insert(
            name.to_owned(),
            DiskStatRow {
                read_ios,
                read_sectors,
                write_ios,
                write_sectors,
                in_flight,
            },
        );
    }
    map
}

fn collect_processes() -> (Vec<ProcessIoSample>, u64, u64) {
    let Ok(entries) = fs::read_dir("/proc") else {
        return (Vec::new(), 0, 0);
    };
    let mut total_seen = 0u64;
    let mut inaccessible = 0u64;
    let mut rows = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        if total_seen >= MAX_PROCESSES as u64 {
            break;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        total_seen += 1;
        let proc_dir = entry.path();
        let Ok(io_text) = fs::read_to_string(proc_dir.join("io")) else {
            inaccessible += 1;
            continue;
        };
        let comm = read_trimmed(&proc_dir.join("comm")).unwrap_or_else(|| format!("pid-{pid}"));
        let mut rchar = 0u64;
        let mut wchar = 0u64;
        let mut read_bytes = 0u64;
        let mut write_bytes = 0u64;
        let mut syscr = 0u64;
        let mut syscw = 0u64;
        for line in io_text.lines() {
            if let Some((k, v)) = line.split_once(':')
                && let Ok(val) = v.trim().parse::<u64>()
            {
                match k.trim() {
                    "rchar" => rchar = val,
                    "wchar" => wchar = val,
                    "read_bytes" => read_bytes = val,
                    "write_bytes" => write_bytes = val,
                    "syscr" => syscr = val,
                    "syscw" => syscw = val,
                    _ => {}
                }
            }
        }
        rows.push(ProcessIoSample {
            pid,
            name: comm,
            read_bytes: read_bytes.max(rchar),
            write_bytes: write_bytes.max(wchar),
            other_bytes: 0,
            read_ops: syscr,
            write_ops: syscw,
            cpu_time_100ns: 0,
        });
    }
    rows.sort_by_key(|p| p.pid);
    (rows, total_seen, inaccessible)
}

fn is_whole_disk_name(name: &str) -> bool {
    if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
        return false;
    }
    if name.starts_with("nvme") {
        // Whole NVMe namespace is `nvme0n1`, partition is `nvme0n1p1`.
        return !name
            .rsplit_once('p')
            .is_some_and(|(_, tail)| !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()));
    }
    !name.ends_with(|c: char| c.is_ascii_digit())
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}
