//! 同一宿主的读者可共用一次实测。按授权路径向 Apps 发送去重后的镜像。

mod disk;
mod persistence;
mod readers;
mod resources;

pub use disk::{DiskMetricState, DiskPreview, DiskPulseSummary, DiskStorageSummary, DiskSummary};
pub(in crate::plugins) use persistence::{
    PairedPersistenceData, PersistenceActive, SharedServiceFrame, SharedStartupFrame,
};
pub use resources::ResourcePreview;

pub use readers::{ActivityRequest, ActivityRequests};
pub(crate) use readers::{ActivitySessions, Readers};

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use winstrata_protocols::Permission;

use super::{
    CollectionScope, PROCESS_PLUGIN, PULSE_PLUGIN, PluginError, PluginHost, SERVICES_PLUGIN,
    STARTUP_PLUGIN, apps, budget, dependency, disk as disk_plugin, health, security,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedActivity {
    pub source_pid: u32,
    pub apps_pid: u32,
    pub requests: usize,
    pub sequence: String,
    pub sampled_ns: String,
    pub precision_ns: Option<String>,
    pub partial: bool,
    pub programs: Vec<ActivityProgram>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityProgram {
    pub name: String,
    pub image: String,
    pub logical_bytes: String,
    pub allocated_bytes: Option<String>,
    pub processes: Vec<ActivityProcess>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityProcess {
    pub pid: u32,
    pub started_ns: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPrograms {
    pub source_pid: u32,
    pub dependency_pid: u32,
    pub requests: usize,
    pub sequence: String,
    pub sampled_ns: String,
    pub partial: bool,
    pub paths: Vec<String>,
}

struct SelectedImages {
    sample: Sample,
    requests: usize,
    groups: BTreeMap<String, Vec<ActivityProcess>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Sample {
    sequence: String,
    sampled_ns: String,
    precision_ns: Option<String>,
    partial: bool,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    pid: u32,
    name: String,
    started_ns: String,
    image: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Program {
    name: String,
    logical_bytes: String,
    allocated_bytes: Option<String>,
}

#[derive(PartialEq, Eq)]
pub(super) struct Subscription {
    pub(super) source_pid: u32,
    pub(super) consumer_pid: u32,
    pub(super) graph_generation: u64,
    pub(super) scope: CollectionScope,
}

pub(super) fn check_time(started: Instant) -> Result<(), PluginError> {
    if started.elapsed() >= Duration::from_secs(3) {
        return Err(PluginError::new("unavailable", "activity view budget exhausted"));
    }
    Ok(())
}

fn denied() -> PluginError {
    PluginError::new("permission_denied", "activity needs matching scope and permissions")
}

fn invalid() -> PluginError {
    PluginError::new("invalid_record", "invalid activity projection")
}

fn positive(text: &str) -> bool {
    text.parse::<u64>().is_ok_and(|n| n > 0)
}

impl PluginHost {
    /// 在已有状态读取和订阅边界核对子进程句柄。只回收已经退出的实例。
    pub fn reap_activity_providers(&mut self) -> Result<(), PluginError> {
        self.release_idle_graph()?;
        self.release_idle_persistence()?;
        for id in [
            PROCESS_PLUGIN,
            SERVICES_PLUGIN,
            STARTUP_PLUGIN,
            apps::PLUGIN,
            dependency::PLUGIN,
            security::PLUGIN,
            PULSE_PLUGIN,
            health::PLUGIN,
            budget::PLUGIN,
            disk_plugin::PLUGIN,
        ] {
            let Some(live) = self.live.get_mut(id) else { continue };
            let Some(code) = live.exit_status()? else { continue };
            self.take_process(id).expect("observed activity provider").join_exited();
            self.record_process_exit(id, "faulted")?;
            self.audit(id, "exit", "error", &format!("exit={code}"))?;
        }
        Ok(())
    }

    fn activity_subscription(&mut self) -> Result<Subscription, PluginError> {
        self.activity_pair(apps::PLUGIN)
    }

    // 两个进程必须在本用户同一工作区被显式选择并在运行。独立复核各自清单权限。
    pub(super) fn activity_pair(&mut self, consumer: &str) -> Result<Subscription, PluginError> {
        self.activity_access(consumer, true)
    }

    // 安全状态和证书独立可用。只有用户选择查看模块时才要求进程订阅。
    pub(super) fn activity_access(&mut self, consumer: &str, with_process: bool) -> Result<Subscription, PluginError> {
        self.trust_access(false)?;
        self.reap_activity_providers()?;
        let scope = self.trust_scope()?;
        let saved = crate::onboarding::read_at(&self.trust_storage.user)?;
        if !self.trust_storage.host_restricted
            || scope != self.collection_scope || scope != saved.scope
            || (with_process && !scope.watches_processes()) || scope.roots.is_empty()
            || (!with_process && consumer != security::PLUGIN)
            || !saved.complete
        {
            return Err(denied());
        }
        match consumer {
            apps::PLUGIN => {
                self.require_grant(consumer, Permission::PluginCall)?;
                self.require_grant(consumer, Permission::StoragePrivate)?;
            }
            security::PLUGIN => self.require_grant(consumer, Permission::StoragePrivate)?,
            dependency::PLUGIN => {}
            _ => return Err(denied()),
        }
        self.require_grant(consumer, Permission::HistoryRead)?;
        let provider = |id: &str| {
            let report = self.monitor_candidate(id)?;
            if !saved.opted_in.iter().any(|p| p == id) || !report.enabled {
                return Err(denied());
            }
            if self.budget_paused || report.phase == "paused" {
                return Err(PluginError::new("paused", "activity is paused"));
            }
            report.pid.ok_or_else(|| PluginError::new("not_running", "activity provider stopped"))
        };
        Ok(Subscription {
            source_pid: if with_process { provider(PROCESS_PLUGIN)? } else { 0 },
            consumer_pid: provider(consumer)?,
            graph_generation: if consumer == dependency::PLUGIN {
                self.activity_readers.graph_generation()?
            } else { 0 },
            scope,
        })
    }

    fn process_frame(&mut self, part: &str) -> Result<String, PluginError> {
        self.invoke_raw(PROCESS_PLUGIN, "process.observe", &format!("activity-v1/{part}"))
    }

    fn next_activity_sample(
        &mut self,
        access: &Subscription,
        reader: Option<&ActivityRequest>,
    ) -> Result<(Sample, usize), PluginError> {
        if let Some(ticket) = reader
            && let Some((body, readers)) = self.activity_readers.take_program_frame(ticket, access)?
        {
            return Self::parse_activity_sample(&body).map(|sample| (sample, readers));
        }
        let request = Self::activity_scope(&access.scope)?;
        let (body, readers) = self.process_transfer(request, "take", reader.map(|r| (r, access)))
            .inspect_err(|error| {
                if let Some(ticket) = reader {
                    self.activity_readers.publish_program_frame(ticket, Err(error.code()));
                }
            })?;
        let sample = Self::parse_activity_sample(&body);
        if let Some(ticket) = reader {
            let frame = sample.as_ref().map(|_| (body, readers)).map_err(|e| e.code());
            self.activity_readers.publish_program_frame(ticket, frame);
        }
        sample.map(|s| (s, readers))
    }

    fn parse_activity_sample(body: &str) -> Result<Sample, PluginError> {
        let sample: Sample = serde_json::from_str(body).map_err(|_| invalid())?;
        if sample.rows.len() > 128 || !positive(&sample.sequence)
            || !positive(&sample.sampled_ns)
            || sample.precision_ns.as_deref().is_some_and(|p| !positive(p))
        {
            return Err(invalid());
        }
        Ok(sample)
    }

    pub(super) fn activity_scope(scope: &CollectionScope) -> Result<String, PluginError> {
        serde_json::to_string(&CollectionScope {
            roots: scope.roots.clone(),
            file_types: scope.file_types.clone(),
            processes: scope.processes.clone(),
            software: scope.software.clone(),
            watch_processes: scope.watch_processes,
            ..CollectionScope::default()
        }).map_err(|_| denied())
    }

    pub(super) fn process_modules(&mut self, request: String) -> Result<String, PluginError> {
        match self.process_transfer(request, "modules", None) {
            Ok((body, _)) => Ok(body),
            Err(error) => {
                let _ = self.process_frame("clear");
                Err(error)
            }
        }
    }

    fn process_transfer(
        &mut self,
        request: String,
        operation: &str,
        reader: Option<(&ActivityRequest, &Subscription)>,
    ) -> Result<(String, usize), PluginError> {
        self.activity_transfer(PROCESS_PLUGIN, "process.observe", request, operation, reader)
    }

    pub(super) fn activity_transfer(
        &mut self,
        target: &str,
        capability: &str,
        request: String,
        operation: &str,
        reader: Option<(&ActivityRequest, &Subscription)>,
    ) -> Result<(String, usize), PluginError> {
        let send = |host: &mut Self, part: &str| {
            host.invoke_raw(target, capability, &format!("activity-v1/{part}"))
        };
        if request.len() > 64 * 1024 {
            return Err(PluginError::new("resource_limit", "activity scope exceeds transfer limit"));
        }
        let mut remaining = request.as_str();
        while !remaining.is_empty() {
            let end = remaining.floor_char_boundary(1024 - "activity-v1/scope/".len());
            let (chunk, rest) = remaining.split_at(end);
            if send(self, &format!("scope/{chunk}"))? != "accepted" {
                return Err(invalid());
            }
            remaining = rest;
        }
        // 发出 take 前固定读者集合。其后到达的请求需要自己的下一次实测。
        let readers = match reader {
            Some((request, access)) => self.seal_program_sample(request, access)?,
            None => 1,
        };
        let mut body = String::new();
        for part in 0..384 {
            let frame = send(self, if part == 0 { operation } else { "next" })?;
            if let Some(last) = frame.strip_prefix('=') {
                body.push_str(last);
                return Ok((body, readers));
            }
            body.push_str(frame.strip_prefix('+').filter(|s| !s.is_empty()).ok_or_else(invalid)?);
        }
        Err(invalid())
    }

    /// 一次用户操作，两个内置消费者。返回的时间和序号来自实际采样。
    pub fn shared_activity(&mut self) -> Result<SharedActivity, PluginError> {
        let access = self.activity_subscription()?;
        self.collect_activity(&access, Instant::now(), None)
    }

    /// 仅返回当前可选的镜像。既不查询文件大小也不要求用户额外启用 Apps。
    pub fn dependency_programs(
        &mut self,
        source_pid: u32,
        dependency_pid: u32,
    ) -> Result<DependencyPrograms, PluginError> {
        let access = self.activity_pair(dependency::PLUGIN)?;
        if access.source_pid != source_pid || access.consumer_pid != dependency_pid {
            return Err(denied());
        }
        self.collect_programs(&access, Instant::now(), None)
    }

    fn collect_programs(
        &mut self,
        access: &Subscription,
        started: Instant,
        reader: Option<&ActivityRequest>,
    ) -> Result<DependencyPrograms, PluginError> {
        let SelectedImages { sample, groups, requests } =
            self.selected_images(access, dependency::PLUGIN, started, reader)?;
        if &self.activity_pair(dependency::PLUGIN)? != access {
            return Err(denied());
        }
        check_time(started)?;
        Ok(DependencyPrograms {
            source_pid: access.source_pid,
            dependency_pid: access.consumer_pid,
            requests,
            sequence: sample.sequence,
            sampled_ns: sample.sampled_ns,
            partial: sample.partial,
            paths: groups.into_keys().collect(),
        })
    }

    fn selected_images(
        &mut self,
        access: &Subscription,
        consumer: &str,
        started: Instant,
        reader: Option<&ActivityRequest>,
    ) -> Result<SelectedImages, PluginError> {
        self.trust_unlocked()?;
        let scope = &access.scope;
        check_time(started)?;
        let (mut sample, requests) = match self.next_activity_sample(access, reader) {
            Ok(sample) => sample,
            Err(error) => {
                let _ = self.process_frame("clear");
                return Err(error);
            }
        };
        if &self.activity_pair(consumer)? != access {
            return Err(denied());
        }
        let mut groups = BTreeMap::<String, Vec<ActivityProcess>>::new();
        let mut partial = sample.partial;
        let mut seen = HashSet::new();
        for row in std::mem::take(&mut sample.rows) {
            if row.pid == 0 || !seen.insert(row.pid) || !positive(&row.started_ns)
                || row.name.is_empty() || row.name.len() > 240 || row.name.chars().any(char::is_control)
                || row.image.chars().any(char::is_control)
                || !scope.admits_process(&row.name, Some(&row.image))
            {
                return Err(invalid());
            }
            let path = Path::new(&row.image);
            if !scope.admits_file(path) {
                return Err(denied());
            }
            groups.entry(row.image).or_default().push(ActivityProcess {
                pid: row.pid,
                started_ns: row.started_ns,
                name: row.name,
            });
        }
        // 先逐行核对进程，再按采样中的完整路径分组。同一路径只打开一次父目录。
        let mut images = BTreeMap::<String, Vec<ActivityProcess>>::new();
        for (path, processes) in groups {
            check_time(started)?;
            let Ok((target, _parent)) = self.inspection_path("process.observe", scope, true, Path::new(&path)) else {
                partial = true;
                continue;
            };
            let image = crate::drive_path(&target);
            let Some(stem) = image.file_stem().and_then(|s| s.to_str()) else {
                partial = true;
                continue;
            };
            if !scope.software.is_empty() && !scope.admits_software(stem) {
                continue;
            }
            let Some(image) = image.to_str() else {
                partial = true;
                continue;
            };
            // 程序选择器要把路径交回原始范围核验。Windows 短根目录与展开路径可能不同。
            // Apps 仍按规范路径合并文件。Dependency 保留已经过两套路径核验的原始名称。
            let key = if consumer == dependency::PLUGIN { path } else { image.to_owned() };
            images.entry(key).or_default().extend(processes);
        }
        sample.partial = partial;
        Ok(SelectedImages { sample, requests, groups: images })
    }

    fn collect_activity(
        &mut self,
        access: &Subscription,
        started: Instant,
        reader: Option<&ActivityRequest>,
    ) -> Result<SharedActivity, PluginError> {
        let SelectedImages { sample, requests, groups } =
            self.selected_images(access, apps::PLUGIN, started, reader)?;
        let mut partial = sample.partial;
        let mut programs = Vec::with_capacity(groups.len());
        for (image, processes) in groups {
            check_time(started)?;
            let stem = Path::new(&image).file_stem().and_then(|s| s.to_str()).ok_or_else(invalid)?;
            let payload = format!("activity-v1/image/{image}");
            if payload.len() > 1024 {
                partial = true;
                continue;
            }
            self.trust_access(false)?;
            let body = match self.invoke_raw(apps::PLUGIN, "apps.observe", &payload) {
                Err(e) if e.code() == "unavailable" => {
                    partial = true;
                    continue;
                }
                other => other?,
            };
            let info: Program = serde_json::from_str(&body).map_err(|_| invalid())?;
            if info.name.is_empty() || info.name != stem[..stem.floor_char_boundary(80)]
                || info.logical_bytes.parse::<u64>().is_err()
                || info.allocated_bytes.as_ref().is_some_and(|n| n.parse::<u64>().is_err())
            {
                return Err(invalid());
            }
            programs.push(ActivityProgram {
                image,
                name: info.name,
                logical_bytes: info.logical_bytes,
                allocated_bytes: info.allocated_bytes,
                processes,
            });
        }
        if &self.activity_subscription()? != access {
            return Err(denied());
        }
        check_time(started)?;
        Ok(SharedActivity {
            source_pid: access.source_pid,
            apps_pid: access.consumer_pid,
            requests,
            sequence: sample.sequence,
            sampled_ns: sample.sampled_ns,
            precision_ns: sample.precision_ns,
            partial,
            programs,
        })
    }
}
