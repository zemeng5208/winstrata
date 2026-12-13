//! 计划 064：基于官方 Zstandard（RFC 8878，zstd 1.6.0 静态链接）与内置结构化日志字典的
//! 自动透明无损压缩层（`WSD1` 字典帧 + `WSZ1` 标准帧）。
//!
//! 关键不变量：
//! - 始终在 `WSE1`（AES-256-GCM）加密**之前**压缩，确保加密日志同样获得高压缩率；
//! - 严守“绝不反向膨胀”原则：仅当压缩封装后字节数严格小于原始载荷时才输出压缩帧；
//! - 100% 向下兼容历史未压缩分段（无 `WSD1`/`WSZ1` 魔数的载荷原样透传）；
//! - 解压前强制校验声明长度 `<= max_len`，阻断畸形/压缩炸弹输入（AG-23）；
//! - 明文 `CAPTURES` 分段保持原始 PCAPNG 块不压缩，确保 Wireshark/`tshark` 直接可读。

use std::io::{self, ErrorKind};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use zstd::bulk::{Compressor, Decompressor};
use zstd::dict::{DecoderDictionary, EncoderDictionary};

/// 标准 Zstd 帧封装魔数：`WSZ1` + `u32 le` 原始长度 + Zstd 帧。
pub const MAGIC_ZSTD: &[u8; 4] = b"WSZ1";
/// 字典加速 Zstd 帧封装魔数：`WSD1` + `u32 le` 原始长度 + `u8` 字典版本 + Zstd 字典帧。
pub const MAGIC_DICT: &[u8; 4] = b"WSD1";

const DICT_VERSION: u8 = 1;
/// Zstd 压缩等级 6：在结构化日志压缩率与 <1% CPU 预算之间达到最佳平衡点。
const ZSTD_LEVEL: i32 = 6;
/// 小于该字节数的短载荷几乎无法抵消 8–9 字节帧头，直接存原文以零开销处理。
const MIN_COMPRESS_LEN: usize = 48;
/// 中小结构化记录（<= 8 KiB）启用内置日志字典以显著放大单条日志压缩率。
const DICT_THRESHOLD_LEN: usize = 8 * 1024;
/// 全局进程级统计，供测试、基准与前端遥测观测真实压缩比。
static STAT_RAW_BYTES: AtomicU64 = AtomicU64::new(0);
static STAT_STORED_BYTES: AtomicU64 = AtomicU64::new(0);
static STAT_COMPRESSED_RECORDS: AtomicU64 = AtomicU64::new(0);
static STAT_RAW_RECORDS: AtomicU64 = AtomicU64::new(0);

/// WinStrata 结构化日志与协议内置静态原始字典（Version 1，不可变更以保证历史兼容）。
const LOG_DICT_V1: &[u8] = concat!(
    r#"{"version":{"major":1,"minor":0},"source":{"device":"local-host","provider":"strata."#,
    r#"process","epoch":"ep-"},"sequence":,"time":{"unix_ns":,"precision_ns":null},"#,
    r#""record":{"kind":"observation","event_type":"","subject":{"kind":"","id":""},"#,
    r#""user":null,"process":null,"attribution":{"kind":"observed","evidence":""},"#,
    r#""completeness":{"kind":"complete"}}}"#,
    r#""record":{"kind":"gap","reason":"filtered","sampled","paused","source_failure","lost"}"#,
    r#""attribution":{"kind":"inferred","evidence":""},"attribution":{"kind":"unknown"}"#,
    r#""completeness":{"kind":"partial","reason":""}"#,
    r#"strata.process strata.registry strata.env strata.trace strata.services strata.startup "#,
    r#"strata.pulse strata.health strata.budget strata.script strata.filter strata.tag "#,
    r#"strata.storage strata.net strata.disk strata.trust strata.dependency strata.apps "#,
    r#"strata.update strata.security strata.snapshot strata.rules strata.timeline "#,
    r#"strata.mcp strata.rescue winstrata-core winstrata-desktop winstrata-service "#,
    r#"process.started process.exited thread.started thread.exited module.loaded module.unloaded "#,
    r#"file.created file.modified file.deleted file.renamed registry.changed env.changed "#,
    r#"service.started service.stopped startup.changed pulse.sample net.flow net.interface "#,
    r#"disk.volume disk.smart trust.verified dependency.resolved app.installed app.started "#,
    r#"app.updated app.uninstalled update.observed security.observed snapshot.created "#,
    r#"rule.matched timeline.exported mcp.called rescue.action-executed mode.changed "#,
    r#""application""process""file""registry""service""network""device""publisher""name""path""#,
    r#""sha256""size_bytes""signed""unsigned""verified""healthy""running""stopped""disabled""#,
    r#"C:\Windows\System32\ C:\Windows\SysWOW64\ C:\Program Files\ C:\Program Files (x86)\ "#,
    r#"C:\ProgramData\ C:\Users\ AppData\Local\ AppData\Roaming\ D:\WinStrata\ "#,
    r#"HKEY_LOCAL_MACHINE\SOFTWARE\ HKEY_CURRENT_USER\Software\ Microsoft\Windows\CurrentVersion\"#,
    r#"SVCHOST.EXE explorer.exe chrome.exe msedge.exe Code.exe powershell.exe cmd.exe conhost.exe "#,
    r#".exe .dll .sys .log .json .wsg .wsj .pcapng 127.0.0.1 ::1 localhost TCP UDP HTTPS DNS "#,
)
.as_bytes();

static ENC_DICT: OnceLock<EncoderDictionary<'static>> = OnceLock::new();
static DEC_DICT: OnceLock<DecoderDictionary<'static>> = OnceLock::new();

fn encoder_dict() -> &'static EncoderDictionary<'static> {
    ENC_DICT.get_or_init(|| EncoderDictionary::copy(LOG_DICT_V1, ZSTD_LEVEL))
}

fn decoder_dict() -> &'static DecoderDictionary<'static> {
    DEC_DICT.get_or_init(|| DecoderDictionary::copy(LOG_DICT_V1))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct CompressionStats {
    pub algorithm: &'static str,
    pub level: i32,
    pub raw_bytes: u64,
    pub stored_bytes: u64,
    pub saved_bytes: u64,
    pub compressed_records: u64,
    pub raw_records: u64,
    pub saved_percent: f64,
}

/// 读取当前进程内已发生的日志/存储压缩累计统计。
pub fn stats() -> CompressionStats {
    let raw = STAT_RAW_BYTES.load(Ordering::Relaxed);
    let stored = STAT_STORED_BYTES.load(Ordering::Relaxed);
    let saved = raw.saturating_sub(stored);
    let saved_percent = if raw > 0 {
        (saved as f64) * 100.0 / (raw as f64)
    } else {
        0.0
    };
    CompressionStats {
        algorithm: "zstd-1.6+dict-v1",
        level: ZSTD_LEVEL,
        raw_bytes: raw,
        stored_bytes: stored,
        saved_bytes: saved,
        compressed_records: STAT_COMPRESSED_RECORDS.load(Ordering::Relaxed),
        raw_records: STAT_RAW_RECORDS.load(Ordering::Relaxed),
        saved_percent,
    }
}

/// 对单条 `Hybrid` 记录载荷执行自动透明 Zstd 压缩（自动择优字典帧/标准帧，绝不膨胀）。
pub(crate) fn compress_record(raw: &[u8]) -> io::Result<Vec<u8>> {
    if raw.len() < MIN_COMPRESS_LEN || raw.len() > u32::MAX as usize {
        record_stat(raw.len(), raw.len(), false);
        return Ok(raw.to_vec());
    }

    let raw_len = raw.len() as u32;
    let best = if raw.len() <= DICT_THRESHOLD_LEN {
        // 小/中型结构化日志：使用内置日志字典帧 WSD1，显著提升单条 JSON 压缩率。
        let mut comp = Compressor::with_prepared_dictionary(encoder_dict())
            .map_err(|e| io::Error::other(format!("zstd dict compressor init: {e}")))?;
        let body = comp
            .compress(raw)
            .map_err(|e| io::Error::other(format!("zstd dict compress: {e}")))?;
        let mut out = Vec::with_capacity(9 + body.len());
        out.extend_from_slice(MAGIC_DICT);
        out.extend_from_slice(&raw_len.to_le_bytes());
        out.push(DICT_VERSION);
        out.extend_from_slice(&body);
        out
    } else {
        // 大型载荷/快照/批次块：使用标准 Zstd 帧 WSZ1，获得完整窗口压缩率。
        let body = zstd::bulk::compress(raw, ZSTD_LEVEL)
            .map_err(|e| io::Error::other(format!("zstd compress: {e}")))?;
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(MAGIC_ZSTD);
        out.extend_from_slice(&raw_len.to_le_bytes());
        out.extend_from_slice(&body);
        out
    };

    if best.len() < raw.len() {
        record_stat(raw.len(), best.len(), true);
        Ok(best)
    } else {
        record_stat(raw.len(), raw.len(), false);
        Ok(raw.to_vec())
    }
}

/// 透明解压 `WSD1` / `WSZ1` 记录；历史未压缩数据直接透传。严格限制最大输出长度以防压缩炸弹。
pub(crate) fn decompress_record(stored: Vec<u8>, max_len: usize) -> io::Result<Vec<u8>> {
    if stored.len() >= 9 && stored.starts_with(MAGIC_DICT) {
        let expected = u32::from_le_bytes(stored[4..8].try_into().unwrap()) as usize;
        if expected > max_len {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "compressed record exceeds maximum allowed uncompressed length",
            ));
        }
        let ver = stored[8];
        if ver != DICT_VERSION {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("unsupported log compression dictionary version {ver}"),
            ));
        }
        let mut decomp = Decompressor::with_prepared_dictionary(decoder_dict())
            .map_err(|e| io::Error::other(format!("zstd dict decompressor init: {e}")))?;
        let plain = decomp
            .decompress(&stored[9..], expected)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("zstd dict decode: {e}")))?;
        if plain.len() != expected {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "decompressed payload length mismatch",
            ));
        }
        return Ok(plain);
    }

    if stored.len() >= 8 && stored.starts_with(MAGIC_ZSTD) {
        let expected = u32::from_le_bytes(stored[4..8].try_into().unwrap()) as usize;
        if expected > max_len {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "compressed record exceeds maximum allowed uncompressed length",
            ));
        }
        let plain = zstd::bulk::decompress(&stored[8..], expected)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("zstd decode: {e}")))?;
        if plain.len() != expected {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "decompressed payload length mismatch",
            ));
        }
        return Ok(plain);
    }

    // 未压缩的历史记录直接原样返回（100% 向下兼容）
    Ok(stored)
}

/// 面向整批日志、归档或导出块的高压缩比 Zstd 块压缩接口。
pub fn compress_batch_block(raw: &[u8]) -> io::Result<Vec<u8>> {
    if raw.len() < MIN_COMPRESS_LEN || raw.len() > u32::MAX as usize {
        return Ok(raw.to_vec());
    }
    let raw_len = raw.len() as u32;
    let body = zstd::bulk::compress(raw, ZSTD_LEVEL)
        .map_err(|e| io::Error::other(format!("zstd batch compress: {e}")))?;
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(MAGIC_ZSTD);
    out.extend_from_slice(&raw_len.to_le_bytes());
    out.extend_from_slice(&body);
    if out.len() < raw.len() {
        Ok(out)
    } else {
        Ok(raw.to_vec())
    }
}

/// 解压整批 Zstd 块（兼容未压缩原文）。
pub fn decompress_batch_block(stored: Vec<u8>, max_len: usize) -> io::Result<Vec<u8>> {
    decompress_record(stored, max_len)
}

fn record_stat(raw_len: usize, stored_len: usize, compressed: bool) {
    STAT_RAW_BYTES.fetch_add(raw_len as u64, Ordering::Relaxed);
    STAT_STORED_BYTES.fetch_add(stored_len as u64, Ordering::Relaxed);
    if compressed {
        STAT_COMPRESSED_RECORDS.fetch_add(1, Ordering::Relaxed);
    } else {
        STAT_RAW_RECORDS.fetch_add(1, Ordering::Relaxed);
    }
}
