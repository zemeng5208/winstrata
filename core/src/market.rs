//! 计划 043：本地优先统一扩展市场（官方 / 社区 / 已安装 / 更新）、复合包、冲突检测与显式发布同意。

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winstrata_protocols::PluginVersion;

use crate::{Core, OFFICIAL};

const MARKET_FILE: &str = "market.json";
const MAX_SOURCES: usize = 16;
const MAX_PACKAGES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageTier {
    Official,
    Community,
    Unverified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSource {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub location: String,
    pub enabled: bool,
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageDependency {
    pub id: String,
    pub min_version: PluginVersion,
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptComponent {
    pub id: String,
    pub language: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompositeComponents {
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default)]
    pub scripts: Vec<ScriptComponent>,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub widgets: Vec<String>,
    #[serde(default)]
    pub docs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPackage {
    pub id: String,
    pub name: String,
    pub version: PluginVersion,
    pub tier: PackageTier,
    pub source_id: String,
    pub license: String,
    pub description: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub signed: bool,
    #[serde(default)]
    pub delisted: bool,
    #[serde(default)]
    pub rescue: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<PackageDependency>,
    #[serde(default)]
    pub components: CompositeComponents,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub bundled_files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledMarketPackage {
    pub package: MarketPackage,
    pub enabled: bool,
    pub granted_permissions: Vec<String>,
    pub pending_permissions: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MarketState {
    pub sources: Vec<MarketSource>,
    pub catalog: Vec<MarketPackage>,
    pub installed: Vec<InstalledMarketPackage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationReport {
    pub ok: bool,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarketView {
    pub official_count: usize,
    pub community: Vec<MarketPackage>,
    pub installed: Vec<InstalledMarketPackage>,
    pub updates: Vec<(String, PluginVersion, PluginVersion)>,
    pub sources: Vec<MarketSource>,
}

fn valid_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 || id.contains("..") || id.ends_with('.') {
        return false;
    }
    let mut bytes = id.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

fn version_compatible(installed: PluginVersion, dep: &PackageDependency) -> bool {
    if dep.exact {
        return installed == dep.min_version;
    }
    if dep.min_version.major == 0 {
        installed.major == 0
            && installed.minor == dep.min_version.minor
            && installed.patch >= dep.min_version.patch
    } else {
        installed.major == dep.min_version.major
            && (installed.minor > dep.min_version.minor
                || (installed.minor == dep.min_version.minor
                    && installed.patch >= dep.min_version.patch))
    }
}

pub fn validate_market_package(pkg: &MarketPackage, state: &MarketState) -> ValidationReport {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    if !valid_id(&pkg.id) {
        errors.push("invalid package identifier".into());
    }
    if pkg.tier != PackageTier::Official && OFFICIAL.iter().any(|o| o.id == pkg.id) {
        errors.push("cannot reuse reserved official plugin identifier".into());
    }
    if pkg.rescue && pkg.id != "strata.rescue" {
        errors.push("rescue capability is reserved exclusively for strata.rescue".into());
    }
    if pkg.delisted {
        errors.push("package is delisted and cannot be installed or published".into());
    }
    if pkg.license.trim().is_empty() {
        errors.push("package license declaration is required".into());
    }
    for f in &pkg.bundled_files {
        let lower = f.to_ascii_lowercase();
        if lower.contains("..")
            || lower.ends_with(".wsv")
            || lower.ends_with(".wsj")
            || lower.ends_with(".pcapng")
            || lower.contains("credential")
            || lower.contains("secret")
        {
            errors.push(format!(
                "package contains forbidden private/monitoring artifact: {f}"
            ));
        }
    }
    if !pkg.signed || pkg.tier == PackageTier::Unverified {
        warnings.push("package is unsigned or unverified; review permissions carefully".into());
    }
    if pkg.sha256.is_empty() {
        warnings.push("package lacks SHA-256 integrity digest".into());
    }

    // Dependency & capability conflict checks
    for dep in &pkg.dependencies {
        if let Some(inst) = state.installed.iter().find(|i| i.package.id == dep.id) {
            if !version_compatible(inst.package.version, dep) {
                errors.push(format!(
                    "dependency version conflict for {}: installed {}, requires {}",
                    dep.id, inst.package.version, dep.min_version
                ));
            }
        } else if OFFICIAL.iter().any(|o| o.id == dep.id) {
            // Built-ins are always present at 1.0.0
            let builtin_ver = PluginVersion {
                major: 1,
                minor: 0,
                patch: 0,
            };
            if !version_compatible(builtin_ver, dep) {
                errors.push(format!(
                    "official dependency version conflict for {}",
                    dep.id
                ));
            }
        } else {
            errors.push(format!("missing dependency: {}", dep.id));
        }
    }

    // Capability conflict check against other installed enabled packages
    let caps: BTreeSet<&str> = pkg.capabilities.iter().map(String::as_str).collect();
    for inst in &state.installed {
        if inst.package.id != pkg.id && inst.enabled {
            for c in &inst.package.capabilities {
                if caps.contains(c.as_str()) {
                    errors.push(format!(
                        "capability conflict on '{}' with installed package {}",
                        c, inst.package.id
                    ));
                }
            }
        }
    }

    ValidationReport {
        ok: errors.is_empty(),
        warnings,
        errors,
    }
}

impl Core {
    fn market_path(&mut self) -> io::Result<PathBuf> {
        let (dir, _) = self.active(1)?;
        Ok(dir.io_path().join(MARKET_FILE))
    }

    fn load_market(&mut self) -> io::Result<MarketState> {
        let path = self.market_path()?;
        let mut state: MarketState = match fs::read(&path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?,
            Err(e) if e.kind() == ErrorKind::NotFound => MarketState::default(),
            Err(e) => return Err(e),
        };
        if state.sources.is_empty() {
            state.sources.push(MarketSource {
                id: "official-local".into(),
                name: "WinStrata Official Built-in Index".into(),
                kind: "official".into(),
                location: "builtin://official".into(),
                enabled: true,
                verified: true,
            });
        }
        Ok(state)
    }

    fn save_market(&mut self, state: &MarketState) -> io::Result<()> {
        let path = self.market_path()?;
        let tmp = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(state)
            .map_err(|e| io::Error::other(e.to_string()))?;
        fs::write(&tmp, &bytes)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// 返回统一市场视图（官方计数、社区目录、已安装、可用更新与来源列表）。
    pub fn market_view(&mut self) -> io::Result<MarketView> {
        let state = self.load_market()?;
        let mut updates = Vec::new();
        for inst in &state.installed {
            if let Some(latest) = state
                .catalog
                .iter()
                .filter(|c| c.id == inst.package.id && !c.delisted)
                .max_by_key(|c| (c.version.major, c.version.minor, c.version.patch))
                && (latest.version.major, latest.version.minor, latest.version.patch)
                    > (
                        inst.package.version.major,
                        inst.package.version.minor,
                        inst.package.version.patch,
                    )
            {
                updates.push((
                    inst.package.id.clone(),
                    inst.package.version,
                    latest.version,
                ));
            }
        }
        Ok(MarketView {
            official_count: OFFICIAL.len(),
            community: state.catalog,
            installed: state.installed,
            updates,
            sources: state.sources,
        })
    }

    /// 注册本地或自定义公开索引来源（不依赖专有云账号）。
    pub fn market_add_source(&mut self, source: MarketSource) -> io::Result<()> {
        if !valid_id(&source.id) || source.name.trim().is_empty() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "invalid source"));
        }
        let mut state = self.load_market()?;
        if state.sources.len() >= MAX_SOURCES {
            return Err(io::Error::new(ErrorKind::InvalidInput, "source limit reached"));
        }
        state.sources.retain(|s| s.id != source.id);
        state.sources.push(source);
        self.save_market(&state)
    }

    /// 自由提交社区/本地复合包：自动执行格式、依赖、安全与隐私检查，正式发布前必须显式同意。
    pub fn market_submit_package(
        &mut self,
        pkg: MarketPackage,
        confirm_public_release: bool,
    ) -> io::Result<ValidationReport> {
        let mut state = self.load_market()?;
        let report = validate_market_package(&pkg, &state);
        if !report.ok {
            return Ok(report);
        }
        if !confirm_public_release {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "explicit user confirmation is required before publishing to the market",
            ));
        }
        if state.catalog.len() >= MAX_PACKAGES {
            return Err(io::Error::new(ErrorKind::InvalidInput, "catalog limit reached"));
        }
        let mut stored = pkg;
        stored.warnings = report.warnings.clone();
        state
            .catalog
            .retain(|c| !(c.id == stored.id && c.version == stored.version));
        state.catalog.push(stored);
        self.save_market(&state)?;
        Ok(report)
    }

    /// 安装复合包（默认所有内含脚本保持未激活状态，权限显式记录）。
    pub fn market_install(&mut self, id: &str) -> io::Result<InstalledMarketPackage> {
        let mut state = self.load_market()?;
        let mut pkg = state
            .catalog
            .iter()
            .filter(|c| c.id == id && !c.delisted)
            .max_by_key(|c| (c.version.major, c.version.minor, c.version.patch))
            .cloned()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "package not found in market"))?;
        let check = validate_market_package(&pkg, &state);
        if !check.ok {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                check.errors.join("; "),
            ));
        }
        // Installed scripts MUST start inactive by default
        for s in &mut pkg.components.scripts {
            s.active = false;
        }
        let granted = pkg.permissions.clone();
        let entry = InstalledMarketPackage {
            package: pkg,
            enabled: false,
            granted_permissions: granted,
            pending_permissions: Vec::new(),
        };
        state.installed.retain(|i| i.package.id != id);
        state.installed.push(entry.clone());
        self.save_market(&state)?;
        Ok(entry)
    }

    /// 启用、禁用或调整已安装市场扩展权限。
    pub fn market_set_enabled(&mut self, id: &str, enabled: bool) -> io::Result<()> {
        let mut state = self.load_market()?;
        let target = state
            .installed
            .iter()
            .find(|i| i.package.id == id)
            .cloned()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "package not installed"))?;
        if enabled {
            let check = validate_market_package(&target.package, &state);
            if !check.ok {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    check.errors.join("; "),
                ));
            }
        }
        if let Some(inst) = state.installed.iter_mut().find(|i| i.package.id == id) {
            inst.enabled = enabled;
        }
        self.save_market(&state)
    }

    pub fn market_revoke_permission(&mut self, id: &str, permission: &str) -> io::Result<()> {
        let mut state = self.load_market()?;
        let inst = state
            .installed
            .iter_mut()
            .find(|i| i.package.id == id)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "package not installed"))?;
        inst.granted_permissions.retain(|p| p != permission);
        if !inst.pending_permissions.iter().any(|p| p == permission) {
            inst.pending_permissions.push(permission.to_owned());
        }
        self.save_market(&state)
    }

    /// 卸载第三方/社区市场扩展（官方 25 个内置身份不可卸载）。
    pub fn market_uninstall(&mut self, id: &str) -> io::Result<()> {
        if OFFICIAL.iter().any(|o| o.id == id) {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "builtin_retained: official plugins remain installed",
            ));
        }
        let mut state = self.load_market()?;
        let before = state.installed.len();
        state.installed.retain(|i| i.package.id != id);
        if state.installed.len() == before {
            return Err(io::Error::new(ErrorKind::NotFound, "package not installed"));
        }
        self.save_market(&state)
    }
}
