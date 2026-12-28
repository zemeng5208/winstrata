//! 原生采样线程的暂停与恢复。与 Pulse 一样，写完本次检查点才确认暂停。
//! 仅供 Process、Services 和 Startup 复用。控制通道只作唤醒，每位读者单独接收快照。
use std::io;
use std::sync::{Arc, Mutex, Weak};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

pub(super) struct SetPaused(bool, SyncSender<()>);

type Reply<T> = SyncSender<(u64, T)>;

struct Waiting<T> {
    reply: Reply<T>,
    after: Option<i64>,
    ticket: Arc<()>,
}

// 只有一个等待位置，不缓存已完成的快照。普通读取仍在开始枚举前取走。
pub(super) struct Readers<T>(Mutex<Option<Waiting<T>>>);

impl<T> Default for Readers<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> Readers<T> {
    fn register(
        &self,
        control: &Control,
        join_active: bool,
        reply: Reply<T>,
    ) -> Result<Weak<()>, &'static str> {
        let mut slot = self.0.lock().map_err(|_| "unavailable")?;
        if slot.is_some() {
            return Err("busy");
        }
        // 模块、服务和启动项可加入登记后完成的实测。时间不可用时仍等下一轮。
        let after = if join_active {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .ok().and_then(|d| i64::try_from(d.as_nanos()).ok())
        } else {
            None
        };
        let ticket = Arc::new(());
        let read = Arc::downgrade(&ticket);
        *slot = Some(Waiting { reply, after, ticket });
        // 唤醒只提前原线程的下一轮，不改变本次请求可领取的快照。
        control.notify(None, read.clone());
        Ok(read)
    }

    pub(super) fn request(&self, control: &Control, join_active: bool) -> Result<(u64, T), &'static str> {
        let (reply, result) = mpsc::sync_channel(1);
        let read = self.register(control, join_active, reply)?;
        result.recv_timeout(Duration::from_secs(2)).map_err(|_| {
            // 超时只撤销自己的等候，不能误删已接手后的新请求。
            if let Ok(mut slot) = self.0.lock() {
                slot.take_if(|reader| read.ptr_eq(&Arc::downgrade(&reader.ticket)));
            }
            "unavailable"
        })
    }

    pub(super) fn take(&self, completed: Option<i64>) -> Option<Reply<T>> {
        self.0.lock().ok()?.take_if(|reader| {
            completed.is_none_or(|end| reader.after.is_some_and(|start| start < end))
        }).map(|reader| reader.reply)
    }

    pub(super) fn sample(
        &self,
        capture: impl FnOnce() -> io::Result<T>,
        completed: impl FnOnce(&T) -> i64,
    ) -> io::Result<(T, Option<Reply<T>>)> {
        let waiting = self.take(None);
        let snapshot = capture()?;
        // 在跟踪、检查点和投递前关闭本轮。
        let reader = waiting.or_else(|| self.take(Some(completed(&snapshot))));
        Ok((snapshot, reader))
    }

    #[cfg(test)]
    pub(super) fn assert_join_rules(join_active: bool) {
        let readers = Self::default();
        let (control, _worker) = channel();
        for (after, joins) in [(None, false), (Some(11), false), (Some(10), false), (Some(9), true)] {
            let (reply, _result) = mpsc::sync_channel(1);
            *readers.0.lock().unwrap() = Some(Waiting { reply, after, ticket: Arc::new(()) });
            assert!(matches!(readers.request(&control, join_active), Err("busy")));
            assert_eq!(readers.take(Some(10)).is_some(), joins);
            assert_eq!(readers.take(None).is_some(), !joins);
            assert!(readers.take(None).is_none());
        }
    }
}

// 通道只作唤醒。暂停始终优先，一次最多挂起一条控制命令。
// 读取方在采样线程接手请求后立即释放凭据，过期的唤醒不再触发采样。
#[derive(Default)]
struct Pending {
    change: Option<SetPaused>,
    read: Weak<()>,
}

pub struct Control {
    signal: Option<SyncSender<()>>,
    pending: Arc<Mutex<Pending>>,
}

pub struct Worker {
    commands: Receiver<()>,
    pending: Arc<Mutex<Pending>>,
    started: Option<Instant>,
    paused: bool,
}

pub fn channel() -> (Control, Worker) {
    let (send, commands) = mpsc::sync_channel(1);
    let pending = Arc::new(Mutex::new(Pending::default()));
    let worker = Worker { commands, pending: Arc::clone(&pending), started: None, paused: false };
    (Control { signal: Some(send), pending }, worker)
}

impl Control {
    pub(super) fn notify(&self, change: Option<SetPaused>, read: Weak<()>) -> bool {
        let Some(signal) = &self.signal else { return false };
        let Ok(mut slot) = self.pending.lock() else { return false };
        if slot.change.is_some() {
            return false;
        }
        *slot = Pending { change, read };
        // 通道中尚有信号时，接收方同样会看到更新后的请求。
        !matches!(signal.try_send(()), Err(mpsc::TrySendError::Disconnected(())))
    }

    pub fn set_paused(&self, paused: bool) -> bool {
        // 沿用 Pulse 的确认预算，在宿主既有的 3 秒期限前返回。
        let (ack, reply) = mpsc::sync_channel(0);
        self.notify(Some(SetPaused(paused, ack)), Weak::new())
            && reply.recv_timeout(Duration::from_millis(2600)).is_ok()
    }

    pub fn stop(&mut self) {
        // 即使上条命令超时仍在队列里，关闭唯一发送端也无需等待队列腾空。
        self.signal.take();
    }
}

impl Worker {
    #[cfg(test)]
    pub(super) fn has_pending_read(&self) -> bool {
        self.pending.lock().unwrap().read.upgrade().is_some()
    }

    fn next_read(&self, due: Instant, interval: Duration, read: Weak<()>) -> Instant {
        if !self.paused && read.upgrade().is_some() && let Some(start) = self.started {
            // 只提前下一轮，连续点击也不能让两次采样的开始间隔低于正常周期。
            return due.min(start + interval);
        }
        due
    }

    /// 首次直接采样。常规间隔从上次工作结束算起，暂停时阻塞等候控制消息。
    pub fn next(
        &mut self,
        interval: Duration,
        mut checkpoint: impl FnMut() -> io::Result<()>,
    ) -> io::Result<bool> {
        let mut due = Instant::now();
        if self.started.is_some() {
            due += interval;
        }
        loop {
            if self.paused {
                if self.commands.recv().is_err() {
                    return Ok(false);
                }
            } else {
                match self.commands.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(()) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return Ok(false),
                }
            }
            let Pending { change, read } = {
                let Ok(mut slot) = self.pending.lock() else { return Ok(false) };
                std::mem::take(&mut *slot)
            };
            let Some(SetPaused(paused, ack)) = change else {
                due = self.next_read(due, interval, read);
                continue;
            };
            if paused && !self.paused {
                checkpoint()?;
            }
            // 对端已超时就维持原状态。重复确认不触发采样，也不重复写盘。
            if ack.send(()).is_ok() && self.paused != paused {
                self.paused = paused;
                if !paused {
                    break;
                }
            }
        }
        self.started = Some(Instant::now());
        Ok(true)
    }
}

/// 市场实时视图只保留成功采样数和最近一次来源状态，不把明细写入兼容文件。
#[derive(Default)]
pub struct Progress(Mutex<(u64, &'static str)>);

impl Progress {
    pub fn observe(
        &self,
        mut worker: Worker,
        interval: Duration,
        mut capture_partial: impl FnMut() -> io::Result<bool>,
    ) {
        while matches!(worker.next(interval, || Ok(())), Ok(true)) {
            let sample = capture_partial();
            let Ok(mut state) = self.0.lock() else { break };
            state.1 = match sample {
                Ok(partial) => {
                    state.0 += 1;
                    if partial { "partial" } else { "ok" }
                }
                Err(_) => "unavailable",
            };
        }
    }

    pub fn status(&self) -> String {
        let (samples, quality) = self.0.lock()
            .map(|state| *state)
            .unwrap_or((0, "unavailable"));
        let quality = if quality.is_empty() { "waiting" } else { quality };
        format!("samples={samples} quality={quality}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_read_wakes_the_worker_but_cannot_take_an_in_flight_scan() {
        let readers = Readers::<()>::default();
        let (control, worker) = channel();
        let (reply, _result) = mpsc::sync_channel(1);
        let ticket = readers.register(&control, false, reply).unwrap();
        assert!(worker.has_pending_read());
        assert!(readers.take(Some(i64::MAX)).is_none());
        assert!(worker.has_pending_read());
        assert!(readers.take(None).is_some());
        assert!(!worker.has_pending_read());
        assert!(ticket.upgrade().is_none());
        assert!(readers.take(None).is_none());
    }

    #[test]
    fn pending_reads_respect_the_interval_pause_and_cancellation() {
        let (_, mut worker) = channel();
        let start = Instant::now();
        let interval = Duration::from_millis(200);
        let earliest = start + interval;
        let due = earliest + Duration::from_millis(80);
        let ticket = Arc::new(());
        let read = Arc::downgrade(&ticket);
        assert_eq!(worker.next_read(due, interval, read.clone()), due);
        worker.started = Some(start);
        assert_eq!(worker.next_read(due, interval, read.clone()), earliest);
        assert_eq!(worker.next_read(earliest, interval, read.clone()), earliest);
        worker.paused = true;
        assert_eq!(worker.next_read(due, interval, read.clone()), due);
        worker.paused = false;
        drop(ticket);
        assert_eq!(worker.next_read(due, interval, read), due);
    }

    #[test]
    fn a_pending_read_never_blocks_a_pause_or_replaces_its_acknowledgement() {
        let (control, mut worker) = channel();
        let ticket = Arc::new(());
        assert!(control.notify(None, Arc::downgrade(&ticket)));
        assert!(worker.has_pending_read());
        let (ack, wait) = mpsc::sync_channel(1);
        assert!(control.notify(Some(SetPaused(true, ack)), Weak::new()));
        assert!(!control.notify(None, Arc::downgrade(&ticket)));
        assert!(!worker.has_pending_read());
        let mut saved = 0;
        drop(control);
        assert!(!worker.next(Duration::ZERO, || {
            saved += 1;
            Ok(())
        }).unwrap());
        assert_eq!(saved, 1);
        wait.try_recv().unwrap();
        assert!(worker.paused);
    }

    #[test]
    fn shutdown_with_an_abandoned_request_does_not_wait_for_queue_space() {
        let (mut control, mut worker) = channel();
        let (ack, wait) = mpsc::sync_channel(0);
        drop(wait);
        assert!(control.notify(Some(SetPaused(true, ack)), Weak::new()));
        control.stop();
        control.stop();
        assert!(!control.set_paused(false));
        assert!(!worker.next(Duration::ZERO, || Ok(())).unwrap());
    }

    #[test]
    fn abandoned_pause_does_not_leave_the_worker_suspended() {
        let (control, mut worker) = channel();
        let (ack, wait) = mpsc::sync_channel(0);
        drop(wait);
        assert!(control.notify(Some(SetPaused(true, ack)), Weak::new()));
        let mut saved = false;
        assert!(worker.next(Duration::ZERO, || {
            saved = true;
            Ok(())
        }).unwrap());
        assert!(saved && !worker.paused);
    }
}
