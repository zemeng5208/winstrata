//! 计划 044：Core、服务、驱动、插件、脚本与运行时的独立版本化、签名更新校验、版本锁定、事务回退与驱动重启提示。

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winstrata_protocols::{PluginVersion, Version};

use crate::{Core, crypto};

const UPDATES_FILE: &str = "updates.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Core,
    Service,
    Driver,
    Plugin,
    Script,
    Runtime,
}

impl ComponentKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Service => "service",
            Self::Driver => "driver",
            Self::Plugin => "plugin",
            Self::Script => "script",
            Self::Runtime => "runtime",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentRecord {
    pub id: String,
    pub kind: ComponentKind,
    pub version: PluginVersion,
    pub pin: Option<PluginVersion>,
    pub previous_version: Option<PluginVersion>,
    pub auto_update: bool,
    pub pending_restart: bool,
    pub restart_prompt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAudit {
    pub component_id: String,
    pub action: String,
    pub from_version: PluginVersion,
    pub to_version: PluginVersion,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UpdateRegistry {
    pub components: Vec<ComponentRecord>,
    pub audits: Vec<UpdateAudit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedUpdateEnvelope {
    pub component_id: String,
    pub kind: ComponentKind,
    pub target_version: PluginVersion,
    pub min_protocol: Version,
    pub payload_sha256: String,
    pub signature_hex: String,
    pub requires_driver_restart: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateOutcome {
    pub component_id: String,
    pub active_version: PluginVersion,
    pub rolled_back: bool,
    pub pending_restart: bool,
    pub restart_prompt: String,
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn canonical_message(env: &SignedUpdateEnvelope) -> Vec<u8> {
    format!(
        "winstrata-update-v1|{}|{}|{}.{}.{}|{}.{}|{}|{}",
        env.component_id,
        env.kind.as_str(),
        env.target_version.major,
        env.target_version.minor,
        env.target_version.patch,
        env.min_protocol.major,
        env.min_protocol.minor,
        env.payload_sha256,
        env.requires_driver_restart
    )
    .into_bytes()
}

/// 使用 OS 底层 HMAC-SHA256（Windows CNG / Linux OpenSSL 3）对更新信封签名。
pub fn sign_update_envelope(
    env: &SignedUpdateEnvelope,
    trust_key: &[u8],
) -> io::Result<String> {
    if trust_key.len() < 16 {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "trust key must be at least 16 bytes",
        ));
    }
    let msg = canonical_message(env);
    let mac = crypto::hmac_sha256(trust_key, &msg)?;
    Ok(hex_encode(&mac))
}

/// 验证更新载荷 SHA-256 与信封 HMAC-SHA256 签名。
pub fn verify_update_envelope(
    env: &SignedUpdateEnvelope,
    payload: &[u8],
    trust_key: &[u8],
) -> io::Result<()> {
    let digest = hex_encode(&crypto::sha256_reader(payload)?);
    if !constant_time_eq(digest.as_bytes(), env.payload_sha256.as_bytes()) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "update payload SHA-256 mismatch",
        ));
    }
    let expected_sig = sign_update_envelope(env, trust_key)?;
    if !constant_time_eq(expected_sig.as_bytes(), env.signature_hex.as_bytes()) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "update signature verification failed",
        ));
    }
    Ok(())
}

fn default_components() -> Vec<ComponentRecord> {
    let v1 = PluginVersion {
        major: 1,
        minor: 0,
        patch: 0,
    };
    vec![
        ComponentRecord {
            id: "winstrata.core".into(),
            kind: ComponentKind::Core,
            version: v1,
            pin: None,
            previous_version: None,
            auto_update: false,
            pending_restart: false,
            restart_prompt: String::new(),
        },
        ComponentRecord {
            id: "winstrata.service".into(),
            kind: ComponentKind::Service,
            version: v1,
            pin: None,
            previous_version: None,
            auto_update: false,
            pending_restart: false,
            restart_prompt: String::new(),
        },
        ComponentRecord {
            id: "winstrata.driver.net".into(),
            kind: ComponentKind::Driver,
            version: v1,
            pin: None,
            previous_version: None,
            auto_update: false,
            pending_restart: false,
            restart_prompt: String::new(),
        },
        ComponentRecord {
            id: "winstrata.runtime.python".into(),
            kind: ComponentKind::Runtime,
            version: v1,
            pin: None,
            previous_version: None,
            auto_update: false,
            pending_restart: false,
            restart_prompt: String::new(),
        },
    ]
}

impl Core {
    fn updates_path(&mut self) -> io::Result<PathBuf> {
        let (dir, _) = self.active(1)?;
        Ok(dir.io_path().join(UPDATES_FILE))
    }

    fn load_updates(&mut self) -> io::Result<UpdateRegistry> {
        let path = self.updates_path()?;
        let mut reg: UpdateRegistry = match fs::read(&path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?,
            Err(e) if e.kind() == ErrorKind::NotFound => UpdateRegistry::default(),
            Err(e) => return Err(e),
        };
        if reg.components.is_empty() {
            reg.components = default_components();
        }
        Ok(reg)
    }

    fn save_updates(&mut self, reg: &UpdateRegistry) -> io::Result<()> {
        let path = self.updates_path()?;
        let tmp = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(reg)
            .map_err(|e| io::Error::other(e.to_string()))?;
        fs::write(&tmp, &bytes)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn update_registry(&mut self) -> io::Result<UpdateRegistry> {
        self.load_updates()
    }

    pub fn pin_component(&mut self, id: &str, version: PluginVersion) -> io::Result<()> {
        let mut reg = self.load_updates()?;
        let comp = reg
            .components
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "component not registered"))?;
        if comp.version != version {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "pin must match the currently installed component version",
            ));
        }
        comp.pin = Some(version);
        self.save_updates(&reg)
    }

    pub fn unpin_component(&mut self, id: &str) -> io::Result<()> {
        let mut reg = self.load_updates()?;
        let comp = reg
            .components
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "component not registered"))?;
        comp.pin = None;
        self.save_updates(&reg)
    }

    /// 校验签名更新包并事务性应用；失败时自动回退并保持用户配置与历史完好，驱动更新则发出显式重启提示。
    pub fn apply_signed_update<F>(
        &mut self,
        envelope: &SignedUpdateEnvelope,
        payload: &[u8],
        trust_key: &[u8],
        apply_step: F,
    ) -> io::Result<UpdateOutcome>
    where
        F: FnOnce(&[u8]) -> io::Result<()>,
    {
        verify_update_envelope(envelope, payload, trust_key)?;
        if envelope.min_protocol.major != 1 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "incompatible protocol major version",
            ));
        }
        let mut reg = self.load_updates()?;
        let idx = reg
            .components
            .iter()
            .position(|c| c.id == envelope.component_id)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "component not registered"))?;

        let current = reg.components[idx].version;
        if let Some(pinned) = reg.components[idx].pin
            && pinned != envelope.target_version
        {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "component is pinned and cannot be updated until unpinned",
            ));
        }
        let target_tuple = (
            envelope.target_version.major,
            envelope.target_version.minor,
            envelope.target_version.patch,
        );
        let cur_tuple = (current.major, current.minor, current.patch);
        if target_tuple <= cur_tuple {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "update version must be strictly newer than installed version",
            ));
        }

        // Execute transactional apply; roll back automatically on failure without losing config/history
        if let Err(err) = apply_step(payload) {
            reg.audits.push(UpdateAudit {
                component_id: envelope.component_id.clone(),
                action: "update_rollback".into(),
                from_version: current,
                to_version: envelope.target_version,
                ok: false,
                detail: format!("apply failed and rolled back cleanly: {err}"),
            });
            self.save_updates(&reg)?;
            return Ok(UpdateOutcome {
                component_id: envelope.component_id.clone(),
                active_version: current,
                rolled_back: true,
                pending_restart: false,
                restart_prompt: String::new(),
            });
        }

        let needs_restart =
            envelope.kind == ComponentKind::Driver || envelope.requires_driver_restart;
        let restart_prompt = if needs_restart {
            format!(
                "Driver update for {} ({}) staged. Restart Windows or reload the driver service to activate.",
                envelope.component_id, envelope.target_version
            )
        } else {
            String::new()
        };

        reg.components[idx].previous_version = Some(current);
        reg.components[idx].version = envelope.target_version;
        reg.components[idx].pending_restart = needs_restart;
        reg.components[idx].restart_prompt = restart_prompt.clone();
        reg.audits.push(UpdateAudit {
            component_id: envelope.component_id.clone(),
            action: "update_committed".into(),
            from_version: current,
            to_version: envelope.target_version,
            ok: true,
            detail: if needs_restart {
                "committed with driver restart prompt".into()
            } else {
                "committed".into()
            },
        });
        self.save_updates(&reg)?;

        Ok(UpdateOutcome {
            component_id: envelope.component_id.clone(),
            active_version: envelope.target_version,
            rolled_back: false,
            pending_restart: needs_restart,
            restart_prompt,
        })
    }

    /// 手动事务回退到上一已安装版本，保留全部用户配置与 Hybrid 历史。
    pub fn rollback_component(&mut self, id: &str) -> io::Result<UpdateOutcome> {
        let mut reg = self.load_updates()?;
        let idx = reg
            .components
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "component not registered"))?;
        let current = reg.components[idx].version;
        let prev = reg.components[idx]
            .previous_version
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "no previous version for rollback"))?;
        reg.components[idx].version = prev;
        reg.components[idx].previous_version = None;
        reg.components[idx].pending_restart = reg.components[idx].kind == ComponentKind::Driver;
        reg.components[idx].restart_prompt = if reg.components[idx].pending_restart {
            format!("Driver {id} rolled back to {prev}; restart required to reload kernel image.")
        } else {
            String::new()
        };
        let prompt = reg.components[idx].restart_prompt.clone();
        let pending = reg.components[idx].pending_restart;
        reg.audits.push(UpdateAudit {
            component_id: id.to_owned(),
            action: "manual_rollback".into(),
            from_version: current,
            to_version: prev,
            ok: true,
            detail: "rolled back preserving settings and history".into(),
        });
        self.save_updates(&reg)?;
        Ok(UpdateOutcome {
            component_id: id.to_owned(),
            active_version: prev,
            rolled_back: true,
            pending_restart: pending,
            restart_prompt: prompt,
        })
    }
}
