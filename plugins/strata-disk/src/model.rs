#![forbid(unsafe_code)]

//! Pure data structures, metric availability states, and vendor-neutral
//! NVMe / ATA SMART buffer decoders for StrataDisk (`strata.disk`).

use serde::Serialize;

pub const PLUGIN_ID: &str = "strata.disk";

pub const MANIFEST: &str = concat!(
    r#"{"version":{"major":1,"minor":0},"id":"strata.disk","name":"StrataDisk","#,
    r#""plugin_version":{"major":1,"minor":0,"patch":0},"kind":"builtin","runtime":"native","#,
    r#""capabilities":["disk.observe","disk.smart","disk.io","disk.budget"],"#,
    r#""permissions":["event.publish","storage.private","history.read","plugin.call"],"#,
    r#""dependencies":[],"events":["disk.health","disk.io","disk.warning","disk.gap"],"rescue":false}"#,
);

/// Explicit availability status for every hardware or OS metric.
///
/// Unsupported, cached-throttled, or permission-denied counters MUST report an
/// explicit non-`Ok` state with `value: None` rather than inventing `0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldState {
    Ok,
    Unsupported,
    Inaccessible,
    Cached,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MetricVal<T> {
    pub state: FieldState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_error: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl<T> MetricVal<T> {
    pub fn ok(value: T) -> Self {
        Self {
            state: FieldState::Ok,
            value: Some(value),
            os_error: None,
            note: None,
        }
    }

    pub fn unsupported(note: &str) -> Self {
        Self {
            state: FieldState::Unsupported,
            value: None,
            os_error: None,
            note: Some(note.to_owned()),
        }
    }

    pub fn inaccessible(os_error: Option<u32>, note: &str) -> Self {
        Self {
            state: FieldState::Inaccessible,
            value: None,
            os_error,
            note: Some(note.to_owned()),
        }
    }

    pub fn cached(value: Option<T>, note: &str) -> Self {
        Self {
            state: FieldState::Cached,
            value,
            os_error: None,
            note: Some(note.to_owned()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Nvme,
    Ssd,
    Hdd,
    Removable,
    Virtual,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Warning,
    Critical,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SmartTelemetry {
    pub protocol: String,
    pub health: HealthStatus,
    pub wear_used_percent: MetricVal<u8>,
    pub remaining_life_percent: MetricVal<u8>,
    pub available_spare_percent: MetricVal<u8>,
    pub temperature_c: MetricVal<i16>,
    pub critical_temperature_c: MetricVal<i16>,
    pub power_on_hours: MetricVal<u64>,
    pub power_cycles: MetricVal<u64>,
    pub unsafe_shutdowns: MetricVal<u64>,
    pub media_errors: MetricVal<u64>,
    pub physical_data_read_bytes: MetricVal<u64>,
    pub physical_data_written_bytes: MetricVal<u64>,
    pub predict_failure: MetricVal<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PhysicalDriveInfo {
    pub device_id: String,
    pub model: String,
    pub serial: String,
    pub bus_type: String,
    pub media_kind: MediaKind,
    pub capacity_bytes: MetricVal<u64>,
    pub os_logical_read_bytes: MetricVal<u64>,
    pub os_logical_write_bytes: MetricVal<u64>,
    pub os_read_ops: MetricVal<u64>,
    pub os_write_ops: MetricVal<u64>,
    pub queue_depth: MetricVal<u32>,
    pub smart: SmartTelemetry,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VolumeInfo {
    pub mount: String,
    pub filesystem: String,
    pub kind: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProcessIoSample {
    pub pid: u32,
    pub name: String,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub other_bytes: u64,
    pub read_ops: u64,
    pub write_ops: u64,
    pub cpu_time_100ns: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlatformSnapshot {
    pub drives: Vec<PhysicalDriveInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub processes: Vec<ProcessIoSample>,
    pub total_processes_seen: u64,
    pub inaccessible_processes: u64,
}

/// Decode a standard 512-byte NVMe SMART / Health Information Log page (`0x02`).
///
/// Layout follows the NVM Express Base Specification:
/// - byte 0: Critical Warning bitmask
/// - bytes 1..3: Composite Temperature in Kelvin (LE `u16`)
/// - byte 3: Available Spare (%)
/// - byte 4: Available Spare Threshold (%)
/// - byte 5: Percentage Used (0..=255)
/// - bytes 32..48: Data Units Read (1000 * 512-byte sectors)
/// - bytes 48..64: Data Units Written (1000 * 512-byte sectors)
/// - bytes 112..128: Power Cycles
/// - bytes 128..144: Power On Hours
/// - bytes 144..160: Unsafe Shutdowns
/// - bytes 160..176: Media and Data Integrity Errors
pub fn decode_nvme_health_log(raw: &[u8]) -> Option<SmartTelemetry> {
    if raw.len() < 192 {
        return None;
    }
    let crit_warn = raw[0];
    let temp_kelvin = u16::from_le_bytes([raw[1], raw[2]]);
    let temperature_c = if temp_kelvin >= 173 && temp_kelvin <= 600 {
        MetricVal::ok((temp_kelvin as i32 - 273) as i16)
    } else {
        MetricVal::unsupported("nvme composite temperature invalid or zero")
    };
    let avail_spare = raw[3];
    let spare_threshold = raw[4];
    let wear_used = raw[5];
    let remaining_life = 100u8.saturating_sub(wear_used);

    let data_units_read = read_le_u128_clamped(&raw[32..48]);
    let data_units_written = read_le_u128_clamped(&raw[48..64]);
    let power_cycles = read_le_u128_clamped(&raw[112..128]);
    let power_on_hours = read_le_u128_clamped(&raw[128..144]);
    let unsafe_shutdowns = read_le_u128_clamped(&raw[144..160]);
    let media_errors = read_le_u128_clamped(&raw[160..176]);

    // NVMe Data Unit = 1,000 units of 512 bytes = 512,000 bytes.
    let read_bytes = data_units_read.saturating_mul(512_000);
    let written_bytes = data_units_written.saturating_mul(512_000);

    let health = if crit_warn != 0 || avail_spare <= spare_threshold {
        HealthStatus::Critical
    } else if wear_used >= 90 || media_errors > 0 {
        HealthStatus::Warning
    } else {
        HealthStatus::Healthy
    };

    Some(SmartTelemetry {
        protocol: "nvme".to_owned(),
        health,
        wear_used_percent: MetricVal::ok(wear_used),
        remaining_life_percent: MetricVal::ok(remaining_life),
        available_spare_percent: MetricVal::ok(avail_spare),
        temperature_c,
        critical_temperature_c: MetricVal::unsupported(
            "nvme threshold log requires separate query",
        ),
        power_on_hours: MetricVal::ok(power_on_hours),
        power_cycles: MetricVal::ok(power_cycles),
        unsafe_shutdowns: MetricVal::ok(unsafe_shutdowns),
        media_errors: MetricVal::ok(media_errors),
        physical_data_read_bytes: MetricVal::ok(read_bytes),
        physical_data_written_bytes: MetricVal::ok(written_bytes),
        predict_failure: MetricVal::ok(crit_warn != 0),
    })
}

/// Decode a standard 512-byte ATA SMART Attribute Data block (`VendorSpecific`).
///
/// ATA SMART table starts at byte offset `2` and holds up to 30 entries of 12 bytes:
/// `[id, flags_lo, flags_hi, normalized_value, worst, raw[6], reserved]`.
/// Only well-known standardized/widely-used attribute IDs are decoded; absent
/// attributes stay `MetricVal::unsupported` rather than returning zero.
pub fn decode_ata_smart_vendor_specific(
    predict_failure: bool,
    vendor_specific: &[u8],
) -> SmartTelemetry {
    if vendor_specific.len() < 362 {
        return unsupported_smart(
            "ata_smart",
            if predict_failure {
                HealthStatus::Critical
            } else {
                HealthStatus::Unknown
            },
            Some(predict_failure),
            "ata smart table shorter than 362 bytes",
        );
    }

    let mut temp_c = None;
    let mut power_on_hours = None;
    let mut power_cycles = None;
    let mut unsafe_shutdowns = None;
    let mut wear_remaining = None;
    let mut wear_used = None;
    let mut lba_written = None;
    let mut lba_read = None;
    let mut reallocated_or_uncorrectable = 0u64;
    let mut found_reallocated = false;

    for idx in 0..30 {
        let start = 2 + idx * 12;
        let entry = &vendor_specific[start..start + 12];
        let id = entry[0];
        if id == 0 {
            continue;
        }
        let normalized = entry[3];
        let raw_u48 = read_le_u48(&entry[5..11]);
        match id {
            5 | 187 | 197 | 198 => {
                found_reallocated = true;
                reallocated_or_uncorrectable = reallocated_or_uncorrectable.saturating_add(raw_u48);
            }
            9 => power_on_hours = Some(raw_u48),
            12 => power_cycles = Some(raw_u48),
            190 | 194 => {
                // Lowest byte of raw temperature on most ATA SSD/HDD drives is Celsius.
                let c = entry[5] as i8 as i16;
                if (-20..=120).contains(&c) {
                    temp_c = Some(c);
                }
            }
            192 => unsafe_shutdowns = Some(raw_u48),
            // Media Wearout Indicator / Wear Leveling / SSD Life Left
            177 | 202 | 231 | 232 | 233 => {
                if (0..=100).contains(&normalized) {
                    wear_remaining = Some(normalized);
                    wear_used = Some(100u8.saturating_sub(normalized));
                }
            }
            241 => lba_written = Some(raw_u48.saturating_mul(512)),
            242 => lba_read = Some(raw_u48.saturating_mul(512)),
            _ => {}
        }
    }

    let health = if predict_failure {
        HealthStatus::Critical
    } else if reallocated_or_uncorrectable > 0 || wear_used.is_some_and(|w| w >= 90) {
        HealthStatus::Warning
    } else if temp_c.is_some()
        || power_on_hours.is_some()
        || wear_remaining.is_some()
        || found_reallocated
    {
        HealthStatus::Healthy
    } else {
        HealthStatus::Unknown
    };

    SmartTelemetry {
        protocol: "ata".to_owned(),
        health,
        wear_used_percent: wear_used
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata wear indicator attribute absent")),
        remaining_life_percent: wear_remaining
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata remaining life attribute absent")),
        available_spare_percent: MetricVal::unsupported("ata smart has no unified spare counter"),
        temperature_c: temp_c
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata temperature attribute absent")),
        critical_temperature_c: MetricVal::unsupported("ata smart table omits critical temp"),
        power_on_hours: power_on_hours
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata power-on hours attribute absent")),
        power_cycles: power_cycles
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata power cycle count absent")),
        unsafe_shutdowns: unsafe_shutdowns
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata unsafe shutdown attribute absent")),
        media_errors: if found_reallocated {
            MetricVal::ok(reallocated_or_uncorrectable)
        } else {
            MetricVal::unsupported("ata reallocated/uncorrectable attribute absent")
        },
        physical_data_read_bytes: lba_read
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata total LBAs read attribute absent")),
        physical_data_written_bytes: lba_written
            .map(MetricVal::ok)
            .unwrap_or_else(|| MetricVal::unsupported("ata total LBAs written attribute absent")),
        predict_failure: MetricVal::ok(predict_failure),
    }
}

pub fn unsupported_smart(
    protocol: &str,
    health: HealthStatus,
    predict_failure: Option<bool>,
    reason: &str,
) -> SmartTelemetry {
    SmartTelemetry {
        protocol: protocol.to_owned(),
        health,
        wear_used_percent: MetricVal::unsupported(reason),
        remaining_life_percent: MetricVal::unsupported(reason),
        available_spare_percent: MetricVal::unsupported(reason),
        temperature_c: MetricVal::unsupported(reason),
        critical_temperature_c: MetricVal::unsupported(reason),
        power_on_hours: MetricVal::unsupported(reason),
        power_cycles: MetricVal::unsupported(reason),
        unsafe_shutdowns: MetricVal::unsupported(reason),
        media_errors: MetricVal::unsupported(reason),
        physical_data_read_bytes: MetricVal::unsupported(reason),
        physical_data_written_bytes: MetricVal::unsupported(reason),
        predict_failure: match predict_failure {
            Some(v) => MetricVal::ok(v),
            None => MetricVal::unsupported(reason),
        },
    }
}

fn read_le_u128_clamped(bytes: &[u8]) -> u64 {
    let mut buf = [0u8; 16];
    buf.copy_from_slice(&bytes[..16]);
    let val = u128::from_le_bytes(buf);
    u64::try_from(val).unwrap_or(u64::MAX)
}

fn read_le_u48(bytes: &[u8]) -> u64 {
    let mut buf = [0u8; 8];
    buf[..6].copy_from_slice(&bytes[..6]);
    u64::from_le_bytes(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvme_health_log_decodes_known_bytes_without_fabricating_thresholds() {
        let mut raw = [0u8; 512];
        raw[0] = 0; // no critical warning
        raw[1..3].copy_from_slice(&315u16.to_le_bytes()); // 315 K = 42 C
        raw[3] = 100; // available spare 100%
        raw[4] = 10; // threshold 10%
        raw[5] = 7; // percentage used 7%
        raw[32..40].copy_from_slice(&10u64.to_le_bytes()); // 10 data units read = 5_120_000 bytes
        raw[48..56].copy_from_slice(&20u64.to_le_bytes()); // 20 data units written = 10_240_000 bytes
        raw[112..120].copy_from_slice(&42u64.to_le_bytes());
        raw[128..136].copy_from_slice(&1234u64.to_le_bytes());
        raw[144..152].copy_from_slice(&3u64.to_le_bytes());
        raw[160..168].copy_from_slice(&0u64.to_le_bytes());

        let parsed = decode_nvme_health_log(&raw).expect("valid 512-byte nvme log");
        assert_eq!(parsed.health, HealthStatus::Healthy);
        assert_eq!(parsed.temperature_c.value, Some(42));
        assert_eq!(parsed.wear_used_percent.value, Some(7));
        assert_eq!(parsed.remaining_life_percent.value, Some(93));
        assert_eq!(parsed.physical_data_read_bytes.value, Some(5_120_000));
        assert_eq!(parsed.physical_data_written_bytes.value, Some(10_240_000));
        assert_eq!(parsed.power_on_hours.value, Some(1234));
        assert_eq!(parsed.critical_temperature_c.state, FieldState::Unsupported);
    }

    #[test]
    fn ata_smart_marks_missing_attributes_unsupported_never_zero() {
        let mut vendor = [0u8; 512];
        // Attribute 0: ID 194 (Temperature) = 38 C
        vendor[2] = 194;
        vendor[2 + 3] = 62;
        vendor[2 + 5] = 38;
        // Attribute 1: ID 9 (Power On Hours) = 500
        vendor[14] = 9;
        vendor[14 + 5..14 + 7].copy_from_slice(&500u16.to_le_bytes());

        let parsed = decode_ata_smart_vendor_specific(false, &vendor);
        assert_eq!(parsed.health, HealthStatus::Healthy);
        assert_eq!(parsed.temperature_c.value, Some(38));
        assert_eq!(parsed.power_on_hours.value, Some(500));
        // Absent wear attribute MUST be Unsupported with value None (not 0).
        assert_eq!(parsed.wear_used_percent.state, FieldState::Unsupported);
        assert_eq!(parsed.wear_used_percent.value, None);
        assert_eq!(parsed.physical_data_written_bytes.value, None);
    }
}
