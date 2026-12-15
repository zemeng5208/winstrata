//! 同一保险库会话内的指标写者可以复用已经验证过的前缀。
//! 只记录近期提交的日志帧（位置、长度和 CRC），不缓存载荷、明文或密钥。

use std::collections::{BTreeSet, VecDeque};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Mutex;

use super::{
    Anchor, CommitRec, DirectoryKey, HEADER_LEN, Hybrid, Index, JournalRevision, METRICS, Recovery,
    Replay, WaterCheck, decode_commit, directory_keys, journal_header, read_frames, reconcile_water,
    replay_prefix,
};

const MAX_FRAMES: usize = 16;
const MAX_FRAME_BYTES: usize = 4096;

struct Receipt {
    start: JournalRevision,
    dirs: [DirectoryKey; 6],
    frame: Box<[u8]>,
}

#[derive(Default)]
pub(crate) struct MetricJournal(Mutex<VecDeque<Receipt>>);

impl MetricJournal {
    pub(crate) fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    // 仅在持有工作区写锁且日志同步成功后记录。不能因缓存失败撤销已提交的数据。
    pub(super) fn publish(
        &self,
        start: JournalRevision,
        record: &CommitRec,
        frame: &[u8],
        dirs: &[Anchor; 6],
    ) {
        if frame.len() > MAX_FRAME_BYTES || !metric_append(record) {
            return self.clear();
        }
        let Ok(dirs) = directory_keys(dirs) else {
            return self.clear();
        };
        let mut recent = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if recent.back().is_some_and(|last| {
            last.dirs != dirs
                || last.start.file != start.file
                || last.start.bytes + last.frame.len() as u64 != start.bytes
        }) {
            recent.clear();
        }
        if recent.len() == MAX_FRAMES {
            recent.pop_front();
        }
        recent.push_back(Receipt {
            start,
            dirs,
            frame: frame.into(),
        });
    }

    fn matches(&self, start: JournalRevision, dirs: [DirectoryKey; 6], mut suffix: &[u8]) -> bool {
        let recent = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for receipt in recent.iter().skip_while(|item| item.start != start) {
            if receipt.dirs != dirs {
                return false;
            }
            let Some(rest) = suffix.strip_prefix(receipt.frame.as_ref()) else {
                return false;
            };
            suffix = rest;
        }
        suffix.is_empty()
    }
}

fn metric_append(record: &CommitRec) -> bool {
    !record.refs.is_empty()
        && record.refs.iter().all(|r| r.category == METRICS)
        && record.waters.iter().all(|w| w.0 == METRICS)
        && record.drops.is_empty()
        && record.dropped_objects.is_empty()
}

impl Hybrid {
    // 调用方已持写锁并核对保险库代次。任何缺口、外部写入或校验失败都回到完整恢复。
    pub(super) fn refresh_metrics(
        &mut self,
        journal: &mut File,
        revision: JournalRevision,
    ) -> io::Result<bool> {
        let (Some(seal), Some(start)) = (&self.seal, self.revision) else {
            return Ok(false);
        };
        let extra = revision.bytes.saturating_sub(start.bytes);
        if start.file != revision.file || extra == 0 || extra > (MAX_FRAMES * MAX_FRAME_BYTES) as u64
        {
            return Ok(false);
        }
        let mut header = [0; HEADER_LEN];
        journal.read_exact(&mut header)?;
        if header != journal_header(self.segment_bytes) {
            return Ok(false);
        }
        journal.seek(SeekFrom::Start(start.bytes))?;
        let mut suffix = vec![0; extra as usize];
        journal.read_exact(&mut suffix)?;
        if !seal
            .recent_metrics
            .matches(start, directory_keys(&self.dirs)?, &suffix)
        {
            return Ok(false);
        }

        let (frames, end) = read_frames(&suffix, 0);
        if end != suffix.len() {
            return Ok(false);
        }
        let mut records = Vec::with_capacity(frames.len());
        for (_, payload) in frames {
            let record = decode_commit(payload)?;
            if !metric_append(&record) {
                return Ok(false);
            }
            records.push(record);
        }
        // 沿用原回放路径验证提交序号、分段、CRC、认证解密、解压和测量值。
        // 临时索引只携带水位和新增指标。验证完毕前不修改旧索引或磁盘。
        let mut delta = replay_prefix(
            &self.dirs,
            &records,
            &BTreeSet::new(),
            Some(seal),
            Replay::Maintenance,
            Index {
                commit: self.index.commit,
                water: self.index.water.clone(),
                ..Index::default()
            },
        )?;
        delta.refresh_tails(&self.dirs)?;
        reconcile_water(&self.dirs, &delta, WaterCheck::Verify)?;

        for (series, mut spans) in delta.metrics {
            self.index.metrics.entry(series).or_default().append(&mut spans);
        }
        self.index.water = delta.water;
        self.index.tail = delta.tail;
        self.index.commit = delta.commit;
        self.revision = Some(revision);
        self.recovery = Recovery {
            commits: delta.commit,
            ..Recovery::default()
        };
        Ok(true)
    }
}
