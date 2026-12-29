mod app_archive;
mod backup;
mod bench;
mod bus;
mod crypto;
mod export;
mod file_registry;
mod files;
mod hybrid;
mod index;
mod market;
mod mcp_dev;
mod migration;
mod network;
mod onboarding;
mod pin_store;
mod platform;
mod plugins;
mod process;
mod resources;
mod runtime;
mod schedule;
mod scope;
mod storage;
mod storage_policy;
mod updates;
mod vault;

use platform::Anchor;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use storage::{
    Config, Location, POINTER, capacity, data_dir, require_disjoint, require_independent_root,
    validate_path,
};

pub use app_archive::{
    AppArchiveInput, AppArchiveItem, AppDetailQuery, AppDetailResult, AppFileRelationView,
    AppProfileView, AppSegmentInput, AppSegmentView, AppSessionInput, AppSessionView,
    AppSummaryFacts, AppVersionRecord, AppsListQuery, AppsListResult, ArchiveError,
    ArchiveTailView, FileRelationItem, FileRelationsQuery, FileRelationsResult, KIND_APP_ARCHIVE,
    KIND_APP_SEGMENT, KIND_APP_SESSION, KIND_RELATION_FACT, KIND_SHARED_FILE, KeyFactView,
    MAX_SAFE_INTEGER, ParentProcessEvidence, REL_CREATES_FILE, REL_DELETES_FILE, REL_EVIDENCE,
    REL_HAS_SEGMENT, REL_HAS_SESSION, REL_MODIFIES_FILE, REL_SPAWNED_CHILD, REL_TARGET,
    REL_USES_SHARED_FILE, RecordStatus, SharedFileDetail, SharedFileRelationInput,
    SharedFileSummary, SharedFilesQuery, SharedFilesResult,
};
pub use backup::{BackupKind, BackupReport, RestoreReport};
pub use bench::{PerfBudget, PerfReport, run_core_perf_suite};
pub use crypto::sha256_reader;
pub use export::{ExportFormat, ExportReport, ExportRequest};
pub use migration::file_identity;
pub use bus::{BusStats, EventBus, Filter, PublishError, PublishOutcome, Subscription};
pub use file_registry::{
    Channel, ChannelView, CollectError, FILE_PROVIDER, FileRegistry, REGISTRY_PROVIDER,
};
pub use hybrid::{
    Batch, CapacityReport, CaptureWrite, CompressionStats, Confidence, DataClass, Hybrid,
    ObjectRecord, PluginMetricWriter, Point, RecordRef, Recovery, Relation, RiskTag as HybridRiskTag, Snapshot,
    SnapshotEntry, StoredCapture, compress_batch_block, compression_stats, decompress_batch_block,
};
pub use index::{
    GraphNode, HistoryDetail, HistoryEvents, HistoryPage, HistoryStep, ObjectProfile, ProfileEvent,
    Provenance, PulseHistoryPage, RelationEdge, RelationGraph, SearchHit, SearchQuery, SearchResult,
};
pub use market::{
    CompositeComponents, InstalledMarketPackage, MarketPackage, MarketSource, MarketState,
    MarketView, PackageDependency, PackageTier, ScriptComponent, ValidationReport,
    validate_market_package,
};
pub use mcp_dev::DevBuildReport;
pub use network::{
    DiskPolicy, FlowFact, InterfaceFact, PacketClass, PacketLedger, PersistFailure, RiskTag,
    flow_event, interface_event,
};
pub use onboarding::{ModeMarker, Onboarding};
pub use pin_store::{
    MAX_NOTE_BYTES, MAX_PINNED_EVENT_KEYS, MAX_PINNED_OBJECT_IDS, MAX_PINS, MAX_PINS_WRITE_BYTES,
    MAX_PIN_DEPTH, MAX_RELATION_KINDS, MAX_ROOT_LABEL_BYTES, PINS_FILE, PINS_SCHEMA_VERSION,
    PinCreateRequest, PinCreateResult, PinInspectResult, PinPreviewRequest, PinPreviewResult,
    PinRecordView, PinReleaseRequest, PinReleaseResult, PinSampleItem, PinStoreView,
};
#[cfg(windows)]
#[doc(hidden)]
pub use plugins::ScriptChild;
pub use plugins::{
    ActivityProcess, ActivityProgram, ActivityRequest, ActivityRequests, DependencyPrograms,
    DependencyStatus, DiskMetricState, DiskPreview, DiskPulseSummary, DiskStorageSummary,
    DiskSummary, LanguageRequirement, OFFICIAL, OfficialPlugin, PluginError, PluginHost,
    PluginReport, PulseArchiveStatus, PulseFrame, ResourcePreview, SecurityReading, SharedActivity,
    pulse_frame, pulse_readings,
};
pub use process::{
    MODULE_LOADED, MODULE_UNLOADED, PROCESS_EXITED, PROCESS_PROVIDER, PROCESS_SERVICE,
    PROCESS_STARTED, PROCESS_UNRESOLVED, ProcessNode, ProcessTracker, THREAD_EXITED,
    THREAD_STARTED,
};
pub use resources::{ProcessResources, StartupFootprint};
pub use runtime::{
    Limits, MAX_ADMISSION_WAIT, MAX_QUEUE, MAX_SUBSCRIPTIONS, MAX_TASK_TIMEOUT, MAX_WORKERS,
    Runtime, RuntimeError,
};
pub use schedule::{Cancel, Scheduler, SchedulerHandle, SchedulerStats, Task, TaskId};
pub use scope::CollectionScope;
pub use storage::Settings;
pub use updates::{
    ComponentKind, ComponentRecord, SignedUpdateEnvelope, UpdateAudit, UpdateOutcome,
    UpdateRegistry, sign_update_envelope, verify_update_envelope,
};
pub use vault::Protection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureExportReport {
    pub packets: usize,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkspaceDiskFootprint {
    pub data_bytes: u64,
    pub hybrid_bytes: Option<u64>,
    pub captures_bytes: u64,
    pub saved_logs_bytes: u64,
    pub vault_locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Stopped,
    Live,
    History,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageState {
    Ready,
    NeedsDirectory { kind: ErrorKind, detail: String },
}

pub struct Core {
    user: String,
    locator_path: PathBuf,
    session: File,
    location: Option<Location>,
    state: StorageState,
    run: RunState,
    pub(crate) paused: bool,
    pub(crate) collectors: Vec<FileRegistry>,
    pub(crate) collector_note: String,
    seal: Option<vault::Seal>,
    // 只保留已解锁实时会话的加密标记写入者。历史查询仍须独立通过读取门禁。
    mode_writer: Option<Box<Hybrid>>,
    history: Option<Box<index::HistorySession>>,
    markers_cache: Option<Box<onboarding::MarkersCache>>,
    #[cfg(test)]
    markers_replays: u64,
    activity: plugins::ActivitySessions,
}

impl Drop for Core {
    fn drop(&mut self) {
        // 正常关闭时主动解锁，避免 Linux 并发 fork 到 exec 之间短暂继承同一打开文件描述。
        let _ = self.session.unlock();
    }
}

impl Core {
    pub fn open() -> io::Result<Self> {
        #[cfg(windows)]
        let default = Some(Path::new(r"D:\WinStrata"));
        #[cfg(target_os = "linux")]
        let default = None;
        Self::open_at(&platform::locator_parent()?, default)
    }

    pub fn open_at(parent: &Path, default: Option<&Path>) -> io::Result<Self> {
        let user = platform::current_id()?;
        let locator = Anchor::open(parent)?.child(OsStr::new("WinStrata"), true, true)?;
        let session = files::lock(&locator, "session.lock")?;
        let location = Location::read(&locator)?;
        drop(locator);
        let mut core = Self {
            user,
            locator_path: parent.join("WinStrata"),
            session,
            location,
            state: StorageState::NeedsDirectory {
                kind: ErrorKind::NotFound,
                detail: "select a storage directory".into(),
            },
            run: RunState::Stopped,
            paused: false,
            collectors: Vec::new(),
            collector_note: String::new(),
            seal: None,
            mode_writer: None,
            history: None,
            markers_cache: None,
            #[cfg(test)]
            markers_replays: 0,
            activity: plugins::ActivitySessions::default(),
        };
        let candidate = core.selected_root().or(default).map(Path::to_owned);
        if let Some(path) = candidate {
            if let Err(error) = core.select_directory(&path) {
                core.suspend(&error);
            }
        }
        Ok(core)
    }

    pub fn current_user(&self) -> &str {
        &self.user
    }

    pub fn selected_root(&self) -> Option<&Path> {
        self.location
            .as_ref()
            .map(|location| location.root.as_path())
    }

    pub fn storage_state(&self) -> &StorageState {
        &self.state
    }
    pub fn run_state(&self) -> RunState {
        self.run
    }

    fn suspend(&mut self, error: &io::Error) {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.state = StorageState::NeedsDirectory {
            kind: error.kind(),
            detail: error.to_string(),
        };
        if self.run == RunState::Live {
            self.stop();
        }
    }

    fn active(&mut self, required: u64) -> io::Result<(Anchor, Config)> {
        if let StorageState::NeedsDirectory { kind, detail } = &self.state {
            return Err(io::Error::new(*kind, detail.clone()));
        }
        let result = self.bind().and_then(|(dir, config)| {
            capacity(&dir, required)?;
            Ok((dir, config))
        });
        if let Err(error) = &result {
            self.suspend(error);
        }
        result
    }

    fn locator(&self) -> io::Result<Anchor> {
        let parent = self
            .locator_path
            .parent()
            .expect("locator is beneath the OS state directory");
        let dir = Anchor::open(parent)?.child(OsStr::new("WinStrata"), false, true)?;
        files::verify_session(&dir, &self.session)?;
        Ok(dir)
    }

    fn bind(&self) -> io::Result<(Anchor, Config)> {
        let location = self
            .location
            .as_ref()
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "select a storage directory"))?;
        self.locator()?;
        location.bind(&self.user)
    }

    pub fn check_capacity(&mut self, required: u64) -> io::Result<()> {
        self.active(required).map(|_| ())
    }

    pub fn settings(&mut self) -> io::Result<Settings> {
        Ok(self.active(0)?.1.settings)
    }

    pub fn update_settings(&mut self, settings: &Settings) -> io::Result<()> {
        settings.validate()?;
        let (dir, mut config) = self.active(0)?;
        self.history = None;
        if config.settings.monitored_roots != settings.monitored_roots {
            self.activity.cancel();
        }
        config.settings = settings.clone();
        if let Err(error) = config.save(&dir) {
            if error.kind() != ErrorKind::InvalidInput {
                self.suspend(&error);
            }
            return Err(error);
        }
        if self.run == RunState::Live && settings.monitored_roots.is_empty() {
            self.stop();
        }
        Ok(())
    }

    pub fn start_live(&mut self) -> io::Result<()> {
        let (dir, config) = self.active(0)?;
        if config.settings.monitored_roots.is_empty() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "select at least one monitoring scope",
            ));
        }
        if let Err(error) = files::probe(&dir) {
            self.suspend(&error);
            return Err(error);
        }
        self.paused = false;
        self.history = None;
        self.activity.cancel();
        self.run = RunState::Live;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.collectors.clear();
        self.mode_writer = None;
        self.paused = false;
        self.run = RunState::Stopped;
    }

    pub fn enter_history(&mut self) {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.collectors.clear();
        self.mode_writer = None;
        self.paused = false;
        self.run = RunState::History;
    }

    // 原子更名后若目录同步失败，下一次选择以磁盘上实际发布的指针为准。
    fn refresh_location(&mut self) -> io::Result<()> {
        let result = self
            .locator()
            .and_then(|dir| Location::read(&dir))
            .and_then(|location| {
                if self.location.is_some() && location.is_none() {
                    return Err(io::Error::new(
                        ErrorKind::NotFound,
                        "the saved storage locator is missing",
                    ));
                }
                Ok(location)
            });
        match result {
            Ok(location) => {
                self.location = location;
                Ok(())
            }
            Err(error) => {
                self.suspend(&error);
                Err(error)
            }
        }
    }

    fn check_destination(&self, root: &Path) -> io::Result<PathBuf> {
        validate_path(root)?;
        let leaf = root.join(&self.user);
        require_disjoint(&leaf, &self.locator_path, &self.locator()?)?;
        Ok(leaf)
    }

    fn publish(&mut self, root: &Path, target: &Anchor, config: &Config) -> io::Result<()> {
        let location = Location::new(root, config);
        let (reachable, _) = location.bind(&self.user)?;
        if !target.same_directory(&reachable)? {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "destination directory changed before publishing the locator",
            ));
        }
        if let Err(error) = self
            .locator()
            .and_then(|dir| files::write_json(&dir, POINTER, &location))
        {
            self.suspend(&error);
            return Err(error);
        }
        self.location = Some(location);
        self.state = StorageState::Ready;
        self.stop();
        self.sync_protection()?;
        Ok(())
    }

    fn sync_protection(&mut self) -> io::Result<()> {
        let Ok((dir, config)) = self.bind() else {
            self.seal = None;
            self.markers_cache = None;
            return Ok(());
        };
        if !vault::exists(&dir)? {
            self.seal = None;
            self.markers_cache = None;
            return Ok(());
        }
        if self.seal.as_ref().is_some_and(|seal| {
            seal.user() != self.user || seal.workspace() != config.workspace_id()
        }) {
            self.seal = None;
            self.markers_cache = None;
        }
        Ok(())
    }

    fn ready_dir(&mut self) -> io::Result<(Anchor, Config)> {
        self.active(0)
    }

    fn is_selected_directory(&self, root: &Path) -> io::Result<bool> {
        let Some(selected) = self.selected_root() else {
            return Ok(false);
        };
        if selected == root {
            return Ok(true);
        }
        // 盘符别名与大小写不同也可能指向当前目录；以实际目录身份判定是否为重选。
        match (
            data_dir(selected, &self.user, false),
            data_dir(root, &self.user, false),
        ) {
            (Ok(current), Ok(candidate)) => current.same_directory(&candidate),
            _ => Ok(false),
        }
    }

    pub fn select_directory(&mut self, root: &Path) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.refresh_location()?;
        let target_path = self.check_destination(root)?;
        if self.is_selected_directory(root)? {
            let result = self.bind().and_then(|(dir, _)| {
                capacity(&dir, 1)?;
                files::probe(&dir)
            });
            return match result {
                Ok(()) => {
                    self.state = StorageState::Ready;
                    self.sync_protection()
                }
                Err(error) => {
                    self.suspend(&error);
                    Err(error)
                }
            };
        }
        if self.run == RunState::Live {
            return Err(io::Error::new(
                ErrorKind::ResourceBusy,
                "stop live monitoring before switching storage",
            ));
        }
        let source = match &self.location {
            Some(location) => {
                let source_path = location.root.join(&self.user);
                let (dir, _) = match self.bind() {
                    Ok(source) => source,
                    Err(error) => {
                        self.suspend(&error);
                        return Err(error);
                    }
                };
                require_disjoint(&target_path, &source_path, &dir)?;
                Some(dir)
            }
            None => None,
        };
        let target = data_dir(root, &self.user, true)?;
        capacity(&target, 1)?;
        files::probe(&target)?;
        // 迁移不能复制中断轮换留下的混合代次。持锁直到新位置完成校验并发布。
        let _writer = match source.as_ref() {
            Some(dir) if vault::exists(dir)? => Some(hybrid::writer_lock(dir)?),
            _ => None,
        };
        let config = if let Some(source) = source {
            migration::copy_and_verify(&source, &target)?;
            let config = Config::load(&target, &self.user)?;
            let (still_selected, original) = self.bind()?;
            if !source.same_directory(&still_selected)? || !config.same_workspace(&original) {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "source workspace changed during migration",
                ));
            }
            config
        } else {
            match Config::load(&target, &self.user) {
                Ok(config) => config,
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    Config::initialize(&target, &self.user)?
                }
                Err(error) => return Err(error),
            }
        };
        self.publish(root, &target, &config)
    }

    // 在已选择的用户目录下打开插件宿主。尚未选择存储时拒绝。
    pub fn open_plugins(&mut self, runtime: &Path) -> Result<PluginHost, PluginError> {
        let (dir, config) = self
            .active(0)
            .map_err(|error| PluginError::new("storage_unavailable", error.to_string()))?;
        let plugins = dir
            .child(OsStr::new("plugins"), true, true)
            .map_err(|error| PluginError::new("storage_unavailable", error.to_string()))?;
        PluginHost::open(
            plugins,
            runtime,
            &self.user,
            plugins::TrustStorage {
                user: dir,
                locator: self.locator_path.clone(),
                workspace: config.workspace_id().to_owned(),
                seal: self.seal.clone(),
                saved_scope: None,
                host_restricted: false,
            },
            self.activity.open(),
        )
    }

    // 在当前用户目录打开混合存储。卷错误会暂停会话；记录内容错误不会。
    pub fn storage_notice(&mut self) -> io::Result<String> {
        self.storage_view(storage_policy::notice)
    }

    pub fn configure_storage(
        &mut self,
        capture_first: u64,
        capture_repeat: u64,
        log_first: u64,
        log_repeat: u64,
    ) -> io::Result<String> {
        self.storage_view(|user| {
            storage_policy::configure(user, capture_first, capture_repeat, log_first, log_repeat)
        })
    }

    pub fn decline_storage(&mut self, category: &str) -> io::Result<String> {
        self.storage_view(|user| storage_policy::decline(user, category))
    }

    pub fn append_saved_log(&mut self, name: &str, bytes: &[u8]) -> io::Result<u64> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "select a storage directory",
            ));
        }
        let (dir, _) = self.active(0)?;
        storage_policy::append_log(&dir, name, bytes)
    }

    /// 以 RFC 8878 Zstd 帧自动压缩追加日志文件（`.log.zst`），支持多帧无缝流式追加与解压读取。
    pub fn append_compressed_log(&mut self, name: &str, bytes: &[u8]) -> io::Result<u64> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "select a storage directory",
            ));
        }
        let (dir, _) = self.active(0)?;
        storage_policy::append_compressed_log(&dir, name, bytes)
    }

    /// 透明读取已保存的日志文件（自动识别并解压 RFC 8878 `.log.zst` 多帧流，同时兼容明文 `.log`）。
    pub fn read_saved_log(&mut self, name: &str) -> io::Result<Vec<u8>> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "select a storage directory",
            ));
        }
        let (dir, _) = self.active(0)?;
        storage_policy::read_log(&dir, name)
    }

    pub fn propose_storage(&mut self, request: &str) -> io::Result<String> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Ok(storage_policy::unavailable());
        }
        let store = self.open_hybrid()?;
        let (dir, _) = self.active(0)?;
        storage_policy::propose(&dir, &store, request)
    }

    pub fn confirm_storage(&mut self, proposal: &str, confirm: bool) -> io::Result<String> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Ok(storage_policy::unavailable());
        }
        let mut store = self.open_hybrid()?;
        let (dir, _) = self.active(0)?;
        storage_policy::confirm(&dir, &mut store, proposal, confirm)
    }

    fn storage_view(
        &mut self,
        call: impl FnOnce(&Anchor) -> io::Result<String>,
    ) -> io::Result<String> {
        if matches!(self.state, StorageState::NeedsDirectory { .. }) {
            return Ok(storage_policy::unavailable());
        }
        let (dir, _) = self.active(0)?;
        call(&dir)
    }

    pub fn open_hybrid(&mut self) -> io::Result<Hybrid> {
        self.open_hybrid_with_activity(true)
    }

    // 状态轮询从索引回放开始就不能续期，但所有读操作仍会检查共享锁。
    fn open_hybrid_with_activity(&mut self, refresh_idle: bool) -> io::Result<Hybrid> {
        let (dir, config) = self.active(1)?;
        let opened = if vault::exists(&dir)? {
            let Some(mut seal) = self.seal.clone() else {
                return Err(vault::locked_error());
            };
            seal.refresh_idle = refresh_idle;
            if seal.is_locked() {
                return Err(vault::locked_error());
            }
            if seal.user() != self.user || seal.workspace() != config.workspace_id() {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "vault identity does not match this workspace",
                ));
            }
            Hybrid::open_sealed(&dir, seal)
        } else if self.seal.is_some() {
            Err(io::Error::new(
                ErrorKind::InvalidData,
                "encryption state does not match the workspace",
            ))
        } else {
            Hybrid::open(&dir)
        };
        match opened {
            Ok(store) => Ok(store),
            Err(error) => {
                if hybrid::suspends(&error) {
                    self.suspend(&error);
                }
                Err(error)
            }
        }
    }

    // 把一批混合记录写入已打开的存储。卷错误会暂停会话并停止实时模式。
    pub fn commit_hybrid(&mut self, store: &mut Hybrid, batch: Batch) -> io::Result<u64> {
        if let StorageState::NeedsDirectory { kind, detail } = &self.state {
            return Err(io::Error::new(*kind, detail.clone()));
        }
        match store.commit(batch) {
            Ok(commit) => Ok(commit),
            Err(error) => {
                if hybrid::suspends(&error) {
                    self.suspend(&error);
                }
                Err(error)
            }
        }
    }

    /// 把一批指标写入插件状态目录所属的用户工作区。
    ///
    /// `state` 必须是 `<user>/plugins/state/<id>`。保险库存在时拒绝写入，避免在锁定后把明文指标写入混合存储。
    pub fn commit_plugin_metrics(state: &Path, batch: Batch) -> io::Result<u64> {
        let user = plugin_workspace(state)?;
        if vault::exists(&user)? {
            return Err(vault::locked_error());
        }
        let mut store = Hybrid::open(&user)?;
        store.commit(batch)
    }

    /// 只读统计插件所属用户工作区中的 WinStrata 逻辑存储占用（分段、捕获与日志）。
    pub fn plugin_workspace_footprint(state: &Path) -> io::Result<WorkspaceDiskFootprint> {
        let user = plugin_workspace(state)?;
        let data_root = user.io_path().join("data");
        let mut data_bytes = 0u64;
        for dir in [
            "databases",
            "events",
            "metrics",
            "captures",
            "snapshots",
            "indexes",
        ] {
            data_bytes = data_bytes.saturating_add(storage_policy::optional_directory_bytes(
                &data_root.join(dir),
            )?);
        }
        let captures_bytes = storage_policy::optional_directory_bytes(&data_root.join("captures"))?;
        let saved_logs_bytes: u64 = storage_policy::log_records(&user)?
            .into_iter()
            .map(|(_, len, _)| len)
            .fold(0u64, u64::saturating_add);
        let vault_locked = vault::exists(&user)?;
        let hybrid_bytes = if vault_locked { None } else { Some(data_bytes) };
        Ok(WorkspaceDiskFootprint {
            data_bytes,
            hybrid_bytes,
            captures_bytes,
            saved_logs_bytes,
            vault_locked,
        })
    }

    /// 使用 Core 的私有所有权与受保护 DACL 在插件状态目录下原子创建或覆写私有文件。
    pub fn write_plugin_private(state: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 48
            || name.starts_with('.')
            || name.ends_with('.')
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "plugin state file name is not valid",
            ));
        }
        let canonical = drive_path(&std::fs::canonicalize(state)?);
        if !canonical.is_dir() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "plugin state is not a directory",
            ));
        }
        let path = canonical.join(name);
        let mut file = match files::create_private(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let existing = files::open_existing(&path, true)?;
                existing.set_len(0)?;
                existing
            }
            Err(error) => return Err(error),
        };
        use std::io::Write;
        file.write_all(bytes)?;
        file.sync_all()
    }

    /// 列出已提交到混合存储抓包分段中的全部风险抓包编号。
    pub fn capture_ids(&mut self) -> io::Result<Vec<winstrata_protocols::Id>> {
        self.open_hybrid()?.capture_ids()
    }

    /// 将已提交的风险抓包导出为受私有权限保护的标准 `.pcapng` 文件。
    pub fn export_pcapng(
        &mut self,
        ids: &[winstrata_protocols::Id],
        destination: &Path,
    ) -> io::Result<CaptureExportReport> {
        let (dir, _) = self.ready_dir()?;
        let store = self.open_hybrid()?;
        export_pcapng_with(&dir, &store, ids, destination)
    }

    // 用户明确选择新的空工作区，原卷离线时仍能开始工作；此操作不代表已迁移历史。
    pub fn select_empty_directory(&mut self, root: &Path) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.refresh_location()?;
        self.check_destination(root)?;
        if let Some(location) = &self.location {
            if location.root == root || self.bind().is_ok() {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    "use verified migration for an available workspace",
                ));
            }
            require_independent_root(root, &location.root)?;
        }
        let target = data_dir(root, &self.user, true)?;
        capacity(&target, 1)?;
        files::probe(&target)?;
        let config = Config::initialize(&target, &self.user)?;
        self.publish(root, &target, &config)
    }

    pub fn protection(&mut self) -> io::Result<Protection> {
        self.expire_history();
        let (dir, _) = self.ready_dir()?;
        if let Some(header) = vault::peek(&dir)? {
            let locked = self.seal.as_ref().is_none_or(|seal| seal.is_locked());
            if locked {
                self.markers_cache = None;
                self.activity.cancel();
            }
            Ok(Protection {
                encrypted: true,
                locked,
                auto_lock_secs: header.auto_lock_secs,
            })
        } else {
            Ok(Protection {
                encrypted: false,
                locked: false,
                auto_lock_secs: 0,
            })
        }
    }

    pub fn device_id(&mut self) -> io::Result<[u8; 16]> {
        let (dir, config) = self.ready_dir()?;
        vault::device_id(&dir, &self.user, config.workspace_id())
    }

    pub fn enable_encryption(&mut self, password: &str, auto_lock_secs: u32) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.require_idle()?;
        vault::check_password(password)?;
        vault::check_auto_lock(auto_lock_secs)?;
        let (dir, config) = self.ready_dir()?;
        let _writer = hybrid::writer_lock(&dir)?;
        if vault::exists(&dir)? {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "encryption is already enabled",
            ));
        }
        let store = Hybrid::open_locked(&dir, None, None)?;
        if store.commits() != 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "enable encryption before the first stored record",
            ));
        }
        drop(store);
        let device = vault::device_id(&dir, &self.user, config.workspace_id())?;
        self.seal = Some(vault::create(
            &dir,
            &config,
            &self.user,
            password,
            auto_lock_secs,
            device,
        )?);
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        let (dir, config) = self.ready_dir()?;
        let _writer = hybrid::writer_lock(&dir)?;
        if !vault::exists(&dir)? {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "encryption is not enabled",
            ));
        }
        let opened = vault::unlock(&dir, &config, &self.user, password)?;
        if let Some(current) = &self.seal {
            if current.user() == opened.user() && current.workspace() == opened.workspace() {
                let mut dek = opened.export_dek()?;
                current.replace_dek(dek);
                current.set_generation(opened.generation());
                crypto::wipe(&mut dek);
                return Ok(());
            }
        }
        self.seal = Some(opened);
        Ok(())
    }

    pub fn lock(&mut self) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        let (dir, _) = self.ready_dir()?;
        if !vault::exists(&dir)? {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "encryption is not enabled",
            ));
        }
        let Some(seal) = &self.seal else {
            return Err(vault::locked_error());
        };
        seal.lock();
        Ok(())
    }

    pub fn change_password(&mut self, current: &str, next: &str) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.require_idle()?;
        let (dir, config) = self.ready_dir()?;
        let Some(seal) = self.seal.clone() else {
            return Err(vault::locked_error());
        };
        let _writer = hybrid::writer_lock(&dir)?;
        vault::check_generation(&dir, Some(&seal))?;
        vault::change_password(
            &dir,
            &seal,
            &self.user,
            config.workspace_id(),
            current,
            next,
        )
    }

    // 校验口令并生成新封装后才准备分段。提交点之后的中断由下一位写入者继续完成。
    pub fn rotate_keys(&mut self, store: &mut Hybrid, password: &str) -> io::Result<()> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.require_idle()?;
        let (dir, config) = self.ready_dir()?;
        let Some(seal) = self.seal.clone() else {
            return Err(vault::locked_error());
        };
        if !store.same_seal(&seal) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "hybrid store does not belong to this session",
            ));
        }
        let _writer = hybrid::writer_lock(&dir)?;
        vault::check_generation(&dir, Some(&seal))?;
        let device = vault::device_id(&dir, &self.user, config.workspace_id())?;
        let mut next = [0u8; 32];
        let result = (|| {
            crypto::random_bytes(&mut next)?;
            let (generation,wrapped) = vault::prepare_rewrap(
                &dir, &self.user, config.workspace_id(), password, &next, seal.auto_lock_secs(), device,
            )?;
            store.rotate_dek_locked(&next, generation, &wrapped)
        })();
        crypto::wipe(&mut next);
        result
    }

    pub fn backup_full(&mut self, package: &Path) -> io::Result<BackupReport> {
        let identity = self.backup_identity()?;
        backup::write_full(&identity.dir, package, &identity.body)
    }

    pub fn backup_incremental(&mut self, package: &Path, base: &Path) -> io::Result<BackupReport> {
        let identity = self.backup_identity()?;
        backup::write_incremental(&identity.dir, package, base, &identity.body)
    }

    pub fn verify_backup(&self, package: &Path) -> io::Result<BackupReport> {
        let _ = self;
        backup::verify(package)
    }

    pub fn restore_full(&mut self, root: &Path, package: &Path) -> io::Result<RestoreReport> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.require_idle()?;
        let report = backup::restore_full(root, &self.user, package)?;
        self.seal = None;
        Ok(report)
    }

    pub fn restore_incremental(
        &mut self,
        root: &Path,
        base: &Path,
        package: &Path,
    ) -> io::Result<RestoreReport> {
        self.history = None;
        self.markers_cache = None;
        self.activity.cancel();
        self.require_idle()?;
        if self.selected_root() != Some(root) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "incremental restore continues the selected workspace",
            ));
        }
        let report = backup::restore_incremental(root, &self.user, base, package)?;
        self.seal = None;
        Ok(report)
    }

    fn require_idle(&self) -> io::Result<()> {
        if self.run == RunState::Live {
            Err(io::Error::new(
                ErrorKind::ResourceBusy,
                "stop monitoring before changing storage protection",
            ))
        } else {
            Ok(())
        }
    }

    fn backup_identity(&mut self) -> io::Result<BackupIdentity> {
        self.require_idle()?;
        let (dir, config) = self.ready_dir()?;
        let encrypted = vault::exists(&dir)?;
        let device_id = vault::device_id(&dir, &self.user, config.workspace_id())?;
        Ok(BackupIdentity {
            dir,
            body: backup::Identity {
                user: self.user.clone(),
                workspace: config.workspace_id().to_owned(),
                device_id,
                encrypted,
            },
        })
    }

    // --- U05-C: 按应用归档档案、共享文件双向关系与固定保护预览 ---

    pub fn record_app_archive(&mut self, input: &AppArchiveInput) -> Result<String, ArchiveError> {
        app_archive::record_app_archive(self, input)
    }

    pub fn record_app_session(&mut self, input: &AppSessionInput) -> Result<String, ArchiveError> {
        app_archive::record_app_session(self, input)
    }

    pub fn append_app_segment(&mut self, input: &AppSegmentInput) -> Result<String, ArchiveError> {
        app_archive::append_app_segment(self, input)
    }

    pub fn record_shared_file_relation(
        &mut self,
        input: &SharedFileRelationInput,
    ) -> Result<(String, String), ArchiveError> {
        app_archive::record_shared_file_relation(self, input)
    }

    pub fn mark_shared_file_deleted(
        &mut self,
        file_obj_id: &str,
        deleted_at_ns: i64,
    ) -> Result<(), ArchiveError> {
        app_archive::mark_shared_file_deleted(self, file_obj_id, deleted_at_ns)
    }

    pub fn archive_apps_list(
        &mut self,
        query: &AppsListQuery,
    ) -> Result<AppsListResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        app_archive::query_apps_list(self, query, None, now_ns)
    }

    pub fn archive_apps_list_with_tail(
        &mut self,
        query: &AppsListQuery,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<AppsListResult, ArchiveError> {
        app_archive::query_apps_list(self, query, tail, now_ns)
    }

    pub fn archive_app_detail(
        &mut self,
        query: &AppDetailQuery,
    ) -> Result<AppDetailResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        app_archive::query_app_detail(self, query, None, now_ns)
    }

    pub fn archive_app_detail_with_tail(
        &mut self,
        query: &AppDetailQuery,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<AppDetailResult, ArchiveError> {
        app_archive::query_app_detail(self, query, tail, now_ns)
    }

    pub fn archive_shared_files(
        &mut self,
        query: &SharedFilesQuery,
    ) -> Result<SharedFilesResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        app_archive::query_shared_files(self, query, None, now_ns)
    }

    pub fn archive_shared_files_with_tail(
        &mut self,
        query: &SharedFilesQuery,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<SharedFilesResult, ArchiveError> {
        app_archive::query_shared_files(self, query, tail, now_ns)
    }

    pub fn archive_file_relations(
        &mut self,
        query: &FileRelationsQuery,
    ) -> Result<FileRelationsResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        app_archive::query_file_relations(self, query, None, now_ns)
    }

    pub fn archive_file_relations_with_tail(
        &mut self,
        query: &FileRelationsQuery,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<FileRelationsResult, ArchiveError> {
        app_archive::query_file_relations(self, query, tail, now_ns)
    }

    pub fn pin_list(&mut self) -> Result<PinStoreView, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        pin_store::pin_list(self, now_ns)
    }

    pub fn pin_list_at(&mut self, now_ns: i64) -> Result<PinStoreView, ArchiveError> {
        pin_store::pin_list(self, now_ns)
    }

    pub fn pin_preview(
        &mut self,
        request: &PinPreviewRequest,
    ) -> Result<PinPreviewResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        pin_store::pin_preview(self, request, None, now_ns)
    }

    pub fn pin_preview_with_tail(
        &mut self,
        request: &PinPreviewRequest,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<PinPreviewResult, ArchiveError> {
        pin_store::pin_preview(self, request, tail, now_ns)
    }

    pub fn pin_create(
        &mut self,
        request: &PinCreateRequest,
    ) -> Result<PinCreateResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        pin_store::pin_create(self, request, None, now_ns)
    }

    pub fn pin_create_with_tail(
        &mut self,
        request: &PinCreateRequest,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<PinCreateResult, ArchiveError> {
        pin_store::pin_create(self, request, tail, now_ns)
    }

    pub fn pin_release(
        &mut self,
        request: &PinReleaseRequest,
    ) -> Result<PinReleaseResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        pin_store::pin_release(self, request, now_ns)
    }

    pub fn pin_release_at(
        &mut self,
        request: &PinReleaseRequest,
        now_ns: i64,
    ) -> Result<PinReleaseResult, ArchiveError> {
        pin_store::pin_release(self, request, now_ns)
    }

    pub fn pin_inspect(&mut self, record_id: &str) -> Result<PinInspectResult, ArchiveError> {
        let now_ns = app_archive::now_unix_ns();
        pin_store::pin_inspect(self, record_id, None, now_ns)
    }

    pub fn pin_inspect_with_tail(
        &mut self,
        record_id: &str,
        tail: Option<&ArchiveTailView>,
        now_ns: i64,
    ) -> Result<PinInspectResult, ArchiveError> {
        pin_store::pin_inspect(self, record_id, tail, now_ns)
    }

    pub fn active_pinned_ids(
        &mut self,
        now_ns: i64,
    ) -> Result<std::collections::BTreeSet<String>, ArchiveError> {
        pin_store::active_pinned_ids(self, now_ns)
    }
}

pub(crate) fn commit_plugin_capture(state: &Path, capture: CaptureWrite) -> io::Result<u64> {
    let user = plugin_workspace(state)?;
    if vault::exists(&user)? {
        return Err(vault::locked_error());
    }
    let mut store = Hybrid::open(&user)?;
    let mut batch = Batch::new();
    batch.append_capture(capture)?;
    store.commit(batch)
}

pub(crate) fn export_plugin_pcapng(
    state: &Path,
    ids: &[winstrata_protocols::Id],
    destination: &Path,
) -> io::Result<CaptureExportReport> {
    let user = plugin_workspace(state)?;
    if vault::exists(&user)? {
        return Err(vault::locked_error());
    }
    let store = Hybrid::open(&user)?;
    export_pcapng_with(&user, &store, ids, destination)
}

fn export_pcapng_with(
    user: &Anchor,
    store: &Hybrid,
    ids: &[winstrata_protocols::Id],
    destination: &Path,
) -> io::Result<CaptureExportReport> {
    use std::io::Write;
    validate_path(destination)?;
    let Some(ext) = destination.extension().and_then(|value| value.to_str()) else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "export destination must end with .pcapng",
        ));
    };
    if !ext.eq_ignore_ascii_case("pcapng") {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "export destination must end with .pcapng",
        ));
    }
    let Some(parent) = destination.parent() else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "export destination must have a parent directory",
        ));
    };
    require_disjoint(destination, user.io_path(), user)?;
    let (packets, bytes) = store.export_pcapng_bytes(ids)?;
    std::fs::create_dir_all(parent)?;
    require_disjoint(destination, user.io_path(), user)?;
    let mut file = files::create_private(destination)?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(destination);
        return Err(error);
    }
    Ok(CaptureExportReport {
        packets,
        bytes: bytes.len() as u64,
    })
}

fn plugin_workspace(state: &Path) -> io::Result<Anchor> {
    let state = std::fs::canonicalize(state)?;
    if !state.is_dir() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "plugin state is not a directory",
        ));
    }
    let state_dir = state.parent().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "plugin state is not inside plugins",
        )
    })?;
    let plugins = state_dir.parent().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "plugin state is not inside plugins",
        )
    })?;
    let user = plugins.parent().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "plugin state is not inside plugins",
        )
    })?;
    if state_dir.file_name() != Some(OsStr::new("state"))
        || plugins.file_name() != Some(OsStr::new("plugins"))
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "plugin state is not inside the user plugin directory",
        ));
    }
    let user = drive_path(user);
    #[cfg(windows)]
    {
        // 普通叶目录句柄会阻止 MoveFileExW 发布同级控制文件。与 Core 共用私有目录
        // 校验和防删除句柄，绝不在校验失败时退回普通打开或创建目录。
        let (Some(root), Some(owner)) = (user.parent(), user.file_name().and_then(OsStr::to_str))
        else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "expected a private workspace directory",
            ));
        };
        storage::data_dir(root, owner, false)
    }
    #[cfg(not(windows))]
    Anchor::open(&user)
}

/// `canonicalize` on Windows returns a `\\?\` path. The anchor accepts a drive path.
fn drive_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        let prefix = [
            u16::from(b'\\'),
            u16::from(b'\\'),
            u16::from(b'?'),
            u16::from(b'\\'),
        ];
        if wide.starts_with(&prefix)
            && wide.len() >= prefix.len() + 3
            && wide[prefix.len() + 1] == u16::from(b':')
        {
            return PathBuf::from(OsString::from_wide(&wide[prefix.len()..]));
        }
    }
    path.to_path_buf()
}

struct BackupIdentity {
    dir: Anchor,
    body: backup::Identity,
}

#[cfg(test)]
mod protect_tests;

#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
mod runtime_tests;

#[cfg(test)]
mod tests;
