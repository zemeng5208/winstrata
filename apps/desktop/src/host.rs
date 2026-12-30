//! Windows 窗口、托盘和 WebView2。
//!
//! 控制器槽位对照 Microsoft.Web.WebView2 1.0.2903.40 的 `WebView2.h`。
//! 找不到已安装的加载器时，窗口仍在，并写明页面地址。界面不因此取得服务权限。

mod folder;
pub(crate) use folder::pick_folder;

use std::ffi::c_void;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_WINDOW, EndPaint, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT, TextOutW,
};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemAlloc, CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowRect, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    IDI_APPLICATION, IsIconic, IsWindow, IsWindowVisible, IsZoomed, KillTimer, LoadIconW,
    NCCALCSIZE_PARAMS, PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    WM_CLOSE, WM_CREATE, WM_DESTROY, WM_LBUTTONUP, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_PAINT, WM_SIZE, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use crate::bridge::{
    APPEARANCE_DARK, APPEARANCE_DESKTOP_BACKDROP, HIDE, MINIMIZE, QUIT, START_DRAG,
    SYNC_APPEARANCE, TOGGLE_MAXIMIZE, TrayLifecycle, WEBVIEW_STATE_ATTACHED,
    WEBVIEW_STATE_HIDDEN_PAUSED, WEBVIEW_STATE_RELEASED, WEBVIEW_STATE_RELEASING,
    WEBVIEW_STATE_UNAVAILABLE,
};

const TRAY_MESSAGE: u32 = 0x8001;
const TRAY_ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ACTION_TIMER_ID: usize = 1;
const TRAY_RELEASE_TIMER_ID: usize = 2;
const ACTION_TIMER_MS: u32 = 200;

struct WindowData {
    // 仅保存在进程内存，供托盘恢复重建新 WebViewProfile 时首次导航换取会话 Cookie。
    // 严禁写入 stderr、日志、窗口标题、托盘提示、WM_PAINT 或 gui.json。
    url: String,
    origin: String,
    token: String,
    action: Arc<AtomicU8>,
    appearance: Option<Arc<AtomicU8>>,
    last_appearance: u8,
    tray: Arc<TrayLifecycle>,
    controller: *mut c_void,
    attached: bool,
    draining_attach: bool,
    webview_generation: u64,
    hidden_at: Option<Instant>,
    active_profile: Option<WebViewProfile>,
    retiring_profiles: Vec<RetiringProfile>,
    // 重开请求等到上个浏览器退完，避免两个实例同时进行启动与清理。
    reopen_after_cleanup: bool,
    // 超时按失败报告。仅保留一次受所有权保护的退出清理，避免无限积压。
    retry_at_exit: Option<WebViewProfile>,
    exit_profiles: Arc<Mutex<Vec<WebViewProfile>>>,
}

impl WindowData {
    fn take_profiles(&mut self) -> Vec<WebViewProfile> {
        let mut profiles = Vec::new();
        profiles.extend(self.active_profile.take());
        if let Some(mut profile) = self.retry_at_exit.take() {
            profile.cleaned = false;
            profiles.push(profile);
        }
        profiles.extend(self.retiring_profiles.drain(..).map(|retiring| retiring.profile));
        profiles
    }
}

static CURRENT_HWND: AtomicIsize = AtomicIsize::new(0);
static CURRENT_WEBVIEW_STATE: AtomicU8 = AtomicU8::new(WEBVIEW_STATE_UNAVAILABLE);
static SNAPSHOT: OnceLock<Mutex<(bool, String)>> = OnceLock::new();

fn snapshot_lock() -> &'static Mutex<(bool, String)> {
    SNAPSHOT.get_or_init(|| Mutex::new((false, "WinStrata".to_owned())))
}

fn reset_snapshot() {
    CURRENT_WEBVIEW_STATE.store(WEBVIEW_STATE_UNAVAILABLE, Ordering::Release);
    if let Ok(mut guard) = snapshot_lock().lock() {
        *guard = (false, "WinStrata".to_owned());
    }
}

fn set_tray_webview_state(state: &WindowData, value: u8) {
    state.tray.set_webview_state(value);
    CURRENT_WEBVIEW_STATE.store(value, Ordering::Release);
}

fn with_window_data<R>(hwnd: HWND, f: impl FnOnce(&WindowData) -> R) -> Option<R> {
    // SAFETY: 仅在窗口 STA 线程读取由 WM_CREATE 写入、WM_DESTROY 清零后释放的 GWLP_USERDATA。
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowData;
    if data.is_null() {
        return None;
    }
    // SAFETY: data 非空且仅在窗口 STA 线程短借用读取，不跨 Win32/COM 重入调用。
    Some(f(unsafe { &*data }))
}

fn with_window_data_mut<R>(hwnd: HWND, f: impl FnOnce(&mut WindowData) -> R) -> Option<R> {
    // SAFETY: 仅在窗口 STA 线程读取由 WM_CREATE 写入、WM_DESTROY 清零后释放的 GWLP_USERDATA。
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowData;
    if data.is_null() {
        return None;
    }
    // SAFETY: data 非空、位于唯一 STA 线程，且闭包内不触发同步重入 window_proc 的外部调用。
    Some(f(unsafe { &mut *data }))
}

fn set_attached_snapshot(attached: bool) {
    if let Ok(mut guard) = snapshot_lock().lock() {
        guard.0 = attached;
    }
}

fn set_tip_snapshot(tip: String) {
    if let Ok(mut guard) = snapshot_lock().lock() {
        guard.1 = tip;
    }
}

#[doc(hidden)]
pub fn last_window_snapshot() -> (bool, String) {
    snapshot_lock()
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_else(|_| (false, "WinStrata".to_owned()))
}

#[doc(hidden)]
pub fn loader_present() -> bool {
    find_loader().is_some()
}

#[doc(hidden)]
pub fn resize_current_window(width: i32, height: i32) -> bool {
    let raw = CURRENT_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return false;
    }
    let hwnd = raw as HWND;
    if unsafe { IsWindow(hwnd) } == 0 {
        return false;
    }
    unsafe { SetWindowPos(hwnd, null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER) != 0 }
}

#[doc(hidden)]
pub fn close_current_window() -> bool {
    let raw = CURRENT_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return false;
    }
    let hwnd = raw as HWND;
    if unsafe { IsWindow(hwnd) } == 0 {
        return false;
    }
    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 }
}

#[doc(hidden)]
pub fn restore_current_window() -> bool {
    let raw = CURRENT_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return false;
    }
    let hwnd = raw as HWND;
    if unsafe { IsWindow(hwnd) } == 0 {
        return false;
    }
    let activation = (TRAY_ICON_ID << 16) | NIN_KEYSELECT;
    unsafe { PostMessageW(hwnd, TRAY_MESSAGE, 0, activation as LPARAM) != 0 }
}

#[doc(hidden)]
pub fn current_window_visible() -> Option<bool> {
    let raw = CURRENT_HWND.load(Ordering::Acquire);
    if raw == 0 {
        return None;
    }
    let hwnd = raw as HWND;
    if unsafe { IsWindow(hwnd) } == 0 {
        return None;
    }
    Some(unsafe { IsWindowVisible(hwnd) != 0 })
}


#[doc(hidden)]
pub fn current_tray_webview_state() -> u8 {
    CURRENT_WEBVIEW_STATE.load(Ordering::Acquire)
}

pub fn run_window(url: &str, token: &str, action: Arc<AtomicU8>) {
    run_window_with_lifecycle(url, token, action, None, None);
}

pub fn run_window_with_appearance(
    url: &str,
    token: &str,
    action: Arc<AtomicU8>,
    appearance: Option<Arc<AtomicU8>>,
) {
    run_window_with_lifecycle(url, token, action, appearance, None);
}

pub fn run_window_with_lifecycle(
    url: &str,
    token: &str,
    action: Arc<AtomicU8>,
    appearance: Option<Arc<AtomicU8>>,
    tray: Option<Arc<TrayLifecycle>>,
) {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: 每次成功初始化都在同一个窗口线程配对释放，包括 S_FALSE。
            unsafe { CoUninitialize() };
        }
    }
    let result = unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32) };
    if result < 0 {
        let _ = writeln!(std::io::stderr(), "WebView2 COM initialization failed ({result:#x})");
        return;
    }
    // 控制器关闭后，仍需在本次 STA 中分派浏览器退出消息。最后才释放 COM。
    let _apartment = Apartment;
    let exit_profiles: Arc<Mutex<Vec<WebViewProfile>>> = Arc::new(Mutex::new(Vec::new()));
    let tray = tray.unwrap_or_else(|| {
        Arc::new(TrayLifecycle::new(crate::prefs::DEFAULT_TRAY_RELEASE_SECS))
    });
    tray.set_webview_state(WEBVIEW_STATE_UNAVAILABLE);
    reset_snapshot();
    let origin = url.split("/?").next().unwrap_or(url).to_owned();
    let initial_appearance = appearance
        .as_ref()
        .map(|flags| flags.load(Ordering::Acquire))
        .unwrap_or(APPEARANCE_DESKTOP_BACKDROP);
    let data = Box::new(WindowData {
        url: url.to_owned(),
        origin,
        token: token.to_owned(),
        action,
        appearance,
        last_appearance: initial_appearance,
        tray,
        controller: null_mut(),
        attached: false,
        draining_attach: false,
        webview_generation: 0,
        hidden_at: None,
        active_profile: None,
        retiring_profiles: Vec::new(),
        reopen_after_cleanup: false,
        retry_at_exit: None,
        exit_profiles: Arc::clone(&exit_profiles),
    });
    let class_name = wide("WinStrataOfficialGui");
    let title = wide("WinStrata");
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: null_mut(),
            lpszClassName: class_name.as_ptr(),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        let owner = Box::into_raw(data);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1320,
            840,
            null_mut(),
            null_mut(),
            null_mut(),
            owner.cast(),
        );
        if hwnd.is_null() {
            return;
        }
        CURRENT_HWND.store(hwnd as isize, Ordering::Release);
        apply_dwm_appearance(hwnd, initial_appearance);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
        ShowWindow(hwnd, SW_SHOW);
        start_webview_attach(hwnd);
        let mut message = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        CURRENT_HWND.compare_exchange(hwnd as isize, 0, Ordering::AcqRel, Ordering::Acquire).ok();
        // 启动中退出时，先移走目录再泵送消息。不得跨 COM 调用持有窗口借用或队列锁。
        if GetWindowLongPtrW(hwnd, GWLP_USERDATA) == owner as isize && (*owner).draining_attach {
            let profiles = (*owner).take_profiles();
            drop(profiles);
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) == owner as isize {
                DestroyWindow(hwnd);
            }
        }
    }
    // 在 GetMessageW 结束后、_apartment (CoUninitialize) 释放前按 PR 088 的
    // MsgWaitForMultipleObjectsEx 同步收尾未回收完的临时目录，避免 WM_DESTROY 内重入。
    let pending = std::mem::take(&mut *exit_profiles.lock().unwrap_or_else(|e| e.into_inner()));
    drop(pending);
}

fn apply_dwm_appearance(hwnd: HWND, flags: u8) {
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let round: u32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            (&round as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let dark: u32 = if (flags & APPEARANCE_DARK) != 0 { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            20, // DWMWA_USE_IMMERSIVE_DARK_MODE
            (&dark as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let backdrop: u32 = if (flags & APPEARANCE_DESKTOP_BACKDROP) != 0 { 3 } else { 1 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            38, // DWMWA_SYSTEMBACKDROP_TYPE (DWMSBT_TRANSIENTWINDOW = 3 Acrylic)
            (&backdrop as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CREATE {
        let created = lparam as *const CREATESTRUCTW;
        let pointer = unsafe { (*created).lpCreateParams } as *mut WindowData;
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, pointer as isize) };
        // SAFETY: hwnd 为刚创建的窗口句柄，启动 200ms 周期定时器驱动命令轮询与渐进回收。
        unsafe { SetTimer(hwnd, ACTION_TIMER_ID, ACTION_TIMER_MS, None) };
        return 0;
    }
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowData;
    if matches!(message, WM_TIMER | WM_CLOSE | TRAY_MESSAGE)
        && !data.is_null()
        // SAFETY: 仅在所属 STA 内短暂读取仍绑定的窗口状态，不跨 Win32 调用。
        && unsafe { (*data).draining_attach }
    {
        return 0;
    }
    match message {
        WM_NCCALCSIZE => {
            if wparam != 0 {
                if unsafe { IsZoomed(hwnd) } != 0 {
                    let params = lparam as *mut NCCALCSIZE_PARAMS;
                    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                    let mut info = unsafe { std::mem::zeroed::<MONITORINFO>() };
                    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                    if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 && !params.is_null() {
                        unsafe { (*params).rgrc[0] = info.rcWork };
                    }
                }
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_NCHITTEST => {
            if unsafe { IsZoomed(hwnd) } == 0 {
                let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
                    let x = ((lparam as usize) & 0xFFFF) as u16 as i16 as i32;
                    let y = (((lparam as usize) >> 16) & 0xFFFF) as u16 as i16 as i32;
                    const BORDER: i32 = 6;
                    let left = x < rect.left + BORDER;
                    let right = x >= rect.right - BORDER;
                    let top = y < rect.top + BORDER;
                    let bottom = y >= rect.bottom - BORDER;
                    let hit = match (left, right, top, bottom) {
                        (true, false, true, false) => Some(HTTOPLEFT),
                        (false, true, true, false) => Some(HTTOPRIGHT),
                        (true, false, false, true) => Some(HTBOTTOMLEFT),
                        (false, true, false, true) => Some(HTBOTTOMRIGHT),
                        (true, false, false, false) => Some(HTLEFT),
                        (false, true, false, false) => Some(HTRIGHT),
                        (false, false, true, false) => Some(HTTOP),
                        (false, false, false, true) => Some(HTBOTTOM),
                        _ => None,
                    };
                    if let Some(code) = hit {
                        return code as LRESULT;
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_SIZE => {
            if !data.is_null() {
                let controller = unsafe { (*data).controller };
                if !controller.is_null() {
                    let mut bounds = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    unsafe { GetClientRect(hwnd, &mut bounds) };
                    unsafe { controller_put_bounds(controller, bounds) };
                }
            }
            0
        }
        folder::PICK_FOLDER => {
            if !data.is_null() {
                // 系统窗口使用嵌套消息循环，不跨调用持有 WindowData 借用。
                let token = unsafe { (*data).token.clone() };
                folder::dispatch(hwnd, &token);
            }
            0
        }
        WM_CLOSE => {
            if data.is_null() {
                return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            }
            let origin = unsafe { (*data).origin.clone() };
            let token = unsafe { (*data).token.clone() };
            folder::cancel(hwnd);
            let decision = request_close(&origin);
            match decision.as_str() {
                "hide" => {
                    hide_to_tray(hwnd);
                    0
                }
                "exit" => {
                    finish_window(hwnd, &origin, &token);
                    0
                }
                _ => 0,
            }
        }
        WM_TIMER => {
            if wparam == TRAY_RELEASE_TIMER_ID {
                cancel_tray_release_timer(hwnd);
                // 提前或上一轮遗留的定时消息也必须重新核对本次隐藏时间与页面许可。
                check_tray_release(hwnd);
                return 0;
            }
            if data.is_null() {
                return 0;
            }
            let (quit, action_code, appearance_now, changed) = unsafe {
                let state = &mut *data;
                let now = state
                    .appearance
                    .as_ref()
                    .map(|flags| flags.load(Ordering::Acquire))
                    .unwrap_or(state.last_appearance);
                let changed = now != state.last_appearance;
                state.last_appearance = now;
                let action = state.action.swap(0, Ordering::AcqRel);
                let quit = (action == QUIT).then(|| (state.origin.clone(), state.token.clone()));
                (quit, action, now, changed)
            };
            if changed || action_code == SYNC_APPEARANCE {
                apply_dwm_appearance(hwnd, appearance_now);
            }
            if matches!(action_code, HIDE | MINIMIZE | QUIT) {
                folder::cancel(hwnd);
            }
            match action_code {
                HIDE => hide_to_tray(hwnd),
                QUIT => {
                    if let Some((origin, token)) = quit {
                        finish_window(hwnd, &origin, &token);
                    }
                    return 0;
                }
                MINIMIZE => {
                    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
                TOGGLE_MAXIMIZE => {
                    unsafe {
                        let cmd = if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE };
                        ShowWindow(hwnd, cmd);
                    }
                }
                START_DRAG => {
                    unsafe {
                        ReleaseCapture();
                        SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
                    }
                }
                _ => {}
            }
            poll_retiring_profiles(hwnd);
            if with_window_data(hwnd, |state| state.tray.take_delay_dirty()) == Some(true) {
                check_tray_release(hwnd);
            }
            0
        }
        TRAY_MESSAGE => {
            if tray_activation(wparam, lparam) && unsafe { IsWindowVisible(hwnd) } == 0 {
                restore_from_tray(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if CURRENT_HWND.compare_exchange(hwnd as isize, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                reset_snapshot();
            }
            // SAFETY: 销毁窗口前先停止两个定时器和文件夹弹窗，避免后续回调。
            unsafe {
                let _ = KillTimer(hwnd, ACTION_TIMER_ID);
                let _ = KillTimer(hwnd, TRAY_RELEASE_TIMER_ID);
            }
            let draining_attach = !data.is_null() && unsafe { (*data).draining_attach };
            folder::cancel(hwnd);
            remove_tray(hwnd);
            if !data.is_null() {
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
                let mut boxed = unsafe { Box::from_raw(data) };
                boxed.webview_generation = boxed.webview_generation.wrapping_add(1);
                let ctl = std::mem::replace(&mut boxed.controller, null_mut());
                boxed.attached = false;
                set_attached_snapshot(false);
                boxed.tray.mark_hidden(false);
                set_tray_webview_state(&boxed, WEBVIEW_STATE_UNAVAILABLE);
                if !ctl.is_null() {
                    // SAFETY: ctl 经 std::mem::replace 唯一移出，仅关闭并释放一次。
                    unsafe { release_controller(ctl) };
                }
                let profiles = boxed.take_profiles();
                if let Ok(mut pending) = boxed.exit_profiles.lock() {
                    pending.extend(profiles);
                }
                drop(boxed);
            }
            if !draining_attach {
                unsafe { PostQuitMessage(0) };
            }
            0
        }
        WM_PAINT => {
            if !data.is_null() && unsafe { !(*data).attached } {
                let text = unsafe {
                    let state = &*data;
                    state.origin.encode_utf16().collect::<Vec<u16>>()
                };
                let mut paint = unsafe { std::mem::zeroed::<PAINTSTRUCT>() };
                let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
                if !hdc.is_null() && !text.is_empty() {
                    unsafe { TextOutW(hdc, 16, 16, text.as_ptr(), text.len() as i32) };
                }
                unsafe { EndPaint(hwnd, &paint) };
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn query_storage_status(origin: &str, token: &str) -> String {
    let address = origin.trim_start_matches("http://");
    let mut stream = match std::net::TcpStream::connect(address) {
        Ok(stream) => stream,
        Err(_) => return String::new(),
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let body = br#"{"command":"storage-status"}"#;
    let header = format!(
        "POST /command HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCookie: winstrata_gui={token}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(header.as_bytes()).is_err() || stream.write_all(body).is_err() {
        return String::new();
    }
    let mut response = String::new();
    let _ = std::io::Read::read_to_string(&mut stream, &mut response);
    response.split("\r\n\r\n").nth(1).unwrap_or("").to_owned()
}

fn request_close(origin: &str) -> String {
    let address = origin.trim_start_matches("http://");
    let mut stream = match std::net::TcpStream::connect(address) {
        Ok(stream) => stream,
        Err(_) => return "ask".to_owned(),
    };
    let _ = stream.write_all(b"GET /close-request HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let mut buffer = String::new();
    let _ = std::io::Read::read_to_string(&mut stream, &mut buffer);
    if buffer.contains("\"action\":\"hide\"") {
        "hide".to_owned()
    } else if buffer.contains("\"action\":\"exit\"") {
        "exit".to_owned()
    } else {
        "ask".to_owned()
    }
}

// 只在确定退出后执行。父窗口仍有效时注销视图，停止页面轮询。
// 让浏览器退出与后台尾批提交重叠，等待上限和目录所有权检查保持不变。
fn finish_window(hwnd: HWND, origin: &str, token: &str) {
    if CURRENT_HWND.compare_exchange(hwnd as isize, 0, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    reset_snapshot();
    // SAFETY: 仅在所属 STA 的窗口过程内调用。先取走唯一的引用，避免 Close 触发
    // 嵌套消息时重复释放。WM_DESTROY 仍负责非正常销毁路径和其余窗口数据。
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowData;
    if !data.is_null() {
        let controller = unsafe { std::ptr::replace(&raw mut (*data).controller, null_mut()) };
        if controller.is_null() {
            // 不销毁正在异步创建控制器的父窗口，否则回调只返回 E_ABORT，
            // 无法再通过本次 WebView 的浏览器句柄确认退出。
            unsafe {
                (*data).draining_attach = true;
                ShowWindow(hwnd, SW_HIDE);
            }
        } else {
            unsafe { release_controller(controller) };
        }
    }
    stop_session(origin, token);
    // SAFETY: Close 可能泵送窗口消息。仅销毁仍与原状态关联的父窗口。
    if !data.is_null() && unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } == data as isize {
        if unsafe { (*data).draining_attach } {
            // 退出主消息循环后再分派关闭回调，避免在当前窗口过程内嵌套等待。
            unsafe { PostQuitMessage(0) };
        } else {
            unsafe { DestroyWindow(hwnd) };
        }
    }
}

fn stop_session(origin: &str, token: &str) {
    let address = origin.trim_start_matches("http://");
    let mut stream = match std::net::TcpStream::connect(address) {
        Ok(stream) => stream,
        Err(_) => return,
    };
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    let body = br#"{"command":"stop"}"#;
    let header = format!(
        "POST /command HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCookie: winstrata_gui={token}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = std::io::Write::write_all(&mut stream, header.as_bytes());
    let _ = std::io::Write::write_all(&mut stream, body);
    let mut buffer = String::new();
    let _ = std::io::Read::read_to_string(&mut stream, &mut buffer);
}

fn tray_activation(wparam: WPARAM, lparam: LPARAM) -> bool {
    // v4 把图标 ID 放在高位。旧版回调把 ID 放在 wParam。
    let notification = lparam as u32;
    let own_icon = match notification >> 16 {
        0 => wparam == TRAY_ICON_ID as WPARAM,
        id => id == TRAY_ICON_ID,
    };
    own_icon
        && matches!(
            notification & 0xffff,
            WM_LBUTTONUP | NIN_SELECT | NIN_KEYSELECT
        )
}

#[test]
fn only_an_activation_of_our_tray_icon_restores_the_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_MOUSEMOVE, WM_RBUTTONUP};
    for event in [WM_MOUSEMOVE, WM_RBUTTONUP, 0] {
        assert!(!tray_activation(1, event as LPARAM));
        assert!(!tray_activation(0, (1 << 16 | event) as LPARAM));
    }
    for event in [WM_LBUTTONUP, NIN_SELECT, NIN_KEYSELECT] {
        assert!(tray_activation(1, event as LPARAM));
        assert!(tray_activation(0, (1 << 16 | event) as LPARAM));
        assert!(!tray_activation(2, event as LPARAM));
        assert!(!tray_activation(1, (2 << 16 | event) as LPARAM));
    }
}

fn cancel_tray_release_timer(hwnd: HWND) {
    // SAFETY: hwnd 为当前窗口线程有效句柄，取消本窗口托盘释放定时器。
    unsafe {
        let _ = KillTimer(hwnd, TRAY_RELEASE_TIMER_ID);
    }
}

fn schedule_tray_release_timer(hwnd: HWND, remaining: Duration) {
    let ms = remaining.as_millis().clamp(1, u32::MAX as u128) as u32;
    // SAFETY: hwnd 为当前窗口线程有效句柄，先取消旧定时器再按剩余时长重设。
    unsafe {
        let _ = KillTimer(hwnd, TRAY_RELEASE_TIMER_ID);
        let _ = SetTimer(hwnd, TRAY_RELEASE_TIMER_ID, ms, None);
    }
}

fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or(1)
        .max(1)
}

fn hide_to_tray(hwnd: HWND) {
    let tip_text = match with_window_data(hwnd, |state| {
        (state.origin.clone(), state.token.clone())
    }) {
        Some((origin, token)) => {
            let status = query_storage_status(&origin, &token);
            crate::prefs::format_tray_tip(&status)
        }
        None => "WinStrata".to_owned(),
    };
    let mut tip = [0u16; 128];
    let encoded: Vec<u16> = tip_text.encode_utf16().take(127).collect();
    tip[..encoded.len()].copy_from_slice(&encoded);
    set_tip_snapshot(tip_text);
    let mut icon = unsafe { std::mem::zeroed::<NOTIFYICONDATAW>() };
    icon.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = hwnd;
    icon.uID = TRAY_ICON_ID;
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    icon.uCallbackMessage = TRAY_MESSAGE;
    icon.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
    icon.szTip = tip;
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &icon) == 0 && Shell_NotifyIconW(NIM_MODIFY, &icon) == 0 {
            // 通知区域不可用时保留任务栏入口，避免用户无法恢复窗口。
            ShowWindow(hwnd, SW_MINIMIZE);
            return;
        }
        icon.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &icon);
    }
    let controller = with_window_data_mut(hwnd, |state| {
        state.hidden_at = Some(Instant::now());
        state.reopen_after_cleanup = false;
        state.tray.mark_hidden(true);
        if !state.controller.is_null() || state.active_profile.is_some() {
            set_tray_webview_state(state, WEBVIEW_STATE_HIDDEN_PAUSED);
        }
        state.controller
    }).unwrap_or(null_mut());
    cancel_tray_release_timer(hwnd);
    if !controller.is_null() {
        // SAFETY: 窗口持有的控制器。结束借用后才调用可能分派消息的 COM 方法。
        unsafe { controller_put_visible(controller, 0) };
    }
    // SAFETY: 已注册通知区域图标。页面确认安全前不安排释放。
    unsafe { ShowWindow(hwnd, SW_HIDE) };
}

fn begin_tray_release(hwnd: HWND) {
    let Some(ctl) = with_window_data_mut(hwnd, |state| {
        state.tray.mark_hidden(false);
        state.webview_generation = state.webview_generation.wrapping_add(1);
        let ctl = std::mem::replace(&mut state.controller, null_mut());
        state.attached = false;
        // 先登记回收，再调用可能分派还原消息的 Close，防止并行挂载。
        if let Some(profile) = state.active_profile.take() {
            state.retiring_profiles.push(RetiringProfile::new(profile, true));
            set_tray_webview_state(state, WEBVIEW_STATE_RELEASING);
        }
        ctl
    }) else {
        return;
    };
    set_attached_snapshot(false);
    if !ctl.is_null() {
        // SAFETY: 仅释放从 WindowData 移出的唯一引用，当前没有窗口数据借用。
        unsafe { release_controller(ctl) };
    }
    poll_retiring_profiles(hwnd);
}

fn poll_retiring_profiles(hwnd: HWND) {
    let now = Instant::now();
    let reopen = with_window_data_mut(hwnd, |state| {
        if state.retiring_profiles.is_empty() && !state.reopen_after_cleanup {
            return false;
        }
        let mut idx = 0;
        while idx < state.retiring_profiles.len() {
            match state.retiring_profiles[idx].poll_nonblocking(now) {
                RetirePoll::Pending => {
                    idx += 1;
                }
                RetirePoll::Cleaned => {
                    let retired = state.retiring_profiles.swap_remove(idx);
                    if retired.count_as_tray_release {
                        state.tray.record_release(now_unix_ms());
                    }
                }
                RetirePoll::TimedOut(error) | RetirePoll::Failed(error) => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "WebView2 temporary profile retained ({:?}, OS {:?})",
                        error.kind(),
                        error.raw_os_error()
                    );
                    let retired = state.retiring_profiles.swap_remove(idx);
                    if error.kind() != std::io::ErrorKind::InvalidData && state.retry_at_exit.is_none() {
                        state.retry_at_exit = Some(retired.profile);
                    }
                    set_tray_webview_state(state, WEBVIEW_STATE_UNAVAILABLE);
                }
            }
        }
        if state.retiring_profiles.is_empty()
            && state.hidden_at.is_some()
            && state.controller.is_null()
            && state.active_profile.is_none()
            && state.tray.webview_state() == WEBVIEW_STATE_RELEASING
        {
            set_tray_webview_state(state, WEBVIEW_STATE_RELEASED);
        }
        state.reopen_after_cleanup
            && state.retiring_profiles.is_empty()
            && state.hidden_at.is_none()
            && state.controller.is_null()
            && state.active_profile.is_none()
            && state.retry_at_exit.as_ref().is_none_or(|old| old.browser_stopped().unwrap_or(false))
            && std::mem::take(&mut state.reopen_after_cleanup)
    });
    if reopen == Some(true) {
        start_webview_attach(hwnd);
    }
}

fn check_tray_release(hwnd: HWND) {
    // SAFETY: 在窗口线程复核可见性，不能由桥接请求直接释放可见窗口。
    if unsafe { IsWindowVisible(hwnd) } != 0 {
        return;
    }
    let delay = with_window_data(hwnd, |state| {
        if state.tray.webview_state() != WEBVIEW_STATE_HIDDEN_PAUSED
            || state.retry_at_exit.is_some() || state.controller.is_null()
            || state.active_profile.as_ref().and_then(|p| p.browser.get()).is_none()
        {
            return None;
        }
        let hidden_at = state.hidden_at?;
        Some(state.tray.release_delay()?.saturating_sub(hidden_at.elapsed()))
    }).flatten();
    cancel_tray_release_timer(hwnd);
    match delay {
        Some(rem) if rem.is_zero() => begin_tray_release(hwnd),
        Some(rem) => schedule_tray_release_timer(hwnd, rem),
        None => {}
    }
}

fn restore_from_tray(hwnd: HWND) {
    // 在任何可能重入的窗口操作之前作废未完成的旧挂载。已挂载页面仍原样保留。
    let Some(appearance) = with_window_data_mut(hwnd, |state| {
        state.tray.mark_hidden(false);
        state.hidden_at = None;
        state.reopen_after_cleanup = state.controller.is_null();
        if state.reopen_after_cleanup {
            state.webview_generation = state.webview_generation.wrapping_add(1);
            if let Some(old) = state.active_profile.take() {
                state.retiring_profiles.push(RetiringProfile::new(old, false));
            }
        } else {
            set_tray_webview_state(state, WEBVIEW_STATE_ATTACHED);
        }
        state.last_appearance
    }) else {
        return;
    };
    cancel_tray_release_timer(hwnd);
    remove_tray(hwnd);
    // SAFETY: 只恢复本窗口。显示、尺寸和可见性调用之间重新检查控制器归属。
    unsafe {
        ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
    }
    apply_dwm_appearance(hwnd, appearance);
    let mut bounds = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd, &mut bounds) };
    let current = || with_window_data(hwnd, |s| {
        if s.hidden_at.is_none() && !s.draining_attach { s.controller } else { null_mut() }
    }).unwrap_or(null_mut());
    let ctl = current();
    if !ctl.is_null() {
        unsafe { controller_put_bounds(ctl, bounds) };
        if current() == ctl {
            unsafe { controller_put_visible(ctl, 1) };
        }
    } else {
        poll_retiring_profiles(hwnd);
    }
}

fn start_webview_attach(hwnd: HWND) {
    let Some((url, generation)) = with_window_data_mut(hwnd, |state| {
        if state.draining_attach || state.hidden_at.is_some() || !state.controller.is_null()
            || state.active_profile.is_some() || !state.retiring_profiles.is_empty()
        {
            return None;
        }
        state.webview_generation = state.webview_generation.wrapping_add(1);
        Some((state.url.clone(), state.webview_generation))
    }).flatten() else {
        return;
    };
    if attach_webview(hwnd, &url, generation).is_none() {
        let _ = with_window_data(hwnd, |state| {
            if state.webview_generation == generation {
                set_tray_webview_state(state, WEBVIEW_STATE_UNAVAILABLE);
            }
        });
    }
}

fn remove_tray(hwnd: HWND) {
    let mut icon = unsafe { std::mem::zeroed::<NOTIFYICONDATAW>() };
    icon.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = hwnd;
    icon.uID = TRAY_ICON_ID;
    unsafe { Shell_NotifyIconW(NIM_DELETE, &icon) };
}

// 在 WebView 仍然有效时固定本次浏览器的句柄。只请求等待权限，退出时不再按 PID 查找。
unsafe fn browser_process(view: *mut c_void) -> Option<OwnedHandle> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

    type BrowserProcessId = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
    // SAFETY: 已取得 ICoreWebView2 引用。WebView2.h 1.0.2903.40 槽位 37 是
    // get_BrowserProcessId(UINT32*)，输出指针在调用期间有效。
    let table = unsafe { *(view as *const *const usize) };
    let get_id: BrowserProcessId = unsafe { std::mem::transmute(*table.add(37)) };
    let mut pid = 0;
    if unsafe { get_id(view, &mut pid) } < 0 || pid == 0 || pid == std::process::id() {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    // SAFETY: 成功时 OpenProcess 返回唯一的非空句柄，由 OwnedHandle 关闭一次。
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

// 目录删除重试保持 ERR-099 的 2,275 ms 有界退避；已验证浏览器进程退出等待独立使用严格有界 10 s。
const PROFILE_RETRIES_MS: [u64; 8] = [25, 50, 100, 200, 400, 500, 500, 500];
const BROWSER_EXIT_WAIT: Duration = Duration::from_secs(10);
const BROWSER_WAIT_SLICE_MS: u32 = 250;

// 只清理本次成功新建并持有句柄的 WebView2 临时目录。不要遍历或接管以往的目录。
struct WebViewProfile {
    path: PathBuf,
    owner: std::fs::File,
    browser: Arc<OnceLock<OwnedHandle>>,
    cleaned: bool,
}

impl WebViewProfile {
    fn open_directory(path: &Path) -> std::io::Result<std::fs::File> {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_READ_ATTRIBUTES,
        };
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(file)
    }

    fn create() -> std::io::Result<Self> {
        // 随机名独立生成，不能把桥接令牌写到目录名里。
        let nonce = crate::bridge::random_token()?;
        let path = std::env::temp_dir().join(format!(
            "winstrata-official-gui-{}-{nonce}", std::process::id()
        ));
        std::fs::create_dir(&path)?;
        let owner = Self::open_directory(&path)?;
        Ok(Self {
            path,
            owner,
            browser: Arc::default(),
            cleaned: false,
        })
    }

    fn try_remove_owned_once(&self) -> std::io::Result<()> {
        use winstrata_core::file_identity;

        let identity = file_identity(&self.owner)?.0;
        let current = match Self::open_directory(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        if file_identity(&current)?.0 != identity {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        std::fs::remove_dir_all(&self.path)
    }

    fn browser_stopped(&self) -> std::io::Result<bool> {
        use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::WaitForSingleObject;

        let Some(browser) = self.browser.get() else {
            // 不把仍在创建控制器的目录视为闲置。仅目录和本次回调持有强引用。
            return Ok(Arc::strong_count(&self.browser) == 1);
        };
        // SAFETY: OnceLock 持有当前进程的内核等待句柄。零等待，不阻塞窗口线程。
        match unsafe { WaitForSingleObject(browser.as_raw_handle(), 0) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(std::io::Error::last_os_error()),
        }
    }

    fn wait_for_browser(&self, budget: Duration) -> std::io::Result<()> {
        use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
        };

        let started = std::time::Instant::now();
        loop {
            // 只有本目录与环境/控制器回调持有该 Arc。回调未交回前只泵消息，
            // 不能把缺少句柄当成浏览器已经退出。两个阶段共用同一截止时间。
            let (count, handle) = if let Some(browser) = self.browser.get() {
                (1, browser.as_raw_handle())
            } else if Arc::strong_count(&self.browser) > 1 {
                (0, null_mut())
            } else {
                return Ok(());
            };
            let remaining = budget.saturating_sub(started.elapsed());
            let wait_ms = if remaining.is_zero() {
                0
            } else {
                let slice = remaining.as_millis().min(u128::from(BROWSER_WAIT_SLICE_MS)) as u32;
                slice.max(1)
            };
            // SAFETY: 主循环已退出，STA 尚未释放。无句柄时只等待消息。
            // 有句柄时由 OnceLock 持有。每次分派后都核对同一截止时间。
            let handles = if count == 0 { std::ptr::null() } else { &handle };
            let result = unsafe {
                MsgWaitForMultipleObjectsEx(count, handles, wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            if count == 1 && result == WAIT_OBJECT_0 {
                return Ok(());
            }
            if result == WAIT_TIMEOUT {
                if started.elapsed() >= budget {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                continue;
            }
            if result != WAIT_OBJECT_0 + count {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: 仅在取到消息后读取 MSG，退出中的窗口会忽略新的用户操作。
            let mut message = unsafe { std::mem::zeroed() };
            if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            if started.elapsed() >= budget {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
        }
    }

    fn remove_owned(&self) -> std::io::Result<()> {
        self.remove_owned_with(BROWSER_EXIT_WAIT)
    }

    fn remove_owned_with(&self, browser_wait: Duration) -> std::io::Result<()> {
        #[cfg(debug_assertions)]
        let wait_started = std::time::Instant::now();
        let released = self.wait_for_browser(browser_wait);
        #[cfg(debug_assertions)]
        if self.browser.get().is_some() {
            let _ = writeln!(std::io::stderr(), "WebView2 browser released={} after {:?}", released.is_ok(), wait_started.elapsed());
        }
        released?;

        // 加载器受限、打不开进程句柄或浏览器刚退出仍有短暂缓存句柄未释放时，
        // 独立保留 2,275 ms 有界目录删除重试。每次都重新核对身份。
        let retry_budget = Duration::from_millis(PROFILE_RETRIES_MS.iter().sum());
        let retry_started = std::time::Instant::now();
        let mut delays = PROFILE_RETRIES_MS.into_iter();
        loop {
            match self.try_remove_owned_once() {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::InvalidData => return Err(error),
                Err(error) => {
                    let Some(delay) = delays.next() else { return Err(error) };
                    let remaining = retry_budget.saturating_sub(retry_started.elapsed());
                    if remaining.is_zero() { return Err(error); }
                    std::thread::sleep(Duration::from_millis(delay).min(remaining));
                }
            }
        }
    }
}

impl Drop for WebViewProfile {
    fn drop(&mut self) {
        if self.cleaned {
            return;
        }
        if let Err(error) = self.remove_owned() {
            let _ = writeln!(std::io::stderr(), "WebView2 temporary profile retained ({:?}, OS {:?})",
                error.kind(), error.raw_os_error());
        }
    }
}

enum RetirePoll {
    Pending,
    Cleaned,
    TimedOut(std::io::Error),
    Failed(std::io::Error),
}

// 托盘释放阶段在主 STA 200ms 定时器中非阻塞推进回收，不调用 sleep 阻塞托盘恢复。
struct RetiringProfile {
    profile: WebViewProfile,
    started: Instant,
    budget: Duration,
    retry_started: Option<Instant>,
    next_retry_at: Option<Instant>,
    retry_step: usize,
    count_as_tray_release: bool,
}

impl RetiringProfile {
    fn new(profile: WebViewProfile, count_as_tray_release: bool) -> Self {
        Self::with_budget(profile, BROWSER_EXIT_WAIT, count_as_tray_release)
    }

    fn with_budget(profile: WebViewProfile, budget: Duration, count_as_tray_release: bool) -> Self {
        Self {
            profile,
            started: Instant::now(),
            budget,
            retry_started: None,
            next_retry_at: None,
            retry_step: 0,
            count_as_tray_release,
        }
    }

    fn poll_nonblocking(&mut self, now: Instant) -> RetirePoll {
        match self.profile.browser_stopped() {
            Ok(false) if now.saturating_duration_since(self.started) < self.budget => {
                return RetirePoll::Pending;
            }
            Ok(false) => {
                self.profile.cleaned = true;
                return RetirePoll::TimedOut(std::io::ErrorKind::TimedOut.into());
            }
            Err(error) => {
                self.profile.cleaned = true;
                return RetirePoll::Failed(error);
            }
            Ok(true) => {}
        }
        let retry_started = *self.retry_started.get_or_insert(now);
        let retry_budget = Duration::from_millis(PROFILE_RETRIES_MS.iter().sum());
        if let Some(next_at) = self.next_retry_at
            && now < next_at
        {
            return RetirePoll::Pending;
        }
        match self.profile.try_remove_owned_once() {
            Ok(()) => {
                self.profile.cleaned = true;
                RetirePoll::Cleaned
            }
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                self.profile.cleaned = true;
                RetirePoll::Failed(error)
            }
            Err(error) => {
                let elapsed = now.saturating_duration_since(retry_started);
                if elapsed >= retry_budget || self.retry_step >= PROFILE_RETRIES_MS.len() {
                    self.profile.cleaned = true;
                    RetirePoll::TimedOut(error)
                } else {
                    let delay = Duration::from_millis(PROFILE_RETRIES_MS[self.retry_step]);
                    self.retry_step += 1;
                    let remaining = retry_budget.saturating_sub(elapsed);
                    self.next_retry_at = Some(now + delay.min(remaining));
                    RetirePoll::Pending
                }
            }
        }
    }
}

fn attach_webview(hwnd: HWND, url: &str, generation: u64) -> Option<()> {
    // WebView2 回调是异步的。只保留一份进程级加载器引用，避免每次打开窗口重复加载。
    static LOADER: OnceLock<Option<(CreateEnvironment, Option<GetBrowserVersion>)>> =
        OnceLock::new();
    let Some((create, get_version)) = LOADER.get_or_init(|| {
        let loader = find_loader()?;
        let wide_loader = wide(loader.to_string_lossy().as_ref());
        let module = unsafe { LoadLibraryW(wide_loader.as_ptr()) };
        if module.is_null() {
            return None;
        }
        let symbol = c"CreateCoreWebView2EnvironmentWithOptions";
        let Some(create) = (unsafe { GetProcAddress(module, symbol.as_ptr().cast()) }) else {
            unsafe { windows_sys::Win32::Foundation::FreeLibrary(module) };
            return None;
        };
        // SAFETY: 符号签名来自已核验的 x64 WebView2Loader，模块保留至进程退出。
        let function: CreateEnvironment = unsafe { std::mem::transmute(create) };
        let version_symbol = c"GetAvailableCoreWebView2BrowserVersionString";
        let get_version: Option<GetBrowserVersion> =
            unsafe { GetProcAddress(module, version_symbol.as_ptr().cast()) }
                .map(|proc| unsafe { std::mem::transmute(proc) });
        Some((function, get_version))
    }) else {
        let _ = writeln!(std::io::stderr(), "WebView2 loader unavailable");
        return None;
    };
    let profile = match WebViewProfile::create() {
        Ok(profile) => profile,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "WebView2 profile unavailable ({:?})", error.kind());
            return None;
        }
    };
    use std::os::windows::ffi::OsStrExt;
    let profile_wide: Vec<_> = profile.path.as_os_str().encode_wide().chain([0]).collect();
    #[cfg(debug_assertions)]
    let _ = writeln!(std::io::stderr(), "WebView2 requesting environment");
    let mut pending = Some(profile);
    let browser = with_window_data_mut(hwnd, |state| {
        if state.webview_generation != generation || state.hidden_at.is_some()
            || state.draining_attach || state.active_profile.is_some() || !state.controller.is_null()
        {
            return None;
        }
        let profile = pending.take()?;
        let browser = Arc::clone(&profile.browser);
        state.active_profile = Some(profile);
        Some(browser)
    }).flatten()?;
    let options = EnvOptions::new(target_browser_version(*get_version));
    let handler = Handler::environment(hwnd, generation, wide(url), browser);
    let result = unsafe { create(null_mut(), profile_wide.as_ptr(), options.cast(), handler) };
    // SAFETY: COM 如需异步使用会自行 AddRef，此处只释放调用方的初始引用。
    unsafe {
        env_options_release(options);
        release(handler);
    }
    if result < 0 {
        let _ = writeln!(std::io::stderr(), "WebView2 environment request failed ({result:#x})");
    }
    (result >= 0).then_some(())
}

fn is_amd64_pe(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut dos = [0u8; 64];
    if file.read_exact(&mut dos).is_err() || &dos[0..2] != b"MZ" {
        return false;
    }
    let pe_offset = u32::from_le_bytes([dos[0x3c], dos[0x3d], dos[0x3e], dos[0x3f]]) as u64;
    if std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(pe_offset)).is_err() {
        return false;
    }
    let mut header = [0u8; 6];
    if file.read_exact(&mut header).is_err() || &header[0..4] != b"PE\0\0" {
        return false;
    }
    u16::from_le_bytes([header[4], header[5]]) == 0x8664
}

fn walk_webview_loader(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case("WebView2Loader.dll"))
                && is_amd64_pe(&path)
            {
                return Some(path);
            }
        } else if path.is_dir() {
            if let Some(found) = walk_webview_loader(&path, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn find_loader() -> Option<PathBuf> {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    if let Some(path) = PATH.get().filter(|p| is_amd64_pe(p)) {
        return Some(path.clone());
    }
    let path = discover_loader()?;
    let _ = PATH.set(path.clone());
    Some(path)
}

fn discover_loader() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("WebView2Loader.dll");
            if beside.is_file() && is_amd64_pe(&beside) {
                return Some(beside);
            }
        }
    }
    let roots = [
        std::env::var_os("ProgramFiles(x86)"),
        std::env::var_os("ProgramFiles"),
    ];
    for root in roots.into_iter().flatten() {
        let application = Path::new(&root)
            .join("Microsoft")
            .join("EdgeWebView")
            .join("Application");
        if let Ok(entries) = std::fs::read_dir(&application) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("WebView2Loader.dll");
                if candidate.is_file() && is_amd64_pe(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        let vswhere = Path::new(&pf86)
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if vswhere.is_file() {
            if let Ok(output) = Command::new(&vswhere)
                .args(["-latest", "-products", "*", "-property", "installationPath"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    for line in stdout.lines().map(str::trim).filter(|s| !s.is_empty()) {
                        let root = Path::new(line);
                        for rel in [
                            r"Common7\IDE\CommonExtensions\Microsoft\Markdown\runtimes\win-x64\native\WebView2Loader.dll",
                            r"Common7\IDE\PrivateAssemblies\WebView2Loader.dll",
                        ] {
                            let candidate = root.join(rel);
                            if candidate.is_file() && is_amd64_pe(&candidate) {
                                return Some(candidate);
                            }
                        }
                        let ide = root.join("Common7").join("IDE");
                        if let Some(found) = walk_webview_loader(&ide, 6) {
                            return Some(found);
                        }
                    }
                }
            }
        }
    }
    None
}

type CreateEnvironment = unsafe extern "system" fn(
    *const u16,
    *const u16,
    *mut c_void,
    *mut Handler,
) -> i32;
type GetBrowserVersion = unsafe extern "system" fn(*const u16, *mut *mut u16) -> i32;

#[repr(C)]
struct Handler {
    vtbl: *const HandlerVtbl,
    refs: AtomicU32,
    hwnd: HWND,
    generation: u64,
    url: Vec<u16>,
    browser: Arc<OnceLock<OwnedHandle>>,
    environment: bool,
}

#[repr(C)]
struct HandlerVtbl {
    query: unsafe extern "system" fn(*mut Handler, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut Handler) -> u32,
    release: unsafe extern "system" fn(*mut Handler) -> u32,
    invoke: unsafe extern "system" fn(*mut Handler, i32, *mut c_void) -> i32,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const ENV_HANDLER: Guid = Guid {
    data1: 0x4e8a3389,
    data2: 0xc9d8,
    data3: 0x4bd2,
    data4: [0xb6, 0xb5, 0x12, 0x4f, 0xee, 0x6c, 0xc1, 0x4d],
};
const CONTROLLER_HANDLER: Guid = Guid {
    data1: 0x6c4819f3,
    data2: 0xc9b7,
    data3: 0x4260,
    data4: [0x81, 0x27, 0xc9, 0xf5, 0xbd, 0xe7, 0xf6, 0x8c],
};
const IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
// ICoreWebView2Environment10, Microsoft.Web.WebView2 1.0.2903.40, WebView2.h.
const ENVIRONMENT10: Guid = Guid {
    data1: 0xee0e_b9df,
    data2: 0x6f12,
    data3: 0x46ce,
    data4: [0xb5, 0x3f, 0x3f, 0x47, 0xb9, 0xc9, 0x28, 0xe0],
};
const CONTROLLER2: Guid = Guid {
    data1: 0xc979_903e,
    data2: 0xd4ca,
    data3: 0x4228,
    data4: [0x92, 0xeb, 0x47, 0xee, 0x3f, 0xa9, 0x6e, 0xab],
};
// ICoreWebView2EnvironmentOptions IID from Microsoft.Web.WebView2 1.0.2903.40 WebView2.h.
const ENV_OPTIONS: Guid = Guid {
    data1: 0x2fde_08a8,
    data2: 0x1e9a,
    data3: 0x4766,
    data4: [0x8c, 0x05, 0x95, 0xa9, 0xce, 0xb9, 0xd1, 0xc5],
};
const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;
const E_POINTER: i32 = 0x8000_4003u32 as i32;
const E_OUTOFMEMORY: i32 = 0x8007_000Eu32 as i32;
const BROWSER_ARGS: &str = "--disk-cache-size=1 --media-cache-size=1 --disable-gpu-shader-disk-cache --disable-background-networking --disable-component-update";
const DEFAULT_TARGET_BROWSER_VERSION: &str = "131.0.2903.40";

fn target_browser_version(get_version: Option<GetBrowserVersion>) -> Vec<u16> {
    if let Some(get_version) = get_version {
        let mut raw: *mut u16 = null_mut();
        // SAFETY: WebView2Loader allocates `raw` via CoTaskMemAlloc on S_OK.
        if unsafe { get_version(std::ptr::null(), &mut raw) } >= 0 && !raw.is_null() {
            let mut len = 0usize;
            while unsafe { *raw.add(len) } != 0 {
                len += 1;
            }
            let mut wide_ver = unsafe { std::slice::from_raw_parts(raw, len) }.to_vec();
            unsafe { CoTaskMemFree(raw.cast()) };
            // Strip trailing channel suffix (e.g. "131.0.2903.40 beta") if present.
            if let Some(space) = wide_ver.iter().position(|&c| c == u16::from(b' ')) {
                wide_ver.truncate(space);
            }
            if !wide_ver.is_empty() {
                wide_ver.push(0);
                return wide_ver;
            }
        }
    }
    wide(DEFAULT_TARGET_BROWSER_VERSION)
}

#[repr(C)]
struct EnvOptions {
    vtbl: *const EnvOptionsVtbl,
    refs: AtomicU32,
    target_version: Vec<u16>,
}

#[repr(C)]
struct EnvOptionsVtbl {
    query: unsafe extern "system" fn(*mut EnvOptions, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut EnvOptions) -> u32,
    release: unsafe extern "system" fn(*mut EnvOptions) -> u32,
    get_additional_browser_arguments:
        unsafe extern "system" fn(*mut EnvOptions, *mut *mut u16) -> i32,
    put_additional_browser_arguments:
        unsafe extern "system" fn(*mut EnvOptions, *const u16) -> i32,
    get_language: unsafe extern "system" fn(*mut EnvOptions, *mut *mut u16) -> i32,
    put_language: unsafe extern "system" fn(*mut EnvOptions, *const u16) -> i32,
    get_target_compatible_browser_version:
        unsafe extern "system" fn(*mut EnvOptions, *mut *mut u16) -> i32,
    put_target_compatible_browser_version:
        unsafe extern "system" fn(*mut EnvOptions, *const u16) -> i32,
    get_allow_single_sign_on_using_os_primary_account:
        unsafe extern "system" fn(*mut EnvOptions, *mut i32) -> i32,
    put_allow_single_sign_on_using_os_primary_account:
        unsafe extern "system" fn(*mut EnvOptions, i32) -> i32,
}

impl EnvOptions {
    fn new(target_version: Vec<u16>) -> *mut Self {
        Box::into_raw(Box::new(Self {
            vtbl: &ENV_OPTIONS_VTBL,
            refs: AtomicU32::new(1),
            target_version,
        }))
    }
}

static ENV_OPTIONS_VTBL: EnvOptionsVtbl = EnvOptionsVtbl {
    query: env_options_query,
    add_ref: env_options_add_ref,
    release: env_options_release,
    get_additional_browser_arguments: env_options_get_args,
    put_additional_browser_arguments: env_options_put_string_unimplemented,
    get_language: env_options_get_empty_string,
    put_language: env_options_put_string_unimplemented,
    get_target_compatible_browser_version: env_options_get_target_version,
    put_target_compatible_browser_version: env_options_put_string_unimplemented,
    get_allow_single_sign_on_using_os_primary_account: env_options_get_bool_false,
    put_allow_single_sign_on_using_os_primary_account: env_options_put_bool_unimplemented,
};

unsafe fn alloc_wide_str(encoded: &[u16], value: *mut *mut u16) -> i32 {
    if value.is_null() {
        return E_POINTER;
    }
    let bytes = encoded.len().saturating_mul(std::mem::size_of::<u16>());
    // SAFETY: WebView2 frees the returned LPWSTR using CoTaskMemFree.
    let ptr = unsafe { CoTaskMemAlloc(bytes) }.cast::<u16>();
    if ptr.is_null() {
        unsafe { *value = null_mut() };
        return E_OUTOFMEMORY;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(encoded.as_ptr(), ptr, encoded.len());
        *value = ptr;
    }
    0
}

unsafe extern "system" fn env_options_query(
    this: *mut EnvOptions,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if out.is_null() {
        return E_POINTER;
    }
    if iid.is_null() || this.is_null() {
        unsafe { *out = null_mut() };
        return E_POINTER;
    }
    let guid = unsafe { &*iid };
    if !same_guid(guid, &IUNKNOWN) && !same_guid(guid, &ENV_OPTIONS) {
        unsafe { *out = null_mut() };
        return E_NOINTERFACE;
    }
    unsafe {
        *out = this.cast();
        env_options_add_ref(this);
    }
    0
}

unsafe extern "system" fn env_options_add_ref(this: *mut EnvOptions) -> u32 {
    unsafe { (*this).refs.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn env_options_release(this: *mut EnvOptions) -> u32 {
    let remaining = unsafe { (*this).refs.fetch_sub(1, Ordering::AcqRel) - 1 };
    if remaining == 0 {
        unsafe { drop(Box::from_raw(this)) };
    }
    remaining
}

unsafe extern "system" fn env_options_get_args(
    _this: *mut EnvOptions,
    value: *mut *mut u16,
) -> i32 {
    let encoded = wide(BROWSER_ARGS);
    unsafe { alloc_wide_str(&encoded, value) }
}

unsafe extern "system" fn env_options_get_empty_string(
    _this: *mut EnvOptions,
    value: *mut *mut u16,
) -> i32 {
    unsafe { alloc_wide_str(&[0u16], value) }
}

unsafe extern "system" fn env_options_get_target_version(
    this: *mut EnvOptions,
    value: *mut *mut u16,
) -> i32 {
    if this.is_null() || value.is_null() {
        return E_POINTER;
    }
    let ver = unsafe { &(*this).target_version };
    unsafe { alloc_wide_str(ver, value) }
}

unsafe extern "system" fn env_options_get_bool_false(
    _this: *mut EnvOptions,
    value: *mut i32,
) -> i32 {
    if value.is_null() {
        return E_POINTER;
    }
    unsafe { *value = 0 };
    0
}

unsafe extern "system" fn env_options_put_string_unimplemented(
    _this: *mut EnvOptions,
    _value: *const u16,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn env_options_put_bool_unimplemented(
    _this: *mut EnvOptions,
    _value: i32,
) -> i32 {
    E_NOTIMPL
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WebViewColor {
    a: u8,
    r: u8,
    g: u8,
    b: u8,
}

impl Handler {
    fn environment(
        hwnd: HWND,
        generation: u64,
        url: Vec<u16>,
        browser: Arc<OnceLock<OwnedHandle>>,
    ) -> *mut Self {
        let handler = Box::new(Self {
            vtbl: &ENV_VTBL,
            refs: AtomicU32::new(1),
            hwnd,
            generation,
            url,
            browser,
            environment: true,
        });
        Box::into_raw(handler)
    }
}

fn generation_callback_allowed(
    current_hwnd: isize,
    hwnd: HWND,
    current_generation: u64,
    callback_generation: u64,
    visible: bool,
) -> bool {
    current_hwnd == hwnd as isize && current_generation == callback_generation && visible
}

static ENV_VTBL: HandlerVtbl = HandlerVtbl {
    query: query_interface,
    add_ref: add_ref,
    release: release,
    invoke: invoke_environment,
};
static CONTROLLER_VTBL: HandlerVtbl = HandlerVtbl {
    query: query_interface,
    add_ref: add_ref,
    release: release,
    invoke: invoke_controller,
};

unsafe extern "system" fn query_interface(
    this: *mut Handler,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if iid.is_null() || out.is_null() || this.is_null() {
        return 0x8000_0003u32 as i32;
    }
    let guid = unsafe { &*iid };
    let handler = unsafe { &*this };
    let matches = same_guid(guid, &IUNKNOWN)
        || (handler.environment && same_guid(guid, &ENV_HANDLER))
        || (!handler.environment && same_guid(guid, &CONTROLLER_HANDLER));
    if !matches {
        unsafe { *out = null_mut() };
        return 0x8000_4002u32 as i32;
    }
    unsafe { *out = this.cast() };
    unsafe { add_ref(this) };
    0
}

unsafe extern "system" fn add_ref(this: *mut Handler) -> u32 {
    unsafe { (*this).refs.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn release(this: *mut Handler) -> u32 {
    let remaining = unsafe { (*this).refs.fetch_sub(1, Ordering::AcqRel) - 1 };
    if remaining == 0 {
        unsafe { drop(Box::from_raw(this)) };
    }
    remaining
}

// SAFETY: called on the UI thread with the live environment from its completed
// handler. WebView2.h 1.0.2903.40 defines the inherited slots used below.
// The temporary user-data folder is still needed for browser state and cleanup.
unsafe fn request_controller(
    environment: *mut c_void,
    hwnd: HWND,
    handler: *mut Handler,
) -> i32 {
    type Query = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type Create = unsafe extern "system" fn(*mut c_void, HWND, *mut Handler) -> i32;
    type Options = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type PutBool = unsafe extern "system" fn(*mut c_void, i32) -> i32;
    type WithOptions = unsafe extern "system" fn(*mut c_void, HWND, *mut c_void, *mut Handler) -> i32;

    let base = unsafe { *(environment as *const *const usize) };
    let query: Query = unsafe { std::mem::transmute(*base) };
    let mut env10: *mut c_void = null_mut();
    let hr = unsafe { query(environment, &ENVIRONMENT10, &mut env10) };
    if hr == E_NOINTERFACE {
        // Older runtimes retain the isolated, cache-limited controller.
        let create: Create = unsafe { std::mem::transmute(*base.add(3)) };
        return unsafe { create(environment, hwnd, handler) };
    }
    if hr < 0 || env10.is_null() {
        return if hr < 0 { hr } else { E_POINTER };
    }

    // Use an off-the-record HTTP cache. Even empty disk-cache block files
    // otherwise receive metadata updates during regular dashboard polling.
    let vtbl = unsafe { *(env10 as *const *const usize) };
    let release_env: Release = unsafe { std::mem::transmute(*vtbl.add(2)) };
    let options: Options = unsafe { std::mem::transmute(*vtbl.add(20)) };
    let mut opts: *mut c_void = null_mut();
    let mut hr = unsafe { options(env10, &mut opts) };
    if hr >= 0 && !opts.is_null() {
        let ovtbl = unsafe { *(opts as *const *const usize) };
        let release_opts: Release = unsafe { std::mem::transmute(*ovtbl.add(2)) };
        let set_private: PutBool = unsafe { std::mem::transmute(*ovtbl.add(6)) };
        hr = unsafe { set_private(opts, 1) };
        if hr >= 0 {
            let create: WithOptions = unsafe { std::mem::transmute(*vtbl.add(21)) };
            hr = unsafe { create(env10, hwnd, opts, handler) };
        }
        unsafe { release_opts(opts) };
    } else if hr >= 0 {
        hr = E_POINTER;
    }
    unsafe { release_env(env10) };
    hr
}

fn can_attach(handler: &Handler) -> bool {
    let current = CURRENT_HWND.load(Ordering::Acquire);
    if current != handler.hwnd as isize {
        return false;
    }
    // SAFETY: 仅在绑定的窗口线程读取当前 HWND，不持有 WindowData 借用。
    let visible = unsafe { IsWindowVisible(handler.hwnd) != 0 };
    with_window_data(handler.hwnd, |state| {
        generation_callback_allowed(
            current, handler.hwnd, state.webview_generation, handler.generation, visible,
        ) && !state.draining_attach
            && state.hidden_at.is_none()
            && state.controller.is_null()
            && state.active_profile.as_ref().is_some_and(|p| Arc::ptr_eq(&handler.browser, &p.browser))
    }).unwrap_or(false)
}

unsafe extern "system" fn invoke_environment(this: *mut Handler, result: i32, environment: *mut c_void) -> i32 {
    if result < 0 || environment.is_null() || this.is_null() {
        let _ = writeln!(std::io::stderr(), "WebView2 environment callback failed ({result:#x})");
        return 0;
    }
    let handler = unsafe { &*this };
    if !can_attach(handler) {
        return 0;
    }
    #[cfg(debug_assertions)]
    let _ = writeln!(std::io::stderr(), "WebView2 requesting controller");
    let controller = Box::into_raw(Box::new(Handler {
        vtbl: &CONTROLLER_VTBL,
        refs: AtomicU32::new(1),
        hwnd: handler.hwnd,
        generation: handler.generation,
        url: handler.url.clone(),
        browser: Arc::clone(&handler.browser),
        environment: false,
    }));
    let result = unsafe { request_controller(environment, handler.hwnd, controller) };
    #[cfg(debug_assertions)]
    if result >= 0 {
        let _ = writeln!(std::io::stderr(), "WebView2 controller request returned ({result:#x})");
    }
    // SAFETY: 注册成功后由控制器持有自己的回调引用。同步失败也要释放初始引用。
    unsafe { release(controller) };
    if result < 0 {
        let _ = writeln!(std::io::stderr(), "WebView2 controller request failed ({result:#x})");
    }
    result
}

unsafe extern "system" fn invoke_controller(this: *mut Handler, result: i32, controller: *mut c_void) -> i32 {
    if result < 0 || controller.is_null() || this.is_null() {
        let _ = writeln!(std::io::stderr(), "WebView2 controller callback failed ({result:#x})");
        return 0;
    }
    let handler = unsafe { &*this };
    #[cfg(debug_assertions)]
    let _ = writeln!(std::io::stderr(), "WebView2 controller callback entered");
    type AddRef = unsafe extern "system" fn(*mut c_void) -> u32;
    type GetWebView = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type Navigate = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type QueryInterface = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
    type PutBackgroundColor = unsafe extern "system" fn(*mut c_void, WebViewColor) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    let vtbl = unsafe { *(controller as *const *const usize) };
    let add_ref_ctl: AddRef = unsafe { std::mem::transmute(*vtbl.add(1)) };
    let qi_ctl: QueryInterface = unsafe { std::mem::transmute(*vtbl) };
    if !can_attach(handler) {
        // SAFETY: 迟到的控制器不接收导航。保留原目录的进程句柄供回收。
        unsafe { close_unattached_controller(controller, &handler.browser) };
        return 0;
    }
    let mut ctl2: *mut c_void = null_mut();
    if unsafe { qi_ctl(controller, &CONTROLLER2, &mut ctl2) } >= 0 && !ctl2.is_null() {
        let ctl2_vtbl = unsafe { *(ctl2 as *const *const usize) };
        let put_bg: PutBackgroundColor = unsafe { std::mem::transmute(*ctl2_vtbl.add(27)) };
        let rel_ctl2: Release = unsafe { std::mem::transmute(*ctl2_vtbl.add(2)) };
        unsafe {
            let _ = put_bg(ctl2, WebViewColor { a: 0, r: 0, g: 0, b: 0 });
            rel_ctl2(ctl2);
        }
    }
    // 回调期间控制器有效。完成可能分派消息的 COM 操作前不向窗口移交引用。
    // 隐藏、恢复和退出都能作废本次请求，因此在导航和移交前分别重新核对。
    if !can_attach(handler) {
        unsafe { close_unattached_controller(controller, &handler.browser) };
        return 0;
    }
    let mut bounds = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(handler.hwnd, &mut bounds) };
    let get_webview: GetWebView = unsafe { std::mem::transmute(*vtbl.add(25)) };
    let mut webview = null_mut();
    if unsafe { get_webview(controller, &mut webview) } < 0 || webview.is_null() {
        unsafe { close_unattached_controller(controller, &handler.browser) };
        return 0;
    }
    // SAFETY: 持有刚取得的 ICoreWebView2 引用，下面无论能否导航都配对释放。
    if let Some(process) = unsafe { browser_process(webview) } {
        let _ = handler.browser.set(process);
    }
    let view_vtbl = unsafe { *(webview as *const *const Navigate) };
    unsafe { controller_put_bounds(controller, bounds) };
    let navigated = can_attach(handler)
        && unsafe { (*view_vtbl.add(5))(webview, handler.url.as_ptr()) } >= 0;
    let release: Release = unsafe { std::mem::transmute(*view_vtbl.add(2)) };
    unsafe { release(webview) };
    if navigated && can_attach(handler) {
        unsafe { controller_put_visible(controller, 1) };
    }
    // SAFETY: 新的唯一引用交给仍有效的窗口，或在失效时立即关闭并释放。
    unsafe { add_ref_ctl(controller) };
    let attached = navigated && can_attach(handler)
        && with_window_data_mut(handler.hwnd, |state| {
            state.controller = controller;
            state.attached = true;
            set_tray_webview_state(state, WEBVIEW_STATE_ATTACHED);
        }).is_some();
    if !attached {
        unsafe { release_controller(controller) };
    } else {
        set_attached_snapshot(true);
        #[cfg(debug_assertions)]
        let _ = writeln!(std::io::stderr(), "WebView2 controller attached");
    }
    0
}

// SAFETY: 调用方须保证 controller 是有效 ICoreWebView2Controller COM 指针（WebView2 1.0.2903.40）。
unsafe fn controller_put_visible(controller: *mut c_void, visible: i32) {
    type PutBool = unsafe extern "system" fn(*mut c_void, i32) -> i32;
    // SAFETY: WebView2.h 1.0.2903.40 ICoreWebView2Controller 槽位 4 为 put_IsVisible(BOOL)。
    let vtbl = unsafe { *(controller as *const *const usize) };
    let put_visible: PutBool = unsafe { std::mem::transmute(*vtbl.add(4)) };
    unsafe {
        let _ = put_visible(controller, visible);
    }
}

unsafe fn controller_put_bounds(controller: *mut c_void, bounds: RECT) {
    type PutBounds = unsafe extern "system" fn(*mut c_void, RECT) -> i32;
    let vtbl = unsafe { *(controller as *const *const usize) };
    let put_bounds: PutBounds = unsafe { std::mem::transmute(*vtbl.add(6)) };
    unsafe { put_bounds(controller, bounds) };
}

unsafe fn close_unattached_controller(controller: *mut c_void, browser: &OnceLock<OwnedHandle>) {
    type Ref = unsafe extern "system" fn(*mut c_void) -> u32;
    type GetWebView = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    // SAFETY: 沿用已核验的 WebView2 1.0.2903.40 接口槽位。只释放自己取得的引用。
    unsafe {
        let table = *(controller as *const *const usize);
        let add_ref: Ref = std::mem::transmute(*table.add(1));
        let get_webview: GetWebView = std::mem::transmute(*table.add(25));
        add_ref(controller);
        let mut view = null_mut();
        if get_webview(controller, &mut view) >= 0 && !view.is_null() {
            if let Some(process) = browser_process(view) {
                let _ = browser.set(process);
            }
            let release: Ref = std::mem::transmute(*(*(view as *const *const usize)).add(2));
            release(view);
        }
        release_controller(controller);
    }
}

unsafe fn release_controller(controller: *mut c_void) {
    type Close = unsafe extern "system" fn(*mut c_void) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    let vtbl = unsafe { *(controller as *const *const usize) };
    type PutVisible = unsafe extern "system" fn(*mut c_void, i32) -> i32;
    // SAFETY: 与挂载时相同的 ICoreWebView2Controller，先停止显示，
    // 再发出 Close 并配对释放本窗口的引用。隐藏失败也必须继续关闭。
    let put_visible: PutVisible = unsafe { std::mem::transmute(*vtbl.add(4)) };
    let close: Close = unsafe { std::mem::transmute(*vtbl.add(24)) };
    let release: Release = unsafe { std::mem::transmute(*vtbl.add(2)) };
    let (hidden, closed) = unsafe {
        let hidden = put_visible(controller, 0);
        let closed = close(controller);
        release(controller);
        (hidden, closed)
    };
    if hidden < 0 || closed < 0 {
        let _ = writeln!(std::io::stderr(), "WebView2 shutdown returned ({hidden:#x}, {closed:#x})");
    }
}

fn same_guid(left: &Guid, right: &Guid) -> bool {
    left.data1 == right.data1
        && left.data2 == right.data2
        && left.data3 == right.data3
        && left.data4 == right.data4
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[test]
fn temporary_profile_keeps_live_browser_data_and_cleans_after_exit() {
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, WM_APP};

    let retry_budget = Duration::from_millis(PROFILE_RETRIES_MS.iter().sum());
    assert_eq!(BROWSER_EXIT_WAIT, Duration::from_secs(10));
    assert_eq!(retry_budget, Duration::from_millis(2_275));
    assert_ne!(BROWSER_EXIT_WAIT, retry_budget);

    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let marker = path.join("owned");
    std::fs::write(&marker, b"active").unwrap();
    // 用无名事件精确控制等待边界。超时前后都不得遍历仍在使用的目录。
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    assert!(!event.is_null());
    // SAFETY: 仅向本次守卫转移一个非空事件句柄，发出信号前保持存活。
    profile.browser.set(unsafe { OwnedHandle::from_raw_handle(event) }).unwrap();
    // 只向当前测试线程投递标记。退回单纯阻塞等待时，这条消息会留在队列里。
    const MARK: u32 = WM_APP + 31;
    // SAFETY: 首次 PeekMessageW 建立本线程队列。标记不携带指针，也没有窗口接收者。
    let mut message = unsafe { std::mem::zeroed() };
    let mut take_marker = || unsafe { PeekMessageW(&mut message, null_mut(), MARK, MARK, PM_REMOVE) };
    assert_eq!(take_marker(), 0);
    assert_ne!(unsafe { PostMessageW(null_mut(), MARK, 0, 0) }, 0);
    assert_eq!(
        profile
            .remove_owned_with(Duration::from_millis(300))
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(take_marker(), 0);
    assert_eq!(std::fs::read(marker).unwrap(), b"active");
    assert_ne!(unsafe { SetEvent(event) }, 0);
    drop(profile);
    assert!(!path.exists());
}

#[test]
fn temporary_profile_waits_for_unfinished_controller_without_deleting_the_directory() {
    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let pending = Arc::clone(&profile.browser);
    let marker = path.join("active");
    std::fs::write(&marker, b"open").unwrap();
    assert_eq!(
        profile.remove_owned_with(Duration::from_millis(50)).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(std::fs::read(marker).unwrap(), b"open");
    drop(pending);
    drop(profile);
    assert!(!path.exists());
}

#[test]
fn temporary_profile_retries_until_the_last_cache_handle_is_released() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::mpsc;
    let profile = WebViewProfile::create().unwrap();
    let directory = profile.path.join("cache");
    std::fs::create_dir(&directory).unwrap();
    let busy = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(directory.join("active"))
        .unwrap();
    let (begin, ready) = mpsc::channel();
    let closer = std::thread::spawn(move || {
        ready.recv().unwrap();
        std::thread::sleep(Duration::from_millis(900));
        drop(busy);
    });
    begin.send(()).unwrap();
    profile.remove_owned().unwrap();
    closer.join().unwrap();
    assert!(!profile.path.exists());
}

#[test]
fn temporary_profile_preserves_a_replacement_and_removes_only_its_own_files() {
    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let replacement = WebViewProfile::create().unwrap();
    let original = replacement.path.clone();
    let displaced = path.with_extension("moved");
    std::fs::write(path.join("cache"), b"temporary").unwrap();
    std::fs::write(original.join("keep"), b"other profile").unwrap();
    std::fs::rename(&path, &displaced).unwrap();
    std::fs::rename(&original, &path).unwrap();
    assert_eq!(profile.remove_owned().unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(std::fs::read(path.join("keep")).unwrap(), b"other profile");
    std::fs::rename(&path, &original).unwrap();
    std::fs::rename(&displaced, &path).unwrap();
    drop(profile);
    assert!(!path.exists());
    assert!(original.join("keep").exists());
    drop(replacement);
    assert!(!original.exists());
}

#[test]
fn webview_callback_balances_registration_and_caller_references() {
    let handler = Handler::environment(null_mut(), 1, Vec::new(), Arc::default());
    let mut registered = null_mut();
    // SAFETY: 只使用本模块构造的真实回调。每份引用只释放一次，归零后不再访问。
    unsafe {
        assert_eq!(query_interface(handler, &ENV_HANDLER, &mut registered), 0);
        assert_eq!(registered, handler.cast());
        assert_eq!(release(handler), 1);
        assert_eq!(release(registered.cast()), 0);
        let rejected = Handler::environment(null_mut(), 1, Vec::new(), Arc::default());
        assert_eq!(release(rejected), 0);
    }
}

#[test]
fn environment_options_balances_refs_and_allocates_browser_args() {
    unsafe extern "system" fn fake_get_version(
        _folder: *const u16,
        out: *mut *mut u16,
    ) -> i32 {
        let encoded = wide("132.0.2957.0 beta");
        unsafe { alloc_wide_str(&encoded, out) }
    }

    let read_cotask_string = |ptr: *mut u16| unsafe {
        assert!(!ptr.is_null());
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16(std::slice::from_raw_parts(ptr, len)).unwrap();
        CoTaskMemFree(ptr.cast());
        text
    };

    let options = EnvOptions::new(target_browser_version(Some(fake_get_version)));
    let fallback = target_browser_version(None);
    assert_eq!(fallback, wide(DEFAULT_TARGET_BROWSER_VERSION));

    let mut queried = null_mut();
    let mut unknown = null_mut();
    let mut rejected = null_mut();
    let mut args_ptr: *mut u16 = null_mut();
    let mut lang_ptr: *mut u16 = null_mut();
    let mut version_ptr: *mut u16 = null_mut();
    let mut sso: i32 = 1;
    // SAFETY: 只操作本模块构造的真实 COM 对象，逐项核验接口查询、引用计数与 CoTaskMem 分配释放。
    unsafe {
        assert_eq!(env_options_query(options, &ENV_OPTIONS, &mut queried), 0);
        assert_eq!(queried, options.cast());
        assert_eq!(env_options_query(options, &IUNKNOWN, &mut unknown), 0);
        assert_eq!(unknown, options.cast());
        assert_eq!(env_options_query(options, &ENV_HANDLER, &mut rejected), E_NOINTERFACE);
        assert!(rejected.is_null());
        assert_eq!(env_options_add_ref(options), 4);
        assert_eq!(env_options_release(options), 3);

        assert_eq!(env_options_get_args(options, null_mut()), E_POINTER);
        assert_eq!(env_options_get_args(options, &mut args_ptr), 0);
        let args = read_cotask_string(args_ptr);
        assert!(args.contains("--disk-cache-size=1"), "{args}");
        assert!(args.contains("--disable-gpu-shader-disk-cache"), "{args}");

        assert_eq!(env_options_get_empty_string(options, null_mut()), E_POINTER);
        assert_eq!(env_options_get_empty_string(options, &mut lang_ptr), 0);
        assert_eq!(read_cotask_string(lang_ptr), "");

        assert_eq!(env_options_get_target_version(options, null_mut()), E_POINTER);
        assert_eq!(env_options_get_target_version(options, &mut version_ptr), 0);
        assert_eq!(read_cotask_string(version_ptr), "132.0.2957.0");

        assert_eq!(env_options_get_bool_false(options, &mut sso), 0);
        assert_eq!(sso, 0);
        assert_eq!(env_options_put_string_unimplemented(options, std::ptr::null()), E_NOTIMPL);
        assert_eq!(env_options_put_bool_unimplemented(options, 1), E_NOTIMPL);

        assert_eq!(env_options_release(unknown.cast()), 2);
        assert_eq!(env_options_release(queried.cast()), 1);
        assert_eq!(env_options_release(options), 0);
    }
}

#[test]
fn stale_generation_and_hidden_window_callbacks_are_rejected() {
    let hwnd = 0x1234isize as HWND;
    assert!(generation_callback_allowed(hwnd as isize, hwnd, 2, 2, true));
    assert!(!generation_callback_allowed(hwnd as isize, hwnd, 3, 2, true));
    assert!(!generation_callback_allowed(hwnd as isize, hwnd, 2, 2, false));
    assert!(!generation_callback_allowed(0, hwnd, 2, 2, true));
}

#[test]
fn retiring_profile_waits_for_late_controller_before_touching_directory() {
    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let callback = Arc::clone(&profile.browser);
    let mut retiring = RetiringProfile::new(profile, false);
    let now = retiring.started + Duration::from_secs(3);
    assert!(matches!(retiring.poll_nonblocking(now), RetirePoll::Pending));
    assert!(retiring.retry_started.is_none());
    assert!(path.is_dir());
    drop(callback);
    assert!(matches!(retiring.poll_nonblocking(now), RetirePoll::Cleaned));
    assert!(!path.exists());
}

#[test]
fn retiring_profile_polls_nonblockingly_and_cleans_after_signal() {
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let marker = path.join("cache");
    std::fs::write(&marker, b"live").unwrap();
    // SAFETY: 创建无名手动复位事件，由 OwnedHandle 接管并在函数结束时释放。
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    assert!(!event.is_null());
    profile
        .browser
        .set(unsafe { OwnedHandle::from_raw_handle(event) })
        .unwrap();

    let mut retiring = RetiringProfile::new(profile, true);
    let started = Instant::now();
    assert!(matches!(
        retiring.poll_nonblocking(Instant::now()),
        RetirePoll::Pending
    ));
    assert!(started.elapsed() < Duration::from_millis(200));
    assert_eq!(std::fs::read(&marker).unwrap(), b"live");

    // SAFETY: event 句柄仍由 retiring.profile.browser 持有且有效。
    assert_ne!(unsafe { SetEvent(event) }, 0);
    assert!(matches!(
        retiring.poll_nonblocking(Instant::now()),
        RetirePoll::Cleaned
    ));
    assert!(!path.exists());
}

#[test]
fn retiring_profile_times_out_nonblockingly_when_budget_expires() {
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let marker = path.join("cache");
    std::fs::write(&marker, b"still-alive").unwrap();
    // SAFETY: 创建无名手动复位事件，由 OwnedHandle 持有。
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    assert!(!event.is_null());
    profile
        .browser
        .set(unsafe { OwnedHandle::from_raw_handle(event) })
        .unwrap();

    let mut retiring = RetiringProfile::with_budget(profile, Duration::from_millis(50), true);
    assert!(matches!(
        retiring.poll_nonblocking(retiring.started),
        RetirePoll::Pending
    ));
    let timed_out = retiring.poll_nonblocking(retiring.started + Duration::from_millis(60));
    assert!(matches!(
        timed_out,
        RetirePoll::TimedOut(ref err) if err.kind() == std::io::ErrorKind::TimedOut
    ));
    assert_eq!(std::fs::read(&marker).unwrap(), b"still-alive");
    // SAFETY: event 仍由 retiring.profile.browser 持有。
    assert_ne!(unsafe { SetEvent(event) }, 0);
    drop(retiring);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn retiring_profile_rejects_replaced_directory_and_reparse_point() {
    let profile = WebViewProfile::create().unwrap();
    let path = profile.path.clone();
    let replacement = WebViewProfile::create().unwrap();
    let replacement_path = replacement.path.clone();
    let displaced = path.with_extension("displaced");
    std::fs::write(path.join("owned"), b"temp").unwrap();
    std::fs::write(replacement_path.join("keep"), b"other").unwrap();

    std::fs::rename(&path, &displaced).unwrap();
    std::fs::rename(&replacement_path, &path).unwrap();
    let mut retiring = RetiringProfile::new(profile, true);
    let result = retiring.poll_nonblocking(Instant::now());
    assert!(matches!(
        result,
        RetirePoll::Failed(ref err) if err.kind() == std::io::ErrorKind::InvalidData
    ));
    assert_eq!(std::fs::read(path.join("keep")).unwrap(), b"other");
    std::fs::rename(&path, &replacement_path).unwrap();
    std::fs::rename(&displaced, &path).unwrap();
    drop(retiring);
    let _ = std::fs::remove_dir_all(&path);
    drop(replacement);

    // 验证 reparse point (NTFS junction) 同样被拒绝，不删除目标目录内容。
    let profile2 = WebViewProfile::create().unwrap();
    let path2 = profile2.path.clone();
    let displaced2 = path2.with_extension("displaced2");
    let victim = path2.with_extension("victim");
    std::fs::create_dir(&victim).unwrap();
    std::fs::write(victim.join("keep"), b"victim-data").unwrap();
    std::fs::rename(&path2, &displaced2).unwrap();
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&path2)
        .arg(&victim)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if status.is_ok_and(|out| out.status.success()) {
        let mut retiring2 = RetiringProfile::new(profile2, true);
        let res = retiring2.poll_nonblocking(Instant::now());
        assert!(matches!(
            res,
            RetirePoll::Failed(ref err) if err.kind() == std::io::ErrorKind::InvalidData
        ));
        assert_eq!(std::fs::read(victim.join("keep")).unwrap(), b"victim-data");
        let _ = std::fs::remove_dir(&path2);
        drop(retiring2);
    } else {
        let mut profile2 = profile2;
        profile2.cleaned = true;
        drop(profile2);
    }
    let _ = std::fs::remove_dir_all(&displaced2);
    let _ = std::fs::remove_dir_all(&victim);
}
