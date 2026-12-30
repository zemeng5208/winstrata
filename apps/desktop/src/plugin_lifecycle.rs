//! Authenticated `lifecycle-v1` bridge handler for U07-B plugin sleep/wake,
//! fault isolation status/reset, and per-plugin resource budgets.

use serde::Deserialize;
use serde_json::{Value, json};
use winstrata_core::{Core, PluginBudget, PluginHost, ProcessResources, StorageState};

const RESCUE_PLUGIN: &str = "strata.rescue";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    command: String,
    request: Request,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Status,
    Sleep {
        plugin: String,
    },
    Wake {
        plugin: String,
    },
    ResetFault {
        plugin: String,
    },
    SetBudget {
        plugin: String,
        budget: BudgetInput,
    },
    ClearBudget {
        plugin: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BudgetInput {
    #[serde(default)]
    cpu_ppm: Option<u64>,
    #[serde(default)]
    mem_kib: Option<u64>,
    #[serde(default)]
    io_bytes_per_sec: Option<u64>,
    #[serde(default)]
    queue_limit: Option<u64>,
    #[serde(default)]
    max_retries: Option<u32>,
    #[serde(default)]
    sleep_idle_secs: Option<u64>,
}

impl From<BudgetInput> for PluginBudget {
    fn from(input: BudgetInput) -> Self {
        Self {
            cpu_ppm: input.cpu_ppm,
            mem_kib: input.mem_kib,
            io_bytes_per_sec: input.io_bytes_per_sec,
            queue_limit: input.queue_limit,
            max_retries: input.max_retries,
            sleep_idle_secs: input.sleep_idle_secs,
        }
    }
}

fn valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(*b, b'.' | b'-'))
        && !id.contains("..")
        && !id.ends_with('.')
}

fn map_error(code: &str) -> (u16, Value) {
    let status = match code {
        "rescue_excluded" | "permission_denied" | "locked" | "forbidden" => 403,
        "invalid_limit" | "invalid_input" | "in_process_unsupported" | "unsupported_version" => 400,
        "not_found" | "not_installed" => 404,
        "busy" => 409,
        _ => 400,
    };
    (status, json!({"ok": false, "code": code}))
}

fn plugin_row(host: &PluginHost, report: winstrata_core::PluginReport) -> Value {
    let lifecycle = host.lifecycle_status(&report.id).ok();
    let eval = host.budget_evaluation_snapshot(&report.id);
    let live_pid_usage = report.pid.map(|pid| {
        let res = ProcessResources::for_pid(pid);
        json!({
            "cpuUs": res.cpu_us,
            "rssKiB": res.rss_kib,
            "peakRssKiB": res.peak_rss_kib,
            "readBytes": res.read_bytes,
            "writeBytes": res.write_bytes,
        })
    });
    json!({
        "id": report.id,
        "name": report.name,
        "kind": report.kind,
        "phase": report.phase,
        "availability": report.availability,
        "enabled": report.enabled,
        "pid": report.pid,
        "lifecycle": lifecycle,
        "budget": eval.budget,
        "budgetEvaluation": {
            "level": eval.level,
            "reason": eval.reason,
            "warnCount": eval.warn_count,
            "paused": eval.paused,
            "usage": eval.usage,
        },
        "usage": live_pid_usage,
    })
}

fn status_payload(host: &PluginHost) -> Value {
    let plugins: Vec<Value> = host
        .list()
        .into_iter()
        .filter(|report| report.id != RESCUE_PLUGIN)
        .map(|report| plugin_row(host, report))
        .collect();
    json!({
        "ok": true,
        "plugins": plugins,
    })
}

/// Process a `lifecycle-v1` bridge request.
/// Returns `(http_status, json_body)`.
pub(super) fn respond(
    core_slot: Option<&mut Core>,
    host_slot: Option<&mut PluginHost>,
    body: &[u8],
) -> (u16, Value) {
    let Ok(Command { command, request }) = serde_json::from_slice(body) else {
        return (403, json!({"ok": false, "code": "forbidden"}));
    };
    if command != "lifecycle-v1" {
        return (403, json!({"ok": false, "code": "forbidden"}));
    }

    let Some(core) = core_slot else {
        return map_error("unavailable");
    };
    if !matches!(core.storage_state(), StorageState::Ready) {
        return map_error("unavailable");
    }
    match core.protection() {
        Ok(state) if state.locked => {
            if let Some(host) = host_slot {
                host.clear_dormant();
            }
            return map_error("locked");
        }
        Err(_) => return map_error("unavailable"),
        Ok(_) => {}
    }

    let Some(host) = host_slot else {
        return match request {
            Request::Status => (
                200,
                json!({"ok": true, "plugins": [], "unavailable": true}),
            ),
            _ => (403, json!({"ok": false, "code": "forbidden"})),
        };
    };

    match request {
        Request::Status => (200, status_payload(host)),
        Request::Sleep { plugin } => {
            if !valid_plugin_id(&plugin) || plugin == RESCUE_PLUGIN {
                return map_error("rescue_excluded");
            }
            match host.sleep_plugin(&plugin) {
                Ok(lifecycle) => {
                    let phase = host
                        .report(&plugin)
                        .map(|r| r.phase)
                        .unwrap_or_else(|_| "stopped".to_owned());
                    (200, json!({"ok": true, "phase": phase, "lifecycle": lifecycle}))
                }
                Err(error) => map_error(error.code()),
            }
        }
        Request::Wake { plugin } => {
            if !valid_plugin_id(&plugin) || plugin == RESCUE_PLUGIN {
                return map_error("rescue_excluded");
            }
            match host.wake_plugin(&plugin) {
                Ok(lifecycle) => {
                    let phase = host
                        .report(&plugin)
                        .map(|r| r.phase)
                        .unwrap_or_else(|_| "running".to_owned());
                    (200, json!({"ok": true, "phase": phase, "lifecycle": lifecycle}))
                }
                Err(error) => map_error(error.code()),
            }
        }
        Request::ResetFault { plugin } => {
            if !valid_plugin_id(&plugin) || plugin == RESCUE_PLUGIN {
                return map_error("rescue_excluded");
            }
            match host.reset_fault(&plugin) {
                Ok(lifecycle) => {
                    let phase = host
                        .report(&plugin)
                        .map(|r| r.phase)
                        .unwrap_or_else(|_| "stopped".to_owned());
                    (200, json!({"ok": true, "phase": phase, "lifecycle": lifecycle}))
                }
                Err(error) => map_error(error.code()),
            }
        }
        Request::SetBudget { plugin, budget } => {
            if !valid_plugin_id(&plugin) {
                return map_error("invalid_input");
            }
            if plugin == RESCUE_PLUGIN {
                return map_error("rescue_excluded");
            }
            let cfg: PluginBudget = budget.into();
            if let Err(error) = cfg.validate() {
                return map_error(error.code());
            }
            match host.set_plugin_budget(&plugin, cfg.clone()) {
                Ok(()) => (200, json!({"ok": true, "plugin": plugin, "budget": cfg})),
                Err(error) => map_error(error.code()),
            }
        }
        Request::ClearBudget { plugin } => {
            if !valid_plugin_id(&plugin) {
                return map_error("invalid_input");
            }
            if plugin == RESCUE_PLUGIN {
                return map_error("rescue_excluded");
            }
            match host.clear_plugin_budget(&plugin) {
                Ok(()) => (200, json!({"ok": true, "plugin": plugin})),
                Err(error) => map_error(error.code()),
            }
        }
    }
}
