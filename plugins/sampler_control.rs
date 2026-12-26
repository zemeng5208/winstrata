//! 原生采样线程的暂停与恢复。与 Pulse 一样，写完本次检查点才确认暂停。
//! 只编译进使用它的插件，不启动线程，不传输采样数据。
use std::io;
use std::sync::{Arc, Mutex, Weak};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

pub(super) struct SetPaused(bool, SyncSender<()>);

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
