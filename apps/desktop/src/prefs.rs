use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const OFFICIAL_GUI: &str = "winstrata.gui";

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
#[serde(deny_unknown_fields)]
struct Stored {
    version: u32,
    theme: Option<Theme>,
    language: Option<Language>,
    close: Option<ClosePreference>,
    #[serde(default)]
    dashboard: Option<DashboardLayout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub theme: Option<Theme>,
    pub language: Option<Language>,
    pub close: Option<ClosePreference>,
    pub dashboard: Option<DashboardLayout>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: None,
            language: None,
            close: None,
            dashboard: None,
        }
    }
}

impl Preferences {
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
        Ok(Self {
            theme: stored.theme,
            language: stored.language,
            close: stored.close,
            dashboard: stored.dashboard,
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
        let stored = Stored {
            version: 1,
            theme: self.theme,
            language: self.language,
            close: self.close,
            dashboard: self.dashboard.clone(),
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
