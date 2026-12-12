use std::path::{Path, PathBuf};

use winstrata_core::{Core, OFFICIAL, PluginHost, RunState, StorageState};
use winstrata_service::{Endpoint, GuiClient, Privilege, current_privilege};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PluginView {
    pub id: String,
    pub name: String,
    pub plan: u16,
    pub kind: String,
    pub phase: String,
    pub availability: String,
    pub enabled: bool,
    pub grants: Vec<String>,
    pub pending: Vec<String>,
    pub pid: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub user: String,
    pub storage: String,
    pub run: String,
    pub plugins: Vec<PluginView>,
    pub service: String,
    pub privilege: String,
}

pub fn observe_at(locator: &Path, endpoint: Option<&Endpoint>) -> Observation {
    if let Err(error) = current_privilege() {
        return unavailable(&error.to_string());
    }
    match Core::open_at(locator, None) {
        Ok(mut core) => describe(&mut core, endpoint, &mut None, None),
        Err(error) => unavailable(&error.to_string()),
    }
}

pub(crate) fn describe(
    core: &mut Core,
    endpoint: Option<&Endpoint>,
    server: &mut Option<u32>,
    monitor: Option<&PluginHost>,
) -> Observation {
    let mut observation = core_view(core, monitor);
    observation.privilege = match current_privilege() {
        Ok(Privilege::WindowsElevated) => "windows_elevated".to_owned(),
        Ok(Privilege::WindowsOrdinary) => "windows_ordinary".to_owned(),
        Ok(Privilege::NotWindows) => "not_windows".to_owned(),
        Err(error) => format!("unavailable: {error}"),
    };
    observation.service = endpoint
        .map(|ep| service_status(ep,server))
        .unwrap_or_else(|| "not_configured".to_owned());
    observation
}

pub fn observe_service(endpoint: &Endpoint) -> String {
    service_status(endpoint,&mut None)
}

fn service_status(endpoint:&Endpoint, server:&mut Option<u32>) -> String {
    let mut client = match GuiClient::connect(endpoint) {
        Ok(client) => client,
        Err(error) => return format!("unavailable: {error}"),
    };
    match client.status() {
        Ok(snapshot) => {
            *server = client.server_pid();
            let drivers = snapshot
                .drivers
                .iter()
                .map(|driver| {
                    format!(
                        "{}:{}:{}",
                        driver.driver, driver.phase, driver.subscriptions
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "connected faults={} audit_dropped={} {drivers}",
                snapshot.faults, snapshot.audit_dropped
            )
        }
        Err(error) => format!("unavailable: {error}"),
    }
}

fn core_view(core: &mut Core, monitor: Option<&PluginHost>) -> Observation {
    let storage = match core.storage_state() {
        StorageState::Ready => "ready".to_owned(),
        StorageState::NeedsDirectory { detail, .. } => format!("needs_directory: {detail}"),
    };
    let run = match core.run_state() {
        RunState::Stopped => "stopped",
        RunState::Live => "live",
        RunState::History => "history",
    };
    let ready = matches!(core.storage_state(), StorageState::Ready);
    let plugins = if ready {
        let reports = monitor.map(PluginHost::list).or_else(|| {
            let runtime = runtime_binary()?;
            Some(core.open_plugins(&runtime).ok()?.list())
        });
        match reports {
            Some(reports) => reports
                .into_iter()
                .map(|report| PluginView {
                    plan: OFFICIAL
                        .iter()
                        .find(|official| official.id == report.id)
                        .map_or(0, |official| official.plan),
                    id: report.id,
                    name: report.name,
                    kind: report.kind,
                    phase: report.phase,
                    availability: report.availability,
                    enabled: report.enabled,
                    grants: report.grants,
                    pending: report.pending,
                    pid: report.pid,
                })
                .collect(),
            None => official_views("not_observed"),
        }
    } else {
        official_views("not_observed")
    };
    Observation {
        user: core.current_user().to_owned(),
        storage,
        run: run.to_owned(),
        plugins,
        service: String::new(),
        privilege: String::new(),
    }
}

fn official_views(availability: &str) -> Vec<PluginView> {
    OFFICIAL
        .iter()
        .map(|plugin| PluginView {
            id: plugin.id.to_owned(),
            name: plugin.name.to_owned(),
            plan: plugin.plan,
            kind: "builtin".to_owned(),
            phase: "stopped".to_owned(),
            availability: availability.to_owned(),
            enabled: false,
            grants: Vec::new(),
            pending: Vec::new(),
            pid: None,
        })
        .collect()
}

fn unavailable(detail: &str) -> Observation {
    Observation {
        user: String::new(),
        storage: format!("unavailable: {detail}"),
        run: "not_observed".to_owned(),
        plugins: official_views("not_observed"),
        service: format!("unavailable: {detail}"),
        privilege: "not_observed".to_owned(),
    }
}

pub(crate) fn runtime_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    if dir.file_name().and_then(|name| name.to_str()) == Some("deps") {
        dir.pop();
    }
    let name = if cfg!(windows) {
        "winstrata-runtime.exe"
    } else {
        "winstrata-runtime"
    };
    let path = dir.join(name);
    path.is_file().then_some(path)
}
