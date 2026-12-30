use std::io::{Read, Write};
use std::net::TcpStream;

use winstrata_desktop::Bridge;

pub(super) struct WindowThreadGuard {
    thread: Option<std::thread::JoinHandle<()>>,
    address: std::net::SocketAddr,
    token: String,
}

impl WindowThreadGuard {
    pub(super) fn spawn(bridge: &Bridge) -> Self {
        let address = bridge.address();
        let token = bridge.token().to_owned();
        let url = format!("http://{address}/?token={token}");
        let window_token = token.clone();
        let action = bridge.action();
        let appearance = bridge.appearance();
        let tray = bridge.tray_lifecycle();
        let thread = std::thread::spawn(move || {
            winstrata_desktop::run_window_with_lifecycle(
                &url, &window_token, action, Some(appearance), Some(tray),
            );
        });
        Self {
            thread: Some(thread),
            address,
            token,
        }
    }

    pub(super) fn is_finished(&self) -> bool {
        self.thread
            .as_ref()
            .is_none_or(std::thread::JoinHandle::is_finished)
    }

    pub(super) fn join(mut self) -> std::thread::Result<()> {
        match self.thread.take() {
            Some(thread) => thread.join(),
            None => Ok(()),
        }
    }
}

impl Drop for WindowThreadGuard {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        if !thread.is_finished() {
            // 仅在提前 panic 展开时自动请求退出并回收窗口与 WebView2 进程树，绝不二次 panic。
            for body in [
                r#"{"command":"set-close","close":"exit"}"#,
                r#"{"command":"window-close-click"}"#,
            ] {
                if let Ok(mut stream) =
                    TcpStream::connect_timeout(&self.address, std::time::Duration::from_secs(2))
                {
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
                    let request = format!(
                        "POST /command HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCookie: winstrata_gui={}\r\nConnection: close\r\n\r\n{body}",
                        body.len(),
                        self.token
                    );
                    if stream.write_all(request.as_bytes()).is_ok() {
                        let mut sink = [0u8; 256];
                        let _ = stream.read(&mut sink);
                    }
                }
            }
            let _ = winstrata_desktop::close_current_window();
        }
        let _ = thread.join();
    }
}
