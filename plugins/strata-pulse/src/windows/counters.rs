//! 每个采样线程持有一条本机查询。只返回汇总，不保存进程、设备或热区名称。
use std::{
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    ptr::null_mut,
    slice,
};

use windows_sys::Win32::System::Performance::{
    PDH_ACCESS_DENIED, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_NO_COUNTER, PDH_CSTATUS_NO_INSTANCE,
    PDH_CSTATUS_NO_OBJECT, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W as Item,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PDH_NO_DATA, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};

use crate::sample::{
    CPU_TEMPERATURE, GPU_USAGE, GPU_VRAM_TOTAL, GPU_VRAM_USED, Reading, SENSOR_TEMPERATURE,
};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ITEMS: usize = 8192;
const MAX_ADAPTERS: usize = 32;
type Result<T> = std::result::Result<T, &'static str>;

fn error(status: u32) -> &'static str {
    match status {
        PDH_CSTATUS_NO_COUNTER | PDH_CSTATUS_NO_INSTANCE | PDH_CSTATUS_NO_OBJECT | PDH_NO_DATA => {
            "no_counter"
        }
        PDH_ACCESS_DENIED | 5 => "access_denied",
        _ => "pdh_error",
    }
}

fn reading(
    id: &'static str,
    unit: &'static str,
    source: &'static str,
    result: Result<i64>,
) -> Reading {
    match result {
        Ok(n) => Reading::measured(id, n, unit, source),
        Err("baseline") => Reading::baseline(id, unit, source),
        Err(reason @ ("no_counter" | "access_denied")) => {
            Reading::unsupported(id, unit, source, reason)
        }
        Err(reason) => Reading::failed(id, unit, source, reason),
    }
}

pub(super) struct Counters {
    query: PDH_HQUERY,
    engine: Result<PDH_HCOUNTER>,
    memory: Result<PDH_HCOUNTER>,
    thermal: Result<PDH_HCOUNTER>,
    kelvin: Result<PDH_HCOUNTER>,
    warm: bool,
    buffer: Vec<u64>,
}

impl Drop for Counters {
    fn drop(&mut self) {
        if !self.query.is_null() {
            // SAFETY: 查询拥有所有添加的计数器，只有采样线程使用并最终释放它。
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

impl Counters {
    pub(super) fn new() -> Self {
        let mut query = null_mut();
        // SAFETY: 空数据源表示本机实时计数器。输出仅在调用成功时使用。
        let status = unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) };
        if status != 0 {
            query = null_mut();
        }
        let add = |path: &str| {
            if status != 0 {
                return Err(error(status));
            }
            let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
            let mut handle = null_mut();
            // SAFETY: 本地固定英文路径有终止符，句柄的生命周期隶属 query。
            let code = unsafe { PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut handle) };
            if code == 0 {
                Ok(handle)
            } else {
                Err(error(code))
            }
        };
        Self {
            query,
            engine: add(r"\GPU Engine(*)\Utilization Percentage"),
            memory: add(r"\GPU Adapter Memory(*)\Dedicated Usage"),
            thermal: add(r"\Thermal Zone Information(*)\High Precision Temperature"),
            kelvin: add(r"\Thermal Zone Information(*)\Temperature"),
            warm: false,
            buffer: Vec::new(),
        }
    }

    pub(super) fn sample(&mut self) -> [Reading; 5] {
        let status = if self.query.is_null() {
            PDH_NO_DATA
        } else {
            // SAFETY: 查询仅由此线程更新，每轮同时刷新所有计数器。
            unsafe { PdhCollectQueryData(self.query) }
        };
        let ready = |counter: Result<PDH_HCOUNTER>| {
            counter.and_then(|h| {
                if status == 0 {
                    Ok(h)
                } else {
                    Err(error(status))
                }
            })
        };
        let gpu = ready(self.engine).and_then(|h| {
            if !self.warm {
                return Err("baseline");
            }
            engine_usage(&rows(h, &mut self.buffer)?)
        });
        self.warm = status == 0;
        let memory = ready(self.memory).and_then(|h| adapter_usage(&rows(h, &mut self.buffer)?));
        // 高精度读数为十分之一开尔文。部分 ACPI 提供方只返回整开尔文。
        let mut thermal =
            ready(self.thermal).and_then(|h| temperatures(&rows(h, &mut self.buffer)?, 100));
        if matches!(thermal, Err("no_counter" | "invalid_temperature")) {
            let fallback =
                ready(self.kelvin).and_then(|h| temperatures(&rows(h, &mut self.buffer)?, 1000));
            if fallback != Err("no_counter") {
                thermal = fallback;
            }
        }
        [
            reading(
                GPU_USAGE,
                "ppm",
                if matches!(gpu, Ok((_, true))) {
                    "pdh.gpu.engine.partial"
                } else {
                    "pdh.gpu.engine"
                },
                gpu.map(|(n, _)| n),
            ),
            reading(
                GPU_VRAM_USED,
                "bytes",
                "pdh.gpu.adapter",
                memory.map(|(n, _)| n),
            ),
            reading(
                GPU_VRAM_TOTAL,
                "bytes",
                "d3dkmt.segment",
                memory.and_then(|(_, n)| n),
            ),
            reading(
                SENSOR_TEMPERATURE,
                "millic",
                "pdh.thermal",
                thermal.map(|(n, _)| n),
            ),
            reading(
                CPU_TEMPERATURE,
                "millic",
                "pdh.thermal",
                thermal.and_then(|(_, n)| n.ok_or("no_counter")),
            ),
        ]
    }
}

struct Rows<'a> {
    items: &'a [Item],
    storage: &'a [u16],
}

impl<'a> Rows<'a> {
    fn name(&self, item: &Item) -> Result<&'a [u16]> {
        // PDH 把名称写在结构表后。拒绝外部指针、奇数字节地址和没有终止符的名称。
        let base = self.storage.as_ptr() as usize;
        let offset = (item.szName as usize)
            .checked_sub(base)
            .ok_or("invalid_name")?;
        if offset < size_of_val(self.items)
            || !offset.is_multiple_of(2)
            || offset >= size_of_val(self.storage)
        {
            return Err("invalid_name");
        }
        let name = &self.storage[offset / 2..];
        let length = name
            .iter()
            .take(256)
            .position(|&n| n == 0)
            .ok_or("invalid_name")?;
        Ok(&name[..length])
    }
}

fn rows(handle: PDH_HCOUNTER, storage: &mut Vec<u64>) -> Result<Rows<'_>> {
    let mut bytes = 0;
    let mut count = 0;
    // SAFETY: 空缓冲区只查询本次实例数组的字节数。
    let status = unsafe {
        PdhGetFormattedCounterArrayW(handle, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut())
    };
    if status != PDH_MORE_DATA {
        return Err(if status == 0 {
            "no_counter"
        } else {
            error(status)
        });
    }
    if bytes as usize > MAX_BYTES || (bytes as usize) < size_of::<Item>() {
        return Err("counter_limit");
    }
    // 用 u64 对齐 PDH 结构和联合体。复用容量，但每次仅传入本轮申请的字节数。
    let needed = (bytes as usize).div_ceil(8);
    if storage.len() < needed {
        storage.resize(needed, 0);
    }
    let capacity = bytes;
    let data = storage.as_mut_ptr().cast::<Item>();
    // SAFETY: 上面已分配足够字节。实例集合变化或缓冲区不足时不读取结果。
    let status = unsafe {
        PdhGetFormattedCounterArrayW(handle, PDH_FMT_DOUBLE, &mut bytes, &mut count, data)
    };
    if status != 0 {
        return Err(error(status));
    }
    if count == 0 {
        return Err("no_counter");
    }
    if bytes > capacity
        || count as usize > MAX_ITEMS
        || count as usize > bytes as usize / size_of::<Item>()
    {
        return Err("counter_limit");
    }
    // SAFETY: 成功返回的表长度已检查，u64 对齐满足 Item，返回视图借用 storage。
    let items = unsafe { slice::from_raw_parts(data, count as usize) };
    // SAFETY: 名称所在的已写字节范围不大于传给 PDH 的容量，不读取末尾填充。
    let storage = unsafe { slice::from_raw_parts(data.cast::<u16>(), bytes as usize / 2) };
    Ok(Rows { items, storage })
}

fn value(item: &Item) -> Result<f64> {
    match item.FmtValue.CStatus {
        PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA => {
            // SAFETY: 查询固定使用 PDH_FMT_DOUBLE，且此项已成功格式化。
            let n = unsafe { item.FmtValue.Anonymous.doubleValue };
            if n.is_finite() && n >= 0.0 {
                Ok(n)
            } else {
                Err("invalid_value")
            }
        }
        status => Err(error(status)),
    }
}

fn engine_usage(rows: &Rows<'_>) -> Result<(i64, bool)> {
    let mut engines = BTreeMap::<&[u16], f64>::new();
    let mut omitted = None;
    const PID_PREFIX: [u16; 4] = [b'p' as u16, b'i' as u16, b'd' as u16, b'_' as u16];
    for item in rows.items {
        // 新进程未取得第二次增量时 PDH 会单独标记该实例。
        let percent = match value(item) {
            Ok(n) => n,
            Err(reason) => {
                omitted = Some(reason);
                continue;
            }
        };
        let name = rows.name(item)?;
        let tail = name.strip_prefix(&PID_PREFIX).ok_or("invalid_name")?;
        let end = tail
            .iter()
            .position(|&c| c == u16::from(b'_'))
            .ok_or("invalid_name")?;
        if end == 0 || end + 1 >= tail.len() {
            return Err("invalid_name");
        }
        // 按 LUID、物理设备与引擎合并进程的占用。不同引擎并行，不相加。
        *engines.entry(&tail[end + 1..]).or_default() += percent;
    }
    let busiest = engines
        .values()
        .copied()
        .reduce(f64::max)
        .ok_or(omitted.unwrap_or("no_counter"))?;
    Ok((
        (busiest.min(100.0) * 10_000.0).round() as i64,
        omitted.is_some(),
    ))
}

fn temperatures(rows: &Rows<'_>, scale: i64) -> Result<(i64, Option<i64>)> {
    let mut sensor = None;
    let mut cpu = None;
    for item in rows.items {
        let raw = value(item)?;
        let millic = (raw * scale as f64).round() as i64 - 273_150;
        if !(-100_000..=250_000).contains(&millic) {
            continue;
        }
        sensor = Some(sensor.map_or(millic, |old: i64| old.max(millic)));
        let name = String::from_utf16_lossy(rows.name(item)?);
        let zone = name.rsplit(['.', '\\']).next().unwrap_or("");
        if zone.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("cpu"))
            && zone[3..].bytes().all(|b| b.is_ascii_digit())
        {
            cpu = Some(cpu.map_or(millic, |old: i64| old.max(millic)));
        }
    }
    Ok((sensor.ok_or("invalid_temperature")?, cpu))
}

#[repr(C)]
struct OpenAdapter {
    low: u32,
    high: u32,
    handle: u32,
}

#[repr(C)]
struct QueryAdapter {
    handle: u32,
    kind: u32,
    data: *mut u64,
    size: u32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTOpenAdapterFromLuid(open: *mut OpenAdapter) -> i32;
    fn D3DKMTQueryAdapterInfo(query: *const QueryAdapter) -> i32;
    fn D3DKMTCloseAdapter(handle: *const u32) -> i32;
}

fn dedicated(high: u32, low: u32) -> Result<i64> {
    let mut adapter = OpenAdapter {
        low,
        high,
        handle: 0,
    };
    // SAFETY: D3DKMT_OPENADAPTERFROMLUID 为 LUID 和一个 32 位输出句柄。
    let status = unsafe { D3DKMTOpenAdapterFromLuid(&mut adapter) };
    if status < 0 {
        return Err(adapter_error(status));
    }
    // KMTQAITYPE_GETSEGMENTSIZE=3，依次是专用显存、专用系统内存、共享内存。
    let mut sizes = [0_u64; 3];
    let query = QueryAdapter {
        handle: adapter.handle,
        kind: 3,
        data: sizes.as_mut_ptr(),
        size: size_of_val(&sizes) as u32,
    };
    // SAFETY: 查询只写固定大小的本地数组。无论查询结果如何，立即关闭自己的句柄。
    let (status, close) = unsafe {
        (
            D3DKMTQueryAdapterInfo(&query),
            D3DKMTCloseAdapter(&adapter.handle),
        )
    };
    if status < 0 {
        return Err(adapter_error(status));
    }
    if close < 0 {
        return Err("adapter_close");
    }
    i64::try_from(sizes[0]).map_err(|_| "counter_overflow")
}

fn adapter_error(status: i32) -> &'static str {
    match status as u32 {
        0xc0000022 => "access_denied",
        0xc00000bb => "no_counter",
        _ => "adapter_query",
    }
}

fn luid(name: &str) -> Result<(u32, u32)> {
    let (upper, rest) = name
        .strip_prefix("luid_0x")
        .and_then(|s| s.split_once("_0x"))
        .ok_or("invalid_name")?;
    let (lower, _) = rest.split_once("_phys_").ok_or("invalid_name")?;
    Ok((
        u32::from_str_radix(upper, 16).map_err(|_| "invalid_name")?,
        u32::from_str_radix(lower, 16).map_err(|_| "invalid_name")?,
    ))
}

fn adapter_usage(rows: &Rows<'_>) -> Result<(i64, Result<i64>)> {
    let mut adapters = BTreeSet::new();
    let mut used = 0i64;
    for item in rows.items {
        let value = value(item)?;
        if value >= i64::MAX as f64 {
            return Err("counter_overflow");
        }
        used = used.checked_add(value as i64).ok_or("counter_overflow")?;
        let key = luid(&String::from_utf16_lossy(rows.name(item)?));
        adapters.insert(key);
        if adapters.len() > MAX_ADAPTERS {
            return Err("counter_limit");
        }
    }
    let total = adapters.into_iter().try_fold(0i64, |sum, key| {
        let (high, low) = key?;
        sum.checked_add(dedicated(high, low)?)
            .ok_or("counter_overflow")
    });
    Ok((used, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 与系统返回的布局相同，名称位于表后，名称的生命周期由 storage 保证。
    fn with_rows(samples: &[(&str, f64)], check: impl FnOnce(&Rows<'_>)) {
        let mut storage = vec![0_u16; samples.len() * size_of::<Item>() / 2];
        let mut names = Vec::new();
        for &(name, _) in samples {
            names.push(storage.len());
            storage.extend(name.encode_utf16().chain([0]));
        }
        let items: Vec<_> = samples
            .iter()
            .zip(names)
            .map(|((_, n), at)| {
                let mut item = Item {
                    szName: storage.as_mut_ptr().wrapping_add(at),
                    ..Default::default()
                };
                item.FmtValue.Anonymous.doubleValue = *n;
                item
            })
            .collect();
        check(&Rows {
            items: &items,
            storage: &storage,
        });
    }

    #[test]
    fn combines_processes_only_on_the_same_gpu_engine() {
        with_rows(
            &[
                ("pid_1_luid_0x0_0xa_phys_0_eng_0_engtype_3d", 35.0),
                ("pid_2_luid_0x0_0xa_phys_0_eng_0_engtype_3d", 30.25),
                ("pid_3_luid_0x0_0xa_phys_0_eng_1_engtype_copy", 60.0),
                ("pid_4_luid_0x0_0xb_phys_0_eng_0_engtype_3d", 45.0),
            ],
            |rows| assert_eq!(engine_usage(rows), Ok((652_500, false))),
        );
        with_rows(
            &[
                ("pid_1_luid_0x0_0xa_phys_0_eng_0", 0.0),
                ("pid_2_luid_0x0_0xa_phys_0_eng_0", f64::NAN),
            ],
            |rows| assert_eq!(engine_usage(rows), Ok((0, true))),
        );
        assert_eq!(luid("luid_0x00000000_0x0001004d_phys_0"), Ok((0, 0x1004d)));
        assert!(luid("luid_0x1_0xxyz_phys_0").is_err());
    }

    #[test]
    fn a_generic_thermal_zone_is_not_a_cpu_sensor() {
        with_rows(&[(r"\_TZ.TZ00", 3010.0)], |rows| {
            assert_eq!(temperatures(rows, 100), Ok((27_850, None)));
        });
        with_rows(&[(r"\_TZ.CPU0", 310.0), (r"\_TZ.TZ00", 320.0)], |rows| {
            assert_eq!(temperatures(rows, 1000), Ok((46_850, Some(36_850))));
        });
        with_rows(&[("TZ00", 0.0)], |rows| {
            assert_eq!(temperatures(rows, 100), Err("invalid_temperature"))
        });
    }

    #[test]
    fn unavailable_and_invalid_counters_cannot_turn_into_zeroes() {
        for code in [PDH_ACCESS_DENIED, PDH_CSTATUS_NO_COUNTER, PDH_NO_DATA] {
            let result = reading(GPU_USAGE, "ppm", "pdh.gpu.engine", Err(error(code)));
            assert_eq!(result.status, crate::sample::Status::Unsupported);
            assert_eq!(result.value, None);
        }
        let storage = [0_u16; 32];
        let items = [Item::default()];
        let rows = Rows {
            items: &items,
            storage: &storage,
        };
        assert_eq!(rows.name(&items[0]), Err("invalid_name"));
        let mut missing = Item {
            szName: storage.as_ptr().wrapping_add(32).cast_mut(),
            ..Default::default()
        };
        assert_eq!(rows.name(&missing), Err("invalid_name"));
        missing.FmtValue.CStatus = PDH_ACCESS_DENIED;
        assert_eq!(value(&missing), Err("access_denied"));
    }
}
