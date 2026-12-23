//! 只转发已经授权的程序路径。依赖图沿用原插件，桌面可按次订阅 Process 的下一次实测。
//! 读取下一页仍要检查目录、插件权限、进程选择、工作区和密钥。
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::json;
use winstrata_protocols::Permission;

use super::{PROCESS_PLUGIN, PluginError, PluginHost, activity::Subscription};
use winstrata_protocols::process_modules::{MAX_TRANSFER, Sample, Selection};

pub(super) const PLUGIN: &str = "strata.dependency";
pub(super) const PROGRAM: &str = "winstrata-strata-dependency";
pub(super) const MANIFEST: &str = include_str!("../../../plugins/strata-dependency/manifest.json");
const INSPECT: &str = "dependency.inspect";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Trace {
        paths: Vec<PathBuf>,
    },
    Page {
        paths: Vec<PathBuf>,
        sample: String,
        offset: usize,
    },
}

fn invalid() -> PluginError {
    PluginError::new("invalid_input", "expected distinct local program paths")
}

// 页游标绑定文件身份、大小与最后写入时间。只读属性，不解析或执行文件内容。
// 身份只在宿主内存比较，不发送给插件，不进入结果、历史或日志。
#[derive(PartialEq, Eq)]
struct Identity {
    file: (u64, u128),
    length: u64,
    modified: std::time::SystemTime,
}

fn generation(targets: &[PathBuf]) -> Result<Vec<Identity>, PluginError> {
    use std::fs::OpenOptions;
    let mut identities = Vec::with_capacity(targets.len());
    let mut options = OpenOptions::new();
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .read(true)
            .custom_flags(libc::O_PATH | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        };
        options
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    for target in targets {
        let file = options.open(target)?;
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(invalid());
        }
        identities.push(Identity {
            file: crate::file_identity(&file)?.0,
            length: meta.len(),
            modified: meta.modified()?,
        });
    }
    Ok(identities)
}

// 宿主保留一次已授权的有序选择，避免每页重复向子进程发送长路径。
// 比较时还要核对路径和别名，因为不同路径可能指向同一文件。
pub(super) struct Active {
    selection: Selection,
    images: Vec<Identity>,
    providers: Option<(u32, u32)>,
    frame: Option<Frame>,
    sample: String,
}

struct Frame {
    sequence: String,
    sampled_ns: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageIdentity<'a> {
    sample: &'a str,
    sampled_ns: &'a str,
    process_sequence: Option<&'a str>,
}

fn stale() -> PluginError {
    PluginError::new("missing", "no matching dependency sample")
}

fn invalid_frame() -> PluginError {
    PluginError::new("invalid_record", "invalid dependency source")
}

impl PluginHost {
    pub(super) fn owns_dependency_sample(&self, id: &str) -> bool {
        self.dependency_sample
            .as_ref()
            .is_some_and(|a| a.selection.caller == id)
    }

    pub(super) fn has_shared_dependencies(&self) -> bool {
        self.dependency_sample.as_ref().is_some_and(|a| a.providers.is_some())
    }

    // 来源消失时先撤销宿主游标，再通知仍在运行的消费者清空缓存。
    pub(super) fn detach_dependency_caller(&mut self, id: &str) {
        if id == PROCESS_PLUGIN && self.has_shared_dependencies() {
            let _ = self.forget_dependencies();
        } else if id == PLUGIN || self.owns_dependency_sample(id) {
            self.dependency_sample = None;
        }
    }

    pub(super) fn forget_dependencies(&mut self) -> Result<(), PluginError> {
        if self.dependency_sample.take().is_some() && self.live.contains_key(PLUGIN) {
            self.invoke_raw(PLUGIN, INSPECT, r#"{"op":"forget"}"#)?;
        }
        Ok(())
    }

    pub(super) fn inspect_dependencies(
        &mut self,
        caller: &str,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = self.authorized_dependencies(caller, payload, None);
        if let Err(e) = &result
            && (e.code() == "locked"
                || self.owns_dependency_sample(caller)
                    && matches!(
                        e.code(),
                        "permission_denied" | "not_found" | "changed_during_inspection"
                    ))
        {
            self.forget_dependencies()?;
        }
        result
    }

    /// 可信桌面只提交有序路径或该次查询的游标。普通插件调用没有模块传输入口。
    pub fn shared_dependencies(
        &mut self,
        source_pid: u32,
        dependency_pid: u32,
        payload: &str,
    ) -> Result<String, PluginError> {
        let result = (|| {
            let access = self.activity_pair(PLUGIN)?;
            if (access.source_pid, access.consumer_pid) != (source_pid, dependency_pid) {
                return Err(stale());
            }
            let result = self.authorized_dependencies(PLUGIN, payload, Some(&access))?;
            if self.activity_pair(PLUGIN)? != access {
                return Err(PluginError::new("permission_denied", "dependency source changed"));
            }
            Ok(result)
        })();
        if self.dependency_sample.as_ref().is_some_and(|active| {
            active.providers.is_some() && result.as_ref().is_err_and(|e| {
                e.code() != "missing" || active.sample.is_empty()
            })
        })
        {
            self.forget_dependencies()?;
        }
        result
    }

    /// 页面离开时只释放自己的图。旧页面的迟到请求不能清除新样本。
    pub fn release_shared_dependencies(
        &mut self,
        source_pid: u32,
        dependency_pid: u32,
        sample: &str,
    ) -> Result<(), PluginError> {
        if self.dependency_sample.as_ref().is_some_and(|a| {
            a.providers == Some((source_pid, dependency_pid))
                && !sample.is_empty() && a.sample == sample
        }) {
            self.forget_dependencies()?;
        }
        Ok(())
    }

    fn transfer_modules(
        &mut self,
        access: &Subscription,
        request: String,
        count: usize,
    ) -> Result<Frame, PluginError> {
        let body = self.process_modules(request)?;
        if body.len() > MAX_TRANSFER {
            return Err(invalid_frame());
        }
        let projection: Sample = serde_json::from_str(&body).map_err(|_| invalid_frame())?;
        if !projection.valid_for(count) || &self.activity_pair(PLUGIN)? != access {
            return Err(invalid_frame());
        }
        let mut remaining = body.as_str();
        while !remaining.is_empty() {
            let end = remaining.floor_char_boundary(1024 - "modules-v1/".len());
            let (part, rest) = remaining.split_at(end);
            if self.invoke_raw(PLUGIN, INSPECT, &format!("modules-v1/{part}"))? != "accepted" {
                return Err(invalid_frame());
            }
            remaining = rest;
        }
        Ok(Frame {
            sequence: projection.sequence.to_string(),
            sampled_ns: projection.sampled_unix_ns.to_string(),
        })
    }

    fn authorized_dependencies(
        &mut self,
        caller: &str,
        payload: &str,
        access: Option<&Subscription>,
    ) -> Result<String, PluginError> {
        self.require_grant(caller, Permission::HistoryRead)?;
        self.require_grant(PLUGIN, Permission::HistoryRead)?;
        if [caller, PLUGIN]
            .iter()
            .any(|id| self.live.get(*id).is_some_and(|p| p.paused))
        {
            return Err(PluginError::new(
                "paused",
                "dependency inspection is paused",
            ));
        }
        if payload.len() > 1024 {
            return Err(invalid());
        }
        let request: Request = serde_json::from_str(payload).map_err(|_| invalid())?;
        let (paths, cursor) = match request {
            Request::Trace { paths } => (paths, None),
            Request::Page {
                paths,
                sample,
                offset,
            } => (paths, Some((sample, offset))),
        };
        if paths.is_empty() || paths.len() > 8 {
            return Err(invalid());
        }
        if access.is_some() && cursor.is_some() {
            // 同一次查看的自动续页不能推迟空闲锁定。
            self.trust_access(false)?;
        } else {
            self.trust_unlocked()?;
        }
        let scope = self.trust_scope()?;
        let providers = access.map(|a| (a.source_pid, a.consumer_pid));
        // 先拒绝旧图的续页。旧路径不匹配或已删除，也不能清除之后的选择。
        // 若范围变更已清空当前图，仍按新范围检查路径，保留拒绝访问的既有语义。
        if let Some((sample, _)) = &cursor
            && let Some(active) = &self.dependency_sample
            && (active.providers != providers || active.selection.caller != caller
                || sample.is_empty() || active.sample != *sample)
        {
            return Err(stale());
        }
        let mut targets = Vec::new();
        #[cfg(windows)]
        let mut aliases = Vec::new();
        let mut parents = Vec::new();
        for path in paths {
            let checked = self.inspection_path(INSPECT, &scope, true, &path);
            // 路径检查已确认文件缺失时，放回同一文件也不能恢复旧页。
            // 提供方拒绝过期游标也会返回 missing，此时应保留更新的采样。
            if checked.as_ref().is_err_and(|e| e.code() == "missing")
                && self.owns_dependency_sample(caller)
            {
                self.forget_dependencies()?;
            }
            let (canonical, parent) = checked?;
            let target = crate::drive_path(&canonical);
            if access.is_some() && !scope.software.is_empty()
                && !target.file_stem().and_then(|s| s.to_str()).is_some_and(|s| scope.admits_software(s))
            {
                return Err(PluginError::new("permission_denied", "program outside software scope"));
            }
            if targets.contains(&target) {
                return Err(invalid());
            }
            #[cfg(windows)]
            if !path.as_os_str().eq_ignore_ascii_case(target.as_os_str()) {
                // 只转发已通过原始和规范范围核验的别名，不展开来自其他进程的任意路径。
                aliases.push((targets.len(), path));
            }
            targets.push(target);
            parents.push(parent);
        }
        // 文件类型受限时不读取任何额外同目录文件的元数据。
        let siblings = scope.file_types.is_empty()
            && (!self.trust_storage.host_restricted || self.collection_scope.file_types.is_empty());
        let selection = Selection {
            caller: caller.to_owned(),
            paths: targets,
            siblings,
            #[cfg(windows)]
            aliases,
        };
        let stamp = generation(&selection.paths)?;
        let same = self.dependency_sample.as_ref().is_some_and(|a| {
            a.selection == selection && a.images == stamp && a.providers == providers
        });
        let fresh = cursor.is_none();
        let body = if let Some((sample, offset)) = cursor {
            if !same {
                if self.owns_dependency_sample(caller) {
                    self.forget_dependencies()?;
                }
                return Err(stale());
            }
            json!({"op":"page", "caller":caller, "sample":sample, "offset":offset})
        } else {
            let op = if access.is_some() { "shared" } else { "trace" };
            json!({"op":op, "compare":same, "selection":selection})
        }
        .to_string();
        if body.len() > 1024 {
            return Err(invalid());
        }
        // 先记录当前身份，让采样后的锁定、范围变化或失败也能清理子进程缓存。
        let count = selection.paths.len();
        let request = access.filter(|_| fresh)
            .map(|a| serde_json::to_string(&(&selection, &a.scope.processes)))
            .transpose().map_err(|_| invalid())?;
        if !same {
            self.dependency_sample = Some(Box::new(Active {
                selection,
                images: stamp,
                providers,
                frame: None,
                sample: String::new(),
            }));
        }
        if let (Some(access), Some(request)) = (access, request) {
            // 一旦准备新图，失败时连同已登记的配置一起清空。迟到的旧页不会走到这里。
            self.dependency_sample.as_mut().ok_or_else(stale)?.sample.clear();
            #[cfg(windows)]
            {
                // 同一授权选择并行核对 SCM 配置。普通调用不能发出该内部命令。
                let active = self.dependency_sample.as_ref().ok_or_else(stale)?;
                let prepare = json!({"op":"prepare", "selection":active.selection}).to_string();
                if prepare.len() > 1024 || self.invoke_raw(PLUGIN, INSPECT, &prepare)? != "accepted" {
                    return Err(invalid_frame());
                }
            }
            let frame = self.transfer_modules(access, request, count)?;
            self.dependency_sample.as_mut().ok_or_else(stale)?.frame = Some(frame);
        }
        let result = self.invoke_raw(PLUGIN, INSPECT, &body)?;
        if access.is_some() {
            self.trust_access(false)?;
        } else {
            self.trust_unlocked()?;
        }
        let page: PageIdentity<'_> = serde_json::from_str(&result).map_err(|_| invalid_frame())?;
        let active = self.dependency_sample.as_mut().ok_or_else(invalid_frame)?;
        if page.sample.is_empty() || !fresh && page.sample != active.sample
            || page.process_sequence != active.frame.as_ref().map(|f| f.sequence.as_str())
            || active.frame.as_ref().is_some_and(|f| page.sampled_ns != f.sampled_ns)
        {
            return Err(invalid_frame());
        }
        if fresh {
            active.sample = page.sample.to_owned();
        }
        if self.trust_scope()? != scope {
            return Err(PluginError::new(
                "permission_denied",
                "scope changed during observation",
            ));
        }
        if !self
            .dependency_sample
            .as_ref()
            .is_some_and(|a| generation(&a.selection.paths).is_ok_and(|images| a.images == images))
        {
            return Err(PluginError::new(
                "changed_during_inspection",
                "selected image changed",
            ));
        }
        Ok(result)
    }
}
