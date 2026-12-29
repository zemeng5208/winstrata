//! 共享检索的按需快照。游标只确定排序位置，不能替代当前工作区和范围授权。

use std::io::{self, ErrorKind};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use winstrata_protocols::{Event, Id};

use super::{ObjectProfile, RelationGraph, SearchQuery, SearchResult, SearchScope, SearchView};
use crate::hybrid::{EventFilter, HistoryIndex, history_expired};
use crate::plugins::PendingPulse;
use crate::{Core, PluginHost, crypto, vault};

const IDLE: Duration = Duration::from_secs(300);

pub(crate) struct HistorySession {
    token: String,
    workspace: String,
    scope: SearchScope,
    query: SearchQuery,
    series: Option<String>,
    pending: Option<PendingPulse>,
    index: HistoryIndex,
    last_read: Instant,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryStep {
    First,
    Last,
    Previous(String),
    Next(String),
}

impl HistoryStep {
    fn edge(&self) -> (Option<&str>, bool) {
        match self {
            Self::First => (None, false),
            Self::Last => (None, true),
            Self::Previous(value) => (Some(value), true),
            Self::Next(value) => (Some(value), false),
        }
    }

    fn links<T: ToString>(
        &self,
        first: Option<T>,
        last: Option<T>,
        more: bool,
    ) -> (Option<String>, Option<String>) {
        let (edge, backwards) = self.edge();
        let (prev, next) = if backwards {
            (more, edge.is_some())
        } else {
            (edge.is_some(), more)
        };
        (
            first.filter(|_| prev).map(|v| v.to_string()),
            last.filter(|_| next).map(|v| v.to_string()),
        )
    }
}

#[derive(Debug, Serialize)]
pub struct HistoryPage {
    pub snapshot: String,
    pub commit: String,
    pub previous: Option<String>,
    pub next: Option<String>,
    pub result: SearchResult,
}

#[derive(Debug, Serialize)]
pub struct HistoryEvents {
    pub previous: Option<String>,
    pub next: Option<String>,
    pub events: Vec<Event>,
}

#[derive(Debug, Serialize)]
pub struct HistoryDetail {
    pub profile: ObjectProfile,
    pub graph: RelationGraph,
    pub history: HistoryEvents,
}

#[derive(Debug)]
pub struct PulseHistoryPage {
    pub snapshot: String,
    pub commit: u64,
    pub series: String,
    pub previous: Option<String>,
    pub next: Option<String>,
    pub points: Vec<crate::Point>,
    /// 与 points 逐项对应。仅表明打开快照时的状态。
    pub pending: Vec<bool>,
    pub pending_count: Option<usize>,
    pub gap: bool,
    pub blocked: bool,
}

impl Core {
    /// 同一工作区保留至多一次主动检索。新查询、显式释放、锁定、撤权或空闲到期后重开。
    pub fn open_history(&mut self, query: SearchQuery) -> io::Result<HistoryPage> {
        let start = Instant::now();
        let token = self.begin_history(query, None)?;
        self.read_page(&token, HistoryStep::First, start)
    }

    fn begin_history(&mut self, query: SearchQuery, series: Option<String>) -> io::Result<String> {
        self.history = None;
        query.range()?;
        let scope = SearchScope::current(self)?;
        let (_, config) = self.active(0)?;
        let index = HistoryIndex::capture(self.open_hybrid()?, series.as_deref())?;
        let mut nonce = [0; 16];
        crypto::random_bytes(&mut nonce)?;
        let token = format!("{:032x}", u128::from_be_bytes(nonce));
        self.history = Some(Box::new(HistorySession {
            token: token.clone(),
            workspace: config.workspace_id().to_owned(),
            scope,
            query,
            series,
            pending: None,
            index,
            last_read: Instant::now(),
        }));
        Ok(token)
    }

    /// 仅访问内置 Pulse 标量。沿用已提交的时序编码和个人工作区的读取边界。
    pub fn open_pulse_history(
        &mut self,
        name: &str,
        min_unix_ns: Option<i64>,
        max_unix_ns: Option<i64>,
        limit: usize,
    ) -> io::Result<PulseHistoryPage> {
        let token = self.begin_pulse(name, min_unix_ns, max_unix_ns, limit)?;
        self.pulse_history_page(&token, HistoryStep::Last)
    }

    fn begin_pulse(
        &mut self,
        name: &str,
        min_unix_ns: Option<i64>,
        max_unix_ns: Option<i64>,
        limit: usize,
    ) -> io::Result<String> {
        self.history = None;
        if !crate::plugins::PULSE_SERIES.contains(&name) || !(1..=4096).contains(&limit) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "invalid Pulse series or page size",
            ));
        }
        let query = SearchQuery {
            min_unix_ns,
            max_unix_ns,
            limit,
            ..SearchQuery::default()
        };
        self.begin_history(query, Some(format!("pulse.{name}")))
    }

    fn pulse_reader(&mut self, host: &mut PluginHost, pid: u32) -> io::Result<()> {
        if self.seal.is_some() || self.paused || self.run != crate::RunState::Live {
            return Err(history_expired());
        }
        let (user, config) = self.active(0)?;
        host.check_pulse_reader(pid, &user, config.workspace_id())
    }

    /// 在同一个已授权的采集进程中冻结一条序列。水位移动则重取一次，绝不混合两代。
    pub fn open_monitored_pulse_history(
        &mut self,
        host: &mut PluginHost,
        pid: u32,
        name: &str,
        min_unix_ns: Option<i64>,
        max_unix_ns: Option<i64>,
        limit: usize,
    ) -> io::Result<PulseHistoryPage> {
        self.history = None;
        if !(1..=50).contains(&limit) || !crate::plugins::PULSE_SERIES.contains(&name) {
            return Err(history_expired());
        }
        for attempt in 0..2 {
            self.pulse_reader(host, pid)?;
            let mark = host.pulse_mark(pid)?;
            let token = self.begin_pulse(name, min_unix_ns, max_unix_ns, limit)?;
            let state = self.history.as_mut().ok_or_else(history_expired)?;
            match host.capture_pulse_tail(pid, &token, name, mark, state.query.range()?) {
                Ok(tail) => state.pending = Some(tail),
                Err(e) => {
                    self.history = None;
                    if attempt == 0 && e.kind() == ErrorKind::WouldBlock {
                        continue;
                    }
                    return Err(e);
                }
            }
            return self.monitored_pulse_history_page(host, pid, &token, HistoryStep::Last);
        }
        Err(history_expired())
    }

    pub fn monitored_pulse_history_page(
        &mut self,
        host: &mut PluginHost,
        pid: u32,
        snapshot: &str,
        step: HistoryStep,
    ) -> io::Result<PulseHistoryPage> {
        self.pulse_reader(host, pid)?;
        let page = self.read_pulse_page(snapshot, step, Some((host, pid)))?;
        self.pulse_reader(host, pid)?;
        Ok(page)
    }

    pub fn release_pulse_view(&mut self, host: &mut PluginHost, snapshot: &str) -> bool {
        let source = self.history.as_ref().filter(|s| s.token == snapshot).and_then(|s| s.pending);
        if let Some(source) = source
            && self.pulse_reader(host, source.pid).is_ok()
        {
            host.close_pulse_tail(source.pid, snapshot);
        }
        self.close_history(snapshot)
    }

    pub fn pulse_history_page(
        &mut self,
        snapshot: &str,
        step: HistoryStep,
    ) -> io::Result<PulseHistoryPage> {
        self.read_pulse_page(snapshot, step, None)
    }

    fn read_pulse_page(
        &mut self,
        snapshot: &str,
        step: HistoryStep,
        monitor: Option<(&mut PluginHost, u32)>,
    ) -> io::Result<PulseHistoryPage> {
        let pending = self.history.as_ref().filter(|s| s.token == snapshot).and_then(|s| s.pending);
        if pending.map(|s| s.pid) != monitor.as_ref().map(|p| p.1) {
            return Err(history_expired());
        }
        self.read_snapshot(snapshot, |view, query, series| {
            let series = series.ok_or_else(history_expired)?;
            let (value, backwards) = step.edge();
            let edge = value
                .map(serde_json::from_str)
                .transpose()
                .map_err(|_| history_expired())?;
            let tail = match (pending, monitor) {
                (Some(source), Some((host, _))) => {
                    host.pulse_tail_page(source, snapshot, edge, backwards, query.limit)?
                }
                (None, None) => Vec::new(),
                _ => return Err(history_expired()),
            };
            let (items, more) = view.hybrid.metric_window(
                series, query.range()?, query.limit, edge, backwards, tail,
            )?;
            let (previous, next) = step.links(
                items.first().map(serde_json::to_string).transpose()?,
                items.last().map(serde_json::to_string).transpose()?,
                more,
            );
            Ok(PulseHistoryPage {
                snapshot: snapshot.to_owned(),
                commit: view.hybrid.commits(),
                series: series.to_owned(),
                previous,
                next,
                pending: items.iter().map(|p| p.is_pending()).collect(),
                pending_count: pending.map(|s| s.count),
                gap: pending.is_some_and(|s| s.gap),
                blocked: pending.is_some_and(|s| s.blocked),
                points: items.into_iter().map(|p| p.point()).collect(),
            })
        })
    }

    /// 翻页不重新打开和回放整个日志。第一页之后的普通追加只在刷新时可见。
    pub fn history_page(&mut self, snapshot: &str, step: HistoryStep) -> io::Result<HistoryPage> {
        self.read_page(snapshot, step, Instant::now())
    }

    fn read_page(
        &mut self,
        snapshot: &str,
        step: HistoryStep,
        start: Instant,
    ) -> io::Result<HistoryPage> {
        self.read_history(snapshot, |view, query| {
            let (edge, backwards) = step.edge();
            if edge.is_some_and(|id| Id::new(id).is_err()) {
                return Err(history_expired());
            }
            let (result, more) = view.search(query, edge, backwards, start)?;
            let (previous, next) = step.links(
                result.hits.first().map(|hit| &hit.id),
                result.hits.last().map(|hit| &hit.id),
                more,
            );
            Ok(HistoryPage {
                snapshot: snapshot.to_owned(),
                commit: view.hybrid.commits().to_string(),
                previous,
                next,
                result,
            })
        })
    }

    /// 画像、关系与最后一页事件使用同一批已提交证据。
    pub fn history_detail(&mut self, snapshot: &str, id: &str) -> io::Result<HistoryDetail> {
        self.read_history(snapshot, |view, query| {
            let profile = view
                .profile(id, Instant::now())?
                .ok_or_else(missing_object)?;
            let graph = view.graph(id, 2, Instant::now())?;
            let history = view.events(EventFilter::Subject(id), query, HistoryStep::Last)?;
            Ok(HistoryDetail {
                profile,
                graph,
                history,
            })
        })
    }

    pub fn history_events(
        &mut self,
        snapshot: &str,
        id: &str,
        step: HistoryStep,
    ) -> io::Result<HistoryEvents> {
        self.read_history(snapshot, |view, query| {
            view.authorized(id)?.ok_or_else(missing_object)?;
            view.events(EventFilter::Subject(id), query, step)
        })
    }

    /// 缺口不属于某个对象。只读取明确记录的缺口，按检索中的事件时间和来源筛选。
    pub fn history_gaps(&mut self, snapshot: &str, step: HistoryStep) -> io::Result<HistoryEvents> {
        self.read_history(snapshot, |view, query| {
            view.events(EventFilter::Gaps(&query.sources), query, step)
        })
    }

    /// 旧页面的延迟释放不会关闭后续查询。
    pub fn close_history(&mut self, snapshot: &str) -> bool {
        if self.history.as_ref().is_some_and(|s| s.token == snapshot) {
            self.history = None;
            true
        } else {
            false
        }
    }

    pub(crate) fn expire_history(&mut self) {
        if self.history.as_ref().is_some_and(|s| {
            s.last_read.elapsed() >= IDLE || self.seal.as_ref().is_some_and(vault::Seal::is_locked)
        }) {
            self.history = None;
        }
    }

    // 桌面状态轮询只需要模式标记。复用未发生结构化写入的索引，不延长检索或保险库的空闲期限。
    pub(crate) fn current_history_objects<T>(
        &mut self,
        read: impl FnOnce(&crate::Hybrid) -> io::Result<T>,
    ) -> io::Result<Option<T>> {
        self.expire_history();
        if self
            .history
            .as_ref()
            .is_none_or(|s| !s.index.objects_current())
        {
            return Ok(None);
        }
        let (user, config) = self.active(0)?;
        let Some(mut state) = self.history.take() else {
            return Ok(None);
        };
        if state.workspace != config.workspace_id() {
            return Ok(None);
        }
        let mut seal = self.seal.clone();
        if let Some(ref mut key) = seal {
            key.refresh_idle = false;
        }
        let value = match state.index.read(user, seal, read) {
            Ok(value) => value,
            Err(e) if e.kind() == ErrorKind::InvalidInput => return Ok(None),
            Err(e) => return Err(e),
        };
        // 读取期间写入者可能替换过标记。此时沿用原方法读最新提交。
        let current = state.index.objects_current();
        self.history = Some(state);
        Ok(current.then_some(value))
    }

    fn read_history<T>(
        &mut self,
        snapshot: &str,
        read: impl FnOnce(&SearchView<'_>, &SearchQuery) -> io::Result<T>,
    ) -> io::Result<T> {
        self.read_snapshot(snapshot, |view, query, series| {
            if series.is_some() {
                return Err(history_expired());
            }
            read(view, query)
        })
    }

    fn read_snapshot<T>(
        &mut self,
        snapshot: &str,
        read: impl FnOnce(&SearchView<'_>, &SearchQuery, Option<&str>) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.seal.as_ref().is_some_and(vault::Seal::is_locked) {
            self.history = None;
            return Err(vault::locked_error());
        }
        self.expire_history();
        if self.history.as_ref().is_none_or(|s| s.token != snapshot) {
            return Err(history_expired());
        }
        let mut state = self.history.take().ok_or_else(history_expired)?;
        let (user, config) = self.active(0)?;
        if config.workspace_id() != state.workspace || state.scope != SearchScope::current(self)? {
            return Err(history_expired());
        }
        let answer = state.index.read(user, self.seal.clone(), |hybrid| {
            read(
                &SearchView {
                    hybrid,
                    scope: &state.scope,
                },
                &state.query,
                state.series.as_deref(),
            )
        })?;
        if state.scope != SearchScope::current(self)? {
            return Err(history_expired());
        }
        state.last_read = Instant::now();
        self.history = Some(state);
        Ok(answer)
    }
}

fn missing_object() -> io::Error {
    io::Error::new(ErrorKind::NotFound, "object not found")
}

impl SearchView<'_> {
    fn events(
        &self,
        filter: EventFilter<'_>,
        query: &SearchQuery,
        step: HistoryStep,
    ) -> io::Result<HistoryEvents> {
        let (start, end) = query.range()?;
        let (edge, backwards) = step.edge();
        let position = edge
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| history_expired())?;
        let page =
            self.hybrid
                .event_window(start, end, query.page_size(), filter, position, backwards)?;
        // 纳秒和序号以字符串内的精确整数传递，浏览器不解析游标。
        let (previous, next) = step.links(
            page.first
                .map(|key| serde_json::to_string(&key))
                .transpose()?,
            page.last
                .map(|key| serde_json::to_string(&key))
                .transpose()?,
            page.more,
        );
        Ok(HistoryEvents {
            previous,
            next,
            events: page.events,
        })
    }
}
