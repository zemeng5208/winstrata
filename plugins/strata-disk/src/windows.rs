//! Windows physical drive, volume, SMART, and per-process I/O collector.
//!
//! Uses `dwDesiredAccess = 0` for non-privileged storage descriptors (`StorageDeviceProperty`,
//! `StorageDeviceSeekPenaltyProperty`, `StorageDeviceTemperatureProperty`) and attempts
//! `FILE_READ_ATTRIBUTES` / `GENERIC_READ` handles for `IOCTL_DISK_GET_LENGTH_INFO`,
//! `IOCTL_DISK_PERFORMANCE`, NVMe Health Log (`0x02`), and `IOCTL_STORAGE_PREDICT_FAILURE`.
//! Inaccessible (`ERROR_ACCESS_DENIED`) or unsupported fields record explicit `FieldState` values
//! and never invent `0`.

use std::collections::BTreeMap;
use std::mem::{self, size_of};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, FILETIME, GENERIC_READ, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    BusTypeAta, BusTypeFileBackedVirtual, BusTypeNvme, BusTypeRAID, BusTypeSas, BusTypeSata,
    BusTypeScsi, BusTypeSpaces, BusTypeUsb, BusTypeVirtual, CreateFileW, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
    GetVolumeInformationW, OPEN_EXISTING, STORAGE_BUS_TYPE,
};
use windows_sys::Win32::Storage::Nvme::NVME_LOG_PAGE_HEALTH_INFO;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DISK_PERFORMANCE, GET_LENGTH_INFORMATION,
    IOCTL_DISK_GET_LENGTH_INFO, IOCTL_DISK_PERFORMANCE, IOCTL_STORAGE_PREDICT_FAILURE,
    IOCTL_STORAGE_QUERY_PROPERTY, NVMeDataTypeLogPage, PropertyStandardQuery, ProtocolTypeNvme,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_PREDICT_FAILURE, STORAGE_PROPERTY_QUERY,
    STORAGE_PROTOCOL_SPECIFIC_DATA, STORAGE_TEMPERATURE_DATA_DESCRIPTOR, StorageDeviceProperty,
    StorageDeviceProtocolSpecificProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTemperatureProperty,
};
use windows_sys::Win32::System::Threading::{
    GetProcessIoCounters, GetProcessTimes, IO_COUNTERS, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::model::{
    FieldState, HealthStatus, MediaKind, MetricVal, PhysicalDriveInfo, PlatformSnapshot,
    ProcessIoSample, SmartTelemetry, VolumeInfo, decode_ata_smart_vendor_specific,
    decode_nvme_health_log, unsupported_smart,
};

const MAX_PHYSICAL_DRIVES: usize = 8;
const MAX_PROCESSES: usize = 4_096;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

pub fn collect(include_smart: bool) -> PlatformSnapshot {
    let volumes = collect_volumes(true);
    let drives = collect_physical_drives(include_smart);
    let (processes, total_processes_seen, inaccessible_processes) = collect_processes();
    PlatformSnapshot {
        drives,
        volumes,
        processes,
        total_processes_seen,
        inaccessible_processes,
    }
}

pub(super) fn collect_volumes(include_removable: bool) -> Vec<VolumeInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for idx in 0..26u32 {
        if (mask & (1 << idx)) == 0 {
            continue;
        }
        let letter = (b'A' + idx as u8) as char;
        let mount = format!("{letter}:\\");
        let wide = wide_z(&mount);
        let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
        let kind = match dtype {
            DRIVE_FIXED => "fixed",
            DRIVE_REMOVABLE => "removable",
            DRIVE_REMOTE => "remote",
            DRIVE_CDROM => "cdrom",
            DRIVE_RAMDISK => "ramdisk",
            _ => continue,
        };
        if !matches!(dtype, DRIVE_FIXED | DRIVE_RAMDISK)
            && !(include_removable && dtype == DRIVE_REMOVABLE)
        {
            continue;
        }
        let mut fs_buf = [0u16; 64];
        let mut serial = 0u32;
        let mut max_comp = 0u32;
        let mut flags = 0u32;
        let fs_ok = unsafe {
            GetVolumeInformationW(
                wide.as_ptr(),
                ptr::null_mut(),
                0,
                &mut serial,
                &mut max_comp,
                &mut flags,
                fs_buf.as_mut_ptr(),
                fs_buf.len() as u32,
            )
        } != 0;
        let filesystem = if fs_ok {
            utf16_z(&fs_buf)
        } else {
            String::new()
        };

        let mut available = 0u64;
        let mut total = 0u64;
        let mut free = 0u64;
        let space_ok =
            unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) }
                != 0;
        if !space_ok {
            continue;
        }
        out.push(VolumeInfo {
            mount,
            filesystem,
            kind: kind.to_owned(),
            total_bytes: total,
            free_bytes: free,
            available_bytes: available,
        });
    }
    out
}

pub(super) fn collect_physical_drives(include_smart: bool) -> Vec<PhysicalDriveInfo> {
    let mut drives = Vec::new();
    for index in 0..MAX_PHYSICAL_DRIVES {
        let device_id = format!(r"\\.\PhysicalDrive{index}");
        let wide = wide_z(&device_id);
        let Some(query_handle) = open_device(&wide, 0) else {
            continue;
        };

        let (model, serial, bus_code, bus_type) =
            query_device_descriptor(query_handle.as_raw_handle());
        let seek_penalty = query_seek_penalty(query_handle.as_raw_handle());
        let media_kind = classify_media(bus_code, seek_penalty);

        // Capacity and disk performance often need `FILE_READ_ATTRIBUTES` or `GENERIC_READ`.
        let attr_handle = open_device(&wide, FILE_READ_ATTRIBUTES);
        let read_handle = open_device(&wide, GENERIC_READ);

        let capacity_bytes = query_capacity(
            read_handle
                .as_ref()
                .or(attr_handle.as_ref())
                .unwrap_or(&query_handle)
                .as_raw_handle(),
        );
        let (os_logical_read_bytes, os_logical_write_bytes, os_read_ops, os_write_ops, queue_depth) =
            query_disk_performance(
                read_handle
                    .as_ref()
                    .or(attr_handle.as_ref())
                    .unwrap_or(&query_handle)
                    .as_raw_handle(),
            );

        let temp_fallback = query_temperature(query_handle.as_raw_handle());
        let mut smart = if !include_smart {
            let mut deferred =
                unsupported_smart("deferred", HealthStatus::Unknown, None, "smart deferred");
            deferred.temperature_c = temp_fallback;
            deferred
        } else {
            let smart_handle = read_handle
                .as_ref()
                .or(attr_handle.as_ref())
                .unwrap_or(&query_handle)
                .as_raw_handle();
            collect_drive_smart(smart_handle, bus_code, temp_fallback)
        };

        if smart.health == HealthStatus::Unknown
            && matches!(smart.temperature_c.state, FieldState::Ok)
        {
            smart.health = HealthStatus::Healthy;
        }

        drives.push(PhysicalDriveInfo {
            device_id,
            model,
            serial,
            bus_type,
            media_kind,
            capacity_bytes,
            os_logical_read_bytes,
            os_logical_write_bytes,
            os_read_ops,
            os_write_ops,
            queue_depth,
            smart,
        });
    }
    drives
}

fn open_device(wide_path: &[u16], access: u32) -> Option<OwnedHandle> {
    let raw = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        None
    } else {
        Some(unsafe { OwnedHandle::from_raw_handle(raw) })
    }
}

fn query_device_descriptor(
    handle: *mut core::ffi::c_void,
) -> (String, String, STORAGE_BUS_TYPE, String) {
    let mut query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut buf = [0u8; 1024];
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&mut query as *mut STORAGE_PROPERTY_QUERY).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if !ok || (returned as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return (String::new(), String::new(), 0, "unknown".to_owned());
    }
    let desc = unsafe { ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
    let limit = (returned as usize).min(buf.len());
    let vendor = cstr_at(&buf[..limit], desc.VendorIdOffset);
    let product = cstr_at(&buf[..limit], desc.ProductIdOffset);
    let serial = cstr_at(&buf[..limit], desc.SerialNumberOffset);
    let model = match (vendor.is_empty(), product.is_empty()) {
        (true, true) => String::new(),
        (false, true) => vendor,
        (true, false) => product,
        (false, false) => format!("{vendor} {product}"),
    };
    let bus_name = bus_type_name(desc.BusType).to_owned();
    (model, serial, desc.BusType, bus_name)
}

fn query_seek_penalty(handle: *mut core::ffi::c_void) -> Option<bool> {
    let mut query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc: DEVICE_SEEK_PENALTY_DESCRIPTOR = unsafe { mem::zeroed() };
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&mut query as *mut STORAGE_PROPERTY_QUERY).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            (&mut desc as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast(),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if ok && (returned as usize) >= size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() {
        Some(desc.IncursSeekPenalty)
    } else {
        None
    }
}

fn query_capacity(handle: *mut core::ffi::c_void) -> MetricVal<u64> {
    let mut info: GET_LENGTH_INFORMATION = unsafe { mem::zeroed() };
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_DISK_GET_LENGTH_INFO,
            ptr::null(),
            0,
            (&mut info as *mut GET_LENGTH_INFORMATION).cast(),
            size_of::<GET_LENGTH_INFORMATION>() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if ok && info.Length >= 0 {
        MetricVal::ok(info.Length as u64)
    } else {
        classify_ioctl_failure(unsafe { GetLastError() }, "IOCTL_DISK_GET_LENGTH_INFO")
    }
}

#[allow(clippy::type_complexity)]
fn query_disk_performance(
    handle: *mut core::ffi::c_void,
) -> (
    MetricVal<u64>,
    MetricVal<u64>,
    MetricVal<u64>,
    MetricVal<u64>,
    MetricVal<u32>,
) {
    let mut perf: DISK_PERFORMANCE = unsafe { mem::zeroed() };
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_DISK_PERFORMANCE,
            ptr::null(),
            0,
            (&mut perf as *mut DISK_PERFORMANCE).cast(),
            size_of::<DISK_PERFORMANCE>() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if ok && (returned as usize) >= size_of::<DISK_PERFORMANCE>() {
        (
            MetricVal::ok(perf.BytesRead.max(0) as u64),
            MetricVal::ok(perf.BytesWritten.max(0) as u64),
            MetricVal::ok(perf.ReadCount as u64),
            MetricVal::ok(perf.WriteCount as u64),
            MetricVal::ok(perf.QueueDepth),
        )
    } else {
        let err = unsafe { GetLastError() };
        (
            classify_ioctl_failure(err, "IOCTL_DISK_PERFORMANCE"),
            classify_ioctl_failure(err, "IOCTL_DISK_PERFORMANCE"),
            classify_ioctl_failure(err, "IOCTL_DISK_PERFORMANCE"),
            classify_ioctl_failure(err, "IOCTL_DISK_PERFORMANCE"),
            classify_ioctl_failure(err, "IOCTL_DISK_PERFORMANCE"),
        )
    }
}

fn query_temperature(handle: *mut core::ffi::c_void) -> MetricVal<i16> {
    let mut query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTemperatureProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut buf = [0u8; 256];
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&mut query as *mut STORAGE_PROPERTY_QUERY).cast(),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if !ok || (returned as usize) < size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() {
        return classify_ioctl_failure(
            unsafe { GetLastError() },
            "StorageDeviceTemperatureProperty",
        );
    }
    let desc =
        unsafe { ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>()) };
    if desc.InfoCount > 0 {
        MetricVal::ok(desc.TemperatureInfo[0].Temperature)
    } else {
        MetricVal::unsupported("temperature descriptor returned zero entries")
    }
}

fn collect_drive_smart(
    handle: *mut core::ffi::c_void,
    bus_code: STORAGE_BUS_TYPE,
    temp_fallback: MetricVal<i16>,
) -> SmartTelemetry {
    if bus_code == BusTypeNvme {
        if let Some(mut nvme) = query_nvme_health(handle) {
            if !matches!(nvme.temperature_c.state, FieldState::Ok)
                && matches!(temp_fallback.state, FieldState::Ok)
            {
                nvme.temperature_c = temp_fallback;
            }
            return nvme;
        }
        // Retry ATA predict-failure as a fallback, otherwise mark NVMe SMART status accurately.
        let mut smart = query_predict_failure(handle, "nvme_fallback");
        if !matches!(smart.temperature_c.state, FieldState::Ok) {
            smart.temperature_c = temp_fallback;
        }
        return smart;
    }

    if bus_code == BusTypeUsb
        || bus_code == BusTypeVirtual
        || bus_code == BusTypeFileBackedVirtual
        || bus_code == BusTypeSpaces
    {
        let mut s = unsupported_smart(
            bus_type_name(bus_code),
            HealthStatus::Unknown,
            None,
            "smart pass-through not supported on virtual or usb bus",
        );
        s.temperature_c = temp_fallback;
        return s;
    }

    let mut smart = query_predict_failure(handle, bus_type_name(bus_code));
    if !matches!(smart.temperature_c.state, FieldState::Ok)
        && matches!(temp_fallback.state, FieldState::Ok)
    {
        smart.temperature_c = temp_fallback;
    }
    smart
}

fn query_nvme_health(handle: *mut core::ffi::c_void) -> Option<SmartTelemetry> {
    let header_len = 8 + size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>();
    let total_len = header_len + 512;
    let mut buf = vec![0u8; total_len];

    // First 8 bytes: STORAGE_PROPERTY_QUERY::PropertyId & QueryType.
    buf[0..4].copy_from_slice(&(StorageDeviceProtocolSpecificProperty as i32).to_le_bytes());
    buf[4..8].copy_from_slice(&(PropertyStandardQuery as i32).to_le_bytes());

    let proto = STORAGE_PROTOCOL_SPECIFIC_DATA {
        ProtocolType: ProtocolTypeNvme,
        DataType: NVMeDataTypeLogPage as u32,
        ProtocolDataRequestValue: NVME_LOG_PAGE_HEALTH_INFO as u32,
        ProtocolDataRequestSubValue: 0,
        ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
        ProtocolDataLength: 512,
        FixedProtocolReturnData: 0,
        ProtocolDataRequestSubValue2: 0,
        ProtocolDataRequestSubValue3: 0,
        ProtocolDataRequestSubValue4: 0,
    };
    unsafe {
        ptr::write_unaligned(
            buf.as_mut_ptr()
                .add(8)
                .cast::<STORAGE_PROTOCOL_SPECIFIC_DATA>(),
            proto,
        );
    }
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_STORAGE_QUERY_PROPERTY,
            buf.as_ptr().cast(),
            total_len as u32,
            buf.as_mut_ptr().cast(),
            total_len as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if !ok || (returned as usize) < header_len + 192 {
        return None;
    }
    let resp_proto = unsafe {
        ptr::read_unaligned(buf.as_ptr().add(8).cast::<STORAGE_PROTOCOL_SPECIFIC_DATA>())
    };
    let data_start = 8usize.saturating_add(resp_proto.ProtocolDataOffset as usize);
    let data_len = resp_proto.ProtocolDataLength as usize;
    let limit = (returned as usize).min(buf.len());
    if data_start >= limit || data_start.saturating_add(192) > limit {
        return None;
    }
    let end = data_start.saturating_add(data_len).min(limit);
    decode_nvme_health_log(&buf[data_start..end])
}

fn query_predict_failure(handle: *mut core::ffi::c_void, proto_label: &str) -> SmartTelemetry {
    let mut out: STORAGE_PREDICT_FAILURE = unsafe { mem::zeroed() };
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle as HANDLE,
            IOCTL_STORAGE_PREDICT_FAILURE,
            ptr::null(),
            0,
            (&mut out as *mut STORAGE_PREDICT_FAILURE).cast(),
            size_of::<STORAGE_PREDICT_FAILURE>() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    } != 0;
    if ok && (returned as usize) >= 4 {
        let mut parsed =
            decode_ata_smart_vendor_specific(out.PredictFailure != 0, &out.VendorSpecific);
        parsed.protocol = proto_label.to_owned();
        return parsed;
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_ACCESS_DENIED {
        SmartTelemetry {
            protocol: proto_label.to_owned(),
            health: HealthStatus::Unknown,
            wear_used_percent: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            remaining_life_percent: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            available_spare_percent: MetricVal::inaccessible(
                Some(err),
                "smart ioctl access denied",
            ),
            temperature_c: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            critical_temperature_c: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            power_on_hours: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            power_cycles: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            unsafe_shutdowns: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            media_errors: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
            physical_data_read_bytes: MetricVal::inaccessible(
                Some(err),
                "smart ioctl access denied",
            ),
            physical_data_written_bytes: MetricVal::inaccessible(
                Some(err),
                "smart ioctl access denied",
            ),
            predict_failure: MetricVal::inaccessible(Some(err), "smart ioctl access denied"),
        }
    } else {
        unsupported_smart(
            proto_label,
            HealthStatus::Unknown,
            None,
            &format!("smart ioctl unsupported (win32 error {err})"),
        )
    }
}

fn collect_processes() -> (Vec<ProcessIoSample>, u64, u64) {
    let snap_raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap_raw == INVALID_HANDLE_VALUE || snap_raw.is_null() {
        return (Vec::new(), 0, 0);
    }
    let _snap = unsafe { OwnedHandle::from_raw_handle(snap_raw) };

    let mut entry: PROCESSENTRY32W = unsafe { mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut has_row = unsafe { Process32FirstW(_snap.as_raw_handle() as HANDLE, &mut entry) } != 0;

    let mut total_seen = 0u64;
    let mut inaccessible = 0u64;
    let mut rows: BTreeMap<u32, ProcessIoSample> = BTreeMap::new();

    while has_row && total_seen < MAX_PROCESSES as u64 {
        let pid = entry.th32ProcessID;
        let name = utf16_z(&entry.szExeFile);
        if pid > 0 {
            total_seen += 1;
            let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if raw.is_null() {
                inaccessible += 1;
            } else {
                let proc_handle = unsafe { OwnedHandle::from_raw_handle(raw) };
                let mut counters: IO_COUNTERS = unsafe { mem::zeroed() };
                let io_ok = unsafe {
                    GetProcessIoCounters(proc_handle.as_raw_handle() as HANDLE, &mut counters)
                } != 0;
                let cpu_time_100ns = process_cpu_100ns(proc_handle.as_raw_handle());
                if io_ok {
                    rows.insert(
                        pid,
                        ProcessIoSample {
                            pid,
                            name,
                            read_bytes: counters.ReadTransferCount,
                            write_bytes: counters.WriteTransferCount,
                            other_bytes: counters.OtherTransferCount,
                            read_ops: counters.ReadOperationCount,
                            write_ops: counters.WriteOperationCount,
                            cpu_time_100ns,
                        },
                    );
                } else {
                    inaccessible += 1;
                }
            }
        }
        has_row = unsafe { Process32NextW(_snap.as_raw_handle() as HANDLE, &mut entry) } != 0;
    }

    (rows.into_values().collect(), total_seen, inaccessible)
}

fn process_cpu_100ns(handle: *mut core::ffi::c_void) -> u64 {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let ok = unsafe {
        GetProcessTimes(
            handle as HANDLE,
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    } != 0;
    if ok {
        filetime_to_u64(kernel).saturating_add(filetime_to_u64(user))
    } else {
        0
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn classify_media(bus: STORAGE_BUS_TYPE, seek_penalty: Option<bool>) -> MediaKind {
    if bus == BusTypeNvme {
        MediaKind::Nvme
    } else if bus == BusTypeVirtual || bus == BusTypeFileBackedVirtual {
        MediaKind::Virtual
    } else if bus == BusTypeUsb {
        MediaKind::Removable
    } else if let Some(sp) = seek_penalty {
        if sp { MediaKind::Hdd } else { MediaKind::Ssd }
    } else {
        MediaKind::Unknown
    }
}

fn bus_type_name(bus: STORAGE_BUS_TYPE) -> &'static str {
    if bus == BusTypeNvme {
        "nvme"
    } else if bus == BusTypeSata {
        "sata"
    } else if bus == BusTypeAta {
        "ata"
    } else if bus == BusTypeUsb {
        "usb"
    } else if bus == BusTypeVirtual || bus == BusTypeFileBackedVirtual {
        "virtual"
    } else if bus == BusTypeSpaces {
        "spaces"
    } else if bus == BusTypeRAID {
        "raid"
    } else if bus == BusTypeScsi {
        "scsi"
    } else if bus == BusTypeSas {
        "sas"
    } else {
        "other"
    }
}

fn classify_ioctl_failure<T>(err: u32, op: &str) -> MetricVal<T> {
    if err == ERROR_ACCESS_DENIED {
        MetricVal::inaccessible(Some(err), &format!("{op}: access denied"))
    } else {
        MetricVal::unsupported(&format!("{op}: win32 error {err}"))
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn utf16_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_owned()
}

fn cstr_at(buf: &[u8], offset: u32) -> String {
    let idx = offset as usize;
    if offset == 0 || idx >= buf.len() {
        return String::new();
    }
    let slice = &buf[idx..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_owned()
}
