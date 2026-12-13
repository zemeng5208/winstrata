use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use winstrata_kernel::DriverHost;

use super::{Endpoint, Privilege};
use crate::session::Session;

pub(crate) struct Connection(UnixStream);

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

pub(super) fn current_user() -> io::Result<String> {
    Ok(format!("uid:{}", effective_user()))
}

pub(super) fn current_privilege() -> io::Result<Privilege> {
    Ok(Privilege::NotWindows)
}

pub(super) fn unique_endpoint() -> io::Result<Endpoint> {
    let dir = std::env::temp_dir().join(super::next_name("ws008"));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let file = dir.join("s");
    let address = path_text(&file)?;
    if address.len() >= 100 {
        let _ = fs::remove_dir(&dir);
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "endpoint path exceeds the socket limit",
        ));
    }
    Ok(Endpoint {
        address,
        owned_file: Some(file),
        owned_dir: Some(dir),
    })
}

pub(super) fn user_endpoint() -> io::Result<Endpoint> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "XDG_RUNTIME_DIR is not set"))?;
    let runtime = PathBuf::from(runtime);
    endpoint_in(&runtime)
}

fn endpoint_in(runtime: &Path) -> io::Result<Endpoint> {
    private_directory(runtime)?;
    let dir = runtime.join("winstrata");
    match fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    private_directory(&dir)?;
    // 仅解析用户端点。桌面读取状态时不能删除仍存活的监听地址。
    let file = dir.join("service.sock");
    Ok(Endpoint {
        address: path_text(&file)?,
        owned_file: None,
        owned_dir: None,
    })
}

pub(super) fn connect(address: &str, _gui: bool) -> io::Result<Connection> {
    let stream = UnixStream::connect(address)?;
    stream.set_read_timeout(Some(super::IO_TIMEOUT))?;
    stream.set_write_timeout(Some(super::IO_TIMEOUT))?;
    Ok(Connection(stream))
}

pub(super) fn serve<H>(
    address: &str,
    session: Session<H>,
    stop: Arc<AtomicBool>,
) -> io::Result<JoinHandle<()>>
where
    H: DriverHost + Send + 'static,
{
    let path = Path::new(address);
    let parent = path.parent().ok_or(ErrorKind::InvalidInput)?;
    private_directory(parent)?;
    let lease = fs::File::open(parent)?;
    lease.try_lock().map_err(io::Error::from)?;
    if let Ok(meta) = path.symlink_metadata() {
        if !meta.file_type().is_socket() || meta.uid() != effective_user() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        // 兼容未持目录锁的旧服务。只有明确拒绝连接的旧套接字才可回收。
        match UnixStream::connect(path) {
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(path)?,
            _ => return Err(ErrorKind::AddrInUse.into()),
        }
    }
    let listener = UnixListener::bind(address)?;
    set_mode(Path::new(address), 0o600)?;
    listener.set_nonblocking(true)?;
    Ok(thread::spawn(move || {
        let _lease = lease;
        accept_loop(listener, session, stop)
    }))
}

fn accept_loop<H>(listener: UnixListener, mut session: Session<H>, stop: Arc<AtomicBool>)
where
    H: DriverHost,
{
    while !stop.load(Ordering::Acquire) {
        if !wait_readable(listener.as_raw_fd(), 200) {
            continue;
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        if stream.set_nonblocking(true).is_err() {
            session.record_fault();
            continue;
        }
        let peer = match peer_user(&stream) {
            Ok(peer) => peer,
            Err(_) => {
                session.record_fault();
                continue;
            }
        };
        super::conversation(Connection(stream), &mut session, &peer, &stop);
    }
}

impl Connection {
    pub(crate) fn server_pid(&self) -> Option<u32> {
        u32::try_from(peer(&self.0).ok()?.pid)
            .ok()
            .filter(|pid| *pid > 0)
    }
}

fn peer_user(stream: &UnixStream) -> io::Result<String> {
    Ok(format!("uid:{}", peer(stream)?.uid))
}

fn peer(stream: &UnixStream) -> io::Result<libc::ucred> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SO_PEERCRED 由内核填写连接对端的有效用户，不读取请求里的身份字符串。
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut libc::ucred as *mut libc::c_void,
            &mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    if len != size_of::<libc::ucred>() as libc::socklen_t || cred.uid != effective_user() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "peer user does not own the service",
        ));
    }
    Ok(cred)
}

fn wait_readable(fd: i32, timeout_ms: i32) -> bool {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let ready = unsafe { libc::poll(&mut poll, 1, timeout_ms) };
        if ready < 0 {
            if io::Error::last_os_error().kind() == ErrorKind::Interrupted {
                continue;
            }
            return false;
        }
        return ready > 0;
    }
}

fn effective_user() -> u32 {
    unsafe { libc::geteuid() }
}

fn private_directory(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.uid() != effective_user() || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "service directory must be private to the current user",
        ));
    }
    Ok(())
}

fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions)
}

fn path_text(path: &Path) -> io::Result<String> {
    path.to_str()
        .filter(|text| !text.is_empty() && !text.contains('\0'))
        .map(str::to_owned)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "endpoint path is not Unicode"))
}

impl super::FrameIo<'_> {
    fn ready(&self, events: i16) -> io::Result<()> {
        let mut p = libc::pollfd {
            fd: self.stream.0.as_raw_fd(),
            events,
            revents: 0,
        };
        loop {
            let ms = super::wait_ms(Some(self.stop), self.deadline)?;
            // SAFETY: 连接在整个等待期间有效，单个 pollfd 位于当前栈上。
            match unsafe { libc::poll(&mut p, 1, ms as i32) } {
                -1 => return Err(io::Error::last_os_error()),
                0 => continue,
                _ => return Ok(()),
            }
        }
    }
}

impl Read for super::FrameIo<'_> {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        self.ready(libc::POLLIN)?;
        self.stream.read(data)
    }
}
impl Write for super::FrameIo<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.ready(libc::POLLOUT)?;
        self.stream.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn lookup_preserves_live_service_and_restart_reclaims_only_stale_sockets() {
    use crate::session::{GuiClient, Service};
    let mut temp = unique_endpoint().unwrap();
    let dir = temp.owned_dir.clone().unwrap();
    let endpoint = || endpoint_in(&dir).unwrap();
    let path = PathBuf::from(endpoint().address());
    let service = Service::listen_catalog(endpoint()).unwrap();
    assert!(Service::listen_catalog(endpoint()).is_err());
    GuiClient::connect(&endpoint()).unwrap().status().unwrap();
    drop(service);
    let second = Service::listen_catalog(endpoint()).unwrap();
    GuiClient::connect(&endpoint()).unwrap().status().unwrap();
    drop(second);
    fs::remove_file(&path).unwrap();
    fs::write(&path, b"keep").unwrap();
    assert!(Service::listen_catalog(endpoint()).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"keep");
    fs::remove_file(&path).unwrap();
    fs::remove_dir(path.parent().unwrap()).unwrap();
    temp.cleanup();
}
