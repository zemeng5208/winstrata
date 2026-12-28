//! 共享服务与启动项持久化视图协调。
//! 单次实采可在同组多读者与 `strata.dependency` 之间复用，每位读者独立筛选、翻页与释放。

use std::sync::Arc;
use std::time::Instant;

use winstrata_protocols::Permission;
use winstrata_protocols::persistence_view::{
    MAX_TRANSFER, PersistencePageRequest, PersistencePluginPage, ServiceSample, StartupSample,
    valid_kind_filter,
};

use super::{
    CollectionScope, PluginError, PluginHost, SERVICES_PLUGIN, STARTUP_PLUGIN, check_time, denied,
    invalid, security,
};

const SECURITY_CAP: &str = "security.observe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::plugins) struct PersistenceProviders {
    pub services_pid: Option<u32>,
    pub startup_pid: Option<u32>,
    pub security_pid: u32,
}

impl PersistenceProviders {
    pub(super) fn valid(self) -> bool {
        self.security_pid != 0
            && (self.services_pid.is_some() || self.startup_pid.is_some())
            && self.services_pid != Some(0)
            && self.startup_pid != Some(0)
            && self.services_pid != Some(self.security_pid)
            && self.startup_pid != Some(self.security_pid)
            && !self
                .services_pid
                .is_some_and(|svc| self.startup_pid == Some(svc))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PersistenceAccess {
    pub(super) providers: PersistenceProviders,
    pub(super) persistence_generation: u64,
    pub(super) services_generation: Option<u64>,
    pub(super) startup_generation: Option<u64>,
    pub(super) scope: CollectionScope,
}

#[derive(Clone)]
pub(in crate::plugins) struct SharedServiceFrame {
    pub pid: u32,
    pub sample: Arc<ServiceSample>,
    pub raw: Arc<str>,
}

#[derive(Clone)]
pub(in crate::plugins) struct SharedStartupFrame {
    pub pid: u32,
    pub sample: Arc<StartupSample>,
    pub raw: Arc<str>,
}

#[derive(Clone, Default)]
pub(in crate::plugins) struct PairedPersistenceData {
    pub services: Option<SharedServiceFrame>,
    pub startup: Option<SharedStartupFrame>,
}

pub(in crate::plugins) struct PersistenceActive {
    providers: PersistenceProviders,
    persistence_generation: u64,
    services_generation: Option<u64>,
    startup_generation: Option<u64>,
    scope: CollectionScope,
    sample: String,
    services_sequence: Option<String>,
    services_sampled_ns: Option<String>,
    startup_sequence: Option<String>,
    startup_sampled_ns: Option<String>,
    readers: PersistenceReaders,
}

struct PersistenceReaders {
    group: u64,
    count: usize,
    issued: u8,
    live: Vec<u8>,
}

impl PersistenceReaders {
    fn accepts(&self, reader: Option<u8>) -> bool {
        match reader {
            Some(id) => self.count > 1 && self.live.contains(&id),
            None => self.count == 1 && self.live.contains(&1),
        }
    }

    fn issue(&mut self) -> Result<(Option<u8>, Option<usize>), PluginError> {
        if usize::from(self.issued) >= self.count {
            return Err(stale());
        }
        let id = self.issued + 1;
        self.issued = id;
        self.live.push(id);
        if self.count == 1 {
            Ok((None, None))
        } else {
            Ok((Some(id), Some(self.count)))
        }
    }

    fn metadata(&self, reader: Option<u8>) -> (Option<u8>, Option<usize>) {
        if self.count == 1 {
            (None, None)
        } else {
            (reader, Some(self.count))
        }
    }
}

fn stale() -> PluginError {
    PluginError::new("missing", "no matching persistence sample")
}

fn invalid_kind() -> PluginError {
    PluginError::new("invalid_input", "persistence kind does not match selected providers")
}

pub(super) fn check_persistence_kind(
    services_pid: Option<u32>,
    startup_pid: Option<u32>,
    kind: &str,
) -> Result<(), PluginError> {
    if !valid_kind_filter(kind) {
        return Err(invalid_kind());
    }
    if matches!(kind, "service" | "driver") && services_pid.is_none() {
        return Err(invalid_kind());
    }
    if matches!(kind, "startup" | "task") && startup_pid.is_none() {
        return Err(invalid_kind());
    }
    Ok(())
}

impl PluginHost {
    pub(in crate::plugins) fn persistence_uses_services(&self) -> bool {
        self.persistence_sample
            .as_ref()
            .is_some_and(|active| active.providers.services_pid.is_some())
    }

    pub(in crate::plugins) fn persistence_uses_startup(&self) -> bool {
        self.persistence_sample
            .as_ref()
            .is_some_and(|active| active.providers.startup_pid.is_some())
    }

    pub(in crate::plugins) fn detach_persistence_provider(&mut self, id: &str) {
        if id == security::PLUGIN {
            self.persistence_sample = None;
        } else if (id == SERVICES_PLUGIN && self.persistence_uses_services())
            || (id == STARTUP_PLUGIN && self.persistence_uses_startup())
        {
            let _ = self.forget_persistence();
        }
    }

    pub(in crate::plugins) fn forget_persistence(&mut self) -> Result<(), PluginError> {
        if self.persistence_sample.take().is_some() && self.live.contains_key(security::PLUGIN) {
            let _ = self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/forget");
        }
        Ok(())
    }

    pub(in crate::plugins) fn release_idle_persistence(&mut self) -> Result<(), PluginError> {
        let stale_cache = self.persistence_sample.as_ref().is_some_and(|active| {
            self.activity_readers.persistence_generation().ok()
                != Some(active.persistence_generation)
                || active.services_generation.is_some_and(|g| {
                    self.activity_readers.services_generation().ok() != Some(g)
                })
                || active.startup_generation.is_some_and(|g| {
                    self.activity_readers.startup_generation().ok() != Some(g)
                })
                || (active.readers.live.is_empty()
                    && !self.activity_readers.pending(active.readers.group))
        });
        if stale_cache {
            self.forget_persistence()?;
        }
        Ok(())
    }

    pub(super) fn discard_persistence_group(&mut self, group: u64) -> Result<(), PluginError> {
        if self
            .persistence_sample
            .as_ref()
            .is_some_and(|active| active.readers.group == group)
        {
            self.forget_persistence()?;
        }
        Ok(())
    }

    pub(in crate::plugins) fn verify_persistence_source(
        &self,
        id: &str,
        expected_pid: u32,
        saved: &crate::Onboarding,
    ) -> Result<(), PluginError> {
        let report = self.monitor_candidate(id)?;
        if !saved.opted_in.iter().any(|p| p == id) || !report.enabled {
            return Err(denied());
        }
        if self.budget_paused || report.phase == "paused" {
            return Err(PluginError::new("paused", "persistence provider is paused"));
        }
        match report.pid {
            None => Err(PluginError::new(
                "not_running",
                "persistence provider stopped",
            )),
            Some(pid) if pid != expected_pid => Err(denied()),
            Some(_) => Ok(()),
        }
    }

    pub(super) fn persistence_access(
        &mut self,
        providers: PersistenceProviders,
        refresh_idle: bool,
    ) -> Result<PersistenceAccess, PluginError> {
        if !providers.valid() {
            return Err(denied());
        }
        if refresh_idle {
            self.trust_unlocked()?;
        } else {
            self.trust_access(false)?;
        }
        self.reap_activity_providers()?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !self.trust_storage.host_restricted
            || !saved.complete
            || scope != self.collection_scope
            || scope != saved.scope
            || scope.roots.is_empty()
        {
            return Err(denied());
        }
        self.require_grant(security::PLUGIN, Permission::HistoryRead)?;
        self.require_grant(security::PLUGIN, Permission::StoragePrivate)?;
        self.verify_persistence_source(security::PLUGIN, providers.security_pid, &saved)?;
        if let Some(svc_pid) = providers.services_pid {
            self.verify_persistence_source(SERVICES_PLUGIN, svc_pid, &saved)?;
        }
        if let Some(st_pid) = providers.startup_pid {
            self.verify_persistence_source(STARTUP_PLUGIN, st_pid, &saved)?;
        }
        let persistence_generation = self.activity_readers.persistence_generation()?;
        let services_generation = providers
            .services_pid
            .map(|_| self.activity_readers.services_generation())
            .transpose()?;
        let startup_generation = providers
            .startup_pid
            .map(|_| self.activity_readers.startup_generation())
            .transpose()?;
        Ok(PersistenceAccess {
            providers,
            persistence_generation,
            services_generation,
            startup_generation,
            scope,
        })
    }

    pub(in crate::plugins) fn sample_shared_services(
        &mut self,
        pid: u32,
    ) -> Result<SharedServiceFrame, PluginError> {
        let started=Instant::now();
        let (body, _) = match self.activity_transfer(
            SERVICES_PLUGIN,
            "services.observe",
            String::new(),
            "take",
            None,
        ) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("WS_PAIR services 0 {}",started.elapsed().as_micros());
                let _ = self.invoke_raw(SERVICES_PLUGIN, "services.observe", "activity-v1/clear");
                return Err(error);
            }
        };
        eprintln!("WS_PAIR services 1 {}",started.elapsed().as_micros());
        if body.len() > MAX_TRANSFER {
            return Err(invalid());
        }
        let sample: ServiceSample = serde_json::from_str(&body).map_err(|_| invalid())?;
        if !sample.valid() {
            return Err(invalid());
        }
        Ok(SharedServiceFrame {
            pid,
            sample: Arc::new(sample),
            raw: Arc::from(body),
        })
    }

    pub(in crate::plugins) fn sample_shared_startup(
        &mut self,
        pid: u32,
    ) -> Result<SharedStartupFrame, PluginError> {
        let started=Instant::now();
        let (body, _) = match self.activity_transfer(
            STARTUP_PLUGIN,
            "startup.observe",
            String::new(),
            "take",
            None,
        ) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("WS_PAIR startup 0 {}",started.elapsed().as_micros());
                let _ = self.invoke_raw(STARTUP_PLUGIN, "startup.observe", "activity-v1/clear");
                return Err(error);
            }
        };
        eprintln!("WS_PAIR startup 1 {}",started.elapsed().as_micros());
        if body.len() > MAX_TRANSFER {
            return Err(invalid());
        }
        let sample: StartupSample = serde_json::from_str(&body).map_err(|_| invalid())?;
        if !sample.valid() {
            return Err(invalid());
        }
        Ok(SharedStartupFrame {
            pid,
            sample: Arc::new(sample),
            raw: Arc::from(body),
        })
    }

    fn send_persistence_chunks(&mut self, prefix: &str, raw: &str) -> Result<(), PluginError> {
        if raw.len() > MAX_TRANSFER {
            return Err(PluginError::new(
                "resource_limit",
                "persistence sample exceeds transfer limit",
            ));
        }
        let mut remaining = raw;
        while !remaining.is_empty() {
            let end = remaining.floor_char_boundary(1024 - prefix.len());
            let (chunk, rest) = remaining.split_at(end);
            if self.invoke_raw(security::PLUGIN, SECURITY_CAP, &format!("{prefix}{chunk}"))?
                != "accepted"
            {
                let _ = self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/clear");
                return Err(invalid());
            }
            remaining = rest;
        }
        Ok(())
    }

    fn read_persistence_page(&mut self, command: &str) -> Result<PersistencePluginPage, PluginError> {
        let mut body = String::new();
        for part in 0..384 {
            let payload = if part == 0 { command } else { "persistence-v1/next" };
            let frame = match self.invoke_raw(security::PLUGIN, SECURITY_CAP, payload) {
                Ok(frame) => frame,
                Err(error) => {
                    let _ =
                        self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/clear");
                    return Err(error);
                }
            };
            if let Some(last) = frame.strip_prefix('=') {
                body.push_str(last);
                return serde_json::from_str(&body).map_err(|_| invalid());
            }
            let Some(chunk) = frame.strip_prefix('+').filter(|s| !s.is_empty()) else {
                let _ = self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/clear");
                return Err(invalid());
            };
            body.push_str(chunk);
        }
        let _ = self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/clear");
        Err(invalid())
    }

    pub(super) fn build_persistence_group(
        &mut self,
        access: &PersistenceAccess,
        kind: &str,
        group: u64,
        count: usize,
        paired: PairedPersistenceData,
        opened: Instant,
    ) -> Result<String, PluginError> {
        check_persistence_kind(
            access.providers.services_pid,
            access.providers.startup_pid,
            kind,
        )?;
        check_time(opened)?;
        let services = if let Some(svc_pid) = access.providers.services_pid {
            if let Some(frame) = paired.services.filter(|f| f.pid == svc_pid) {
                Some(frame)
            } else {
                let frame = self.sample_shared_services(svc_pid).inspect_err(|e| {
                    self.activity_readers.fail_paired_persistence(group, e.code());
                })?;
                Some(frame)
            }
        } else {
            None
        };
        check_time(opened).inspect_err(|e| {
            self.activity_readers.fail_paired_persistence(group, e.code());
        })?;
        let startup = if let Some(st_pid) = access.providers.startup_pid {
            if let Some(frame) = paired.startup.filter(|f| f.pid == st_pid) {
                Some(frame)
            } else {
                let frame = self.sample_shared_startup(st_pid).inspect_err(|e| {
                    self.activity_readers.fail_paired_persistence(group, e.code());
                })?;
                Some(frame)
            }
        } else {
            None
        };
        self.activity_readers
            .publish_paired_persistence(group, services.clone(), startup.clone());
        if self.persistence_access(access.providers, false)? != *access {
            return Err(denied());
        }
        check_time(opened)?;
        // 新传输开始后，插件可能已替换旧样本。任何失败都清理分块、缓存和宿主游标。
        let frames = PairedPersistenceData { services, startup };
        self.install_persistence_page(access, kind, group, count, frames, opened)
            .inspect_err(|_| {
                self.persistence_sample = None;
                if self.live.contains_key(security::PLUGIN) {
                    let _ = self.invoke_raw(security::PLUGIN, SECURITY_CAP, "persistence-v1/forget");
                }
            })
    }

    fn install_persistence_page(
        &mut self,
        access: &PersistenceAccess,
        kind: &str,
        group: u64,
        count: usize,
        frames: PairedPersistenceData,
        opened: Instant,
    ) -> Result<String, PluginError> {
        let PairedPersistenceData { services, startup } = frames;
        if let Some(svc) = &services {
            self.send_persistence_chunks("persistence-v1/services/", &svc.raw)?;
        }
        if let Some(st) = &startup {
            self.send_persistence_chunks("persistence-v1/startup/", &st.raw)?;
        }
        let plugin_page = self.read_persistence_page(&format!("persistence-v1/build/{kind}"))?;
        let expected_svc_seq = services.as_ref().map(|s| s.sample.sequence.as_str());
        let expected_svc_ns = services.as_ref().map(|s| s.sample.sampled_ns.as_str());
        let expected_st_seq = startup.as_ref().map(|s| s.sample.sequence.as_str());
        let expected_st_ns = startup.as_ref().map(|s| s.sample.sampled_ns.as_str());
        if !plugin_page.valid(services.is_some(), startup.is_some())
            || plugin_page.kind != kind
            || plugin_page.flagged_only
            || plugin_page.offset != 0
            || plugin_page.services_sequence.as_deref() != expected_svc_seq
            || plugin_page.services_sampled_ns.as_deref() != expected_svc_ns
            || plugin_page.startup_sequence.as_deref() != expected_st_seq
            || plugin_page.startup_sampled_ns.as_deref() != expected_st_ns
        {
            return Err(invalid());
        }
        if self.persistence_access(access.providers, false)? != *access {
            return Err(denied());
        }
        check_time(opened)?;
        let mut readers = PersistenceReaders {
            group,
            count,
            issued: 0,
            live: Vec::new(),
        };
        let (reader, requests) = readers.issue()?;
        let sample = plugin_page.sample.clone();
        let page = plugin_page.into_page(
            access.providers.services_pid,
            access.providers.startup_pid,
            access.providers.security_pid,
            reader,
            requests,
        );
        if !page.valid() {
            return Err(invalid());
        }
        let encoded = serde_json::to_string(&page).map_err(|_| invalid())?;
        self.persistence_sample = Some(Box::new(PersistenceActive {
            providers: access.providers,
            persistence_generation: access.persistence_generation,
            services_generation: access.services_generation,
            startup_generation: access.startup_generation,
            scope: access.scope.clone(),
            sample,
            services_sequence: services.as_ref().map(|s| s.sample.sequence.clone()),
            services_sampled_ns: services.as_ref().map(|s| s.sample.sampled_ns.clone()),
            startup_sequence: startup.as_ref().map(|s| s.sample.sequence.clone()),
            startup_sampled_ns: startup.as_ref().map(|s| s.sample.sampled_ns.clone()),
            readers,
        }));
        Ok(encoded)
    }

    pub(super) fn join_persistence_group(
        &mut self,
        access: &PersistenceAccess,
        kind: &str,
        group: u64,
        opened: Instant,
    ) -> Result<String, PluginError> {
        check_persistence_kind(
            access.providers.services_pid,
            access.providers.startup_pid,
            kind,
        )?;
        check_time(opened)?;
        let (sample, expected_svc_seq, expected_svc_ns, expected_st_seq, expected_st_ns) = {
            let active = self.persistence_sample.as_ref().ok_or_else(stale)?;
            if active.readers.group != group
                || active.providers != access.providers
                || active.persistence_generation != access.persistence_generation
                || active.services_generation != access.services_generation
                || active.startup_generation != access.startup_generation
                || active.scope != access.scope
                || usize::from(active.readers.issued) >= active.readers.count
            {
                return Err(stale());
            }
            (
                active.sample.clone(),
                active.services_sequence.clone(),
                active.services_sampled_ns.clone(),
                active.startup_sequence.clone(),
                active.startup_sampled_ns.clone(),
            )
        };
        let req_json = serde_json::to_string(&PersistencePageRequest {
            sample: sample.clone(),
            kind: kind.to_owned(),
            flagged_only: false,
            offset: 0,
        })
        .map_err(|_| invalid())?;
        let command = format!("persistence-v1/page/{req_json}");
        if command.len() > 1024 {
            return Err(invalid());
        }
        let plugin_page = self.read_persistence_page(&command)?;
        if !plugin_page.valid(
            access.providers.services_pid.is_some(),
            access.providers.startup_pid.is_some(),
        ) || plugin_page.sample != sample
            || plugin_page.kind != kind
            || plugin_page.flagged_only
            || plugin_page.offset != 0
            || plugin_page.services_sequence != expected_svc_seq
            || plugin_page.services_sampled_ns != expected_svc_ns
            || plugin_page.startup_sequence != expected_st_seq
            || plugin_page.startup_sampled_ns != expected_st_ns
        {
            return Err(invalid());
        }
        if self.persistence_access(access.providers, false)? != *access {
            return Err(denied());
        }
        check_time(opened)?;
        let active = self.persistence_sample.as_mut().ok_or_else(stale)?;
        if active.readers.group != group || active.sample != sample {
            return Err(stale());
        }
        let (reader, requests) = active.readers.issue()?;
        let page = plugin_page.into_page(
            access.providers.services_pid,
            access.providers.startup_pid,
            access.providers.security_pid,
            reader,
            requests,
        );
        if !page.valid() {
            return Err(invalid());
        }
        serde_json::to_string(&page).map_err(|_| invalid())
    }

    /// 零重采翻页，使用 `trust_access(false)` 绝不续期空闲锁。
    #[allow(clippy::too_many_arguments)]
    pub fn persistence_page(
        &mut self,
        services_pid: Option<u32>,
        startup_pid: Option<u32>,
        security_pid: u32,
        sample: &str,
        kind: &str,
        flagged_only: bool,
        offset: usize,
        reader: Option<u8>,
    ) -> Result<String, PluginError> {
        let providers = PersistenceProviders {
            services_pid,
            startup_pid,
            security_pid,
        };
        if !providers.valid() || sample.is_empty() || sample.len() > 80 {
            return Err(denied());
        }
        check_persistence_kind(services_pid, startup_pid, kind)?;
        let access = self.persistence_access(providers, false)?;
        let (
            expected_svc_seq,
            expected_svc_ns,
            expected_st_seq,
            expected_st_ns,
            reader_meta,
        ) = {
            let active = self.persistence_sample.as_ref().ok_or_else(stale)?;
            if active.providers != providers
                || active.sample != sample
                || active.persistence_generation != access.persistence_generation
                || active.services_generation != access.services_generation
                || active.startup_generation != access.startup_generation
                || active.scope != access.scope
                || !active.readers.accepts(reader)
            {
                return Err(stale());
            }
            (
                active.services_sequence.clone(),
                active.services_sampled_ns.clone(),
                active.startup_sequence.clone(),
                active.startup_sampled_ns.clone(),
                active.readers.metadata(reader),
            )
        };
        let req_json = serde_json::to_string(&PersistencePageRequest {
            sample: sample.to_owned(),
            kind: kind.to_owned(),
            flagged_only,
            offset,
        })
        .map_err(|_| invalid())?;
        let command = format!("persistence-v1/page/{req_json}");
        if command.len() > 1024 {
            return Err(PluginError::new("invalid_input", "page request exceeds frame limit"));
        }
        let plugin_page = self.read_persistence_page(&command)?;
        if !plugin_page.valid(services_pid.is_some(), startup_pid.is_some())
            || plugin_page.sample != sample
            || plugin_page.kind != kind
            || plugin_page.flagged_only != flagged_only
            || plugin_page.offset != offset
            || plugin_page.services_sequence != expected_svc_seq
            || plugin_page.services_sampled_ns != expected_svc_ns
            || plugin_page.startup_sequence != expected_st_seq
            || plugin_page.startup_sampled_ns != expected_st_ns
        {
            return Err(invalid());
        }
        if self.persistence_access(providers, false)? != access {
            return Err(denied());
        }
        let page = plugin_page.into_page(
            services_pid,
            startup_pid,
            security_pid,
            reader_meta.0,
            reader_meta.1,
        );
        if !page.valid() {
            return Err(invalid());
        }
        serde_json::to_string(&page).map_err(|_| invalid())
    }

    /// 独立释放单个读者；末位读者且队列无待领票据时触发插件 `forget`。
    pub fn release_persistence_reader(
        &mut self,
        services_pid: Option<u32>,
        startup_pid: Option<u32>,
        security_pid: u32,
        sample: &str,
        reader: Option<u8>,
    ) -> Result<(), PluginError> {
        let providers = PersistenceProviders {
            services_pid,
            startup_pid,
            security_pid,
        };
        let Some(active) = self.persistence_sample.as_mut().filter(|a| {
            a.providers == providers && !sample.is_empty() && a.sample == sample
        }) else {
            return Ok(());
        };
        if active.readers.accepts(reader) {
            active.readers.live.retain(|&id| id != reader.unwrap_or(1));
        }
        self.release_idle_persistence()
    }
}
