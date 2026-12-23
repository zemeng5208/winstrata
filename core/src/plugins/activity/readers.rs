//! 一位宿主只服务当前用户和工作区。这里只合并固定字段、同一对实例的下一次采样。
//! 登记时不接触数据。进入原宿主串行边界后才核验并交付，不在登记锁内执行 IPC。

use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use super::{PluginError, PluginHost, SharedActivity, Subscription, check_time, denied};

const LIMIT: usize = 16;

#[derive(Default)]
pub(crate) struct ActivitySessions(Vec<Weak<Mutex<Queue>>>);

pub(crate) struct Readers(Arc<Mutex<Queue>>);

#[derive(Default)]
struct Queue {
    sequence: u64,
    closed: bool,
    groups: Vec<Group>,
}

struct Group {
    id: u64,
    providers: (u32, u32),
    opened: Instant,
    readers: usize,
    state: State,
}

enum State {
    Open,
    Sampling,
    Ready(Subscription, Arc<SharedActivity>),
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
        self.0.retain(|q| {
            let Some(queue) = q.upgrade() else { return false };
            queue.lock().unwrap_or_else(|e| e.into_inner()).groups.clear();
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
        if source_pid == 0 || apps_pid == 0 || source_pid == apps_pid {
            return Err(denied());
        }
        let owner = self.0.upgrade().ok_or_else(denied)?;
        let mut queue = owner.lock().map_err(|_| denied())?;
        if queue.closed { return Err(denied()); }
        queue.groups.retain(|g| check_time(g.opened).is_ok());
        if queue.groups.iter().map(|g| g.readers).sum::<usize>() >= LIMIT {
            return Err(limit());
        }
        let providers = (source_pid, apps_pid);
        let id = if let Some(g) = queue.groups.iter_mut()
            .find(|g| g.providers == providers && matches!(g.state, State::Open))
        {
            g.readers += 1;
            g.id
        } else {
            let id = queue.sequence.checked_add(1).ok_or_else(limit)?;
            queue.sequence = id;
            queue.groups.push(Group {
                id, providers, opened: Instant::now(), readers: 1, state: State::Open,
            });
            id
        };
        Ok(ActivityRequest { queue: self.0.clone(), id })
    }
}

impl Readers {
    pub(crate) fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).groups.clear();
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
        if matches!(id, super::PROCESS_PLUGIN | super::apps::PLUGIN) {
            self.activity_readers.clear();
        }
    }

    pub fn activity_requests(&self) -> ActivityRequests {
        ActivityRequests(Arc::downgrade(&self.activity_readers.0))
    }

    /// 第一位读者触发采集。其余读者各自复核权限后只能领取自己登记的那一份。
    pub fn deliver_activity(&mut self, request: ActivityRequest) -> Result<Arc<SharedActivity>, PluginError> {
        let (providers, opened) = self.activity_readers.access(&request, |g| Ok((g.providers, g.opened)))?;
        let access = self.activity_subscription().inspect_err(|_| self.activity_readers.clear())?;
        if providers != (access.source_pid, access.consumer_pid) { return Err(denied()); }
        let existing = self.activity_readers.access(&request, |g| match &g.state {
            State::Open => Ok(None),
            State::Ready(original, sample) if original == &access => Ok(Some(Arc::clone(sample))),
            State::Failed(code) => Err(PluginError::new(code, "shared activity failed")),
            _ => Err(denied()),
        })?;
        if let Some(sample) = existing { return Ok(sample); }
        let result = self.collect_activity(&access, opened, Some(&request));
        self.activity_readers.access(&request, |g| match result {
            Ok(sample) if matches!(g.state, State::Sampling) => {
                let sample = Arc::new(sample);
                g.state = State::Ready(access, Arc::clone(&sample));
                Ok(sample)
            }
            Ok(_) => Err(denied()),
            Err(error) => {
                g.state = State::Failed(error.code());
                Err(error)
            }
        })
    }
}
