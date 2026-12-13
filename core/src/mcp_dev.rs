//! 计划 046：面向本机外部 Agent 的 MCP 插件与脚本创建、编辑、校验构建、安装热重载、打包与显式发布工作流。
//!
//! 严格拒绝非本机来源、凭据泄露与监测数据外泄，且公开市场发布必须经过显式用户确认（`REQ-22.03`、`REQ-24.03`、`REQ-26.01`、`REQ-26.03`）。

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::json;
use winstrata_protocols::{Manifest, PluginVersion};

use crate::{
    CompositeComponents, Core, MarketPackage, OFFICIAL, PackageTier, PluginHost, ScriptComponent,
    ValidationReport, sha256_reader,
};

const DEV_DIR: &str = "mcp-dev";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DevBuildReport {
    pub ext_id: String,
    pub version: PluginVersion,
    pub runtime: String,
    pub entry: String,
    pub sha256: String,
    pub checks_passed: bool,
    pub diagnostics: Vec<String>,
}

fn is_local_peer(peer: &str) -> bool {
    let trimmed = peer.trim();
    if trimmed == "stdio" {
        return true;
    }
    let host = trimmed
        .strip_prefix('[')
        .and_then(|s| s.split(']').next())
        .unwrap_or_else(|| trimmed.split(':').next().unwrap_or(trimmed));
    host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn require_local(peer: &str) -> io::Result<()> {
    if !is_local_peer(peer) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "remote_rejected: MCP development workflows accept local stdio or loopback peers only",
        ));
    }
    Ok(())
}

fn valid_ext_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 48 || id.contains("..") || id.ends_with('.') {
        return false;
    }
    if OFFICIAL.iter().any(|o| o.id == id) || id.starts_with("strata.") {
        return false;
    }
    let mut bytes = id.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

fn runtime_entry(runtime: &str) -> io::Result<&'static str> {
    match runtime {
        "native" => Ok("readme.txt"),
        "python" => Ok("main.py"),
        "javascript" => Ok("main.js"),
        "typescript" => Ok("main.ts"),
        _ => Err(io::Error::new(
            ErrorKind::InvalidInput,
            "unsupported extension runtime",
        )),
    }
}

/// 扫描源代码或打包文件，阻止外部模型凭据或本机监测数据进入扩展包（REQ-26.01 / REQ-26.03）。
fn check_credential_and_data_isolation(file_name: &str, content: &str) -> io::Result<()> {
    let lower_name = file_name.to_ascii_lowercase();
    if lower_name.ends_with(".env")
        || lower_name.ends_with(".wsv")
        || lower_name.ends_with(".wsj")
        || lower_name.ends_with(".pcapng")
        || lower_name.contains("credential")
        || lower_name.contains("secret")
    {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "credential_isolation: forbidden credential or monitoring file name",
        ));
    }
    for marker in [
        "OPENAI_API_KEY=",
        "ANTHROPIC_API_KEY=",
        "GEMINI_API_KEY=",
        "ghp_",
        "sk-live-",
        "AKIA",
        "BEGIN PRIVATE KEY",
    ] {
        if content.contains(marker) {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "credential_isolation: external credentials must remain outside WinStrata packages",
            ));
        }
    }
    Ok(())
}

impl Core {
    /// 创建本地第三方插件/脚本脚手架（无需重编译 Core）。
    pub fn mcp_dev_scaffold(
        &mut self,
        peer: &str,
        ext_id: &str,
        display_name: &str,
        runtime: &str,
        capability: &str,
        entry_source: &str,
    ) -> io::Result<DevBuildReport> {
        require_local(peer)?;
        if !valid_ext_id(ext_id) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid or reserved extension id",
            ));
        }
        let entry = runtime_entry(runtime)?;
        check_credential_and_data_isolation(entry, entry_source)?;

        let (dir, _) = self.active(1)?;
        let ext_dir = dir.io_path().join(DEV_DIR).join(ext_id);
        fs::create_dir_all(&ext_dir)?;

        let manifest_json = json!({
            "version": { "major": 1, "minor": 0 },
            "id": ext_id,
            "name": display_name,
            "plugin_version": { "major": 1, "minor": 0, "patch": 0 },
            "kind": "third_party",
            "runtime": runtime,
            "capabilities": [capability],
            "permissions": ["history.read", "storage.private"],
            "dependencies": [],
            "events": [],
            "rescue": false
        });
        let manifest_str = serde_json::to_string_pretty(&manifest_json)
            .map_err(|e| io::Error::other(e.to_string()))?;
        Manifest::from_json(&manifest_str)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e.to_string()))?;

        fs::write(ext_dir.join("manifest.json"), manifest_str.as_bytes())?;
        fs::write(ext_dir.join(entry), entry_source.as_bytes())?;

        self.mcp_dev_build_and_test(peer, ext_id)
    }

    /// 编辑本地扩展源码或升级补丁版本（严格拦截路径穿越与凭据泄露）。
    pub fn mcp_dev_edit(
        &mut self,
        peer: &str,
        ext_id: &str,
        file_name: &str,
        content: &str,
        bump_patch: bool,
    ) -> io::Result<DevBuildReport> {
        require_local(peer)?;
        if !valid_ext_id(ext_id) || !valid_file_name(file_name) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid extension id or file name",
            ));
        }
        check_credential_and_data_isolation(file_name, content)?;

        let (dir, _) = self.active(1)?;
        let ext_dir = dir.io_path().join(DEV_DIR).join(ext_id);
        if !ext_dir.is_dir() {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                "extension workspace not found",
            ));
        }
        fs::write(ext_dir.join(file_name), content.as_bytes())?;

        if bump_patch {
            let mpath = ext_dir.join("manifest.json");
            let mut val: serde_json::Value = serde_json::from_slice(&fs::read(&mpath)?)
                .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
            let patch = val["plugin_version"]["patch"].as_u64().unwrap_or(0) + 1;
            val["plugin_version"]["patch"] = json!(patch);
            let updated = serde_json::to_string_pretty(&val)
                .map_err(|e| io::Error::other(e.to_string()))?;
            fs::write(&mpath, updated.as_bytes())?;
        }

        self.mcp_dev_build_and_test(peer, ext_id)
    }

    /// 校验清单、入口文件、凭据隔离与包哈希完整性。
    pub fn mcp_dev_build_and_test(
        &mut self,
        peer: &str,
        ext_id: &str,
    ) -> io::Result<DevBuildReport> {
        require_local(peer)?;
        let (dir, _) = self.active(1)?;
        let ext_dir = dir.io_path().join(DEV_DIR).join(ext_id);
        let raw_manifest = fs::read_to_string(ext_dir.join("manifest.json"))?;
        let manifest = Manifest::from_json(&raw_manifest)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
        let entry = runtime_entry(manifest.runtime.as_str())?;
        let entry_path = ext_dir.join(entry);
        let mut diagnostics = Vec::new();
        if !entry_path.is_file() {
            diagnostics.push(format!("missing runtime entry file: {entry}"));
        } else {
            let src = fs::read_to_string(&entry_path)?;
            check_credential_and_data_isolation(entry, &src)?;
        }
        if manifest.rescue {
            diagnostics.push("third_party extension cannot declare rescue=true".into());
        }
        let mut combined = raw_manifest.into_bytes();
        if let Ok(entry_bytes) = fs::read(&entry_path) {
            combined.extend_from_slice(&entry_bytes);
        }
        let digest = sha256_reader(combined.as_slice())?;
        let mut sha256 = String::with_capacity(64);
        for b in digest {
            let _ = write!(&mut sha256, "{b:02x}");
        }
        Ok(DevBuildReport {
            ext_id: manifest.id.as_str().to_owned(),
            version: manifest.plugin_version,
            runtime: manifest.runtime.as_str().to_owned(),
            entry: entry.to_owned(),
            sha256,
            checks_passed: diagnostics.is_empty(),
            diagnostics,
        })
    }

    /// 将本地扩展直接安装或热更新到真实 `PluginHost`（无需重编译 Core）。
    pub fn mcp_dev_install_or_reload(
        &mut self,
        peer: &str,
        ext_id: &str,
        host: &mut PluginHost,
    ) -> io::Result<PluginVersion> {
        require_local(peer)?;
        let report = self.mcp_dev_build_and_test(peer, ext_id)?;
        if !report.checks_passed {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                report.diagnostics.join("; "),
            ));
        }
        let (dir, _) = self.active(1)?;
        let ext_dir = dir.io_path().join(DEV_DIR).join(ext_id);
        let already = host.report(ext_id).is_ok();
        let res = if already {
            host.update(ext_id, &ext_dir)
        } else {
            host.install(&ext_dir)
        };
        let plugin_report = res.map_err(|e| io::Error::other(e.to_string()))?;
        Ok(plugin_report.version.unwrap_or(report.version))
    }

    /// 打包为复合市场包并提交；缺少显式 `confirm_public_release: true` 时严格拒绝公开。
    pub fn mcp_dev_publish(
        &mut self,
        peer: &str,
        ext_id: &str,
        license: &str,
        confirm_public_release: bool,
    ) -> io::Result<ValidationReport> {
        require_local(peer)?;
        let build = self.mcp_dev_build_and_test(peer, ext_id)?;
        if !build.checks_passed {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                build.diagnostics.join("; "),
            ));
        }
        let (dir, _) = self.active(1)?;
        let ext_dir = dir.io_path().join(DEV_DIR).join(ext_id);
        let raw_manifest = fs::read_to_string(ext_dir.join("manifest.json"))?;
        let manifest = Manifest::from_json(&raw_manifest)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
        let mut bundled_files = Vec::new();
        for entry in fs::read_dir(&ext_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if entry.file_type()?.is_file() {
                let text = fs::read_to_string(entry.path()).unwrap_or_default();
                check_credential_and_data_isolation(&name, &text)?;
                bundled_files.push(name);
            }
        }
        let pkg = MarketPackage {
            id: manifest.id.as_str().to_owned(),
            name: manifest.name.as_str().to_owned(),
            version: manifest.plugin_version,
            tier: PackageTier::Community,
            source_id: "local-mcp-dev".into(),
            license: license.to_owned(),
            description: format!("Local MCP packaged {} extension", build.runtime),
            sha256: build.sha256,
            signed: false,
            delisted: false,
            rescue: false,
            permissions: manifest
                .permissions
                .iter()
                .map(|p| p.as_str().to_owned())
                .collect(),
            capabilities: manifest
                .capabilities
                .iter()
                .map(|c| c.as_str().to_owned())
                .collect(),
            dependencies: Vec::new(),
            components: CompositeComponents {
                plugins: vec![build.entry.clone()],
                scripts: vec![ScriptComponent {
                    id: format!("{ext_id}-entry"),
                    language: build.runtime,
                    active: false,
                }],
                rules: Vec::new(),
                widgets: Vec::new(),
                docs: Vec::new(),
            },
            warnings: Vec::new(),
            bundled_files,
        };
        self.market_submit_package(pkg, confirm_public_release)
    }
}
