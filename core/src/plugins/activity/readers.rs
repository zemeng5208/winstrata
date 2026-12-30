//! 一位宿主只服务当前用户和工作区。只合并相同实例、字段、选择和时序的请求。
//! 登记时不接触数据。进入原宿主串行边界后才核验并交付，不在登记锁内执行 IPC。

use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use super::{
    DependencyPrograms, DiskPreview, PULSE_PLUGIN, PluginError, PluginHost, ResourcePreview,
    SERVICES_PLUGIN, STARTUP_PLUGIN, SharedActivity, Subscription, apps, budget, check_time,
    denied, dependency, disk_plugin, health,
    persistence::{
        PairedPersistenceData, PersistenceAccess, PersistenceProviders, SharedServiceFrame,
        SharedStartupFrame, check_persistence_kind,
    },
    security,
};

const LIMIT: usize = 16;

#[derive(Default)]
pub(crate) struct ActivitySessions(Vec<Weak<Mutex<Queue>>>);

pub(crate) struct Readers(Arc<Mutex<Queue>>);

#[derive(Default)]
struct Queue {
    sequence: u64,
    graph_generation: u64,
    services_generation: u64,
    startup_generation: u64,
    persistence_generation: u64,
    preview_cpu: Option<budget::CpuBase>,
    closed: bool,
    groups: Vec<Group>,
}

impl Queue {
    fn seal(&mut self, id: u64) -> Result<usize, PluginError> {
        let owner = self.groups.iter_mut().find(|g| g.id == id).ok_or_else(denied)?;
        check_time(owner.opened)?;
        if !matches!(owner.state, State::Open) { return Err(denied()); }
        owner.state = State::Sampling;
        Ok(owner.readers)
    }

    // 票全部领取后图仍可翻页。保留权限代次，不能只靠当前的选择和路径判断。
    // services_generation 与 startup_generation 独立于纯进程 graph_generation，
    // 确保服务/启动项暂停或退出不误伤纯 Process+Dependency 依赖图。
    fn cancel(&mut self, provider: Option<&str>) {
        if matches!(provider, None | Some(super::PROCESS_PLUGIN | dependency::PLUGIN)) {
            match self.graph_generation.checked_add(1) {
                Some(next) => self.graph_generation = next,
                None => self.closed = true,
            }
        }
        if matches!(provider, None | Some(SERVICES_PLUGIN)) {
            match self.services_generation.checked_add(1) {
                Some(next) => self.services_generation = next,
                None => self.closed = true,
            }
        }
        if matches!(provider, None | Some(STARTUP_PLUGIN)) {
            match self.startup_generation.checked_add(1) {
                Some(next) => self.startup_generation = next,
                None => self.closed = true,
            }
        }
        if matches!(provider, None | Some(security::PLUGIN)) {
            match self.persistence_generation.checked_add(1) {
                Some(next) => self.persistence_generation = next,
                None => self.closed = true,
            }
        }
        if matches!(provider, None | Some(PULSE_PLUGIN | health::PLUGIN | budget::PLUGIN)) {
            self.preview_cpu = None;
        }
        if let Some(id) = provider {
            self.groups.retain(|g| {
                g.view.consumer() != id
                    && (!matches!(g.view, View::Resources(_)) || !matches!(id, PULSE_PLUGIN | budget::PLUGIN))
                    && (!matches!(g.view, View::Disk) || id != PULSE_PLUGIN)
                    && (id != super::PROCESS_PLUGIN || !g.view.uses_process())
                    && (id != SERVICES_PLUGIN || !g.view.uses_services())
                    && (id != STARTUP_PLUGIN || !g.view.uses_startup())
            });
        } else {
            self.groups.clear();
        }
    }
}

// 只保存有界的原始有序路径，避免把别名、顺序或大小写不同的请求合到一起。
#[derive(Clone, PartialEq, Eq)]
enum View {
    Activity,
    Programs,
    Graph {
        payload: Arc<str>,
        services: Option<u32>,
        startup: Option<u32>,
    },
    Resources(u32),
    Disk,
    Security { audit: Arc<str>, modules: bool },
    Persistence {
        services: Option<u32>,
        startup: Option<u32>,
    },
}

impl View {
    fn uses_process(&self) -> bool {
        !matches!(
            self,
            Self::Security { modules: false, .. }
                | Self::Resources(_)
                | Self::Disk
                | Self::Persistence { .. }
        )
    }

    fn uses_services(&self) -> bool {
        matches!(
            self,
            Self::Graph { services: Some(_), .. } | Self::Persistence { services: Some(_), .. }
        )
    }

    fn uses_startup(&self) -> bool {
        matches!(
            self,
            Self::Graph { startup: Some(_), .. } | Self::Persistence { startup: Some(_), .. }
        )
    }

    fn persistence_sources(&self) -> (Option<u32>, Option<u32>) {
        match self {
            Self::Graph { services, startup, .. } | Self::Persistence { services, startup } => {
                (*services, *startup)
            }
            _ => (None, None),
        }
    }

    fn consumer(&self) -> &'static str {
        match self {
            Self::Activity => apps::PLUGIN,
            Self::Programs | Self::Graph { .. } => dependency::PLUGIN,
            Self::Security { .. } | Self::Persistence { .. } => security::PLUGIN,
            Self::Resources(_) => health::PLUGIN,
            Self::Disk => disk_plugin::PLUGIN,
        }
    }
}

#[derive(Clone)]
enum Reading {
    Activity(Arc<SharedActivity>),
    Programs(Arc<DependencyPrograms>),
    Security(Arc<security::SecurityReading>),
    Resources(Arc<ResourcePreview>),
    Disk(Arc<DiskPreview>),
    // 依赖图仍只在原插件保留一份。领取首页也要重新核对路径和文件身份。
    Graph,
}

struct Group {
    view: View,
    id: u64,
    providers: (u32, u32),
    opened: Instant,
    readers: usize,
    state: State,
}

enum State {
    Open,
    Sampling,
    // 仅供同一轮的另一种视图领取一次。每个领取者仍须核对自己的授权。
    Paired { leader: u64, original: Subscription, frame: Option<(String, usize)> },
    PairedPersistence {
        leader: u64,
        // 只接收配对时尚未采集的来源，防止沿链转交登记前的旧帧。
        services: Option<u32>,
        startup: Option<u32>,
        data: PairedPersistenceData,
    },
    Ready(Subscription, Reading),
    ReadyPersistence(PersistenceAccess),
    Failed(&'static str),
}

/// 仅允许登记，不持有宿主、用户数据或采样结果。
#[derive(Clone)]
pub struct ActivityRequests(Weak<Mutex<Queue>>);

/// 一次性登记。取消或完成最后一个请求时立即释放待交付结果。
pub struct ActivityRequest {
    queue: Weak<Mutex<Queue>>,
    id: u64,
}

impl ActivitySessions {
    pub(crate) fn open(&mut self) -> Readers {
        self.0.retain(|q| q.strong_count() != 0);
        let queue = Arc::new(Mutex::new(Queue::default()));
        self.0.push(Arc::downgrade(&queue));
        Readers(queue)
    }

    pub(crate) fn cancel(&mut self) {
        self.cancel_for(None);
    }

    pub(crate) fn selection_changed(&mut self, old: &[String], new: &[String]) {
        let changed = |id: &str| old.iter().any(|p| p == id) != new.iter().any(|p| p == id);
        for id in [
            super::PROCESS_PLUGIN,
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
            if changed(id) { self.cancel_for(Some(id)); }
        }
    }

    fn cancel_for(&mut self, provider: Option<&str>) {
        self.0.retain(|q| {
            let Some(queue) = q.upgrade() else { return false };
            queue.lock().unwrap_or_else(|e| e.into_inner()).cancel(provider);
            true
        });
    }
}

impl Drop for ActivitySessions {
    fn drop(&mut self) {
        for queue in self.0.iter().filter_map(Weak::upgrade) {
            let mut guard = queue.lock().unwrap_or_else(|e| e.into_inner());
            guard.groups.clear();
            guard.closed = true;
        }
    }
}

impl Drop for ActivityRequest {
    fn drop(&mut self) {
        if let Some(queue) = self.queue.upgrade()
            && let Ok(mut queue) = queue.lock()
        {
            queue.groups.retain_mut(|g| {
                if g.id != self.id { return true; }
                g.readers -= 1;
                g.readers != 0
            });
        }
    }
}

fn limit() -> PluginError {
    PluginError::new("resource_limit", "activity request limit reached")
}

impl ActivityRequests {
    pub fn register(&self, source_pid: u32, apps_pid: u32) -> Result<ActivityRequest, PluginError> {
        self.register_view(source_pid, apps_pid, View::Activity)
    }

    /// 只登记实例。诊断与预算预览固定字段，不接收自定义计数或限额。
    pub fn register_resources(&self, pulse: u32, health: u32, budget: u32) -> Result<ActivityRequest, PluginError> {
        if budget == 0 || budget == pulse || budget == health { return Err(denied()); }
        self.register_view(pulse, health, View::Resources(budget))
    }

    /// 只登记实例。磁盘与存储预览固定字段，不接收自定义参数。
    pub fn register_disk(&self, disk: u32, pulse: u32) -> Result<ActivityRequest, PluginError> {
        self.register_view(disk, pulse, View::Disk)
    }

    pub fn register_programs(&self, source: u32, consumer: u32) -> Result<ActivityRequest, PluginError> {
        self.register_view(source, consumer, View::Programs)
    }

    pub fn register_dependencies(
        &self,
        source: u32,
        consumer: u32,
        payload: &str,
    ) -> Result<ActivityRequest, PluginError> {
        self.register_dependencies_with_persistence(source, consumer, payload, None, None)
    }

    pub fn register_dependencies_with_persistence(
        &self,
        source: u32,
        consumer: u32,
        payload: &str,
        services: Option<u32>,
        startup: Option<u32>,
    ) -> Result<ActivityRequest, PluginError> {
        dependency::check_trace(payload)?;
        if services == Some(0)
            || startup == Some(0)
            || services.is_some_and(|s| s == source || s == consumer)
            || startup.is_some_and(|s| s == source || s == consumer)
            || services.is_some_and(|s| startup == Some(s))
        {
            return Err(denied());
        }
        self.register_view(
            source,
            consumer,
            View::Graph {
                payload: payload.into(),
                services,
                startup,
            },
        )
    }

    pub fn register_persistence(
        &self,
        services: Option<u32>,
        startup: Option<u32>,
        security_pid: u32,
        kind: &str,
    ) -> Result<ActivityRequest, PluginError> {
        let providers = PersistenceProviders {
            services_pid: services,
            startup_pid: startup,
            security_pid,
        };
        if !providers.valid() {
            return Err(denied());
        }
        check_persistence_kind(services, startup, kind)?;
        self.register_view(0, security_pid, View::Persistence { services, startup })
    }

    pub fn register_security(
        &self,
        source: Option<u32>,
        security: u32,
        paths: &[std::path::PathBuf],
    ) -> Result<ActivityRequest, PluginError> {
        if paths.len() > 4 || paths.iter().any(|p| !p.is_absolute()
            || p.to_str().is_none_or(|s| s.len() > 1024 || s.chars().any(char::is_control)))
        {
            return Err(PluginError::new("invalid_input", "invalid audit selection"));
        }
        let audit = serde_json::to_string(paths).map_err(|_| denied())?;
        let view = View::Security { audit: audit.into(), modules: source.is_some() };
        self.register_view(source.unwrap_or(0), security, view)
    }

    /// 同一操作的两份登记一起进入队列。队列余量不足时，两份都不受理。
    pub fn register_program_details(
        &self, source: u32, dependency: u32, apps: u32,
    ) -> Result<[ActivityRequest; 2], PluginError> {
        if apps == dependency { return Err(denied()); }
        self.register_views(source, [(dependency, View::Programs), (apps, View::Activity)])
    }

    fn register_view(&self, source: u32, consumer: u32, view: View) -> Result<ActivityRequest, PluginError> {
        let [single] = self.register_views(source, [(consumer, view)])?;
        Ok(single)
    }

    fn register_views<const N: usize>(
        &self, source: u32, views: [(u32, View); N],
    ) -> Result<[ActivityRequest; N], PluginError> {
        if views.iter().any(|(consumer, view)|
            (source != 0) != (view.uses_process() || matches!(view, View::Resources(_) | View::Disk)) || *consumer == 0 || source == *consumer)
        {
            return Err(denied());
        }
        let owner = self.0.upgrade().ok_or_else(denied)?;
        let mut queue = owner.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        queue.groups.retain(|g| check_time(g.opened).is_ok());
        if queue.groups.iter().map(|g| g.readers).sum::<usize>() + N > LIMIT
            || queue.sequence.checked_add(N as u64).is_none()
        {
            return Err(limit());
        }
        let opened = Instant::now();
        let ids = views.map(|(consumer, view)| {
            let providers = (source, consumer);
            if let Some(g) = queue.groups.iter_mut()
                .find(|g| g.providers == providers && g.view == view && matches!(g.state, State::Open))
            {
                g.readers += 1;
                g.id
            } else {
                queue.sequence += 1;
                let id = queue.sequence;
                queue.groups.push(Group {
                    id, providers, view, opened, readers: 1, state: State::Open,
                });
                id
            }
        });
        drop(queue);
        Ok(ids.map(|id| ActivityRequest { queue: self.0.clone(), id }))
    }
}

impl Readers {
    pub(crate) fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).cancel(None);
    }

    /// True if any active reader group currently references `id`.
    pub(in crate::plugins) fn has_active_reader(&self, id: &str) -> bool {
        let Ok(queue) = self.0.lock() else {
            return true;
        };
        queue.groups.iter().any(|g| {
            g.view.consumer() == id
                || (matches!(g.view, View::Resources(_)) && matches!(id, PULSE_PLUGIN | budget::PLUGIN))
                || (matches!(g.view, View::Disk) && id == PULSE_PLUGIN)
                || (id == super::PROCESS_PLUGIN && g.view.uses_process())
                || (id == SERVICES_PLUGIN && g.view.uses_services())
                || (id == STARTUP_PLUGIN && g.view.uses_startup())
        })
    }

    pub(in crate::plugins) fn graph_generation(&self) -> Result<u64, PluginError> {
        let queue = self.0.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        Ok(queue.graph_generation)
    }

    pub(in crate::plugins) fn services_generation(&self) -> Result<u64, PluginError> {
        let queue = self.0.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        Ok(queue.services_generation)
    }

    pub(in crate::plugins) fn startup_generation(&self) -> Result<u64, PluginError> {
        let queue = self.0.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        Ok(queue.startup_generation)
    }

    pub(in crate::plugins) fn persistence_generation(&self) -> Result<u64, PluginError> {
        let queue = self.0.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        Ok(queue.persistence_generation)
    }

    pub(super) fn seal_with_persistence_pairing(
        &self,
        request: &ActivityRequest,
        services: Option<u32>,
        startup: Option<u32>,
        is_persistence: bool,
    ) -> Result<(usize, PairedPersistenceData), PluginError> {
        if !request.queue.ptr_eq(&Arc::downgrade(&self.0)) {
            return Err(denied());
        }
        let mut queue = self.0.lock().map_err(|_| denied())?;
        let owner_idx = queue
            .groups
            .iter()
            .position(|g| g.id == request.id)
            .ok_or_else(denied)?;
        check_time(queue.groups[owner_idx].opened)?;
        let (count, paired) = match std::mem::replace(&mut queue.groups[owner_idx].state, State::Sampling) {
            State::Open => (queue.groups[owner_idx].readers, PairedPersistenceData::default()),
            State::PairedPersistence { data, .. } => (queue.groups[owner_idx].readers, data),
            other => {
                queue.groups[owner_idx].state = other;
                return Err(denied());
            }
        };
        let can_share_services = services.is_some() && paired.services.is_none();
        let can_share_startup = startup.is_some() && paired.startup.is_none();
        if can_share_services || can_share_startup {
            for group in &mut queue.groups {
                if group.id == request.id
                    || !matches!(group.state, State::Open)
                    || check_time(group.opened).is_err()
                {
                    continue;
                }
                let opposite = if is_persistence {
                    matches!(group.view, View::Graph { .. })
                } else {
                    matches!(group.view, View::Persistence { .. })
                };
                if !opposite {
                    continue;
                }
                let (peer_svc, peer_st) = group.view.persistence_sources();
                let shares_svc = can_share_services && peer_svc == services;
                let shares_st = can_share_startup && peer_st == startup;
                if shares_svc || shares_st {
                    group.state = State::PairedPersistence {
                        leader: request.id,
                        services: services.filter(|_| shares_svc),
                        startup: startup.filter(|_| shares_st),
                        data: PairedPersistenceData::default(),
                    };
                }
            }
        }
        Ok((count, paired))
    }

    pub(in crate::plugins) fn publish_paired_persistence(
        &self,
        leader: u64,
        services: Option<SharedServiceFrame>,
        startup: Option<SharedStartupFrame>,
    ) {
        let mut queue = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for group in &mut queue.groups {
            let State::PairedPersistence {
                leader: id,
                services: expected_svc,
                startup: expected_st,
                data,
            } = &mut group.state else {
                continue;
            };
            if *id != leader {
                continue;
            }
            if let Some(frame) = &services
                && *expected_svc == Some(frame.pid)
            {
                data.services = Some(frame.clone());
            }
            if let Some(frame) = &startup
                && *expected_st == Some(frame.pid)
            {
                data.startup = Some(frame.clone());
            }
        }
    }

    pub(in crate::plugins) fn fail_paired_persistence(&self, leader: u64, code: &'static str) {
        let mut queue = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for group in &mut queue.groups {
            let matches_leader = matches!(
                group.state,
                State::PairedPersistence { leader: id, .. } if id == leader
            );
            if matches_leader {
                group.state = State::Failed(code);
            }
        }
    }

    pub(in crate::plugins) fn pending(&self, id: u64) -> bool {
        self.0.lock().is_ok_and(|q| q.groups.iter().any(|g| g.id == id && check_time(g.opened).is_ok()))
    }

    fn access<T>(
        &self,
        request: &ActivityRequest,
        f: impl FnOnce(&mut Group) -> Result<T, PluginError>,
    ) -> Result<T, PluginError> {
        if !request.queue.ptr_eq(&Arc::downgrade(&self.0)) { return Err(denied()); }
        let mut queue = self.0.lock().map_err(|_| denied())?;
        let group = queue.groups.iter_mut().find(|g| g.id == request.id).ok_or_else(denied)?;
        check_time(group.opened)?;
        f(group)
    }

    // 软件活动和依赖选择器的输入都是同一范围、同一精度的下一次进程快照。
    // 只共享 Process 原始帧。应用占用、路径选择和模块检查分别投影和授权。
    pub(super) fn take_program_frame(
        &self, request: &ActivityRequest, access: &Subscription,
    ) -> Result<Option<(String, usize)>, PluginError> {
        self.access(request, |g| match &mut g.state {
            State::Open => Ok(None),
            State::Paired { original, frame, .. } if original == access => {
                let data = frame.take().ok_or_else(denied)?;
                g.state = State::Sampling;
                Ok(Some(data))
            }
            _ => Err(denied()),
        })
    }

    // 首组已经解析完毕，原始缓冲区移交给另一组，末位读者取消时随组释放。
    pub(super) fn publish_program_frame(&self, request: &ActivityRequest, result: Result<(String, usize), &'static str>) {
        let mut queue = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for g in &mut queue.groups {
            let State::Paired { leader, frame, .. } = &mut g.state else { continue };
            if *leader != request.id { continue; }
            match result {
                Ok(data) => *frame = Some(data),
                Err(code) => g.state = State::Failed(code),
            }
            break;
        }
    }

    pub(super) fn seal(&self, request: &ActivityRequest) -> Result<usize, PluginError> {
        self.access(request, |g| {
            if !matches!(g.state, State::Open) { return Err(denied()); }
            g.state = State::Sampling;
            Ok(g.readers)
        })
    }
}

impl PluginHost {
    pub(in crate::plugins) fn invalidate_activity(&self, id: &str) {
        if matches!(
            id,
            super::PROCESS_PLUGIN
                | SERVICES_PLUGIN
                | STARTUP_PLUGIN
                | apps::PLUGIN
                | dependency::PLUGIN
                | security::PLUGIN
                | PULSE_PLUGIN
                | health::PLUGIN
                | budget::PLUGIN
                | disk_plugin::PLUGIN
        ) {
            self.activity_readers.0.lock().unwrap_or_else(|e| e.into_inner()).cancel(Some(id));
        }
    }

    pub fn activity_requests(&self) -> ActivityRequests {
        ActivityRequests(Arc::downgrade(&self.activity_readers.0))
    }

    // 不在登记锁内查询授权或等待插件。没有另一类请求时不访问额外的提供方。
    pub(super) fn seal_program_sample(
        &mut self, request: &ActivityRequest, access: &Subscription,
    ) -> Result<usize, PluginError> {
        let target = self.activity_readers.access(request, |g| match g.view {
            View::Activity => Ok(View::Programs),
            View::Programs => Ok(View::Activity),
            _ => Err(denied()),
        })?;
        let waiting = |g: &Group| {
            g.view == target && g.providers.0 == access.source_pid
                && matches!(g.state, State::Open) && check_time(g.opened).is_ok()
        };
        {
            let mut queue = self.activity_readers.0.lock().map_err(|_| denied())?;
            if !queue.groups.iter().any(waiting) {
                // 检查与封组在同一把锁内完成，避免并发登记只加入其中一侧。
                return queue.seal(request.id);
            }
        }
        let other = self.activity_pair(target.consumer()).ok().filter(|peer|
            peer.source_pid == access.source_pid && peer.scope == access.scope);
        let mut queue = self.activity_readers.0.lock().map_err(|_| denied())?;
        let mut total = queue.seal(request.id)?;
        if let Some(peer) = other
            && let Some(group) = queue.groups.iter_mut()
                .find(|g| waiting(g) && g.providers.1 == peer.consumer_pid)
        {
            total += group.readers;
            group.state = State::Paired { leader: request.id, original: peer, frame: None };
        }
        Ok(total)
    }

    // 登记时尚未拿到宿主锁。每个领取者必须独立核验当前授权和实例。
    fn begin_read(
        &mut self,
        request: &ActivityRequest,
        accepts: fn(&View) -> bool,
    ) -> Result<(Subscription, View, Instant, Option<Reading>), PluginError> {
        let (providers, view, opened) = self.activity_readers.access(request, |g| {
            if !accepts(&g.view) { return Err(denied()); }
            Ok((g.providers, g.view.clone(), g.opened))
        })?;
        let access = self.activity_access(view.consumer(), view.uses_process()).inspect_err(|_| {
            // Process 不可用时，失败的模块请求不能连带取消安全插件的独立检查。
            if matches!(view, View::Security { modules: true, .. }) {
                let mut queue = self.activity_readers.0.lock().unwrap_or_else(|e| e.into_inner());
                queue.groups.retain(|g| !matches!(g.view, View::Security { modules: true, .. }));
            } else {
                self.invalidate_activity(view.consumer());
            }
        })?;
        if providers != (access.source_pid, access.consumer_pid) { return Err(denied()); }
        let saved = self.activity_readers.access(request, |g| match &g.state {
            State::Open | State::PairedPersistence { .. } => Ok(None),
            State::Paired { original, frame: Some(_), .. } if original == &access => Ok(None),
            State::Ready(original, data) if original == &access => Ok(Some(data.clone())),
            State::Failed(code) => Err(PluginError::new(code, "shared request failed")),
            _ => Err(denied()),
        })?;
        Ok((access, view, opened, saved))
    }

    fn finish_read<T>(
        &self,
        request: &ActivityRequest,
        access: Subscription,
        result: Result<T, PluginError>,
        save: fn(&T) -> Reading,
    ) -> Result<T, PluginError> {
        self.activity_readers.access(request, |g| match result {
            Ok(data) if matches!(g.state, State::Sampling) => {
                g.state = State::Ready(access, save(&data));
                Ok(data)
            }
            Ok(_) => Err(denied()),
            Err(error) => {
                g.state = State::Failed(error.code());
                Err(error)
            }
        })
    }

    /// 第一位读者触发采集。其余读者各自复核权限后只能领取自己登记的那一份。
    pub fn deliver_activity(&mut self, request: ActivityRequest) -> Result<Arc<SharedActivity>, PluginError> {
        let (access, _, opened, saved) = self.begin_read(&request, |v| *v == View::Activity)?;
        if let Some(Reading::Activity(sample)) = saved { return Ok(sample); }
        let result = self.collect_activity(&access, opened, Some(&request)).map(Arc::new);
        self.finish_read(&request, access, result, |data| Reading::Activity(Arc::clone(data)))
    }

    pub fn deliver_programs(&mut self, request: ActivityRequest) -> Result<Arc<DependencyPrograms>, PluginError> {
        let (access, _, opened, saved) = self.begin_read(&request, |v| *v == View::Programs)?;
        if let Some(Reading::Programs(list)) = saved { return Ok(list); }
        let result = self.collect_programs(&access, opened, Some(&request)).map(Arc::new);
        self.finish_read(&request, access, result, |data| Reading::Programs(Arc::clone(data)))
    }

    /// 只在三个实例仍获授权、两份投影来自同一次采样时交付给桌面。
    pub fn deliver_program_details(
        &mut self, [programs, activity]: [ActivityRequest; 2],
    ) -> Result<(Arc<DependencyPrograms>, Arc<SharedActivity>), PluginError> {
        let started = self.activity_readers.access(&programs, |g| Ok(g.opened))?
            .min(self.activity_readers.access(&activity, |g| Ok(g.opened))?);
        let dependency = self.activity_pair(dependency::PLUGIN)?;
        let apps = self.activity_pair(apps::PLUGIN)?;
        if apps.scope != dependency.scope || apps.source_pid != dependency.source_pid {
            return Err(denied());
        }
        let list = self.deliver_programs(programs)?;
        let view = self.deliver_activity(activity)?;
        if view.sequence != list.sequence || view.sampled_ns != list.sampled_ns
            || view.requests != list.requests || list.requests < 2
            || dependency != self.activity_pair(dependency::PLUGIN)?
            || apps != self.activity_pair(apps::PLUGIN)?
        {
            return Err(denied());
        }
        check_time(started)?;
        Ok((list, view))
    }

    /// 共用在同次预览开始前登记的请求。后到者重新读宿主计数，不把 Pulse 帧标为新采样。
    pub fn deliver_resources(&mut self, request: ActivityRequest) -> Result<Arc<ResourcePreview>, PluginError> {
        let (ids, opened) = self.activity_readers.access(&request, |g| {
            let View::Resources(budget) = g.view else { return Err(denied()); };
            Ok(([g.providers.0, g.providers.1, budget], g.opened))
        })?;
        let access = self.resource_access(ids)?;
        let saved = self.activity_readers.access(&request, |g| match &g.state {
            State::Open => Ok(None),
            State::Ready(original, Reading::Resources(data)) if original == &access => Ok(Some(Arc::clone(data))),
            State::Failed(code) => Err(PluginError::new(code, "shared preview failed")),
            _ => Err(denied()),
        })?;
        if let Some(data) = saved { return Ok(data); }
        let (count, previous) = {
            let mut queue = self.activity_readers.0.lock().map_err(|_| denied())?;
            (queue.seal(request.id)?, queue.preview_cpu)
        };
        let result = self.preview_resources(ids, count, previous, opened).and_then(|(data, base)| {
            if self.resource_access(ids)? != access { return Err(denied()); }
            check_time(opened)?;
            let mut queue = self.activity_readers.0.lock().map_err(|_| denied())?;
            if !queue.groups.iter().any(|g| g.id == request.id) { return Err(denied()); }
            queue.preview_cpu = base;
            Ok(Arc::new(data))
        });
        self.finish_read(&request, access, result, |data| Reading::Resources(Arc::clone(data)))
    }

    /// 共用在同次预览开始前登记的请求。后到者独立核验授权，不重复触发 Disk/Pulse 探测。
    pub fn deliver_disk(&mut self, request: ActivityRequest) -> Result<Arc<DiskPreview>, PluginError> {
        let (ids, opened) = self.activity_readers.access(&request, |g| {
            if !matches!(g.view, View::Disk) { return Err(denied()); }
            Ok(([g.providers.0, g.providers.1], g.opened))
        })?;
        let access = self.disk_access(ids)?;
        let saved = self.activity_readers.access(&request, |g| match &g.state {
            State::Open => Ok(None),
            State::Ready(original, Reading::Disk(data)) if original == &access => Ok(Some(Arc::clone(data))),
            State::Failed(code) => Err(PluginError::new(code, "shared disk preview failed")),
            _ => Err(denied()),
        })?;
        if let Some(data) = saved { return Ok(data); }
        let count = self.activity_readers.seal(&request)?;
        let result = self.preview_disk(ids, count, opened).and_then(|data| {
            if self.disk_access(ids)? != access { return Err(denied()); }
            check_time(opened)?;
            let queue = self.activity_readers.0.lock().map_err(|_| denied())?;
            if !queue.groups.iter().any(|g| g.id == request.id) { return Err(denied()); }
            Ok(Arc::new(data))
        });
        self.finish_read(&request, access, result, |data| Reading::Disk(Arc::clone(data)))
    }

    pub fn deliver_security(&mut self, request: ActivityRequest) -> Result<Arc<security::SecurityReading>, PluginError> {
        let (access, view, opened, saved) = self.begin_read(&request, |v| matches!(v, View::Security { .. }))?;
        let View::Security { audit, .. } = view else { return Err(denied()); };
        if let Some(Reading::Security(sample)) = saved {
            self.verify_security_selection(&access, &audit, &sample)?;
            check_time(opened)?;
            return Ok(sample);
        }
        let count = self.activity_readers.seal(&request)?;
        let result = self.collect_security(&access, &audit, opened, count).map(Arc::new);
        self.finish_read(&request, access, result, |data| Reading::Security(Arc::clone(data)))
    }

    pub fn deliver_dependencies(&mut self, request: ActivityRequest) -> Result<String, PluginError> {
        let (access, view, opened, saved) =
            self.begin_read(&request, |v| matches!(v, View::Graph { .. }))?;
        let View::Graph { payload, services, startup } = view else { return Err(denied()) };
        if matches!(saved, Some(Reading::Graph)) {
            return self.read_grouped_graph(
                &access,
                &payload,
                (services, startup),
                request.id,
                None,
                PairedPersistenceData::default(),
                opened,
            );
        }
        // Windows 在取进程前就开始核对服务配置。必须在这两项工作开始前固定读者。
        let (count, paired) = self.activity_readers.seal_with_persistence_pairing(
            &request, services, startup, false,
        )?;
        let result = self.read_grouped_graph(
            &access,
            &payload,
            (services, startup),
            request.id,
            Some(count),
            paired,
            opened,
        );
        let result = self.finish_read(&request, access, result, |_| Reading::Graph);
        if result.is_err() {
            self.discard_graph_group(request.id)?;
        }
        result
    }

    /// 共享服务与启动项持久化视图。同组读者按各自初始分类零重采投影，并可与依赖图共用一次采样。
    pub fn deliver_persistence(
        &mut self,
        request: ActivityRequest,
        kind: &str,
    ) -> Result<String, PluginError> {
        let (providers, opened) = self.activity_readers.access(&request, |g| {
            let View::Persistence { services, startup } = g.view else {
                return Err(denied());
            };
            Ok((
                PersistenceProviders {
                    services_pid: services,
                    startup_pid: startup,
                    security_pid: g.providers.1,
                },
                g.opened,
            ))
        })?;
        check_persistence_kind(providers.services_pid, providers.startup_pid, kind)?;
        let access = self.persistence_access(providers, true)?;
        let ready = self.activity_readers.access(&request, |g| match &g.state {
            State::Open | State::PairedPersistence { .. } => Ok(false),
            State::ReadyPersistence(original) if original == &access => Ok(true),
            State::Failed(code) => Err(PluginError::new(code, "shared persistence request failed")),
            _ => Err(denied()),
        })?;
        if ready {
            return self.join_persistence_group(&access, kind, request.id, opened);
        }
        let (count, paired) = self.activity_readers.seal_with_persistence_pairing(
            &request,
            providers.services_pid,
            providers.startup_pid,
            true,
        )?;
        let result = self.build_persistence_group(&access, kind, request.id, count, paired, opened);
        let finished = self.activity_readers.access(&request, |g| match result {
            Ok(page) if matches!(g.state, State::Sampling) => {
                g.state = State::ReadyPersistence(access);
                Ok(page)
            }
            Ok(_) => Err(denied()),
            Err(error) => {
                g.state = State::Failed(error.code());
                Err(error)
            }
        });
        if finished.is_err() {
            self.discard_persistence_group(request.id)?;
        }
        finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_invalidation_only_cancels_disk_and_pulse_cancels_disk_and_resources() {
        let mut sessions = ActivitySessions::default();
        let readers = sessions.open();
        let inbox = ActivityRequests(Arc::downgrade(&readers.0));

        let _act = inbox.register(10, 11).unwrap();
        let _res = inbox.register_resources(20, 21, 22).unwrap();
        let _dsk = inbox.register_disk(30, 20).unwrap();

        // Disk 变化仅失效 View::Disk，不误伤 Activity 与 Resources。
        readers.0.lock().unwrap().cancel(Some(disk_plugin::PLUGIN));
        {
            let q = readers.0.lock().unwrap();
            assert_eq!(q.groups.len(), 2);
            assert!(q.groups.iter().any(|g| matches!(g.view, View::Activity)));
            assert!(q.groups.iter().any(|g| matches!(g.view, View::Resources(_))));
            assert!(!q.groups.iter().any(|g| matches!(g.view, View::Disk)));
        }

        // Process 变化不影响 View::Disk。
        let _dsk2 = inbox.register_disk(30, 20).unwrap();
        readers.0.lock().unwrap().cancel(Some(crate::plugins::PROCESS_PLUGIN));
        {
            let q = readers.0.lock().unwrap();
            assert!(!q.groups.iter().any(|g| matches!(g.view, View::Activity)));
            assert!(q.groups.iter().any(|g| matches!(g.view, View::Resources(_))));
            assert!(q.groups.iter().any(|g| matches!(g.view, View::Disk)));
        }

        // Pulse 变化同时失效 View::Resources 与 View::Disk，不误伤无关视图。
        let _act2 = inbox.register(10, 11).unwrap();
        readers.0.lock().unwrap().cancel(Some(PULSE_PLUGIN));
        {
            let q = readers.0.lock().unwrap();
            assert_eq!(q.groups.len(), 1);
            assert!(matches!(q.groups[0].view, View::Activity));
        }

        // selection_changed 对 strata.disk 变更触发失效。
        let _dsk3 = inbox.register_disk(30, 20).unwrap();
        sessions.selection_changed(&[disk_plugin::PLUGIN.into()], &[]);
        assert!(!readers.0.lock().unwrap().groups.iter().any(|g| matches!(g.view, View::Disk)));
    }

    #[test]
    fn persistence_generations_and_invalidation_isolate_pure_dependency_graphs() {
        let mut sessions = ActivitySessions::default();
        let readers = sessions.open();
        let inbox = ActivityRequests(Arc::downgrade(&readers.0));
        let trace = r#"{"op":"trace","paths":["/bin/true"]}"#;

        let g0 = readers.graph_generation().unwrap();
        let s0 = readers.services_generation().unwrap();
        let st0 = readers.startup_generation().unwrap();
        let p0 = readers.persistence_generation().unwrap();

        let _pure_graph = inbox.register_dependencies(10, 11, trace).unwrap();
        let _svc_graph = inbox
            .register_dependencies_with_persistence(10, 11, trace, Some(20), None)
            .unwrap();
        let _svc_per = inbox.register_persistence(Some(20), None, 30, "all").unwrap();
        let _st_per = inbox.register_persistence(None, Some(21), 30, "startup").unwrap();

        // Services 变化仅递增 services_generation 并仅取消绑定 services 的组，不误伤纯依赖图或纯启动项视图。
        readers.0.lock().unwrap().cancel(Some(SERVICES_PLUGIN));
        assert_eq!(readers.graph_generation().unwrap(), g0);
        assert_eq!(readers.services_generation().unwrap(), s0 + 1);
        assert_eq!(readers.startup_generation().unwrap(), st0);
        assert_eq!(readers.persistence_generation().unwrap(), p0);
        {
            let q = readers.0.lock().unwrap();
            assert_eq!(q.groups.len(), 2);
            assert!(q.groups.iter().any(|g| matches!(
                g.view,
                View::Graph { services: None, startup: None, .. }
            )));
            assert!(q.groups.iter().any(|g| matches!(
                g.view,
                View::Persistence { services: None, startup: Some(21) }
            )));
        }

        // Process 变化不影响纯启动项持久化视图。
        readers.0.lock().unwrap().cancel(Some(crate::plugins::PROCESS_PLUGIN));
        assert_eq!(readers.graph_generation().unwrap(), g0 + 1);
        assert_eq!(readers.startup_generation().unwrap(), st0);
        assert_eq!(readers.persistence_generation().unwrap(), p0);
        {
            let q = readers.0.lock().unwrap();
            assert_eq!(q.groups.len(), 1);
            assert!(matches!(
                q.groups[0].view,
                View::Persistence { services: None, startup: Some(21) }
            ));
        }

        // Startup 变化仅递增 startup_generation 并取消绑定 startup 的组。
        readers.0.lock().unwrap().cancel(Some(STARTUP_PLUGIN));
        assert_eq!(readers.startup_generation().unwrap(), st0 + 1);
        assert!(readers.0.lock().unwrap().groups.is_empty());

        // 跨消费者配对：Persistence 封组时将共享同一 services PID 的 Graph 标记为 PairedPersistence。
        let per = inbox.register_persistence(Some(20), Some(21), 30, "all").unwrap();
        let dep = inbox
            .register_dependencies_with_persistence(10, 11, trace, Some(20), None)
            .unwrap();
        let (count, _) = readers
            .seal_with_persistence_pairing(&per, Some(20), Some(21), true)
            .unwrap();
        assert_eq!(count, 1);
        {
            let q = readers.0.lock().unwrap();
            let dep_group = q.groups.iter().find(|g| g.id == dep.id).unwrap();
            assert!(matches!(
                dep_group.state,
                State::PairedPersistence { leader, .. } if leader == per.id
            ));
        }
        drop(per);
        drop(dep);
    }
}
