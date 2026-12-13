use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use winstrata_kernel::DriverHost;

use crate::session::Session;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
use windows as platform;

pub(crate) use platform::Connection;

const IO_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Privilege {
    WindowsElevated,
    WindowsOrdinary,
    NotWindows,
}

impl Privilege {
    pub const fn can_manage_drivers(self) -> bool {
        matches!(self, Self::WindowsElevated)
    }
}

pub struct Endpoint {
    address: String,
    owned_file: Option<PathBuf>,
    owned_dir: Option<PathBuf>,
}

impl Endpoint {
    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn unique() -> io::Result<Self> {
        platform::unique_endpoint()
    }

    pub fn user_default() -> io::Result<Self> {
        platform::user_endpoint()
    }

    pub(crate) fn cleanup(&mut self) {
        if let Some(file) = self.owned_file.take() {
            let _ = std::fs::remove_file(file);
        }
        if let Some(dir) = self.owned_dir.take() {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

pub fn current_user() -> io::Result<String> {
    platform::current_user()
}

pub fn current_privilege() -> io::Result<Privilege> {
    platform::current_privilege()
}

impl Endpoint {
    pub(crate) fn anonymous(&self) -> Self {
        Self {
            address: self.address.clone(),
            owned_file: None,
            owned_dir: None,
        }
    }
}

#[cfg(test)]
pub(crate) fn connect(endpoint: &Endpoint) -> io::Result<Connection> {
    connect_for(endpoint, false)
}

pub(crate) fn connect_for(endpoint: &Endpoint, gui: bool) -> io::Result<Connection> {
    platform::connect(&endpoint.address, gui)
}

pub(crate) fn serve<H>(
    endpoint: &Endpoint,
    session: Session<H>,
    stop: Arc<AtomicBool>,
) -> io::Result<JoinHandle<()>>
where
    H: DriverHost + Send + 'static,
{
    platform::serve(&endpoint.address, session, stop)
}

pub(crate) fn next_name(prefix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let number = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{number}", std::process::id())
}

// 一个帧共用同一截止时间。分片到达不能延长等待，退出时也不再接受新请求。
struct FrameIo<'a> {
    stream: &'a mut Connection,
    stop: &'a AtomicBool,
    deadline: Instant,
}

impl<'a> FrameIo<'a> {
    fn new(stream: &'a mut Connection, stop: &'a AtomicBool) -> Self {
        Self {
            stream,
            stop,
            deadline: Instant::now() + IO_TIMEOUT,
        }
    }
}

fn wait_ms(stop: Option<&AtomicBool>, deadline: Instant) -> io::Result<u32> {
    if stop.is_some_and(|s| s.load(Ordering::Acquire)) {
        return Err(io::ErrorKind::ConnectionAborted.into());
    }
    let left = deadline
        .checked_duration_since(Instant::now())
        .ok_or(io::ErrorKind::TimedOut)?;
    let interval = if stop.is_some() {
        left.min(Duration::from_millis(100))
    } else {
        left
    };
    Ok(interval.as_millis().max(1) as u32)
}

fn conversation<H: DriverHost>(
    mut stream: Connection,
    session: &mut Session<H>,
    peer: &str,
    stop: &AtomicBool,
) {
    use crate::protocol::{read_frame, write_frame};
    while !stop.load(Ordering::Acquire) {
        let Ok(input) = read_frame(&mut FrameIo::new(&mut stream, stop)) else {
            return;
        };
        if stop.load(Ordering::Acquire) {
            return;
        }
        let output = crate::session::dispatch(session, peer, &input);
        if write_frame(&mut FrameIo::new(&mut stream, stop), &output).is_err() {
            return;
        }
    }
}
