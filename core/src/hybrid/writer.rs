//! 同一进程内按锁文件身份排队。只有队首尝试操作系统锁，其他工作区互不阻塞。

use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::{self, ErrorKind};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::{Anchor, WRITER_LOCK, files};

type Key = (u64, u128);
type Queue = VecDeque<Arc<Condvar>>;
static QUEUES: Mutex<BTreeMap<Key, Queue>> = Mutex::new(BTreeMap::new());

pub(crate) struct Writer {
    // 字段按声明顺序释放，先关闭文件、释放跨进程锁，再通知下一位。
    _file: File,
    _turn: Turn,
}

struct Turn {
    key: Key,
    ready: Arc<Condvar>,
}

impl Turn {
    fn join(key: Key) -> Self {
        let ready = Arc::new(Condvar::new());
        let mut queues = QUEUES.lock().unwrap_or_else(|e| e.into_inner());
        queues.entry(key).or_default().push_back(ready.clone());
        Self { key, ready }
    }

    fn wait(&self, deadline: Instant) -> io::Result<()> {
        let mut queues = QUEUES.lock().unwrap_or_else(|e| e.into_inner());
        while !Arc::ptr_eq(&queues[&self.key][0], &self.ready) {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or(ErrorKind::WouldBlock)?;
            (queues, _) = self
                .ready
                .wait_timeout(queues, remaining)
                .unwrap_or_else(|e| e.into_inner());
        }
        Ok(())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut queues = QUEUES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(queue) = queues.get_mut(&self.key) {
            let first = queue.front().is_some_and(|v| Arc::ptr_eq(v, &self.ready));
            queue.retain(|v| !Arc::ptr_eq(v, &self.ready));
            if queue.is_empty() {
                queues.remove(&self.key);
            } else if first {
                queue[0].notify_one();
            }
        }
    }
}

pub(crate) fn writer_lock(user: &Anchor) -> io::Result<Writer> {
    let started = Instant::now(); let deadline = Instant::now() + Duration::from_secs(2);
    let file = files::open_lock(user, WRITER_LOCK)?;
    let turn = Turn::join(crate::file_identity(&file)?.0);
    turn.wait(deadline)?;
    loop {
        match file.try_lock().map_err(io::Error::from) {
            Ok(()) => {
                super::WAIT.fetch_add(started.elapsed().as_nanos() as u64, super::Order); super::LOCKS.fetch_add(1,super::Order); super::rekey::resume(user)?;
                return Ok(Writer {
                    _file: file,
                    _turn: turn,
                });
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_waiter_precedes_reentry_and_cancelled_turns_leave_no_queue() {
        let key = (u64::MAX, 1);
        let current = Turn::join(key);
        let cancelled = Turn::join(key);
        let next = Turn::join(key);
        let independent = Turn::join((u64::MAX, 2));
        independent.wait(Instant::now()).unwrap();
        assert_eq!(
            cancelled.wait(Instant::now()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        drop(cancelled);
        drop(current);
        let reentry = Turn::join(key);
        assert_eq!(
            reentry.wait(Instant::now()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        next.wait(Instant::now()).unwrap();
        drop(next);
        reentry.wait(Instant::now()).unwrap();
        drop(reentry);
        assert!(!QUEUES.lock().unwrap().contains_key(&key));
    }
}
