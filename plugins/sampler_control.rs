//! 原生采样线程的暂停与恢复。与 Pulse 一样，写完本次检查点才确认暂停。
//! 只编译进使用它的插件，不启动线程，不传输采样数据。
use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

enum Command {
    SetPaused(bool, SyncSender<()>),
    Stop,
}

pub struct Control(SyncSender<Command>);

pub struct Worker {
    commands: Receiver<Command>,
    delay: Duration,
    paused: bool,
}

pub fn channel() -> (Control, Worker) {
    let (send, commands) = mpsc::sync_channel(1);
    let worker = Worker { commands, delay: Duration::ZERO, paused: false };
    (Control(send), worker)
}

impl Control {
    pub fn set_paused(&self, paused: bool) -> bool {
        // 沿用 Pulse 的确认预算，在宿主既有的 3 秒期限前返回。
        let (ack, reply) = mpsc::sync_channel(0);
        self.0.try_send(Command::SetPaused(paused, ack)).is_ok()
            && reply.recv_timeout(Duration::from_millis(2600)).is_ok()
    }

    pub fn stop(&self) {
        let _ = self.0.send(Command::Stop);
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
            let command = if self.paused {
                self.commands.recv().unwrap_or(Command::Stop)
            } else {
                match self.commands.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => return Ok(true),
                    Err(RecvTimeoutError::Disconnected) => return Ok(false),
                }
            };
            match command {
                Command::Stop => return Ok(false),
                Command::SetPaused(paused, ack) => {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abandoned_pause_does_not_leave_the_worker_suspended() {
        let (control, mut worker) = channel();
        let (ack, wait) = mpsc::sync_channel(0);
        drop(wait);
        control.0.send(Command::SetPaused(true, ack)).unwrap();
        let mut saved = false;
        assert!(worker.next(Duration::ZERO, || {
            saved = true;
            Ok(())
        }).unwrap());
        assert!(saved && !worker.paused);
    }
}
