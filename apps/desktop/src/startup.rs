//! 每个桌面会话仅采样一次，不启动插件，也不记录用户名、路径和请求内容。

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use winstrata_core::{Core, ProcessResources, StartupFootprint, StorageState};

const LOG: &str = "desktop-startup.log";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    version: u8,
    started_unix_ms: Option<u64>,
    elapsed_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    closed_before_state_us: Option<u64>,
    #[serde(flatten)]
    resources: ProcessResources,
    #[serde(flatten)]
    footprint: StartupFootprint,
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

    pub(crate) fn observe(&mut self, core: Option<&mut Core>, server: Option<u32>) {
        self.record(core, false, server);
    }

    pub(crate) fn finish(&mut self, slot: &mut Option<Core>, locator: &std::path::Path) {
        if self.status != Status::Pending {
            return;
        }
        // 首次读状态时另一个窗口可能占用会话。关窗时仅按原来的独占锁规则再试一次。
        // 沿用之前的样本和 Core 已选位置，不提供默认目录，也不重试写入结果不明的记录。
        let core = crate::session::ensure(slot, locator).ok();
        self.record(core, true, None);
    }

    fn record(&mut self, core: Option<&mut Core>, early_close: bool, server: Option<u32>) {
        let elapsed_us = || u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        let sample = self.sample.get_or_insert_with(|| {
            let host = ProcessResources::current();
            Sample {
                version: 1,
                started_unix_ms: self
                    .wall
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .and_then(|d| u64::try_from(d.as_millis()).ok()),
                elapsed_us: (!early_close).then(elapsed_us),
                closed_before_state_us: early_close.then(elapsed_us),
                resources: host,
                footprint: StartupFootprint::measure(host, server),
            }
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
