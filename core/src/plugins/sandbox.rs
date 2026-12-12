//! 语言插件进程的操作系统隔离。
//!
//! Linux 在解释器加载时套用 Landlock，并由预加载库拒绝网络和新程序。
//! 规则无法建立时不启动进程。

#[cfg(unix)]
mod linux {
    use std::fs::File;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use super::super::PluginError;

    const SYS_CREATE: libc::c_long = 444;
    const SYS_ADD: libc::c_long = 445;
    const VERSION_FLAG: libc::c_long = 1;
    const RULE_PATH: libc::c_long = 1;
    const FS_EXECUTE: u64 = 1 << 0;
    const FS_WRITE_FILE: u64 = 1 << 1;
    const FS_READ_FILE: u64 = 1 << 2;
    const FS_READ_DIR: u64 = 1 << 3;
    const FS_REMOVE_DIR: u64 = 1 << 4;
    const FS_REMOVE_FILE: u64 = 1 << 5;
    const FS_MAKE_DIR: u64 = 1 << 7;
    const FS_MAKE_REG: u64 = 1 << 8;
    const FS_REFER: u64 = 1 << 13;
    const FS_TRUNCATE: u64 = 1 << 14;
    const FS_IOCTL_DEV: u64 = 1 << 15;
    const NET_BIND_TCP: u64 = 1 << 0;
    const NET_CONNECT_TCP: u64 = 1 << 1;

    #[repr(C)]
    struct RulesetAttr {
        handled_access_fs: u64,
        handled_access_net: u64,
    }

    #[repr(C)]
    struct PathBeneath {
        allowed_access: u64,
        parent_fd: i32,
        _pad: u32,
    }

    pub struct Ruleset {
        fd: i32,
    }

    impl Drop for Ruleset {
        fn drop(&mut self) {
            unsafe { libc::close(self.fd) };
        }
    }

    impl Ruleset {
        pub fn fd(&self) -> i32 {
            self.fd
        }
    }

    pub fn prepare(
        read: &[impl AsRef<Path>],
        write: &[impl AsRef<Path>],
    ) -> Result<Ruleset, PluginError> {
        let abi = unsafe { libc::syscall(SYS_CREATE, 0, 0, VERSION_FLAG) };
        if abi < 1 {
            return Err(unavailable("landlock is not available"));
        }
        let mut handled = FS_EXECUTE
            | FS_WRITE_FILE
            | FS_READ_FILE
            | FS_READ_DIR
            | FS_REMOVE_DIR
            | FS_REMOVE_FILE
            | FS_MAKE_DIR
            | FS_MAKE_REG;
        if abi >= 2 {
            handled |= FS_REFER;
        }
        if abi >= 3 {
            handled |= FS_TRUNCATE;
        }
        if abi >= 5 {
            handled |= FS_IOCTL_DEV;
        }
        let net = if abi >= 4 {
            NET_BIND_TCP | NET_CONNECT_TCP
        } else {
            0
        };
        let attr = RulesetAttr {
            handled_access_fs: handled,
            handled_access_net: net,
        };
        let fd = unsafe {
            libc::syscall(
                SYS_CREATE,
                &attr as *const RulesetAttr,
                size_of::<RulesetAttr>() as libc::c_long,
                0,
            )
        };
        if fd < 0 {
            return Err(unavailable("landlock ruleset was rejected"));
        }
        let ruleset = Ruleset { fd: fd as i32 };
        let read_access = (FS_EXECUTE | FS_READ_FILE | FS_READ_DIR) & handled;
        let write_access = (read_access
            | FS_WRITE_FILE
            | FS_REMOVE_DIR
            | FS_REMOVE_FILE
            | FS_MAKE_DIR
            | FS_MAKE_REG
            | FS_REFER
            | FS_TRUNCATE)
            & handled;
        for path in read {
            add_path(ruleset.fd, path.as_ref(), read_access)?;
        }
        for path in write {
            add_path(ruleset.fd, path.as_ref(), write_access)?;
        }
        // 描述符需要穿过 exec，预加载库才能套用同一份规则。
        if unsafe { libc::fcntl(ruleset.fd, libc::F_SETFD, 0) } != 0 {
            return Err(unavailable("landlock descriptor could not be inherited"));
        }
        Ok(ruleset)
    }

    fn add_path(ruleset: i32, path: &Path, access: u64) -> Result<(), PluginError> {
        let file = open_path(path)?;
        let metadata = file
            .metadata()
            .map_err(|error| unavailable(error.to_string()))?;
        // 文件规则不能带目录权限，否则内核拒绝字符设备。
        let access = if metadata.is_dir() {
            access
        } else {
            access & FS_READ_FILE
        };
        if access == 0 {
            return Ok(());
        }
        let attr = PathBeneath {
            allowed_access: access,
            parent_fd: file.as_raw_fd(),
            _pad: 0,
        };
        let result = unsafe {
            libc::syscall(
                SYS_ADD,
                ruleset as libc::c_long,
                RULE_PATH,
                &attr as *const PathBeneath,
                0,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(unavailable(format!("landlock rejected {}", path.display())))
        }
    }

    fn open_path(path: &Path) -> Result<File, PluginError> {
        let mut bytes = path.as_os_str().as_bytes().to_vec();
        bytes.push(0);
        let fd = unsafe { libc::open(bytes.as_ptr().cast(), libc::O_PATH | libc::O_CLOEXEC) };
        if fd < 0 {
            Err(unavailable(format!(
                "isolation path is missing: {}",
                path.display()
            )))
        } else {
            Ok(unsafe { File::from_raw_fd(fd) })
        }
    }

    fn unavailable(detail: impl ToString) -> PluginError {
        PluginError::new("isolation_unavailable", detail.to_string())
    }
}

#[cfg(unix)]
pub(super) use linux::prepare as prepare_linux;

#[cfg(windows)]
mod windows {
    use std::ffi::{OsStr, c_void};
    use std::fs::File;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, MutexGuard};

    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT,
        INVALID_HANDLE_VALUE, LocalFree, SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Security::Authorization::{
        EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, GetSecurityInfo,
        NO_MULTIPLE_TRUSTEE, REVOKE_ACCESS, SE_FILE_OBJECT, SetEntriesInAclW,
        SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
    };
    use windows_sys::Win32::Security::Isolation::{
        CreateAppContainerProfile, DeleteAppContainerProfile,
    };
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION,
        FreeSid, GetAce, GetSecurityDescriptorControl, GetSidIdentifierAuthority,
        GetSidSubAuthority, GetSidSubAuthorityCount, INHERIT_ONLY_ACE,
        InitializeSecurityDescriptor, NO_PROPAGATE_INHERIT_ACE, OBJECT_INHERIT_ACE,
        PROTECTED_DACL_SECURITY_INFORMATION, PSID, SE_DACL_AUTO_INHERIT_REQ,
        SE_DACL_AUTO_INHERITED, SE_DACL_PROTECTED, SECURITY_ATTRIBUTES, SECURITY_CAPABILITIES,
        SECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR_CONTROL, SetKernelObjectSecurity,
        SetSecurityDescriptorControl, SetSecurityDescriptorDacl, TOKEN_DUPLICATE, TOKEN_QUERY,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ALL_ACCESS, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_EXECUTE,
        FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_ALWAYS, OPEN_EXISTING, READ_CONTROL, WRITE_DAC,
    };
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::SystemServices::{
        ACCESS_ALLOWED_ACE_TYPE, SECURITY_DESCRIPTOR_REVISION,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
        DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
        GetExitCodeProcess, InitializeProcThreadAttributeList, OpenProcessToken,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
        UpdateProcThreadAttribute, WaitForSingleObject,
    };
    use winstrata_protocols::PluginVersion;

    use super::super::PluginError;
    use super::super::process::{Live, Reap};
    use crate::platform::PluginDesktop;

    // 串行化共享运行时前缀的读改写 DACL 操作，防止并发测试或多插件启停相互覆盖。
    static ACL_LOCK: Mutex<()> = Mutex::new(());

    fn acl_lock() -> MutexGuard<'static, ()> {
        ACL_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) struct GrantRecord {
        path: PathBuf,
        protected: bool,
        propagate: bool,
    }

    struct Guard {
        process: OwnedHandle,
        job: OwnedHandle,
        _desktop: Option<PluginDesktop>,
        _profile: Profile,
        pid: u32,
    }

    // SAFETY: 进程、作业和未附着的私有桌面句柄可跨线程关闭。Profile 独占 SID，
    // 调度线程转交整个守卫，不共享可变状态，也不实现 Sync。
    unsafe impl Send for Guard {}

    impl Drop for Guard {
        fn drop(&mut self) {
            // 退出码可能先于退出信号可见。先回收进程，再按字段顺序关闭作业、桌面及配置。
            let _ = terminate_and_wait(self.process.as_raw_handle());
        }
    }

    impl Guard {
        fn resume_in_job(self, thread: &OwnedHandle) -> Result<Self, PluginError> {
            if unsafe {
                AssignProcessToJobObject(self.job.as_raw_handle(), self.process.as_raw_handle())
            } == 0
            {
                return Err(io_error("job assignment"));
            }
            if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                return Err(io_error("resume"));
            }
            Ok(self)
        }
    }

    fn exit_status(process: HANDLE, timeout_ms: u32) -> std::io::Result<Option<i32>> {
        match unsafe { WaitForSingleObject(process, timeout_ms) } {
            WAIT_OBJECT_0 => {
                let mut code = 0;
                if unsafe { GetExitCodeProcess(process, &mut code) } == 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(Some(code as i32))
            }
            WAIT_TIMEOUT => Ok(None),
            _ => Err(std::io::Error::last_os_error()),
        }
    }

    fn terminate_and_wait(process: HANDLE) -> std::io::Result<i32> {
        let stopped = unsafe { TerminateProcess(process, 1) };
        let error = (stopped == 0).then(std::io::Error::last_os_error);
        // 已退出的进程可能拒绝重复终止。进程句柄的信号才表示回收完成。
        exit_status(process, 3_000)?
            .ok_or_else(|| error.unwrap_or_else(|| std::io::ErrorKind::TimedOut.into()))
    }

    impl Reap for Guard {
        fn id(&self) -> u32 {
            self.pid
        }

        fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
            exit_status(self.process.as_raw_handle(), 0)
        }

        fn kill(&mut self) {
            unsafe { TerminateProcess(self.process.as_raw_handle(), 1) };
        }

        fn wait(&mut self) -> std::io::Result<i32> {
            let process = self.process.as_raw_handle();
            match exit_status(process, 3_000)? {
                Some(code) => Ok(code),
                None => terminate_and_wait(process),
            }
        }
    }

    struct Profile {
        name: Vec<u16>,
        sid: PSID,
        granted: Vec<GrantRecord>,
    }

    impl Drop for Profile {
        fn drop(&mut self) {
            revoke_all(&self.granted, self.sid);
            unsafe {
                DeleteAppContainerProfile(self.name.as_ptr());
                FreeSid(self.sid);
            }
        }
    }

    pub fn spawn_windows(
        command: &Command,
        state: &Path,
        python_prefix: Option<&Path>,
        node_prefix: Option<&Path>,
        read: &[impl AsRef<Path>],
        version: PluginVersion,
    ) -> Result<Live, PluginError> {
        let (stdin, stdout, handles) = pipes(state)?;
        let guard = launch_contained(
            command,
            state,
            python_prefix,
            node_prefix,
            read,
            &[state],
            handles,
        )?;
        Live::from_pipes(Box::new(guard), stdin, stdout, version)
    }

    /// 仅供内置工作台使用。保留进程、作业、私有桌面和权限记录，直至子进程退出。
    #[doc(hidden)]
    pub struct ScriptChild(Guard);

    impl ScriptChild {
        pub fn spawn(
            command: &Command,
            state: &Path,
            prefix: &Path,
            python: bool,
            allow_private: bool,
            debug: bool,
        ) -> Result<Self, PluginError> {
            if !Path::new(command.get_program()).is_absolute() || !prefix.is_absolute() {
                return Err(PluginError::new(
                    "isolation_unavailable",
                    "absolute interpreter required",
                ));
            }
            if state.file_name() != Some(OsStr::new("strata.script")) {
                return Err(PluginError::new(
                    "isolation_unavailable",
                    "invalid workbench state",
                ));
            }
            let root = crate::platform::Anchor::open(&crate::drive_path(state))?;
            let child = |name: &str| -> Result<PathBuf, PluginError> {
                let path = state.join(name);
                let metadata = std::fs::symlink_metadata(&path)?;
                if !metadata.is_dir() || is_reparse_or_symlink(&metadata) {
                    return Err(PluginError::new(
                        "isolation_unavailable",
                        "invalid workbench directory",
                    ));
                }
                Ok(path)
            };
            let sources = child("sources")?;
            let private = child("private")?;
            let debug_dir = child("debug")?;
            let mut read = vec![sources.as_path()];
            let mut write = Vec::new();
            if allow_private {
                write.push(private.as_path());
            } else {
                read.push(private.as_path());
            }
            if debug {
                write.push(debug_dir.as_path());
            }
            let output = |name: &str| -> Result<OwnedHandle, PluginError> {
                let file = crate::files::open_lock(&root, name)?;
                file.set_len(0)?;
                Ok(file.into())
            };
            // 仅将固定的三个句柄交给解释器。输出文件由宿主创建，不授予脚本写工作台的权限。
            let handles = [
                File::open("NUL")?.into(),
                output("script-stdout.log")?,
                output("script-stderr.log")?,
            ];
            launch_contained(
                command,
                &private,
                python.then_some(prefix),
                (!python).then_some(prefix),
                &read,
                &write,
                handles,
            )
            .map(Self)
        }

        pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
            use std::os::windows::process::ExitStatusExt;
            self.0
                .try_wait()
                .map(|status| status.map(|code| std::process::ExitStatus::from_raw(code as u32)))
        }

        pub fn kill(&mut self) -> std::io::Result<()> {
            terminate_and_wait(self.0.process.as_raw_handle()).map(|_| ())
        }

        pub fn wait(&mut self) -> std::io::Result<i32> {
            self.0.wait()
        }
    }

    fn launch_contained(
        command: &Command,
        state: &Path,
        python_prefix: Option<&Path>,
        node_prefix: Option<&Path>,
        read: &[impl AsRef<Path>],
        write: &[&Path],
        handles: [OwnedHandle; 3],
    ) -> Result<Guard, PluginError> {
        let (name, sid) = container_profile()?;
        let mut profile = Profile {
            name,
            sid,
            granted: Vec::new(),
        };
        {
            let _acl_guard = acl_lock();
            if let Some(prefix) = python_prefix {
                grant_python_prefix(prefix, profile.sid, &mut profile.granted)?;
            }
            if let Some(prefix) = node_prefix {
                grant_node_prefix(prefix, profile.sid, &mut profile.granted)?;
            }
            for path in read {
                grant_tree(path.as_ref(), profile.sid, false, &mut profile.granted)?;
            }
            for path in write {
                grant_tree(path, profile.sid, true, &mut profile.granted)?;
            }
        }
        let job = job()?;
        let mut desktop = if node_prefix.is_some() {
            // 配置文件在此处仍持有 SID。新桌面不可用时不允许退回宿主桌面。
            Some(
                unsafe { PluginDesktop::create(profile.sid) }.map_err(|error| {
                    PluginError::new(
                        "isolation_unavailable",
                        format!("private Node desktop: {error}"),
                    )
                })?,
            )
        } else {
            None
        };
        for handle in &handles {
            // SAFETY: 数组独占三个句柄，任一失败均由数组析构回收。
            if unsafe {
                SetHandleInformation(
                    handle.as_raw_handle(),
                    HANDLE_FLAG_INHERIT,
                    HANDLE_FLAG_INHERIT,
                )
            } == 0
            {
                return Err(io_error("script stream inheritance"));
            }
        }
        let inherited = handles.each_ref().map(AsRawHandle::as_raw_handle);
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        if let Some(desktop) = desktop.as_mut() {
            startup.StartupInfo.lpDesktop = desktop.startup_name();
        }
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = inherited[0];
        startup.StartupInfo.hStdOutput = inherited[1];
        startup.StartupInfo.hStdError = inherited[2];
        let mut list_size = 0usize;
        unsafe {
            InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut list_size);
        }
        let mut list = vec![0usize; list_size.div_ceil(size_of::<usize>())];
        if unsafe {
            InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), 2, 0, &mut list_size)
        } == 0
        {
            return Err(io_error("process attribute list"));
        }
        // 继承的桌面句柄优先于 lpDesktop。严格限制为该进程的三个标准流。
        if unsafe {
            UpdateProcThreadAttribute(
                list.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                inherited.as_ptr().cast(),
                size_of_val(&inherited),
                null_mut(),
                null(),
            )
        } == 0
        {
            let error = io_error("standard handle list");
            unsafe { DeleteProcThreadAttributeList(list.as_mut_ptr().cast()) };
            return Err(error);
        }
        let mut capabilities = SECURITY_CAPABILITIES {
            AppContainerSid: profile.sid,
            Capabilities: null_mut(),
            CapabilityCount: 0,
            Reserved: 0,
        };
        if unsafe {
            UpdateProcThreadAttribute(
                list.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                &mut capabilities as *mut SECURITY_CAPABILITIES as *const _,
                size_of::<SECURITY_CAPABILITIES>(),
                null_mut(),
                null(),
            )
        } == 0
        {
            let error = io_error("AppContainer attribute");
            unsafe { DeleteProcThreadAttributeList(list.as_mut_ptr().cast()) };
            return Err(error);
        }
        startup.lpAttributeList = list.as_mut_ptr().cast();
        let mut token = null_mut();
        if unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY | TOKEN_DUPLICATE,
                &mut token,
            )
        } == 0
        {
            let error = io_error("current user token");
            unsafe { DeleteProcThreadAttributeList(list.as_mut_ptr().cast()) };
            return Err(error);
        }
        let mut environment = null_mut();
        // 空令牌配出来的环境会让 CreateProcess 返回 203。计划 004 用当前用户令牌避免了这一点。
        let built = unsafe { CreateEnvironmentBlock(&mut environment, token, 0) };
        let error = (built == 0).then(|| io_error("process environment"));
        unsafe { CloseHandle(token) };
        if let Some(error) = error {
            unsafe { DeleteProcThreadAttributeList(list.as_mut_ptr().cast()) };
            return Err(error);
        }
        let program = wide(command.get_program());
        let mut cmdline = command_line(command, node_prefix.is_some());
        let directory = wide(state.as_os_str());
        let mut info = PROCESS_INFORMATION::default();
        let created = unsafe {
            CreateProcessW(
                program.as_ptr(),
                cmdline.as_mut_ptr(),
                null(),
                null(),
                1,
                CREATE_SUSPENDED
                    | CREATE_NO_WINDOW
                    | CREATE_UNICODE_ENVIRONMENT
                    | EXTENDED_STARTUPINFO_PRESENT,
                environment,
                directory.as_ptr(),
                &startup as *const STARTUPINFOEXW as *const _,
                &mut info,
            )
        };
        let creation_error = (created == 0).then(|| io_error("language process"));
        unsafe {
            DestroyEnvironmentBlock(environment);
            DeleteProcThreadAttributeList(list.as_mut_ptr().cast());
        }
        drop(handles);
        if let Some(error) = creation_error {
            return Err(error);
        }
        let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
        let thread = unsafe { OwnedHandle::from_raw_handle(info.hThread) };
        // 从创建成功起由同一守卫负责回收，包括分配作业或恢复主线程失败的路径。
        let guard = Guard {
            process,
            job,
            _desktop: desktop,
            _profile: profile,
            pid: info.dwProcessId,
        }
        .resume_in_job(&thread)?;
        Ok(guard)
    }

    fn raw_handle(handle: &OwnedHandle) -> HANDLE {
        use std::os::windows::io::AsRawHandle;
        handle.as_raw_handle()
    }

    fn container_profile() -> Result<(Vec<u16>, PSID), PluginError> {
        let guid = crate::platform::fresh_id().map_err(|e| {
            PluginError::new(
                "isolation_unavailable",
                format!("AppContainer identity: {e}"),
            )
        })?;
        create_profile(wide(OsStr::new(&format!("ws015{guid}"))))
    }

    fn create_profile(profile: Vec<u16>) -> Result<(Vec<u16>, PSID), PluginError> {
        let mut sid = null_mut();
        let hr = unsafe {
            CreateAppContainerProfile(
                profile.as_ptr(),
                profile.as_ptr(),
                profile.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if hr < 0 {
            // 创建失败时调用方不拥有该配置，不能删除其他实例正在使用的同名配置。
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("AppContainer profile was rejected: {hr:#x}"),
            ));
        }
        Ok((profile, sid))
    }

    fn is_volume_root(path: &Path) -> bool {
        path.components().all(|component| {
            matches!(
                component,
                std::path::Component::Prefix(_) | std::path::Component::RootDir
            )
        })
    }

    fn is_reparse_or_symlink(metadata: &std::fs::Metadata) -> bool {
        metadata.file_type().is_symlink()
            || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }

    fn skip_python_lib_dir(name: &str) -> bool {
        // site-packages 含有宿主第三方包必须隔离；其余为测试集或 GUI/建环境组件，零能力单进程沙箱既不使用也不应批量改写其 ACL。
        name.eq_ignore_ascii_case("site-packages")
            || name.eq_ignore_ascii_case("test")
            || name.eq_ignore_ascii_case("tests")
            || name.eq_ignore_ascii_case("idlelib")
            || name.eq_ignore_ascii_case("tkinter")
            || name.eq_ignore_ascii_case("turtledemo")
            || name.eq_ignore_ascii_case("ensurepip")
            || name.eq_ignore_ascii_case("venv")
    }

    fn grant_tree(
        root: &Path,
        sid: PSID,
        write: bool,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        let root = std::fs::canonicalize(root).map_err(|error| {
            PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
        })?;
        if is_volume_root(&root) {
            return Err(PluginError::new(
                "isolation_unavailable",
                "sandbox grant would cover a volume root",
            ));
        }
        let mut visited = 0u32;
        grant_one(&root, sid, write, true, granted)?;
        if root.is_dir() {
            walk_grant(&root, &root, sid, write, &mut visited, granted)?;
        }
        Ok(())
    }

    /// 只对前缀根目录及其顶层文件做非继承单句柄授权，不触发子树重传播，也不暴露宿主扩展目录。
    fn grant_prefix_files(
        prefix: &Path,
        sid: PSID,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<PathBuf, PluginError> {
        let prefix = std::fs::canonicalize(prefix).map_err(|error| {
            PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
        })?;
        if is_volume_root(&prefix) {
            return Err(PluginError::new(
                "isolation_unavailable",
                "sandbox grant would cover a volume root",
            ));
        }
        grant_one(&prefix, sid, false, false, granted)?;
        for entry in std::fs::read_dir(&prefix).map_err(|error| {
            PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
        })? {
            let entry = entry.map_err(|error| {
                PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
            })?;
            let path = entry.path();
            let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
                PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
            })?;
            if is_reparse_or_symlink(&metadata) || metadata.is_dir() {
                continue;
            }
            grant_one(&path, sid, false, false, granted)?;
        }
        Ok(prefix)
    }

    fn grant_node_prefix(
        prefix: &Path,
        sid: PSID,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        grant_prefix_files(prefix, sid, granted).map(|_| ())
    }

    fn grant_python_prefix(
        prefix: &Path,
        sid: PSID,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        let prefix = grant_prefix_files(prefix, sid, granted)?;
        let dlls = prefix.join("DLLs");
        if dlls.is_dir() {
            grant_tree(&dlls, sid, false, granted)?;
        }
        let lib = prefix.join("Lib");
        if lib.is_dir() {
            grant_one(&lib, sid, false, false, granted)?;
            for entry in std::fs::read_dir(&lib).map_err(|error| {
                PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
            })? {
                let entry = entry.map_err(|error| {
                    PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
                })?;
                let path = entry.path();
                let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
                    PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
                })?;
                if is_reparse_or_symlink(&metadata) {
                    continue;
                }
                if metadata.is_dir() {
                    let name = path
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or("");
                    if skip_python_lib_dir(name) {
                        continue;
                    }
                    grant_tree(&path, sid, false, granted)?;
                } else {
                    grant_one(&path, sid, false, false, granted)?;
                }
            }
        }
        Ok(())
    }

    fn walk_grant(
        dir: &Path,
        root: &Path,
        sid: PSID,
        write: bool,
        visited: &mut u32,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        for entry in std::fs::read_dir(dir).map_err(|error| {
            PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
        })? {
            let entry = entry.map_err(|error| {
                PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
            })?;
            let path = entry.path();
            let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
                PluginError::new("isolation_unavailable", format!("sandbox path: {error}"))
            })?;
            if is_reparse_or_symlink(&metadata) {
                continue;
            }
            if metadata.is_dir() {
                let Ok(canonical) = std::fs::canonicalize(&path) else {
                    continue;
                };
                if !canonical.starts_with(root) {
                    continue;
                }
            }
            *visited += 1;
            if *visited > 20_000 {
                return Err(PluginError::new(
                    "isolation_unavailable",
                    "sandbox grant exceeded the file limit",
                ));
            }
            // 未受保护的后代通过根目录的 OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE 自动继承，仅补授受保护节点。
            if is_dacl_protected(&path)? {
                grant_one(&path, sid, write, metadata.is_dir(), granted)?;
            }
            if metadata.is_dir() {
                walk_grant(&path, root, sid, write, visited, granted)?;
            }
        }
        Ok(())
    }

    fn is_dacl_protected(path: &Path) -> Result<bool, PluginError> {
        let handle = open_dac_handle(path, READ_CONTROL).map_err(|status| {
            PluginError::new(
                "isolation_unavailable",
                format!("security descriptor was not read: {status}"),
            )
        })?;
        let mut descriptor = null_mut();
        let mut old_acl = null_mut();
        let status = unsafe {
            GetSecurityInfo(
                raw_handle(&handle),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old_acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("security descriptor was not read: {status}"),
            ));
        }
        let mut control = 0;
        let mut revision = 0;
        let protected = unsafe {
            GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) != 0
                && control & SE_DACL_PROTECTED != 0
        };
        unsafe { LocalFree(descriptor) };
        Ok(protected)
    }

    fn effective_file_rx(mask: u32) -> u32 {
        let mut rx = mask & (FILE_GENERIC_READ | FILE_GENERIC_EXECUTE);
        if mask & GENERIC_ALL != 0 {
            rx |= FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
        }
        if mask & GENERIC_READ != 0 {
            rx |= FILE_GENERIC_READ;
        }
        if mask & GENERIC_EXECUTE != 0 {
            rx |= FILE_GENERIC_EXECUTE;
        }
        rx
    }

    fn all_application_packages_sid(sid: PSID) -> bool {
        if sid.is_null() {
            return false;
        }
        // S-1-15-2-1 为 ALL APPLICATION PACKAGES，已在所有零能力 AppContainer 令牌中默认启用。
        unsafe {
            let authority = GetSidIdentifierAuthority(sid);
            if authority.is_null() || (*authority).Value != [0, 0, 0, 0, 0, 15] {
                return false;
            }
            let count = GetSidSubAuthorityCount(sid);
            if count.is_null() || *count != 2 {
                return false;
            }
            let first = GetSidSubAuthority(sid, 0);
            let second = GetSidSubAuthority(sid, 1);
            !first.is_null() && !second.is_null() && *first == 2 && *second == 1
        }
    }

    /// 检查 DACL 是否已通过 S-1-15-2-1 授予只读执行权限；遇到任何非允许 ACE 立即保守返回 false。
    fn has_all_app_packages_read(acl: *const ACL, inheritable_dir: bool) -> bool {
        if acl.is_null() {
            return false;
        }
        let needed = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
        let mut self_rx = 0u32;
        let mut obj_rx = 0u32;
        let mut cont_rx = 0u32;
        unsafe {
            let count = (*acl).AceCount;
            for index in 0..count {
                let mut raw = null_mut();
                if GetAce(acl, u32::from(index), &mut raw) == 0 || raw.is_null() {
                    return false;
                }
                let header = &*raw.cast::<ACE_HEADER>();
                if u32::from(header.AceType) != ACCESS_ALLOWED_ACE_TYPE {
                    return false;
                }
                let ace = &*raw.cast::<ACCESS_ALLOWED_ACE>();
                let sid: PSID = std::ptr::addr_of!(ace.SidStart).cast_mut().cast();
                if !all_application_packages_sid(sid) {
                    continue;
                }
                let flags = u32::from(header.AceFlags);
                let rx = effective_file_rx(ace.Mask);
                if flags & INHERIT_ONLY_ACE == 0 {
                    self_rx |= rx;
                }
                if flags & NO_PROPAGATE_INHERIT_ACE == 0 {
                    if flags & OBJECT_INHERIT_ACE != 0 {
                        obj_rx |= rx;
                    }
                    if flags & CONTAINER_INHERIT_ACE != 0 {
                        cont_rx |= rx;
                    }
                }
            }
        }
        self_rx == needed && (!inheritable_dir || (obj_rx == needed && cont_rx == needed))
    }

    fn last_win32_error() -> u32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32
    }

    fn open_dac_handle(path: &Path, desired_access: u32) -> Result<OwnedHandle, u32> {
        let name = wide(path.as_os_str());
        // 同时打开重解析点本身与目录句柄，不跟随符号链接或挂载点。
        let raw = unsafe {
            CreateFileW(
                name.as_ptr(),
                desired_access,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        };
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            return Err(last_win32_error());
        }
        Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
    }

    /// 仅更新单个内核句柄自身的 DACL，保留自动继承与受保护控制位，不触发 ntmarta 子树遍历重传播。
    fn write_handle_dacl(
        handle: HANDLE,
        old_control: SECURITY_DESCRIPTOR_CONTROL,
        new_acl: *const ACL,
    ) -> Result<(), u32> {
        let mut sd: SECURITY_DESCRIPTOR = unsafe { std::mem::zeroed() };
        let sd_ptr: *mut c_void = (&mut sd as *mut SECURITY_DESCRIPTOR).cast();
        if unsafe { InitializeSecurityDescriptor(sd_ptr, SECURITY_DESCRIPTOR_REVISION) } == 0 {
            return Err(last_win32_error());
        }
        if unsafe { SetSecurityDescriptorDacl(sd_ptr, 1, new_acl, 0) } == 0 {
            return Err(last_win32_error());
        }
        let mut set_bits: SECURITY_DESCRIPTOR_CONTROL = 0;
        if old_control & SE_DACL_PROTECTED != 0 {
            set_bits |= SE_DACL_PROTECTED;
        }
        if old_control & SE_DACL_AUTO_INHERITED != 0 {
            set_bits |= SE_DACL_AUTO_INHERIT_REQ | SE_DACL_AUTO_INHERITED;
        }
        if set_bits != 0
            && unsafe {
                SetSecurityDescriptorControl(
                    sd_ptr,
                    SE_DACL_PROTECTED | SE_DACL_AUTO_INHERIT_REQ | SE_DACL_AUTO_INHERITED,
                    set_bits,
                )
            } == 0
        {
            return Err(last_win32_error());
        }
        if unsafe { SetKernelObjectSecurity(handle, DACL_SECURITY_INFORMATION, sd_ptr) } == 0 {
            return Err(last_win32_error());
        }
        Ok(())
    }

    fn grant_one(
        path: &Path,
        sid: PSID,
        write: bool,
        inheritable: bool,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        if inheritable && path.is_dir() {
            grant_propagating(path, sid, write, granted)
        } else {
            grant_single(path, sid, write, granted)
        }
    }

    fn grant_single(
        path: &Path,
        sid: PSID,
        write: bool,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        let handle = match open_dac_handle(path, READ_CONTROL | WRITE_DAC) {
            Ok(handle) => handle,
            Err(write_err) => {
                if !write && let Ok(read_handle) = open_dac_handle(path, READ_CONTROL) {
                    let mut descriptor = null_mut();
                    let mut old_acl: *mut ACL = null_mut();
                    let status = unsafe {
                        GetSecurityInfo(
                            raw_handle(&read_handle),
                            SE_FILE_OBJECT,
                            DACL_SECURITY_INFORMATION,
                            null_mut(),
                            null_mut(),
                            &mut old_acl,
                            null_mut(),
                            &mut descriptor,
                        )
                    };
                    if status == 0 {
                        let already = has_all_app_packages_read(old_acl, false);
                        unsafe { LocalFree(descriptor) };
                        if already {
                            return Ok(());
                        }
                    }
                }
                return Err(PluginError::new(
                    "isolation_unavailable",
                    format!("sandbox grant was rejected: {write_err}"),
                ));
            }
        };
        let mut descriptor = null_mut();
        let mut old_acl: *mut ACL = null_mut();
        let status = unsafe {
            GetSecurityInfo(
                raw_handle(&handle),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old_acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("security descriptor was not read: {status}"),
            ));
        }
        if !write && has_all_app_packages_read(old_acl, false) {
            unsafe { LocalFree(descriptor) };
            return Ok(());
        }
        let mut old_control: SECURITY_DESCRIPTOR_CONTROL = 0;
        let mut revision = 0;
        if unsafe { GetSecurityDescriptorControl(descriptor, &mut old_control, &mut revision) } == 0
        {
            let err = last_win32_error();
            unsafe { LocalFree(descriptor) };
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("security descriptor control was not read: {err}"),
            ));
        }
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: if write {
                FILE_ALL_ACCESS
            } else {
                FILE_GENERIC_READ | FILE_GENERIC_EXECUTE
            },
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: 0,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid.cast(),
            },
        };
        let mut new_acl: *mut ACL = null_mut();
        let merged = unsafe { SetEntriesInAclW(1, &entry, old_acl, &mut new_acl) };
        unsafe { LocalFree(descriptor) };
        if merged != 0 {
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("sandbox grant was not merged: {merged}"),
            ));
        }
        let written = write_handle_dacl(raw_handle(&handle), old_control, new_acl);
        unsafe { LocalFree(new_acl.cast()) };
        match written {
            Ok(()) => {
                granted.push(GrantRecord {
                    path: path.to_path_buf(),
                    protected: old_control & SE_DACL_PROTECTED != 0,
                    propagate: false,
                });
                Ok(())
            }
            Err(err) => Err(PluginError::new(
                "isolation_unavailable",
                format!("sandbox grant was rejected: {err}"),
            )),
        }
    }

    fn grant_propagating(
        path: &Path,
        sid: PSID,
        write: bool,
        granted: &mut Vec<GrantRecord>,
    ) -> Result<(), PluginError> {
        let name = wide(path.as_os_str());
        let mut descriptor = null_mut();
        let mut old_acl: *mut ACL = null_mut();
        let status = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old_acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("security descriptor was not read: {status}"),
            ));
        }
        if !write && has_all_app_packages_read(old_acl, true) {
            unsafe { LocalFree(descriptor) };
            return Ok(());
        }
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: if write {
                FILE_ALL_ACCESS
            } else {
                FILE_GENERIC_READ | FILE_GENERIC_EXECUTE
            },
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid.cast(),
            },
        };
        let mut new_acl: *mut ACL = null_mut();
        let merged = unsafe { SetEntriesInAclW(1, &entry, old_acl, &mut new_acl) };
        let mut control = 0;
        let mut revision = 0;
        let protected = unsafe {
            GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) != 0
                && control & SE_DACL_PROTECTED != 0
        };
        unsafe { LocalFree(descriptor) };
        if merged != 0 {
            return Err(PluginError::new(
                "isolation_unavailable",
                format!("sandbox grant was not merged: {merged}"),
            ));
        }
        // 只写 DACL 会清掉 SE_DACL_PROTECTED。私有目录随后会因不再受保护而被拒绝。
        let mut information = DACL_SECURITY_INFORMATION;
        if protected {
            information |= PROTECTED_DACL_SECURITY_INFORMATION;
        }
        let written = unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                information,
                null_mut(),
                null_mut(),
                new_acl,
                null(),
            )
        };
        unsafe { LocalFree(new_acl.cast()) };
        if written == 0 {
            granted.push(GrantRecord {
                path: path.to_path_buf(),
                protected,
                propagate: true,
            });
            Ok(())
        } else {
            Err(PluginError::new(
                "isolation_unavailable",
                format!("sandbox grant was rejected: {written}"),
            ))
        }
    }

    fn revoke_all(granted: &[GrantRecord], sid: PSID) {
        if sid.is_null() || granted.is_empty() {
            return;
        }
        let _acl_guard = acl_lock();
        for record in granted.iter().rev() {
            if !record.path.exists() {
                continue;
            }
            if record.propagate {
                revoke_propagating(&record.path, record.protected, sid);
            } else {
                revoke_single(&record.path, sid);
            }
        }
    }

    fn revoke_single(path: &Path, sid: PSID) {
        let Ok(handle) = open_dac_handle(path, READ_CONTROL | WRITE_DAC) else {
            return;
        };
        let mut descriptor = null_mut();
        let mut old_acl: *mut ACL = null_mut();
        let status = unsafe {
            GetSecurityInfo(
                raw_handle(&handle),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old_acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return;
        }
        let mut old_control: SECURITY_DESCRIPTOR_CONTROL = 0;
        let mut revision = 0;
        if unsafe { GetSecurityDescriptorControl(descriptor, &mut old_control, &mut revision) } == 0
        {
            unsafe { LocalFree(descriptor) };
            return;
        }
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: 0,
            grfAccessMode: REVOKE_ACCESS,
            grfInheritance: 0,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid.cast(),
            },
        };
        let mut new_acl: *mut ACL = null_mut();
        let merged = unsafe { SetEntriesInAclW(1, &entry, old_acl, &mut new_acl) };
        unsafe { LocalFree(descriptor) };
        if merged != 0 {
            return;
        }
        let _ = write_handle_dacl(raw_handle(&handle), old_control, new_acl);
        unsafe { LocalFree(new_acl.cast()) };
    }

    fn revoke_propagating(path: &Path, protected: bool, sid: PSID) {
        let name = wide(path.as_os_str());
        let mut descriptor = null_mut();
        let mut old_acl: *mut ACL = null_mut();
        let status = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old_acl,
                null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 {
            return;
        }
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: 0,
            grfAccessMode: REVOKE_ACCESS,
            grfInheritance: 0,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_UNKNOWN,
                ptstrName: sid.cast(),
            },
        };
        let mut new_acl: *mut ACL = null_mut();
        let merged = unsafe { SetEntriesInAclW(1, &entry, old_acl, &mut new_acl) };
        unsafe { LocalFree(descriptor) };
        if merged != 0 {
            return;
        }
        let mut information = DACL_SECURITY_INFORMATION;
        if protected {
            information |= PROTECTED_DACL_SECURITY_INFORMATION;
        }
        unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                information,
                null_mut(),
                null_mut(),
                new_acl,
                null(),
            );
            LocalFree(new_acl.cast());
        }
    }

    fn job() -> Result<OwnedHandle, PluginError> {
        let handle = unsafe { CreateJobObjectW(null(), null()) };
        if handle.is_null() {
            return Err(io_error("job"));
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        if unsafe {
            SetInformationJobObject(
                handle.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err(io_error("job limits"));
        }
        Ok(handle)
    }

    fn pipes(state: &Path) -> Result<(File, File, [OwnedHandle; 3]), PluginError> {
        let inherit = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let mut child_in = null_mut();
        let mut parent_write = null_mut();
        let mut parent_read = null_mut();
        let mut child_out = null_mut();
        if unsafe { CreatePipe(&mut child_in, &mut parent_write, &inherit, 0) } == 0 {
            return Err(io_error("plugin pipes"));
        }
        // 每个已创建的句柄立即交给唯一所有者，后续任何失败都能自动关闭。
        let child_in = unsafe { OwnedHandle::from_raw_handle(child_in) };
        let stdin = unsafe { File::from_raw_handle(parent_write) };
        if unsafe { CreatePipe(&mut parent_read, &mut child_out, &inherit, 0) } == 0 {
            return Err(io_error("plugin pipes"));
        }
        let child_out = unsafe { OwnedHandle::from_raw_handle(child_out) };
        let stdout = unsafe { File::from_raw_handle(parent_read) };
        if unsafe { SetHandleInformation(parent_write, HANDLE_FLAG_INHERIT, 0) } == 0
            || unsafe { SetHandleInformation(parent_read, HANDLE_FLAG_INHERIT, 0) } == 0
        {
            return Err(io_error("parent pipe flags"));
        }
        let log = wide(state.join("stderr.log").as_os_str());
        let child_err = unsafe {
            CreateFileW(
                log.as_ptr(),
                FILE_GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                &inherit,
                OPEN_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            )
        };
        if child_err.is_null() || child_err == (-1isize as HANDLE) {
            return Err(io_error("plugin stderr"));
        }
        let child_err = unsafe { OwnedHandle::from_raw_handle(child_err) };
        Ok((stdin, stdout, [child_in, child_out, child_err]))
    }

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(Some(0)).collect()
    }

    fn command_line(command: &Command, node: bool) -> Vec<u16> {
        let mut parts = Vec::new();
        parts.push(quote(command.get_program()));
        if node {
            // SDK 与工作台入口都经过宿主检查。避免 Node 逐级读取未授权的卷根目录。
            parts.push(quote(OsStr::new("--preserve-symlinks-main")));
            parts.push(quote(OsStr::new("--preserve-symlinks")));
        }
        for arg in command.get_args() {
            parts.push(quote(arg));
        }
        wide(OsStr::new(&parts.join(" ")))
    }

    fn quote(value: &OsStr) -> String {
        let text = value.to_string_lossy();
        format!("\"{}\"", text.replace('"', "\\\""))
    }

    fn io_error(step: &str) -> PluginError {
        PluginError::new(
            "isolation_unavailable",
            format!("{step}: {}", std::io::Error::last_os_error()),
        )
    }

    #[cfg(test)]
    mod tests {
        use std::fs;
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};

        use super::*;
        use crate::platform::path_security;

        #[test]
        fn failed_launch_reaps_the_suspended_process_before_returning() {
            use std::os::windows::process::CommandExt;

            for step in ["job assignment", "resume"] {
                let (name, sid) = container_profile().unwrap();
                let profile = Profile {
                    name,
                    sid,
                    granted: Vec::new(),
                };
                let desktop = unsafe { PluginDesktop::create(profile.sid) }.unwrap();
                let valid_job = job().unwrap();
                let child = Command::new(std::env::current_exe().unwrap())
                    .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
                    .spawn()
                    .unwrap();
                let pid = child.id();
                let process: OwnedHandle = child.into();
                let witness = process.try_clone().unwrap();
                // 用有效的进程句柄替代作业或线程句柄，使真实 Win32 调用拒绝对象类型。
                let job = if step == "job assignment" {
                    process.try_clone().unwrap()
                } else {
                    valid_job
                };
                let guard = Guard {
                    process,
                    job,
                    _desktop: Some(desktop),
                    _profile: profile,
                    pid,
                };
                let error = guard
                    .resume_in_job(&witness)
                    .err()
                    .expect("invalid object must fail");
                let original = std::io::Error::from_raw_os_error(6);
                assert_eq!(error.detail(), format!("{step}: {original}"));
                assert_eq!(exit_status(witness.as_raw_handle(), 0).unwrap(), Some(1));
            }
        }

        #[test]
        fn existing_appcontainer_profile_remains_owned_by_its_creator() {
            let (name, sid) = container_profile().unwrap();
            let owner = Profile {
                name,
                sid,
                granted: Vec::new(),
            };
            for _ in 0..2 {
                let err = create_profile(owner.name.clone()).unwrap_err();
                assert_eq!(err.code(), "isolation_unavailable");
                assert!(err.detail().contains("0x800700b7"), "{err}");
            }
        }

        fn scratch_dir() -> PathBuf {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "winstrata-sandbox-acl-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).unwrap();
            let _ = Command::new("icacls.exe")
                .arg(&dir)
                .arg("/inheritance:d")
                .output()
                .unwrap();
            let _ = Command::new("icacls.exe")
                .arg(&dir)
                .args(["/remove", "*S-1-15-2-1"])
                .output()
                .unwrap();
            dir
        }

        fn sddl_of(path: &Path) -> String {
            path_security(path)
                .unwrap_or_else(|err| panic!("path_security {}: {err}", path.display()))
                .sddl
                .unwrap_or_else(|| panic!("missing sddl for {}", path.display()))
        }

        #[test]
        fn python_prefix_grants_bytecode_skips_site_packages_and_preserves_auto_inheritance() {
            let root = scratch_dir();
            let prefix = root.join("Python312");
            fs::create_dir_all(prefix.join("DLLs")).unwrap();
            fs::create_dir_all(prefix.join("Lib/__pycache__")).unwrap();
            fs::create_dir_all(prefix.join("Lib/encodings")).unwrap();
            fs::create_dir_all(prefix.join("Lib/site-packages")).unwrap();
            fs::create_dir_all(prefix.join("Lib/test")).unwrap();
            fs::create_dir_all(prefix.join("Lib/idlelib")).unwrap();

            let py_exe = prefix.join("python.exe");
            let socket_pyd = prefix.join("DLLs/_socket.pyd");
            let socket_py = prefix.join("Lib/socket.py");
            let socket_pyc = prefix.join("Lib/__pycache__/socket.cpython-312.pyc");
            let enc_init = prefix.join("Lib/encodings/__init__.py");
            let host_pkg = prefix.join("Lib/site-packages/host_only.py");
            let stdlib_test = prefix.join("Lib/test/regrtest_fixture.py");
            let idle_file = prefix.join("Lib/idlelib/idle.py");

            for file in [
                &py_exe,
                &socket_pyd,
                &socket_py,
                &socket_pyc,
                &enc_init,
                &host_pkg,
                &stdlib_test,
                &idle_file,
            ] {
                fs::write(file, b"stub").unwrap();
            }

            let before_prefix = sddl_of(&prefix);
            let before_lib = sddl_of(&prefix.join("Lib"));
            let before_site = sddl_of(&prefix.join("Lib/site-packages"));
            assert!(
                before_prefix.contains("ID") && !before_prefix.contains("D:P"),
                "expected auto-inherited unprotected prefix SDDL, got: {before_prefix}"
            );

            let (name, sid) = container_profile().unwrap();
            let mut profile = Profile {
                name,
                sid,
                granted: Vec::new(),
            };
            grant_python_prefix(&prefix, profile.sid, &mut profile.granted).unwrap();

            // 顶层目录与顶层文件应获得单对象非继承 AppContainer ACE，且保留原有自动继承标记 ID、不置 D:P。
            for single in [&prefix, &py_exe, &prefix.join("Lib"), &socket_py] {
                let sddl = sddl_of(single);
                assert!(
                    sddl.contains("S-1-15-2-"),
                    "missing AppContainer ACE on {}: {sddl}",
                    single.display()
                );
                assert!(
                    sddl.contains("ID") && !sddl.contains("D:P"),
                    "auto-inheritance stripped on {}: {sddl}",
                    single.display()
                );
            }

            // DLLs、Lib\__pycache__ 与运行时标准库子目录必须可读可执行。
            for allowed in [&socket_pyd, &socket_pyc, &enc_init] {
                let sddl = sddl_of(allowed);
                assert!(
                    sddl.contains("S-1-15-2-"),
                    "missing inherited AppContainer ACE on {}: {sddl}",
                    allowed.display()
                );
            }

            // site-packages 及非运行时膨胀目录不得获得任何 AppContainer ACE，也不得被子树重传播触碰。
            for excluded in [
                &prefix.join("Lib/site-packages"),
                &host_pkg,
                &prefix.join("Lib/test"),
                &stdlib_test,
                &prefix.join("Lib/idlelib"),
                &idle_file,
            ] {
                let sddl = sddl_of(excluded);
                assert!(
                    !sddl.contains("S-1-15-2-") && !sddl.contains(";AC)"),
                    "unexpected AppContainer ACE leaked onto {}: {sddl}",
                    excluded.display()
                );
            }
            assert_eq!(sddl_of(&prefix.join("Lib/site-packages")), before_site);

            // Profile 析构后必须撤回全部临时 ACE 并恢复原有继承形态。
            drop(profile);
            for cleaned in [
                &prefix,
                &py_exe,
                &prefix.join("Lib"),
                &socket_py,
                &socket_pyd,
                &socket_pyc,
                &enc_init,
            ] {
                let sddl = sddl_of(cleaned);
                assert!(
                    !sddl.contains("S-1-15-2-"),
                    "AppContainer ACE residue remained on {}: {sddl}",
                    cleaned.display()
                );
            }
            assert!(sddl_of(&prefix).contains("ID") && !sddl_of(&prefix).contains("D:P"));
            assert!(
                sddl_of(&prefix.join("Lib")).contains("ID")
                    && !sddl_of(&prefix.join("Lib")).contains("D:P")
            );
            let _ = (&before_lib, fs::remove_dir_all(root));
        }

        #[test]
        fn existing_all_application_packages_acl_skips_redundant_dacl_writes() {
            let root = scratch_dir();
            let direct_dir = root.join("direct");
            fs::create_dir_all(&direct_dir).unwrap();
            let direct_file = direct_dir.join("runtime.dll");
            fs::write(&direct_file, b"pe").unwrap();
            let out = Command::new("icacls.exe")
                .arg(&direct_dir)
                .args(["/grant", "*S-1-15-2-1:(OI)(CI)(RX)"])
                .output()
                .unwrap();
            assert!(out.status.success());

            // 同时模拟 Program Files 拆分为自身 (RX) 与子项 (OI)(CI)(IO)(GR,GE) 两条 ACE 的布局。
            let split_dir = root.join("program_files_style");
            fs::create_dir_all(&split_dir).unwrap();
            let out1 = Command::new("icacls.exe")
                .arg(&split_dir)
                .args(["/grant", "*S-1-15-2-1:(RX)"])
                .output()
                .unwrap();
            let out2 = Command::new("icacls.exe")
                .arg(&split_dir)
                .args(["/grant", "*S-1-15-2-1:(OI)(CI)(IO)(GR,GE)"])
                .output()
                .unwrap();
            assert!(out1.status.success() && out2.status.success());
            let split_file = split_dir.join("python.exe");
            fs::write(&split_file, b"pe").unwrap();

            let (name, sid) = container_profile().unwrap();
            let mut profile = Profile {
                name,
                sid,
                granted: Vec::new(),
            };
            grant_one(&direct_dir, profile.sid, false, true, &mut profile.granted).unwrap();
            grant_one(
                &direct_file,
                profile.sid,
                false,
                false,
                &mut profile.granted,
            )
            .unwrap();
            grant_one(&split_dir, profile.sid, false, true, &mut profile.granted).unwrap();
            grant_one(&split_file, profile.sid, false, false, &mut profile.granted).unwrap();

            assert!(
                profile.granted.is_empty(),
                "expected S-1-15-2-1 coverage to skip redundant DACL writes, got {} records",
                profile.granted.len()
            );
            for path in [&direct_dir, &direct_file, &split_dir, &split_file] {
                let sddl = sddl_of(path);
                assert!(
                    !sddl.contains("S-1-15-2-"),
                    "unexpected per-profile SID written to {}: {sddl}",
                    path.display()
                );
            }
            drop(profile);
            let _ = fs::remove_dir_all(root);
        }
    }
}

#[cfg(windows)]
pub use windows::ScriptChild;
#[cfg(windows)]
pub(super) use windows::spawn_windows;
