//! 插件仅追加指标。沿用 Hybrid 的写锁、恢复、校验和提交路径。

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::{
    Batch, DirectoryKey, Hybrid, Index, JournalRevision, Op, Recovery, data_dirs, directory_keys,
    input, writer_lock,
};
use crate::{plugin_workspace, vault};

// 两批之间不持有目录句柄。Windows 下长期保留严格的叶目录句柄会阻碍控制文件替换。
struct Cursor {
    user: DirectoryKey,
    dirs: [DirectoryKey; 6],
    revision: Option<JournalRevision>,
    segment_bytes: u32,
    index: Index,
    recovery: Recovery,
}

/// 单个插件采集会话的指标写入端。不会在两次提交之间持有写锁。
/// 仅接受指标，不能用于查询、更新对象或维护分段。暂停时丢弃即可。
pub struct PluginMetricWriter {
    state: PathBuf,
    cached: Option<Cursor>,
}

impl PluginMetricWriter {
    /// 首次提交时打开，之后每次提交都重新检查目录和保护状态。
    pub fn new(state: &Path) -> Self {
        Self {
            state: state.to_owned(),
            cached: None,
        }
    }

    /// 采集器在受保护工作区启动时直接进入内存模式。每次未加密提交仍须在锁内复核。
    pub fn protected(&self) -> io::Result<bool> {
        vault::exists(&plugin_workspace(&self.state)?)
    }

    pub fn commit(&mut self, batch: Batch) -> io::Result<u64> {
        self.commit_with_history(batch, || Ok(()))
    }

    /// 同一写锁内先提交指标，再同步更新未加密工作区的兼容文件。
    /// 保险库存在或校验失败时不会调用回调。回调须有界，不能重入存储。
    /// 回调失败不会撤销已发布的提交，调用方不得重试同一批。
    pub fn commit_with_history(
        &mut self,
        batch: Batch,
        save: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<u64> {
        self.write(batch, None, save)
    }

    // 仅 Core 内已授权的监督线程可以取得 Seal。禁止把密钥交给插件或回调。
    pub(crate) fn commit_sealed(
        &mut self,
        batch: Batch,
        key: DirectoryKey,
        seal: &vault::Seal,
    ) -> io::Result<u64> {
        self.write(batch, Some((key, seal)), || Ok(()))
    }

    fn write(
        &mut self,
        batch: Batch,
        protection: Option<(DirectoryKey, &vault::Seal)>,
        save: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<u64> {
        // 仅在完整提交成功后放回。失败时下次从磁盘重新恢复，不重试结果不明的批次。
        let cached = self.cached.take();
        if batch.ops.iter().any(|op| !matches!(op, Op::Metric { .. })) {
            return Err(input("plugin metric writer accepts only metrics"));
        }
        let user = plugin_workspace(&self.state)?;
        let user_key = user.directory_key()?;
        if protection.is_some_and(|(expected, _)| expected != user_key) {
            return Err(changed_directory());
        }
        let seal = protection.map(|(_, seal)| seal.clone());
        vault::check_generation(&user, seal.as_ref())?;
        let _writer = writer_lock(&user)?;
        let (mut store, keys) = match cached {
            Some(cursor) => {
                if cursor.user != user_key {
                    return Err(changed_directory());
                }
                let dirs = data_dirs(&user, false)?;
                if directory_keys(&dirs)? != cursor.dirs {
                    return Err(changed_directory());
                }
                let mut store = Hybrid {
                    user,
                    dirs,
                    revision: cursor.revision,
                    segment_bytes: cursor.segment_bytes,
                    index: cursor.index,
                    recovery: cursor.recovery,
                    seal,
                    maintaining: false,
                };
                // 写锁内复核保险库代次。仅同一会话可核对的连续指标追加允许增量回放。
                store.refresh_locked()?;
                (store, cursor.dirs)
            }
            None => {
                let store = Hybrid::open_locked(&user, None, seal)?;
                let keys = directory_keys(&store.dirs)?;
                (store, keys)
            }
        };
        // 指标不依赖旧记录去重。保留提交序号、水位、分段尾和保留策略，
        // 避免常驻或复制全库查询索引。该私有实例不能交给普通读者。
        let index = &mut store.index;
        *index = Index {
            commit: index.commit,
            water: std::mem::take(&mut index.water),
            tail: std::mem::take(&mut index.tail),
            retention: index.retention,
            ..Index::default()
        };
        let commit = store.commit_locked(batch)?;
        save()?;
        store.index.metrics.clear();
        self.cached = Some(Cursor {
            user: user_key,
            dirs: keys,
            revision: store.revision,
            segment_bytes: store.segment_bytes,
            index: store.index,
            recovery: store.recovery,
        });
        Ok(commit)
    }
}

fn changed_directory() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidInput,
        "metric workspace directory changed",
    )
}
