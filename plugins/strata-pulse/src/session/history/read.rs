//! 每个 Pulse 会话至多一个只读视图。查询拷贝一条实测序列，保存照常进行。
//! 分页端点使用与 Hybrid 相同的时间、值、位置顺序。相同值也保留每一次测量。

use super::{Pending, Point, SERIES_LIMIT};
use std::time::{Duration, Instant};

const IDLE: Duration = Duration::from_secs(300);
const PAGE: usize = 18;
const MAX_TAIL: usize = 2 * SERIES_LIMIT;

pub(super) struct View {
    token: String,
    points: Vec<Point>,
    touched: Instant,
}

type Capture = (String, String, u64, u64, u64, bool, i64, i64);
type Slice = (String, Option<(i64, i64, usize)>, bool, usize, usize);

impl Pending {
    pub(super) fn expire_read(&mut self, now: Instant) {
        if self.view.as_ref().is_some_and(|v| now.saturating_duration_since(v.touched) >= IDLE) {
            self.view = None;
        }
    }

    pub(super) fn read(&mut self, op: &str) -> Option<String> {
        self.expire_read(Instant::now());
        if let Some(text) = op.strip_prefix("capture/") {
            let (token, series, saved, uncertain, missed, blocked, start, end): Capture =
                serde_json::from_str(text).ok()?;
            if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit())
                || series.is_empty() || series.len() > 128
                || !series.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
                || start > end
            {
                return None;
            }
            // 固定磁盘索引前后的水位必须一致。兼容文件重试不代表新的测量。
            if (self.saved, self.uncertain.frames, self.missed.frames) != (saved, uncertain, missed)
                || (self.failures > 0) != blocked
            {
                return Some("changed".into());
            }
            self.view = None;
            let name = format!("pulse.{series}");
            let waiting = self.retry.as_ref().filter(|q| !q.compatibility_only)
                .and_then(|q| q.slot.as_ref());
            let buffered = waiting.into_iter().flat_map(|batch| batch.metric_chunks(&name))
                .flatten().chain(self.points.get(series.as_str()).into_iter().flatten());
            let in_range = buffered.filter(|p| (start..=end).contains(&p.unix_ns));
            let count = in_range.clone().take(MAX_TAIL + 1).count();
            if count > MAX_TAIL {
                return None;
            }
            let mut points = Vec::with_capacity(count);
            points.extend(in_range.copied());
            points.sort_unstable_by_key(|p| (p.unix_ns, p.value));
            self.view = Some(View { token, points, touched: Instant::now() });
            return Some(count.to_string());
        }
        if let Some(token) = op.strip_prefix("close/") {
            if self.view.as_ref().is_some_and(|v| v.token == token) {
                self.view = None;
                return Some("closed".into());
            }
            return None;
        }
        let (token, edge, backwards, skip, take): Slice =
            serde_json::from_str(op.strip_prefix("slice/")?).ok()?;
        let view = self.view.as_mut()?;
        if token != view.token || skip > 50 || !(1..=PAGE).contains(&take) {
            return None;
        }
        view.touched = Instant::now();
        let items = &view.points;
        // 同时同值时已提交先于待存。待存的序号从 1 开始，0 表示已提交。
        let split = edge.map(|bound| {
            let key = (bound.0, bound.1);
            let first = items.partition_point(|p| (p.unix_ns, p.value) < key);
            if bound.2 == 0 {
                return first;
            }
            let after = items.partition_point(|p| (p.unix_ns, p.value) <= key);
            // 正向从边界后开始，反向从边界前开始。异常游标也不能跨过相邻的值。
            (bound.2 - usize::from(backwards)).clamp(first, after)
        }).unwrap_or(if backwards { items.len() } else { 0 });
        let mut part = Vec::with_capacity(take);
        for i in skip..skip + take {
            let at = if backwards {
                let Some(index) = split.checked_sub(i + 1) else { break };
                index
            } else {
                split + i
            };
            let Some(p) = items.get(at) else { break };
            part.push((p.unix_ns, p.value, at + 1));
        }
        let text = serde_json::to_string(&part).ok()?;
        (text.len() <= 1024).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winstrata_core::Batch;
    use winstrata_protocols::Id;

    const TOKEN: &str = "123456789abcdef0123456789abcdef0";

    #[test]
    fn read_window_is_frozen_bounded_and_keeps_equal_points() {
        let mut buf = Pending::default();
        let low = i64::MIN;
        let high = i64::MAX;
        let point = |t, v| Point { unix_ns: t, value: v };
        let mut earlier = Batch::new();
        earlier.append_metrics(Id::new("pulse.x").unwrap(), vec![point(20, 1), point(20, 1)]).unwrap();
        buf.retry = Some(super::super::Submission {
            slot: Some(earlier), first_ns: 20, frames: 2, points: 2, allocated: 32,
            ordinal: 2, maxima: Default::default(), compatibility_only: false,
        });
        buf.points.insert("x", vec![point(30, 0), point(20, 2), point(10, high), point(20, 1)]);
        let open = format!("capture/{}", serde_json::json!([TOKEN,"x",0,0,0,false,10,25]));
        let slice = |key, edge: Option<(i64,i64,usize)>, reverse, limit| format!("slice/{}",
            serde_json::json!([key,edge,reverse,0,limit]));
        buf.failures = 1;
        assert_eq!(buf.read(&open).unwrap(), "changed");
        assert!(buf.view.is_none());
        buf.failures = 0;
        assert_eq!(buf.read(&open).unwrap(), "5");
        buf.points.clear();
        buf.retry = None;
        buf.saved += 6;
        assert_eq!(buf.read(&open).unwrap(), "changed");
        let mut get = |bound, backwards| {
            let raw = buf.read(&slice(TOKEN, bound, backwards, 18)).unwrap();
            serde_json::from_str::<Vec<(i64,i64,usize)>>(&raw).unwrap()
        };
        let rows = vec![(10,high,1), (20,1,2), (20,1,3), (20,1,4), (20,2,5)];
        assert_eq!(get(None, false), rows);
        assert_eq!(get(Some((20,1,0)), false), rows[1..]);
        assert_eq!(get(Some((20,1,0)), true), rows[..1]);
        assert_eq!(get(Some((20,1,3)), true), [rows[1], rows[0]]);
        assert_eq!(get(Some((20,1,3)), false), rows[3..]);
        assert!(buf.read(&slice("wrong",None,false,1)).is_none());
        assert!(buf.read(&slice(TOKEN,None,false,19)).is_none());
        assert!(buf.read("close/other").is_none());
        assert_eq!(buf.read(&format!("close/{TOKEN}")).unwrap(), "closed");
        assert!(buf.view.is_none());
        buf.points.insert("x", vec![point(high, low); SERIES_LIMIT]);
        let capture = format!("capture/{}", serde_json::json!([TOKEN,"x",6,0,0,false,low,high]));
        assert_eq!(buf.read(&capture).unwrap(), SERIES_LIMIT.to_string());
        let text = buf.read(&slice(TOKEN,None,true,18)).unwrap();
        assert!(text.len() <= 1024);
        let tail = serde_json::from_str::<Vec<(i64,i64,usize)>>(&text).unwrap();
        assert_eq!(tail.len(), 18);
        assert_eq!(tail[0], (high,low,SERIES_LIMIT));
        buf.expire_read(Instant::now() + IDLE);
        assert!(buf.view.is_none());
        assert!(buf.read(&slice(TOKEN,None,true,18)).is_none());
        assert!(buf.read(&capture).is_some());
        buf.release_cursor();
        assert!(buf.view.is_none());
    }
}
