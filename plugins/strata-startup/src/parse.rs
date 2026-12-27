//! 启动项文本的只读解析。
//!
//! 这里不执行命令，也不改文件。快捷方式只取 Shell Link 文档里的本地路径。

#[cfg(any(target_os = "linux", test))]
use std::fmt::Write as _;

#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DesktopFile {
    pub exec: String,
    pub enabled: bool,
}

#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CronEntry {
    pub line: usize,
    pub schedule: String,
    pub user: String,
    pub command: String,
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_desktop(text: &str) -> DesktopFile {
    let mut in_entry = false;
    let mut exec = String::new();
    let mut hidden = false;
    let mut gnome_disabled = false;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key == "Exec" && exec.is_empty() {
            exec = value.to_owned();
        } else if key == "Hidden" && value.eq_ignore_ascii_case("true") {
            hidden = true;
        } else if key == "X-GNOME-Autostart-enabled" && value.eq_ignore_ascii_case("false") {
            gnome_disabled = true;
        }
    }
    DesktopFile {
        exec,
        enabled: !hidden && !gnome_disabled,
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_crontab(text: &str, system: bool) -> Vec<CronEntry> {
    let mut entries = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = tokens.first() else {
            continue;
        };
        if first.contains('=') && !first.starts_with('@') {
            continue;
        }
        let parsed = if first.starts_with('@') {
            if system {
                if tokens.len() < 3 {
                    continue;
                }
                Some((
                    (*first).to_owned(),
                    tokens[1].to_owned(),
                    tokens[2..].join(" "),
                ))
            } else if tokens.len() < 2 {
                continue;
            } else {
                Some(((*first).to_owned(), String::new(), tokens[1..].join(" ")))
            }
        } else if system {
            if tokens.len() < 7 {
                continue;
            }
            Some((
                tokens[..5].join(" "),
                tokens[5].to_owned(),
                tokens[6..].join(" "),
            ))
        } else if tokens.len() < 6 {
            continue;
        } else {
            Some((tokens[..5].join(" "), String::new(), tokens[5..].join(" ")))
        };
        let Some((schedule, user, command)) = parsed else {
            continue;
        };
        if command.is_empty() {
            continue;
        }
        entries.push(CronEntry {
            line: index + 1,
            schedule,
            user,
            command,
        });
    }
    entries
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_timer(text: &str) -> (String, String) {
    let mut schedule = String::new();
    let mut unit = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if matches!(
            key,
            "OnCalendar"
                | "OnBootSec"
                | "OnStartupSec"
                | "OnUnitActiveSec"
                | "OnUnitInactiveSec"
                | "OnActiveSec"
        ) {
            if !schedule.is_empty() {
                schedule.push('|');
            }
            let _ = write!(schedule, "{key}={value}");
        } else if key == "Unit" && unit.is_empty() {
            unit = value.to_owned();
        }
    }
    (schedule, unit)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_exec_start(text: &str) -> String {
    let mut in_service = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_service = line == "[Service]";
            continue;
        }
        if !in_service {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "ExecStart" {
            return value.trim().to_owned();
        }
    }
    String::new()
}

/// 只访问 [MS-SHLLINK] 头、LinkInfo 和本地路径，跳过 IDList、图标和附加数据。
/// 读取必须来自已核对身份的同一文件；不解析网络目标或启动程序。
#[cfg(any(windows, test))]
pub(crate) fn link_target<R: std::io::Read + std::io::Seek>(
    mut file: R,
    len: u64,
) -> std::io::Result<Option<String>> {
    use std::io::{BufRead, BufReader, SeekFrom};
    if len < 76 {
        return Ok(None);
    }
    let mut head = [0; 76];
    file.read_exact(&mut head)?;
    let flags = u32_at(&head, 20);
    if u32_at(&head, 0) != 0x4c || flags & 2 == 0 {
        return Ok(None);
    }
    let mut base = 76u64;
    if flags & 1 != 0 {
        if len < base + 2 {
            return Ok(None);
        }
        let mut size = [0; 2];
        file.read_exact(&mut size)?;
        base += 2 + u64::from(u16::from_le_bytes(size));
        file.seek(SeekFrom::Start(base))?;
    }
    if len < base + 28 {
        return Ok(None);
    }
    let mut info = [0; 32];
    file.read_exact(&mut info[..28])?;
    let size = u64::from(u32_at(&info, 0));
    if size < 28 || len - base < size || u32_at(&info, 8) & 1 == 0 {
        return Ok(None);
    }
    if u32_at(&info, 4) >= 0x24 && size >= 32 {
        file.read_exact(&mut info[28..])?;
        let unicode = u64::from(u32_at(&info, 28));
        if unicode > 0 && unicode < size {
            file.seek(SeekFrom::Start(base + unicode))?;
            // 原解析器接受至多 1024 个 UTF-16 单元。多读一个区分终止符和超限。
            let mut bytes = [0; 2050];
            let n = (size - unicode).min(bytes.len() as u64) as usize;
            file.read_exact(&mut bytes[..n])?;
            if let Some(path) = utf16_z(&bytes[..n]) {
                return Ok(Some(path));
            }
        }
    }
    let local = u64::from(u32_at(&info, 16));
    if local == 0 || local >= size {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(base + local))?;
    // 先找 NUL，沿用启动项文本上限。无法完整表达时交给调用方标记 link-unresolved。
    let mut bytes = Vec::new();
    let remaining = size - local;
    let mut reader = BufReader::new(file.take(remaining.min(super::MAX_TEXT + 1)));
    let n = reader.read_until(0, &mut bytes)?;
    if bytes.last() == Some(&0) {
        bytes.pop();
    } else if n as u64 != remaining {
        return Ok(None);
    }
    if bytes.is_empty() || bytes.len() as u64 > super::MAX_TEXT {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
pub(crate) fn link_local_path(bytes: &[u8]) -> Option<String> {
    link_target(std::io::Cursor::new(bytes), bytes.len() as u64).ok().flatten()
}

#[cfg(any(windows, test))]
fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    // 仅从上面两个固定长度并已读全的头中取固定位置。
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[cfg(any(windows, test))]
fn utf16_z(bytes: &[u8]) -> Option<String> {
    let mut units = Vec::new();
    let mut index = 0;
    while index + 1 < bytes.len() {
        let unit = u16::from_le_bytes([bytes[index], bytes[index + 1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
        index += 2;
        if units.len() > 1024 {
            return None;
        }
    }
    let text = String::from_utf16(&units).ok()?;
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use std::io::Cursor;

    fn fixture() -> Vec<u8> {
        let mut link = vec![0; 76];
        link[0] = 0x4c;
        link[20] = 3;
        link.extend_from_slice(&4u16.to_le_bytes());
        link.extend_from_slice(&[1, 2, 3, 4]);
        let mut info = vec![0; 36];
        info[4] = 36;
        info[8] = 1;
        info[16] = 36;
        info.extend_from_slice(b"C:\\Test.exe\0");
        info[28] = info.len() as u8;
        for word in "C:\\测试工具.exe\0".encode_utf16() {
            info.extend_from_slice(&word.to_le_bytes());
        }
        let size = info.len() as u32;
        info[..4].copy_from_slice(&size.to_le_bytes());
        link.extend(info);
        link
    }

    #[test]
    fn shortcut_skips_tail_preserves_unicode_and_rejects_incomplete_records() {
        let mut link = fixture();
        for end in 0..link.len() {
            assert_eq!(link_local_path(&link[..end]), None, "length {end}");
        }
        let end = link.len();
        link.resize(end + 128 * 1024, 0xab);
        let mut file = Cursor::new(link.as_slice());
        assert_eq!(link_target(&mut file, link.len() as u64).unwrap().as_deref(), Some("C:\\测试工具.exe"));
        assert_eq!(file.position(), end as u64);
        link[82 + 28..82 + 32].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(link_local_path(&link).as_deref(), Some("C:\\Test.exe"));
        link[82 + 16..82 + 20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(link_local_path(&link), None);
        link[82..86].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(link_local_path(&link), None);
    }

    #[test]
    fn oversized_path_is_reported_instead_of_silently_shortened() {
        let mut link = fixture();
        let info_size = 36 + crate::MAX_TEXT as usize + 2;
        link.truncate(82 + 36);
        link[82 + 28] = 0;
        link[82..86].copy_from_slice(&(info_size as u32).to_le_bytes());
        link.resize(82 + info_size, b'x');
        assert!(link_local_path(&link).is_none());
        link[82 + 36 + 12] = 0;
        assert_eq!(link_local_path(&link).as_deref(), Some("xxxxxxxxxxxx"));
    }
}
