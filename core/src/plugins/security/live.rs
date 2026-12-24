//! 只读实时检查。复用原生安全提供方和活动视图授权，不读写插件的持久基线。
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use winstrata_protocols::security_view::{Inspection, Library, MODULE_LIMIT, Modules, Observation};

use super::{PLUGIN, PluginError, PluginHost, denied, invalid};
use crate::plugins::{PROCESS_PLUGIN, activity::{Subscription, check_time}};
use crate::scope::PathClass;

const CAPABILITY: &str = "security.observe";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityReading {
    pub source_pid: Option<u32>,
    pub security_pid: u32,
    pub requests: usize,
    pub process_sequence: Option<String>,
    pub sampled_ns: Option<String>,
    #[serde(flatten)]
    pub observation: Observation,
    // 只有同批请求领取时才需要原始路径和请求内容，绝不交给界面。
    #[serde(skip)]
    inspection: Inspection,
}

fn invalid_record() -> PluginError {
    PluginError::new("invalid_record", "invalid live security response")
}

fn positive(value: &str) -> bool {
    value.parse::<u64>().is_ok_and(|n| n > 0 && n.to_string() == value)
}

impl PluginHost {
    fn audit_targets(&self, access: &Subscription, audit: &str) -> Result<Vec<PathBuf>, PluginError> {
        let raw: Vec<PathBuf> = serde_json::from_str(audit).map_err(|_| invalid("invalid selection"))?;
        let mut paths = Vec::with_capacity(raw.len());
        for path in raw {
            // 按文件、目录各自的范围规则核验。两条路径均拒绝链接和非本地设备。
            let (target, _anchor) = self.inspection_path(CAPABILITY, &access.scope, false, &path)
                .or_else(|_| self.inspection_target(CAPABILITY, &access.scope, false, &path, PathClass::Directory))?;
            let target = crate::drive_path(&target);
            if paths.contains(&target) { return Err(invalid("duplicate audit path")); }
            paths.push(target);
        }
        Ok(paths)
    }

    fn library_allowed(&self, access: &Subscription, row: &Library) -> bool {
        let scope = &access.scope;
        if row.pid == 0 || !positive(&row.started_ns) || row.process.is_empty()
            || row.process.len() > 240 || row.process.chars().any(char::is_control)
            || !scope.admits_process(&row.process, Some(&row.image))
        {
            return false;
        }
        let Ok((target, _anchor)) = self.inspection_path(CAPABILITY, scope, true, Path::new(&row.image))
            else { return false };
        if !scope.software.is_empty()
            && !target.file_stem().and_then(|s| s.to_str()).is_some_and(|s| scope.admits_software(s))
        {
            return false;
        }
        self.inspection_path(CAPABILITY, scope, false, Path::new(&row.path)).is_ok()
    }

    pub(in crate::plugins) fn verify_security_selection(
        &mut self,
        access: &Subscription,
        audit: &str,
        sample: &SecurityReading,
    ) -> Result<(), PluginError> {
        if self.audit_targets(access, audit)? != sample.inspection.audit_paths
            || sample.inspection.modules.as_ref().is_some_and(|m|
                m.rows.iter().any(|row| !self.library_allowed(access, row)))
            || &self.activity_access(PLUGIN, access.source_pid != 0)? != access
        {
            return Err(denied("security selection changed"));
        }
        Ok(())
    }

    fn security_transfer(
        &mut self,
        provider: &str,
        capability: &str,
        request: String,
        op: &str,
    ) -> Result<String, PluginError> {
        match self.activity_transfer(provider, capability, request, op, None) {
            Ok((body, _)) => Ok(body),
            Err(e) => {
                let _ = self.invoke_raw(provider, capability, "activity-v1/clear");
                Err(e)
            }
        }
    }

    pub(in crate::plugins) fn collect_security(
        &mut self,
        access: &Subscription,
        audit: &str,
        opened: Instant,
        requests: usize,
    ) -> Result<SecurityReading, PluginError> {
        self.trust_unlocked()?;
        let audit_paths = self.audit_targets(access, audit)?;
        check_time(opened)?;
        let modules = if access.source_pid != 0 {
            let request = Self::activity_scope(&access.scope)?;
            let body = self.security_transfer(PROCESS_PLUGIN, "process.observe", request, "security")?;
            let mut sample: Modules = serde_json::from_str(&body).map_err(|_| invalid_record())?;
            if !positive(&sample.sequence) || !positive(&sample.sampled_ns)
                || sample.rows.len() > MODULE_LIMIT || &self.activity_pair(PLUGIN)? != access
            {
                return Err(invalid_record());
            }
            let count = sample.rows.len();
            sample.rows.retain(|row| self.library_allowed(access, row));
            sample.partial |= sample.rows.len() != count;
            Some(sample)
        } else {
            None
        };
        let inspection = Inspection { audit_paths, modules };
        check_time(opened)?;
        let request = serde_json::to_string(&inspection).map_err(|_| invalid_record())?;
        let body = self.security_transfer(PLUGIN, CAPABILITY, request, "take")?;
        let observation: Observation = serde_json::from_str(&body).map_err(|_| invalid_record())?;
        if !positive(&observation.observed_ns) || observation.source.is_empty()
            || observation.items.len() > 512
            || observation.items.iter().filter(|i| i.kind == "acl").count() != inspection.audit_paths.len()
            || observation.items.iter().filter(|i| i.kind == "module").any(|i| {
                !inspection.modules.as_ref().is_some_and(|m| m.rows.iter().any(|r|
                    r.path == i.detail && i.id == format!("{}@{}", r.pid, r.started_ns)))
            })
        {
            return Err(invalid_record());
        }
        let sample = SecurityReading {
            source_pid: (access.source_pid != 0).then_some(access.source_pid),
            security_pid: access.consumer_pid,
            requests,
            process_sequence: inspection.modules.as_ref().map(|m| m.sequence.clone()),
            sampled_ns: inspection.modules.as_ref().map(|m| m.sampled_ns.clone()),
            observation,
            inspection,
        };
        self.verify_security_selection(access, audit, &sample)?;
        check_time(opened)?;
        Ok(sample)
    }
}
