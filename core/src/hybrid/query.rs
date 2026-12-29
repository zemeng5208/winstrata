//! 按提交位置读取共享索引。跨页只保留已验过的索引和目录身份，不持有密钥或句柄。

use std::collections::BinaryHeap;
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::ops::Bound::{Excluded, Unbounded};

use winstrata_protocols::Event;

use super::{
    DirectoryKey, EVENTS, HEADER_LEN, Hybrid, INDEXES, Index, JOURNAL, JournalRevision, Location,
    ObjectRecord, STRUCTURED, data_dirs, decode_commit, decode_object, directory_keys, format,
    input, invalid, open_existing, read_frames, writer_lock,
};
use crate::platform::Anchor;
use crate::vault::{self, Seal};

pub(crate) fn expired() -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, "history snapshot expired")
}

pub(crate) struct HistoryIndex {
    user: DirectoryKey,
    dirs: [DirectoryKey; 6],
    generation: Option<[u8; 12]>,
    checked: JournalRevision,
    checked_commit: u64,
    objects_changed: bool,
    segment_bytes: u32,
    index: Index,
}

impl HistoryIndex {
    pub(crate) fn capture(mut store: Hybrid, series: Option<&str>) -> io::Result<Self> {
        store.user_gate()?;
        // 桌面状态仍需对象索引。历史页只保留所选的一组指标，或事件与关系。
        let mut index = Index {
            commit: store.index.commit,
            objects: store.index.objects,
            ..Index::default()
        };
        if let Some(name) = series {
            if let Some(entry) = store.index.metrics.remove_entry(name) {
                index.metrics.insert(entry.0, entry.1);
            }
        } else {
            index.events = store.index.events;
            index.relations = store.index.relations;
        }
        Ok(Self {
            user: store.user.directory_key()?,
            dirs: directory_keys(&store.dirs)?,
            generation: store.seal.as_ref().map(Seal::generation),
            checked: store.revision.ok_or_else(expired)?,
            checked_commit: store.index.commit,
            objects_changed: false,
            segment_bytes: store.segment_bytes,
            index,
        })
    }

    // 状态轮询只需模式标记的位置。与分页共用同一套目录、代次、日志和删除校验，
    // 不保留事件、关系、指标、其他对象、文件句柄或密钥。
    pub(crate) fn capture_objects(store: Hybrid, prefix: &str) -> io::Result<Self> {
        let mut cursor = Self::capture(store, None)?;
        cursor.index.events.clear();
        cursor.index.relations.clear();
        cursor.index.objects.retain(|id, _| id.starts_with(prefix));
        Ok(cursor)
    }

    pub(crate) fn read<T>(
        &mut self,
        user: Anchor,
        seal: Option<Seal>,
        read: impl FnOnce(&Hybrid) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.user != user.directory_key()?
            || self.generation != seal.as_ref().map(Seal::generation)
        {
            return Err(expired());
        }
        let dirs = data_dirs(&user, false)?;
        if self.dirs != directory_keys(&dirs)? {
            return Err(expired());
        }
        let store = Hybrid {
            user,
            dirs,
            revision: None,
            segment_bytes: self.segment_bytes,
            index: std::mem::take(&mut self.index),
            recovery: Default::default(),
            seal,
            maintaining: false,
        };
        // 只在检查日志时取写锁。查询期间允许继续采集，返回前复核清理与锁定。
        self.check(&store)?;
        let result = read(&store)?;
        self.check(&store)?;
        self.index = store.index;
        Ok(result)
    }

    pub(crate) fn objects_current(&self) -> bool {
        !self.objects_changed
    }

    fn check(&mut self, store: &Hybrid) -> io::Result<()> {
        let _writer = writer_lock(&store.user)?;
        vault::check_generation(&store.user, store.seal.as_ref())?;
        store.user_gate()?;
        let mut journal =
            open_existing(&store.dirs[INDEXES as usize].io_path().join(JOURNAL), false)?;
        let revision = JournalRevision::read(&journal)?;
        if revision == self.checked {
            return Ok(());
        }
        // 只验证上次检查之后的提交头和引用。普通追加留到刷新后再看。
        // 日志换代、截断、回收分段或积压超过一帧上限时要求重开，不拼接两次查询。
        let delta = revision
            .bytes
            .checked_sub(self.checked.bytes)
            .ok_or_else(expired)?;
        if revision.file != self.checked.file || delta > (format::MAX_COMMIT + HEADER_LEN) as u64 {
            return Err(expired());
        }
        journal.seek(SeekFrom::Start(self.checked.bytes))?;
        let mut bytes = vec![0; delta as usize];
        journal.read_exact(&mut bytes)?;
        let (frames, end) = read_frames(&bytes, 0);
        if end != bytes.len() {
            return Err(expired());
        }
        for (_, payload) in frames {
            let record = decode_commit(payload)?;
            if self.checked_commit.checked_add(1) != Some(record.seq)
                || !record.drops.is_empty()
                || !record.dropped_objects.is_empty()
            {
                return Err(expired());
            }
            self.objects_changed |= record.refs.iter().any(|entry| entry.category == STRUCTURED);
            self.checked_commit = record.seq;
        }
        self.checked = revision;
        Ok(())
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub(crate) struct EventPosition(i64, u64, usize);

impl EventPosition {
    pub(crate) fn time(self) -> i64 {
        self.0
    }

    fn ordered(self, backwards: bool) -> Self {
        // 按位取反同时反转三个整数的顺序。i64::MIN 也能无溢出往返。
        if backwards {
            Self(!self.0, !self.1, !self.2)
        } else {
            self
        }
    }
}

pub(crate) enum EventFilter<'a> {
    All,
    Subject(&'a str),
    Gaps(&'a [String]),
}

pub(crate) struct EventWindow {
    pub events: Vec<Event>,
    pub first: Option<EventPosition>,
    pub last: Option<EventPosition>,
    pub more: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct IndexedEvent<'a> {
    pub subject: &'a str,
    pub device: &'a str,
    pub provider: &'a str,
    pub position: EventPosition,
    loc: Location,
}

pub(crate) struct QueryReader<'a> {
    store: &'a Hybrid,
    objects: Option<(u32, File)>,
    events: Option<(u32, File)>,
}

impl QueryReader<'_> {
    pub(super) fn event_at(&mut self, loc: Location) -> io::Result<Event> {
        let payload = self.store.read_framed_with(EVENTS, loc, &mut self.events)?;
        let text = std::str::from_utf8(&payload).map_err(|_| invalid("event is not UTF-8"))?;
        Event::from_json(text).map_err(|_| invalid("stored event is invalid"))
    }

    pub(crate) fn observation(&mut self, event: IndexedEvent<'_>) -> io::Result<Event> {
        self.event_at(event.loc)
    }

    pub(crate) fn object(&mut self, id: &str) -> io::Result<Option<ObjectRecord>> {
        let Some((kind, loc)) = self.store.index.objects.get(id) else {
            return Ok(None);
        };
        let payload = self
            .store
            .read_framed_with(STRUCTURED, *loc, &mut self.objects)?;
        let object = decode_object(&payload)?;
        if object.id.as_str() != id || object.kind.as_str() != kind {
            return Err(invalid("object record does not match the index"));
        }
        Ok(Some(object))
    }
}

impl Hybrid {
    pub(crate) fn query_reader(&self) -> QueryReader<'_> {
        QueryReader {
            store: self,
            objects: None,
            events: None,
        }
    }

    pub(crate) fn object_ids(
        &self,
        bound: Option<&str>,
        backwards: bool,
        limit: usize,
    ) -> Vec<&str> {
        let edge = bound.map_or(Unbounded, Excluded);
        let objects = &self.index.objects;
        if backwards {
            objects
                .range::<str, _>((Unbounded, edge))
                .rev()
                .take(limit)
                .map(|(id, _)| id.as_str())
                .collect()
        } else {
            objects
                .range::<str, _>((edge, Unbounded))
                .take(limit)
                .map(|(id, _)| id.as_str())
                .collect()
        }
    }

    pub(crate) fn observations<'a>(
        &'a self,
        first: &'a str,
        last: &'a str,
    ) -> impl Iterator<Item = IndexedEvent<'a>> {
        self.index.events.iter().enumerate().flat_map(
            move |(rank, ((device, provider, _), events))| {
                events.iter().filter_map(move |(&sequence, event)| {
                    let reference = event.subject.reference()?;
                    let subject = reference.id.as_str();
                    if !(first..=last).contains(&subject)
                        || self.index.objects.get(subject)?.0 != reference.kind.as_str()
                    {
                        return None;
                    }
                    Some(IndexedEvent {
                        subject,
                        device,
                        provider,
                        position: EventPosition(event.time, sequence, rank),
                        loc: event.loc,
                    })
                })
            },
        )
    }

    // 原有对象键没有设备字段。若不同设备同时引用同类型同标识对象，不能猜测归属。
    pub(crate) fn ambiguous_subject(&self, id: &str) -> bool {
        let events = &self.index.events;
        if events.first_key_value().map(|(k, _)| &k.0) == events.last_key_value().map(|(k, _)| &k.0)
        {
            return false;
        }
        let mut rows = self.observations(id, id);
        let Some(first) = rows.next() else {
            return false;
        };
        rows.any(|row| row.device != first.device)
    }

    // 跨来源同时间同序号沿用来源顺序。游标只在同一份索引内使用。
    pub(crate) fn event_window(
        &self,
        start_ns: i64,
        end_ns: i64,
        limit: usize,
        filter: EventFilter<'_>,
        bound: Option<EventPosition>,
        backwards: bool,
    ) -> io::Result<EventWindow> {
        self.user_gate()?;
        if start_ns > end_ns {
            return Err(input("event time range is reversed"));
        }
        let cap = limit.min(4096);
        let mut window = EventWindow {
            events: Vec::new(),
            first: None,
            last: None,
            more: false,
        };
        if cap == 0 {
            return Ok(window);
        }
        let subject_kind = match filter {
            EventFilter::Subject(id) => {
                if self.ambiguous_subject(id) {
                    return Ok(window);
                }
                self.index.objects.get(id).map(|(kind, _)| kind.as_str())
            }
            _ => None,
        };
        let bound = bound.map(|p| p.ordered(backwards));
        let mut earliest = BinaryHeap::new();
        for (rank, ((_, provider, _), map)) in self.index.events.iter().enumerate() {
            if let EventFilter::Gaps(sources) = &filter
                && !sources.is_empty()
                && !sources.iter().any(|s| s.eq_ignore_ascii_case(provider))
            {
                continue;
            }
            let mut consider = |(&seq, loc): (&u64, &super::EventLoc)| {
                let included = match filter {
                    EventFilter::All => true,
                    EventFilter::Subject(id) => loc.subject.reference().is_some_and(|r| {
                        r.id.as_str() == id && Some(r.kind.as_str()) == subject_kind
                    }),
                    EventFilter::Gaps(_) => matches!(loc.subject, super::EventSubject::Gap),
                };
                if !included || !(start_ns..=end_ns).contains(&loc.time) {
                    return;
                }
                let pos = EventPosition(loc.time, seq, rank).ordered(backwards);
                if bound.is_some_and(|edge| pos <= edge) {
                    return;
                }
                let key = (pos, loc.loc);
                if earliest.len() < cap {
                    earliest.push(key);
                } else {
                    window.more = true;
                    if let Some(mut last) = earliest.peek_mut()
                        && key < *last
                    {
                        *last = key;
                    }
                }
            };
            let reversed = map.first_key_value().map(|(_, e)| e.time)
                > map.last_key_value().map(|(_, e)| e.time);
            if reversed != backwards {
                map.iter().rev().for_each(&mut consider);
            } else {
                map.iter().for_each(&mut consider);
            }
        }
        let mut ordered = earliest.into_sorted_vec();
        if backwards {
            ordered.reverse();
        }
        window.first = ordered.first().map(|(p, _)| p.ordered(backwards));
        window.last = ordered.last().map(|(p, _)| p.ordered(backwards));
        let mut reader = self.query_reader();
        window.events = ordered
            .into_iter()
            .map(|(_, loc)| reader.event_at(loc))
            .collect::<io::Result<_>>()?;
        Ok(window)
    }
}

// 时间和值沿用 Hybrid::metrics 的顺序。同刻同值以稳定的分段、偏移和组内序号区分。
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub(crate) struct MetricPosition(i64, i64, u32, u64, usize);

impl MetricPosition {
    // 文件帧至少包含头部，不可能从 u64::MAX 开始。同时间同值的内存点排在磁盘点之后。
    pub(crate) fn pending(point: super::Point, position: usize) -> Self {
        Self(point.unix_ns, point.value, u32::MAX, u64::MAX, position)
    }

    pub(crate) fn is_pending(self) -> bool {
        self.2 == u32::MAX && self.3 == u64::MAX
    }

    pub(crate) fn tail_edge(self) -> (i64, i64, usize) {
        (self.0, self.1, if self.is_pending() { self.4 } else { 0 })
    }

    fn ordered(self, backwards: bool) -> Self {
        if backwards {
            Self(!self.0, !self.1, !self.2, !self.3, !self.4)
        } else {
            self
        }
    }

    pub(crate) fn point(self) -> super::Point {
        super::Point {
            unix_ns: self.0,
            value: self.1,
        }
    }
}

impl Hybrid {
    pub(crate) fn metric_window(
        &self,
        series: &str,
        range: (i64, i64),
        limit: usize,
        bound: Option<MetricPosition>,
        backwards: bool,
        pending: Vec<MetricPosition>,
    ) -> io::Result<(Vec<MetricPosition>, bool)> {
        self.user_gate()?;
        let spans = self.index.metrics.get(series).map(Vec::as_slice).unwrap_or_default();
        let edge = bound.map(|p| p.ordered(backwards));
        let cap = limit.min(4096);
        let mut current = None;
        // 多保留一个点判断是否还有下一页。乱序批次只按跨度排除，不能按文件顺序提前退出。
        if pending.len() > cap + 1 {
            return Err(invalid("pending page exceeds the page limit"));
        }
        let mut best = BinaryHeap::<MetricPosition>::new();
        for p in pending {
            let pos = p.ordered(backwards);
            if !p.is_pending() || !(range.0..=range.1).contains(&p.0)
                || edge.is_some_and(|limit| pos <= limit)
            {
                return Err(invalid("invalid pending point"));
            }
            best.push(pos);
        }
        for n in 0..spans.len() {
            let span = &spans[if backwards { spans.len() - n - 1 } else { n }];
            if span.end < range.0 || span.start > range.1 {
                continue;
            }
            let (lo, hi) = if backwards {
                (!span.end, !span.start)
            } else {
                (span.start, span.end)
            };
            if edge.is_some_and(|p| hi < p.0)
                || (best.len() > cap && best.peek().is_some_and(|p| lo > p.0))
            {
                continue;
            }
            let payload = self.read_framed_with(super::METRICS, span.loc, &mut current)?;
            let (name, points) = super::decode_metric(&payload)?;
            if name != series {
                return Err(invalid("metric does not match the index"));
            }
            for (i, (time, value)) in points.into_iter().enumerate() {
                if !(range.0..=range.1).contains(&time) {
                    continue;
                }
                let pos = MetricPosition(time, value, span.loc.segment, span.loc.offset, i)
                    .ordered(backwards);
                if edge.is_some_and(|p| pos <= p) {
                    continue;
                }
                if best.len() <= cap {
                    best.push(pos);
                } else if let Some(mut last) = best.peek_mut()
                    && pos < *last
                {
                    *last = pos;
                }
            }
        }
        let more = best.len() > cap;
        if more {
            best.pop();
        }
        let mut result = best.into_sorted_vec();
        if backwards {
            result.reverse();
            for point in &mut result {
                *point = point.ordered(true);
            }
        }
        Ok((result, more))
    }
}
