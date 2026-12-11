//! 每个桌面会话仅采样一次，不启动插件，也不记录用户名、路径和请求内容。

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use winstrata_core::{Core, ProcessResources, StorageState};

const LOG: &str = "desktop-startup.log";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    version: u8,
    started_unix_ms: Option<u64>,
    elapsed_us: u64,
    #[serde(flatten)]
    resources: ProcessResources,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pending,
    Saved,
    Failed,
}

pub(crate) struct Startup {
    started: Instant,
    wall: SystemTime,
    sample: Option<Sample>,
    status: Status,
}

impl Startup {
    pub(crate) fn begin() -> Self {
        Self {
            started: Instant::now(),
            wall: SystemTime::now(),
            sample: None,
            status: Status::Pending,
        }
    }

    pub(crate) fn observe(&mut self, core: Option<&mut Core>) {
        let sample = self.sample.get_or_insert_with(|| Sample {
            version: 1,
            started_unix_ms: self.wall.duration_since(UNIX_EPOCH).ok()
                .and_then(|d| u64::try_from(d.as_millis()).ok()),
            elapsed_us: u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX),
            resources: ProcessResources::current(),
        });
        let Some(core) = core else { return };
        if self.status != Status::Pending || !matches!(core.storage_state(), StorageState::Ready) {
            return;
        }

        // 同步失败时数据可能已写入，禁止按刷新频率盲目追加同一条记录。
        self.status = Status::Failed;
        if let Ok(mut line) = serde_json::to_vec(sample) {
            line.push(b'\n');
            if core.append_saved_log(LOG, &line).is_ok() {
                self.status = Status::Saved;
            }
        }
    }

    pub(crate) fn view(&self) -> Value {
        let mut view = serde_json::json!(self.sample);
        if let Some(object) = view.as_object_mut() {
            object.insert("status".into(), serde_json::json!(self.status));
        }
        view
    }
}
