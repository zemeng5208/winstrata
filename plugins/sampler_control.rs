//! 原生采样线程的暂停与恢复。与 Pulse 一样，写完本次检查点才确认暂停。
//! 只编译进使用它的插件，不启动线程，不传输采样数据。
use std::io;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

struct SetPaused(bool, SyncSender<()>);

pub struct Control(Option<SyncSender<SetPaused>>);

pub struct Worker {
    commands: Receiver<SetPaused>,
    delay: Duration,
    paused: bool,
}

pub fn channel() -> (Control, Worker) {
    let (send, commands) = mpsc::sync_channel(1);
    let worker = Worker { commands, delay: Duration::ZERO, paused: false };
    (Control(Some(send)), worker)
}

impl Control {
    pub fn set_paused(&self, paused: bool) -> bool {
        // 沿用 Pulse 的确认预算，在宿主既有的 3 秒期限前返回。
        let (ack, reply) = mpsc::sync_channel(0);
        self.0.as_ref().is_some_and(|tx| tx.try_send(SetPaused(paused, ack)).is_ok())
            && reply.recv_timeout(Duration::from_millis(2600)).is_ok()
    }

    pub fn stop(&mut self) {
        // 即使上条命令超时仍在队列里，关闭唯一发送端也无需等待队列腾空。
        self.0.take();
    }
}

impl Worker {
    /// 首次直接采样。常规间隔从上次工作结束算起，暂停时阻塞等候控制消息。
    pub fn next(
        &mut self,
        interval: Duration,
        mut checkpoint: impl FnMut() -> io::Result<()>,
    ) -> io::Result<bool> {
        let due = Instant::now() + self.delay;
        self.delay = interval;
        loop {
            let SetPaused(paused, ack) = if self.paused {
                let Ok(command) = self.commands.recv() else {
                    return Ok(false);
                };
                command
            } else {
                match self.commands.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => return Ok(true),
                    Err(RecvTimeoutError::Disconnected) => return Ok(false),
                }
            };
            if paused && !self.paused {
                checkpoint()?;
            }
            // 对端已超时就维持原状态。重复确认不触发采样，也不重复写盘。
            if ack.send(()).is_ok() && self.paused != paused {
                self.paused = paused;
                if !paused {
                    return Ok(true);
                }
            }
        }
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
    fn shutdown_with_an_abandoned_request_does_not_wait_for_queue_space() {
        let (mut control, mut worker) = channel();
        let (ack, wait) = mpsc::sync_channel(0);
        drop(wait);
        control.0.as_ref().unwrap().send(SetPaused(true, ack)).unwrap();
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
        control.0.as_ref().unwrap().send(SetPaused(true, ack)).unwrap();
        let mut saved = false;
        assert!(worker.next(Duration::ZERO, || {
            saved = true;
            Ok(())
        }).unwrap());
        assert!(saved && !worker.paused);
    }
}
