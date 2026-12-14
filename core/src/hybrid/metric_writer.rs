//! 插件仅追加指标。沿用 Hybrid 的写锁、恢复、校验和提交路径。

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::{Batch, Hybrid, Index, Op, data_dirs, input, writer_lock};
use crate::{plugin_workspace, vault};

/// 单个插件采集会话的指标写入端。不会在两次提交之间持有写锁。
/// 仅接受指标，不能用于查询、更新对象或维护分段。暂停时丢弃即可。
pub struct PluginMetricWriter {
    state: PathBuf,
    cached: Option<Hybrid>,
}

impl PluginMetricWriter {
    /// 首次提交时打开，之后每次提交都重新检查目录和保护状态。
    pub fn new(state: &Path) -> Self {
        Self {
            state: state.to_owned(),
            cached: None,
        }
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
        // 仅在完整提交成功后放回。失败时下次从磁盘重新恢复，不重试结果不明的批次。
        let cached = self.cached.take();
        if batch.ops.iter().any(|op| !matches!(op, Op::Metric { .. })) {
            return Err(input("plugin metric writer accepts only metrics"));
        }
        let user = plugin_workspace(&self.state)?;
        vault::check_generation(&user, None)?;
        let _writer = writer_lock(&user)?;
        let mut store = match cached {
            Some(mut store) => {
                if !store.belongs_to(&user)? {
                    return Err(changed_directory());
                }
                for (current, pinned) in data_dirs(&user, false)?.iter().zip(&store.dirs) {
                    if !pinned.same_directory(current)? {
                        return Err(changed_directory());
                    }
                }
                // 写锁内复核保险库代次。其他写者改动日志时沿用完整恢复。
                store.refresh_locked()?;
                store
            }
            None => Hybrid::open_locked(&user, None, None)?,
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
        self.cached = Some(store);
        Ok(commit)
    }
}

fn changed_directory() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidInput,
        "metric workspace directory changed",
    )
}
