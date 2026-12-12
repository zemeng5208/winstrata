//! 034 仅转发已经授权的程序路径。图的判断和采样由独立插件负责。
//! 读取下一页仍要检查目录、插件权限、进程选择、工作区和密钥。
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::json;
use winstrata_protocols::Permission;

use super::{PluginError, PluginHost};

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
#[derive(PartialEq, serde::Serialize)]
struct Selection {
    caller: String,
    paths: Vec<PathBuf>,
    siblings: bool,
    #[cfg(windows)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<(usize, PathBuf)>,
}

pub(super) struct Active {
    selection: Selection,
    images: Vec<Identity>,
}

impl PluginHost {
    pub(super) fn owns_dependency_sample(&self, id: &str) -> bool {
        self.dependency_sample
            .as_ref()
            .is_some_and(|a| a.selection.caller == id)
    }

    // 当前插件退出时不等待其他进程。移除授权后下一次查询只能创建新基线。
    pub(super) fn detach_dependency_caller(&mut self, id: &str) {
        if id == PLUGIN || self.owns_dependency_sample(id) {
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
        let result = self.authorized_dependencies(caller, payload);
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

    fn authorized_dependencies(
        &mut self,
        caller: &str,
        payload: &str,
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
        self.trust_unlocked()?;
        let scope = self.trust_scope()?;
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
        let same = self
            .dependency_sample
            .as_ref()
            .is_some_and(|a| a.selection == selection && a.images == stamp);
        let body = if let Some((sample, offset)) = cursor {
            if !same {
                if self.owns_dependency_sample(caller) {
                    self.forget_dependencies()?;
                }
                return Err(PluginError::new("missing", "no matching dependency sample"));
            }
            json!({"op":"page", "caller":caller, "sample":sample, "offset":offset})
        } else {
            json!({"op":"trace", "compare":same, "selection":selection})
        }
        .to_string();
        if body.len() > 1024 {
            return Err(invalid());
        }
        // 先记录当前身份，让采样后的锁定、范围变化或失败也能清理子进程缓存。
        if !same {
            self.dependency_sample = Some(Box::new(Active {
                selection,
                images: stamp,
            }));
        }
        let result = self.invoke_raw(PLUGIN, INSPECT, &body)?;
        self.trust_unlocked()?;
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
