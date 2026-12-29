use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const OFFICIAL_GUI: &str = "winstrata.gui";
pub const DEFAULT_TRAY_RELEASE_SECS: u32 = 300;
// 仅用于宿主的原子调度值。文件和桥接均以明确模式区分立即释放与关闭定时器。
pub(crate) const TRAY_IMMEDIATE: u32 = u32::MAX;
pub const ALLOWED_TRAY_RELEASE_SECS: [u32; 5] = [0, 60, 300, 900, 1800];

pub fn validate_tray_release_secs(seconds: u32) -> io::Result<()> {
    if ALLOWED_TRAY_RELEASE_SECS.contains(&seconds) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid tray release delay",
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    WhiteAcrylic,
    BlackAcrylic,
    LiquidGlass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl Language {
    pub const fn fallback(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhCn => "zh-CN",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosePreference {
    Ask,
    Tray,
    Exit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DashboardLayout {
    pub widgets: Vec<String>,
    pub hidden: Vec<String>,
    pub density: String,
    pub refresh_ms: u32,
}

impl DashboardLayout {
    pub fn validate(&self) -> io::Result<()> {
        if self.widgets.len() > 16 || self.hidden.len() > 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "dashboard widget list exceeds limit",
            ));
        }
        for id in self.widgets.iter().chain(self.hidden.iter()) {
            if id.is_empty()
                || id.len() > 48
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid dashboard widget identifier",
                ));
            }
        }
        if !matches!(self.density.as_str(), "comfortable" | "compact") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid dashboard density",
            ));
        }
        if !matches!(self.refresh_ms, 0 | 1000 | 2000 | 5000 | 10000) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid dashboard refresh interval",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiStyle {
    pub titlebar: String,
    pub sidebar: String,
    pub white_preset: String,
    pub black_preset: String,
    pub glass_preset: String,
    pub card: String,
    pub table: String,
    pub controls: String,
    pub backdrop: String,
    pub entrance: String,
    pub hover: String,
    pub switch_style: String,
    pub confirm_style: String,
    pub loader: String,
    pub radius_px: u8,
    pub blur_px: u8,
    pub opacity_pct: u8,
}

impl Default for UiStyle {
    fn default() -> Self {
        Self {
            titlebar: "1C".to_owned(),
            sidebar: "2C".to_owned(),
            white_preset: "3C".to_owned(),
            black_preset: "4C".to_owned(),
            glass_preset: "5C".to_owned(),
            card: "6C".to_owned(),
            table: "7C".to_owned(),
            controls: "8A".to_owned(),
            backdrop: "desktop".to_owned(),
            entrance: "fade-in".to_owned(),
            hover: "card-hover".to_owned(),
            switch_style: "ink-switch".to_owned(),
            confirm_style: "dialog".to_owned(),
            loader: "level-bars".to_owned(),
            radius_px: 14,
            blur_px: 18,
            opacity_pct: 68,
        }
    }
}

impl UiStyle {
    pub fn validate(&self) -> io::Result<()> {
        let valid_loader = matches!(
            self.loader.as_str(),
            "paper-fold"
                | "signal-return"
                | "tide-ring"
                | "stack-blocks"
                | "metronome-dot"
                | "rising-words"
                | "dot-field"
                | "sand-turn"
                | "draft-card"
                | "clock-hands"
                | "orbit-pair"
                | "level-bars"
                | "square-lap"
                | "pendulum"
                | "nested-squares"
                | "gap-ring"
                | "pixel-snake"
                | "flip-tile"
        );
        if !matches!(self.titlebar.as_str(), "1A" | "1B" | "1C")
            || !matches!(self.sidebar.as_str(), "2A" | "2B" | "2C")
            || !matches!(self.white_preset.as_str(), "3A" | "3B" | "3C")
            || !matches!(self.black_preset.as_str(), "4A" | "4B" | "4C")
            || !matches!(self.glass_preset.as_str(), "5A" | "5B" | "5C")
            || !matches!(self.card.as_str(), "6A" | "6B" | "6C")
            || !matches!(self.table.as_str(), "7A" | "7B" | "7C")
            || !matches!(self.controls.as_str(), "8A" | "8B" | "8C")
            || !matches!(self.backdrop.as_str(), "desktop" | "aurora")
            || !matches!(
                self.entrance.as_str(),
                "fade-in" | "fade-up" | "fade-down" | "scale-in" | "slide-left" | "slide-right" | "zoom-in" | "none"
            )
            || !matches!(self.hover.as_str(), "card-hover" | "tilt-card" | "none")
            || !matches!(self.switch_style.as_str(), "ink-switch" | "switch")
            || !matches!(self.confirm_style.as_str(), "dialog" | "hold-to-confirm")
            || !valid_loader
            || !(8..=22).contains(&self.radius_px)
            || !(6..=32).contains(&self.blur_px)
            || !(38..=88).contains(&self.opacity_pct)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid ui style setting",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    version: u32,
    theme: Option<Theme>,
    language: Option<Language>,
    close: Option<ClosePreference>,
    #[serde(default)]
    dashboard: Option<DashboardLayout>,
    #[serde(default)]
    ui_style: Option<UiStyle>,
    #[serde(default)]
    tray_release_secs: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    tray_release_immediate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub theme: Option<Theme>,
    pub language: Option<Language>,
    pub close: Option<ClosePreference>,
    pub dashboard: Option<DashboardLayout>,
    pub ui_style: Option<UiStyle>,
    pub tray_release_secs: Option<u32>,
    pub tray_release_immediate: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: None,
            language: None,
            close: None,
            dashboard: None,
            ui_style: None,
            tray_release_secs: None,
            tray_release_immediate: false,
        }
    }
}

impl Preferences {
    pub fn effective_tray_release_secs(&self) -> u32 {
        if self.tray_release_immediate {
            TRAY_IMMEDIATE
        } else {
            self.tray_release_secs.unwrap_or(DEFAULT_TRAY_RELEASE_SECS)
        }
    }

    pub fn load(directory: &Path) -> io::Result<Self> {
        let path = directory.join("gui.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = fs::read(&path)?;
        if bytes.len() > 8192 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "gui preference is too large"));
        }
        let stored: Stored = serde_json::from_slice(&bytes).map_err(|error| {
            io::Error::new(io::ErrorKind::InvalidData, error.to_string())
        })?;
        if stored.version != 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "gui preference version is not 1",
            ));
        }
        if let Some(dashboard) = &stored.dashboard {
            dashboard.validate()?;
        }
        if let Some(ui_style) = &stored.ui_style {
            ui_style.validate()?;
        }
        if stored.tray_release_immediate && stored.tray_release_secs.is_some() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "ambiguous tray release mode"));
        }
        if let Some(delay) = stored.tray_release_secs {
            validate_tray_release_secs(delay)?;
        }
        Ok(Self {
            theme: stored.theme,
            language: stored.language,
            close: stored.close,
            dashboard: stored.dashboard,
            ui_style: stored.ui_style,
            tray_release_secs: stored.tray_release_secs,
            tray_release_immediate: stored.tray_release_immediate,
        })
    }

    pub fn save(&self, directory: &Path) -> io::Result<()> {
        fs::create_dir_all(directory)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(directory, fs::Permissions::from_mode(0o700));
        }
        if let Some(dashboard) = &self.dashboard {
            dashboard.validate()?;
        }
        if let Some(ui_style) = &self.ui_style {
            ui_style.validate()?;
        }
        if self.tray_release_immediate && self.tray_release_secs.is_some() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "ambiguous tray release mode"));
        }
        if let Some(delay) = self.tray_release_secs {
            validate_tray_release_secs(delay)?;
        }
        let stored = Stored {
            version: 1,
            theme: self.theme,
            language: self.language,
            close: self.close,
            dashboard: self.dashboard.clone(),
            ui_style: self.ui_style.clone(),
            tray_release_secs: self.tray_release_secs,
            tray_release_immediate: self.tray_release_immediate,
        };
        let bytes = serde_json::to_vec_pretty(&stored)
            .map_err(|error| io::Error::other(error.to_string()))?;
        let temporary = directory.join("gui.json.tmp");
        {
            let mut file = create_private(&temporary)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temporary, directory.join("gui.json"))?;
        Ok(())
    }
}

pub fn preference_directory() -> io::Result<PathBuf> {
    Ok(state_directory()?.join("WinStrata"))
}

fn state_directory() -> io::Result<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Some(value) = std::env::var_os("XDG_STATE_HOME").filter(|value| !value.is_empty()) {
            return Ok(PathBuf::from(value));
        }
        let home = std::env::var_os("HOME").filter(|value| !value.is_empty()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "HOME or XDG_STATE_HOME is required")
        })?;
        Ok(PathBuf::from(home).join(".local/state"))
    }
    #[cfg(windows)]
    {
        windows_state_directory()
    }
}

#[cfg(windows)]
fn windows_state_directory() -> io::Result<PathBuf> {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath};

    let mut raw = null_mut();
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut raw) };
    let path = if result < 0 || raw.is_null() {
        Err(io::Error::other(format!("LocalAppData lookup failed ({result:#x})")))
    } else {
        use std::os::windows::ffi::OsStringExt;
        let mut len = 0usize;
        unsafe {
            while *raw.add(len) != 0 {
                len += 1;
            }
            Ok(PathBuf::from(std::ffi::OsString::from_wide(
                std::slice::from_raw_parts(raw, len),
            )))
        }
    };
    unsafe { CoTaskMemFree(raw.cast()) };
    path
}

fn create_private(path: &Path) -> io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// 把存储容量状态渲染为托盘提示文本。
pub fn format_tray_tip(status_json: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(status_json) else {
        return "WinStrata".to_owned();
    };
    let capture_pending = value["capture"]["pending"].as_bool() == Some(true);
    let logs_pending = value["logs"]["pending"].as_bool() == Some(true);
    match (capture_pending, logs_pending) {
        (true, true) => "WinStrata — storage pending: capture, logs".to_owned(),
        (true, false) => "WinStrata — storage pending: capture".to_owned(),
        (false, true) => "WinStrata — storage pending: logs".to_owned(),
        (false, false) => "WinStrata".to_owned(),
    }
}

/// 检测宿主机默认语言区域标签（如 `zh-CN` 或 `en-US`）。
pub fn system_locale() -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;

        let mut buffer = [0u16; 85];
        let written = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
        if written <= 1 {
            return None;
        }
        let len = usize::try_from(written - 1).ok()?;
        let text = std::ffi::OsString::from_wide(&buffer[..len])
            .to_string_lossy()
            .trim()
            .to_owned();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
    #[cfg(unix)]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            let Ok(raw) = std::env::var(key) else {
                continue;
            };
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed == "C" || trimmed == "POSIX" {
                continue;
            }
            let base = trimmed.split(['.', '@']).next().unwrap_or(trimmed);
            return Some(base.replace('_', "-"));
        }
        None
    }
}

/// 官方默认界面保持安装。调用它不会删除文件。
pub fn uninstall_official_gui() -> Result<(), &'static str> {
    Err("builtin_retained")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "winstrata-prefs-{label}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn tray_release_secs_whitelist_round_trips_and_defaults_to_300() {
        let dir = temp_dir("tray-whitelist");
        let default_prefs = Preferences::default();
        assert_eq!(default_prefs.tray_release_secs, None);
        assert_eq!(default_prefs.effective_tray_release_secs(), 300);

        for seconds in ALLOWED_TRAY_RELEASE_SECS {
            let mut prefs = Preferences::default();
            prefs.tray_release_secs = Some(seconds);
            prefs.save(&dir).unwrap();
            let loaded = Preferences::load(&dir).unwrap();
            assert_eq!(loaded.tray_release_secs, Some(seconds));
            assert_eq!(loaded.effective_tray_release_secs(), seconds);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_gui_json_without_tray_release_secs_loads_with_default_300() {
        let dir = temp_dir("tray-legacy");
        let legacy = br#"{"version":1,"theme":"white-acrylic","language":"en","close":"tray"}"#;
        fs::write(dir.join("gui.json"), legacy).unwrap();
        let loaded = Preferences::load(&dir).unwrap();
        assert_eq!(loaded.theme, Some(Theme::WhiteAcrylic));
        assert_eq!(loaded.language, Some(Language::En));
        assert_eq!(loaded.close, Some(ClosePreference::Tray));
        assert_eq!(loaded.tray_release_secs, None);
        assert_eq!(loaded.effective_tray_release_secs(), 300);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tray_release_secs_rejects_invalid_values_on_load_and_save() {
        let dir = temp_dir("tray-invalid");
        let collision = Preferences {
            tray_release_secs: Some(300),
            tray_release_immediate: true,
            ..Preferences::default()
        };
        assert_eq!(collision.save(&dir).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        fs::write(
            dir.join("gui.json"),
            br#"{"version":1,"theme":null,"language":null,"close":null,"tray_release_secs":300,"tray_release_immediate":true}"#,
        )
        .unwrap();
        assert_eq!(Preferences::load(&dir).unwrap_err().kind(), io::ErrorKind::InvalidData);
        for bad in [1, 30, 120, 600, 3600, u32::MAX] {
            let err = validate_tray_release_secs(bad).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            let mut prefs = Preferences::default();
            prefs.tray_release_secs = Some(bad);
            assert_eq!(prefs.save(&dir).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
        fs::write(
            dir.join("gui.json"),
            br#"{"version":1,"theme":null,"language":null,"close":null,"tray_release_secs":120}"#,
        )
        .unwrap();
        assert_eq!(
            Preferences::load(&dir).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );

        fs::write(
            dir.join("gui.json"),
            br#"{"version":1,"theme":null,"language":null,"close":null,"tray_release_secs":-1}"#,
        )
        .unwrap();
        assert_eq!(
            Preferences::load(&dir).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
