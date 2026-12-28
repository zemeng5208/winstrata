//! 每个插件一个子进程。复用原生监督线程转发帧和按授权排空 Pulse 读数。

use std::io::{BufReader, ErrorKind};
use std::path::Path;
use std::process::{Child, Command, Stdio};

// 插件宿主和解释器探测都可能从 GUI 启动。保留进程的原有标准流设置。
pub(super) fn background_command(program: &Path) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}

// 原生插件进程全程仅通过显式管道与宿主通信，不需要控制台会话。
// Windows 使用 DETACHED_PROCESS 而非 CREATE_NO_WINDOW，避免为每个常驻插件额外派生无头 conhost.exe。
#[cfg(windows)]
fn detached_command(program: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::DETACHED_PROCESS;
    let mut command = Command::new(program);
    command.creation_flags(DETACHED_PROCESS);
    command
}

#[cfg(not(windows))]
fn detached_command(program: &Path) -> Command {
    Command::new(program)
}

pub(super) fn native_command(runtime: &Path, manifest: &Path, state: &Path) -> Command {
    let mut command = detached_command(runtime);
    command
        .arg("--manifest")
        .arg(manifest)
        .arg("--state")
        .arg(state)
        .current_dir(state)
        .stderr(Stdio::inherit());
    // 绝对路径启动，不继承调用方环境，避免把其他插件的路径传进进程。
    // Windows 进程仍需要系统环境才能完成加载。
    #[cfg(unix)]
    command.env_clear();
    command
}
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use winstrata_protocols::{PluginFrame, PluginVersion, read_plugin_frame, write_plugin_frame};

use super::PluginError;
use super::pulse::{Progress, PulseArchiveStatus, Sink};

const EXCHANGE_WAIT: Duration = Duration::from_secs(3);

enum Job {
    Frame {
        body: String,
        reply: std::sync::mpsc::Sender<std::io::Result<String>>,
    },
    Archive {
        sink: Option<Box<Sink>>,
        reply: std::sync::mpsc::SyncSender<std::io::Result<()>>,
    },
}

pub(super) trait Reap: Send {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> std::io::Result<Option<i32>>;
    fn kill(&mut self);
    fn wait(&mut self) -> std::io::Result<i32>;
}

struct StdProc(Child);

impl Reap for StdProc {
    fn id(&self) -> u32 {
        self.0.id()
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.0.try_wait()?.map(|status| status.code().unwrap_or(1)))
    }

    fn kill(&mut self) {
        let _ = self.0.kill();
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.0.wait()?.code().unwrap_or(1))
    }
}

pub(super) struct Live {
    proc: Box<dyn Reap>,
    jobs: std::sync::mpsc::Sender<Job>,
    pub(super) progress: Option<Progress>,
    thread: Option<JoinHandle<()>>,
    pub(super) version: PluginVersion,
    pub(super) subscriptions: Vec<crate::bus::Subscription>,
    pub(super) sequence: u64,
    pub(super) paused: bool,
    pub(super) view_only: bool,
}

impl Live {
    pub(super) fn spawn(mut command: Command, version: PluginVersion) -> Result<Self, PluginError> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            PluginError::new(
                "runtime_missing",
                format!("plugin runtime did not start: {error}"),
            )
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| PluginError::new("runtime_missing", "plugin runtime has no stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PluginError::new("runtime_missing", "plugin runtime has no stdout"))?;
        Self::from_pipes(Box::new(StdProc(child)), stdin, stdout, version)
    }

    pub(super) fn from_pipes(
        proc: Box<dyn Reap>,
        stdin: impl std::io::Write + Send + 'static,
        stdout: impl std::io::Read + Send + 'static,
        version: PluginVersion,
    ) -> Result<Self, PluginError> {
        let (jobs, incoming) = std::sync::mpsc::channel();
        let thread = thread::Builder::new()
            .name("ws-plugin".to_owned())
            .spawn(move || supervise(stdin, BufReader::new(stdout), incoming))
            .map_err(|error| PluginError::new("runtime_missing", error.to_string()))?;
        Ok(Self {
            proc,
            jobs,
            thread: Some(thread),
            progress: None,
            version,
            subscriptions: Vec::new(),
            sequence: 0,
            paused: false,
            view_only: false,
        })
    }

    pub(super) fn pid(&self) -> u32 {
        self.proc.id()
    }

    pub(super) fn exchange(&mut self, frame: &PluginFrame) -> Result<PluginFrame, PluginError> {
        let body = frame
            .to_json()
            .map_err(|error| PluginError::new("invalid_input", error.to_string()))?;
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        self.jobs
            .send(Job::Frame {
                body,
                reply: reply_tx,
            })
            .map_err(|_| PluginError::new("faulted", "plugin supervisor stopped"))?;
        match reply_rx.recv_timeout(EXCHANGE_WAIT) {
            Ok(Ok(body)) => PluginFrame::from_json(&body)
                .map_err(|error| PluginError::new("invalid_record", error.to_string())),
            Ok(Err(error)) => Err(Self::io_code(error)),
            Err(_) => Err(PluginError::new("unhealthy", "plugin timed out")),
        }
    }

    pub(super) fn archive(
        &mut self,
        sink: Option<Box<Sink>>,
    ) -> Result<PulseArchiveStatus, PluginError> {
        if let Some(progress) = &self.progress {
            let status = progress.lock().unwrap_or_else(|e| e.into_inner());
            if status.active == sink.is_some() {
                return Ok(status.clone());
            }
        }
        let next = sink.as_ref().map(|s| s.progress.clone());
        let (reply, result) = std::sync::mpsc::sync_channel(0);
        self.jobs
            .send(Job::Archive { sink, reply })
            .map_err(|_| PluginError::new("faulted", "plugin supervisor stopped"))?;
        result
            .recv_timeout(EXCHANGE_WAIT)
            .map_err(|_| PluginError::new("unhealthy", "archive timed out"))?
            .map_err(Self::io_code)?;
        if next.is_some() {
            self.progress = next;
        }
        Ok(self
            .progress
            .as_ref()
            .map(|p| p.lock().unwrap_or_else(|e| e.into_inner()).clone())
            .unwrap_or_default())
    }

    pub(super) fn exit_status(&mut self) -> Result<Option<i32>, PluginError> {
        self.proc.try_wait().map_err(Self::io_code)
    }

    pub(super) fn wait_exit(&mut self) -> Result<i32, PluginError> {
        let started = Instant::now();
        loop {
            match self.proc.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) if started.elapsed() > EXCHANGE_WAIT => {
                    self.proc.kill();
                    return self.proc.wait().map_err(Self::io_code);
                }
                Ok(None) => thread::sleep(Duration::from_millis(10)),
                Err(error) => return Err(Self::io_code(error)),
            }
        }
    }

    pub(super) fn finish(self) {
        self.close(true);
    }

    pub(super) fn join_exited(self) {
        self.close(false);
    }

    fn close(mut self, terminate: bool) {
        drop(self.jobs);
        if terminate {
            self.proc.kill();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = self.proc.wait();
    }

    fn io_code(error: std::io::Error) -> PluginError {
        let code = if error.kind() == ErrorKind::UnexpectedEof {
            "unavailable"
        } else {
            "faulted"
        };
        PluginError::new(code, error.to_string())
    }
}

#[cfg(windows)]
#[test]
fn background_child_keeps_pipes_without_a_console() {
    use std::io::{Read, Write};

    const CHILD: &str = "WINSTRATA_TEST_BACKGROUND_CHILD";
    if std::env::var_os(CHILD).is_some() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> windows_sys::Win32::Foundation::HWND;
        }
        // SAFETY: 仅查询当前测试子进程是否关联控制台。
        assert!(unsafe { GetConsoleWindow() }.is_null());
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input).unwrap();
        assert_eq!(input, "probe");
        println!("background child replied");
        return;
    }
    let mut child = background_command(&std::env::current_exe().unwrap())
        .args([
            "--exact",
            "plugins::process::background_child_keeps_pipes_without_a_console",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"probe").unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("background child replied"));
}

#[cfg(windows)]
#[test]
fn detached_native_child_keeps_pipes_without_attaching_a_console() {
    use std::io::{Read, Write};

    const CHILD: &str = "WINSTRATA_TEST_DETACHED_NATIVE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> windows_sys::Win32::Foundation::HWND;
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        }
        let mut pids = [0u32; 4];
        // SAFETY: 仅查询当前测试子进程是否关联控制台窗口或控制台会话。
        assert!(unsafe { GetConsoleWindow() }.is_null());
        assert_eq!(
            unsafe { GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) },
            0
        );
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input).unwrap();
        assert_eq!(input, "detached-probe");
        println!("detached native child replied");
        return;
    }
    let mut child = detached_command(&std::env::current_exe().unwrap())
        .args([
            "--exact",
            "plugins::process::detached_native_child_keeps_pipes_without_attaching_a_console",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"detached-probe")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("detached native child replied"),
        "{result:?}"
    );
}

fn supervise(
    mut stdin: impl std::io::Write,
    mut stdout: impl std::io::BufRead,
    incoming: std::sync::mpsc::Receiver<Job>,
) {
    let mut send = |body: &str| {
        write_plugin_frame(&mut stdin, body)?;
        read_plugin_frame(&mut stdout)
    };
    let mut archive: Option<Box<Sink>> = None;
    loop {
        let job = if let Some(sink) = archive.as_mut()
            && let Some(wait) = sink.wait()
        {
            if wait.is_zero() {
                sink.tick(&mut send);
            }
            match incoming.recv_timeout(sink.wait().unwrap_or_default()) {
                Ok(job) => job,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        } else {
            let Ok(job) = incoming.recv() else { break };
            job
        };
        match job {
            Job::Archive { sink, reply } => {
                let result = match sink {
                    Some(mut writer) => writer
                        .begin(&mut send, archive.as_deref())
                        .map(|()| archive = Some(writer)),
                    None => {
                        if let Some(writer) = archive.as_mut() {
                            let result = writer.end(&mut send);
                            if result.is_ok() && !writer.has_pending_gap() {
                                archive = None;
                            }
                            result
                        } else {
                            Ok(())
                        }
                    }
                };
                if reply.send(result).is_err() {
                    break;
                }
            }
            Job::Frame { body, reply } => {
                let result = match archive.as_mut() {
                    Some(writer) => writer.exchange(&mut send, &body),
                    None => send(&body),
                };
                if reply.send(result).is_err() {
                    break;
                }
            }
        }
    }
}
