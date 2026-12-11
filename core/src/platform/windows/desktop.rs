//! 每次 Node 启动独占一个不可切换的后台桌面，宿主不切换桌面或更改已有对象的 ACL。

use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSID, SECURITY_ATTRIBUTES};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CREATEWINDOW, DESKTOP_READ_CONTROL, DESKTOP_READOBJECTS,
    DESKTOP_WRITEOBJECTS, HDESK,
};

use super::security::{LocalBlock, sid_text};
use super::{check, current_id, fresh_id};

pub(crate) struct PluginDesktop {
    handle: HDESK,
    name: Vec<u16>,
}

impl PluginDesktop {
    /// # Safety
    /// `sid` 必须来自本次启动的 AppContainer 配置，并在本函数返回前保持有效。
    pub(crate) unsafe fn create(sid: PSID) -> io::Result<Self> {
        let user = current_id()?;
        let package = sid_text(sid)?;
        let name: Vec<u16> = format!("WinStrata-{}\0", fresh_id()?)
            .encode_utf16()
            .collect();
        // 低完整性标签只用于新对象。包 SID 不获得切换桌面、挂钩、写 ACL 或更换所有者的权限。
        let access = DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS;
        let owner = access | DESKTOP_READ_CONTROL;
        let sddl: Vec<u16> = format!(
            "O:{user}D:P(A;;0x{owner:x};;;{user})(A;;0x{access:x};;;{package})S:(ML;;NW;;;LW)\0"
        )
        .encode_utf16()
        .collect();
        let mut raw = null_mut();
        // 描述符及 UTF-16 字符串覆盖整个创建调用。桌面句柄只由宿主持有。
        unsafe {
            check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut raw,
                null_mut(),
            ))?;
        }
        let descriptor = LocalBlock(raw);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let handle =
            unsafe { CreateDesktopW(name.as_ptr(), null(), null(), 0, owner, &attributes) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { handle, name })
    }

    pub(crate) fn startup_name(&mut self) -> *mut u16 {
        self.name.as_mut_ptr()
    }
}

impl Drop for PluginDesktop {
    fn drop(&mut self) {
        // HDESK 必须用 CloseDesktop 关闭，不能交给 CloseHandle。
        unsafe { CloseDesktop(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows_sys::Win32::Security::FreeSid;
    use windows_sys::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
    use windows_sys::Win32::System::StationsAndDesktops::{
        DESKTOP_SWITCHDESKTOP, GetUserObjectInformationW, OpenDesktopW, UOI_IO,
    };

    #[test]
    fn private_desktops_are_distinct_and_close_independently() {
        let mut sid = null_mut();
        let profile: Vec<_> = "WinStrata.Desktop.Test\0".encode_utf16().collect();
        // 只派生 SID，不注册配置文件。创建完成后桌面保存自己的安全描述符副本。
        assert_eq!(
            unsafe { DeriveAppContainerSidFromAppContainerName(profile.as_ptr(), &mut sid) },
            0
        );
        let first = unsafe { PluginDesktop::create(sid) };
        let second = unsafe { PluginDesktop::create(sid) };
        unsafe { FreeSid(sid) };
        let first = first.unwrap();
        let second = second.unwrap();
        assert_ne!(first.name, second.name);
        for desktop in [&first, &second] {
            let mut receives_input = -1i32;
            let mut bytes = 0;
            check(unsafe {
                GetUserObjectInformationW(
                    desktop.handle,
                    UOI_IO,
                    (&mut receives_input as *mut i32).cast(),
                    size_of_val(&receives_input) as u32,
                    &mut bytes,
                )
            })
            .unwrap();
            assert_eq!(receives_input, 0);
            // 仅请求切换权限，绝不实际切换输入桌面。
            let switch =
                unsafe { OpenDesktopW(desktop.name.as_ptr(), 0, 0, DESKTOP_SWITCHDESKTOP) };
            assert!(switch.is_null());
            assert_eq!(
                io::Error::last_os_error().raw_os_error(),
                Some(ERROR_ACCESS_DENIED as i32)
            );
        }
        let name = first.name.clone();
        let exists = |name: &[u16]| {
            let handle = unsafe { OpenDesktopW(name.as_ptr(), 0, 0, DESKTOP_READOBJECTS) };
            if handle.is_null() {
                return false;
            }
            assert_ne!(unsafe { CloseDesktop(handle) }, 0);
            true
        };
        assert!(exists(&name));
        drop(first);
        assert!(!exists(&name));
        assert!(exists(&second.name));
    }
}
