#![forbid(unsafe_code)]

//! StrataServices 采集进程。
//!
//! 宿主沿用现有帧协议。常规模式写插件私有目录，桌面实时模式仅在内存中记录计数和来源状态。
//! 禁用和停止会先结束采样线程，再以 0 退出。采集过程不改服务，也不加载驱动。

#[path = "../../activity_transfer.rs"]
mod wire;
#[path = "../../sampler_control.rs"]
mod sampler_control;
mod session;

use std::env;
use std::fs;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use winstrata_protocols::persistence_view::{MAX_FACTS, MAX_TRANSFER, ServiceFact, ServiceSample};
use winstrata_protocols::{
    Manifest, PluginFrame, PluginKind, Startup, Version, read_plugin_frame, write_plugin_frame,
};
use winstrata_strata_services::{Coverage, Fact, Kind, RunState, ServiceSnapshot, StartType};

use session::Session;

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(_) => ExitCode::from(1),
    }
}

fn run() -> io::Result<u8> {
    let mut manifest_path = None;
    let mut state_path = None;
    let mut view_only = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--manifest" => manifest_path = args.next(),
            "--state" => state_path = args.next(),
            "--activity-view" if !view_only => view_only = true,
            _ => return Ok(1),
        }
    }
    let manifest_path =
        PathBuf::from(manifest_path.ok_or_else(|| io::Error::other("missing manifest"))?);
    let state_path = PathBuf::from(state_path.ok_or_else(|| io::Error::other("missing state"))?);
    if !manifest_path.is_absolute() || !state_path.is_absolute() {
        return Ok(1);
    }
    let manifest_path = fs::canonicalize(&manifest_path)?;
    let state_path = fs::canonicalize(&state_path)?;
    if manifest_path.file_name().and_then(|name| name.to_str()) != Some("manifest.json")
        || !state_path.is_dir()
    {
        return Ok(1);
    }
    let manifest_text = fs::read_to_string(&manifest_path)?;
    let manifest =
        Manifest::from_json(&manifest_text).map_err(|_| io::Error::other("invalid manifest"))?;
    if manifest.id.as_str() != "strata.services"
        || manifest.kind != PluginKind::Builtin
        || manifest.runtime.as_str() != "native"
    {
        return Ok(1);
    }
    if declined(&manifest_path) {
        return Ok(3);
    }
    let mut session = Session::start(&state_path, view_only)?;
    let code = exchange(&manifest, &state_path, &mut session)?;
    session.release()?;
    Ok(code)
}

fn exchange(manifest: &Manifest, state: &Path, session: &mut Session) -> io::Result<u8> {
    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut stdout = io::stdout().lock();
    let mut phase = "running".to_owned();
    let mut transfer = wire::Transfer::default();
    loop {
        let body = read_plugin_frame(&mut reader)?;
        let request =
            PluginFrame::from_json(&body).map_err(|_| io::Error::other("invalid frame"))?;
        let (response, exit) =
            handle(manifest, state, session, &mut phase, &mut transfer, &request);
        let encoded = response
            .to_json()
            .map_err(|_| io::Error::other("invalid response"))?;
        write_plugin_frame(&mut stdout, &encoded)?;
        stdout.flush()?;
        if let Some(code) = exit {
            return Ok(code);
        }
    }
}

fn declined(manifest_path: &Path) -> bool {
    let path = manifest_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("startup.json");
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    match Startup::from_json(&text) {
        Ok(startup) => !startup.ready,
        Err(_) => true,
    }
}

fn handle(
    manifest: &Manifest,
    state: &Path,
    session: &mut Session,
    phase: &mut String,
    transfer: &mut wire::Transfer,
    request: &PluginFrame,
) -> (PluginFrame, Option<u8>) {
    let pid = std::process::id();
    if request.op != "invoke" {
        *transfer = wire::Transfer::default();
    }
    match request.op.as_str() {
        "ping" => (reply(manifest, true, "ok", phase, phase, pid), None),
        "pause" | "resume" => {
            let paused = request.op == "pause";
            if !session.control.set_paused(paused) {
                return (
                    reply(manifest, false, "unavailable", "state change not confirmed", phase, pid),
                    None,
                );
            }
            *phase = if paused { "paused" } else { "running" }.to_owned();
            (reply(manifest, true, "ok", phase, phase, pid), None)
        }
        "stop" | "disable" => {
            session.control.stop();
            (reply(manifest, true, "ok", phase, phase, pid), Some(0))
        }
        "fault" => {
            session.control.stop();
            (reply(manifest, true, "ok", "faulted", phase, pid), Some(7))
        }
        "emit" => {
            let event_type = request.event_type.as_deref().unwrap_or("");
            if manifest
                .events
                .iter()
                .any(|item| item.as_str() == event_type)
            {
                (reply(manifest, true, "ok", event_type, phase, pid), None)
            } else {
                (
                    reply(
                        manifest,
                        false,
                        "rejected",
                        "event is not declared",
                        phase,
                        pid,
                    ),
                    None,
                )
            }
        }
        "invoke" => {
            let capability = request.capability.as_deref().unwrap_or("");
            if capability == "services.observe"
                && let Some(command) = request
                    .payload
                    .as_deref()
                    .and_then(|p| p.strip_prefix("activity-v1/"))
            {
                if phase != "running" && command != "clear" {
                    *transfer = wire::Transfer::default();
                    return (reply(manifest, false, "paused", "paused", phase, pid), None);
                }
                let result = transfer.respond(command, |op, input| {
                    if op != "take" || !input.is_empty() {
                        return Err("invalid_input");
                    }
                    let (sequence, snapshot) = session.next_shared_sample()?;
                    encode_sample(sequence, snapshot)
                });
                return match result {
                    Ok(part) => (reply(manifest, true, "ok", &part, phase, pid), None),
                    Err(code) => {
                        *transfer = wire::Transfer::default();
                        (reply(manifest, false, code, code, phase, pid), None)
                    }
                };
            }
            if manifest
                .capabilities
                .iter()
                .any(|item| item.as_str() == capability)
            {
                (
                    reply(manifest, true, "ok", &session.status(), phase, pid),
                    None,
                )
            } else {
                (
                    reply(
                        manifest,
                        false,
                        "rejected",
                        "capability is not provided",
                        phase,
                        pid,
                    ),
                    None,
                )
            }
        }
        "read_state" if !session.view_only() => {
            match read_state(state, request.name.as_deref().unwrap_or("")) {
                Ok(text) => (reply(manifest, true, "ok", &text, phase, pid), None),
                Err(code) => (reply(manifest, false, code, code, phase, pid), None),
            }
        }
        _ => (
            reply(
                manifest,
                false,
                "rejected",
                "operation is not supported",
                phase,
                pid,
            ),
            None,
        ),
    }
}

fn reply(
    manifest: &Manifest,
    ok: bool,
    code: &str,
    detail: &str,
    phase: &str,
    pid: u32,
) -> PluginFrame {
    PluginFrame {
        version: Version::CURRENT,
        op: "result".to_owned(),
        ok: Some(ok),
        code: Some(code.to_owned()),
        detail: Some(bound(detail)),
        phase: Some(phase.to_owned()),
        capability: None,
        event_type: None,
        name: None,
        payload: None,
        pid: Some(pid),
        plugin_version: Some(manifest.plugin_version),
    }
}

fn bound(value: &str) -> String {
    let mut text: String = value
        .chars()
        .filter(|character| !character.is_control())
        .take(1024)
        .collect();
    if text.is_empty() {
        text.push(' ');
    }
    text
}

fn read_state(state: &Path, name: &str) -> Result<String, &'static str> {
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 40
        || !bytes[0].is_ascii_lowercase()
        || !bytes.iter().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(*byte, b'.' | b'_' | b'-')
        })
        || name.contains("..")
    {
        return Err("rejected");
    }
    let path = state.join(name);
    if path.parent() != Some(state) {
        return Err("rejected");
    }
    let metadata = fs::symlink_metadata(&path).map_err(|_| "missing")?;
    if !metadata.file_type().is_file() || metadata.len() > 1024 {
        return Err("rejected");
    }
    let text = fs::read_to_string(&path).map_err(|_| "missing")?;
    if text.chars().any(char::is_control) {
        return Err("rejected");
    }
    Ok(text)
}

fn clean_opt(text: Option<String>, max: usize) -> Option<String> {
    let raw = text?;
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if out.len() + ch.len_utf8() > max {
            break;
        }
        out.push(ch);
    }
    let out = out.trim().to_owned();
    (!out.is_empty()).then_some(out)
}

fn convert_fact(fact: Fact) -> Option<ServiceFact> {
    let name = clean_opt(Some(fact.name), 240)?;
    let kind = match fact.kind {
        Kind::Service => "service",
        Kind::Driver => "driver",
    };
    let state = match fact.state {
        RunState::Stopped => "stopped",
        RunState::StartPending => "start-pending",
        RunState::StopPending => "stop-pending",
        RunState::Running => "running",
        RunState::ContinuePending => "continue-pending",
        RunState::PausePending => "pause-pending",
        RunState::Paused => "paused",
        RunState::Unknown => "unknown",
    };
    let start_type = match fact.start_type {
        StartType::Boot => "boot",
        StartType::System => "system",
        StartType::Auto => "auto",
        StartType::Demand => "demand",
        StartType::Disabled => "disabled",
        StartType::Unknown => "unknown",
    };
    Some(ServiceFact {
        kind: kind.to_owned(),
        name,
        state: state.to_owned(),
        start_type: start_type.to_owned(),
        binary: clean_opt(fact.binary, 1024),
        pid: fact.pid.filter(|&p| p > 0),
        win32_exit: fact.win32_exit,
        service_exit: fact.service_exit,
        config_error: fact.config_error,
    })
}

// 服务与驱动共享传输预算。两类各保有一半额度并互济余量，避免驱动被数百条服务挤空。
fn encode_sample(sequence: u64, snapshot: ServiceSnapshot) -> Result<String, &'static str> {
    if sequence == 0 || snapshot.sampled_unix_ns <= 0 {
        return Err("invalid_record");
    }
    let mut services = Vec::new();
    let mut drivers = Vec::new();
    for fact in snapshot.facts {
        let Some(item) = convert_fact(fact) else { continue };
        if item.kind == "service" {
            services.push(item);
        } else {
            drivers.push(item);
        }
    }
    services.sort_by(|a, b| a.name.cmp(&b.name));
    services.dedup_by(|a, b| a.name == b.name);
    drivers.sort_by(|a, b| a.name.cmp(&b.name));
    drivers.dedup_by(|a, b| a.name == b.name);
    let total_services = services.len();
    let total_drivers = drivers.len();
    let coverage = match snapshot.coverage {
        Coverage::Complete => "complete",
        Coverage::ActiveOnly => "active_only",
    };
    let mut sample = ServiceSample {
        sequence: sequence.to_string(),
        sampled_ns: snapshot.sampled_unix_ns.to_string(),
        evidence: snapshot.evidence.to_owned(),
        coverage: coverage.to_owned(),
        truncated: snapshot.truncated,
        permission_denied: snapshot.permission_denied,
        services_unreadable: snapshot.services_unreadable,
        driver_permission_denied: snapshot.driver_permission_denied,
        source_failure: clean_opt(snapshot.source_failure, 240),
        total_services,
        total_drivers,
        facts: Vec::new(),
    };
    let base_len = serde_json::to_string(&sample)
        .map_err(|_| "invalid_record")?
        .len();
    if base_len > MAX_TRANSFER {
        return Err("resource_limit");
    }
    let budget = MAX_TRANSFER - base_len;
    let measure = |items: &[ServiceFact]| -> Result<Vec<usize>, &'static str> {
        items
            .iter()
            .map(|item| {
                serde_json::to_string(item)
                    .map(|text| text.len() + 1)
                    .map_err(|_| "invalid_record")
            })
            .collect()
    };
    let service_lens = measure(&services)?;
    let driver_lens = measure(&drivers)?;
    let service_total: usize = service_lens.iter().sum();
    let driver_total: usize = driver_lens.iter().sum();
    let take_within = |lens: &[usize], limit: usize, max_count: usize| -> (usize, usize) {
        let mut used = 0usize;
        let mut count = 0usize;
        for &len in lens {
            if count >= max_count || used + len > limit {
                break;
            }
            used += len;
            count += 1;
        }
        (count, used)
    };
    let (take_services, take_drivers) = if service_total + driver_total <= budget
        && services.len() + drivers.len() <= MAX_FACTS
    {
        (services.len(), drivers.len())
    } else {
        sample.truncated = true;
        let half = budget / 2;
        let half_count = MAX_FACTS / 2;
        if service_total <= half && services.len() <= half_count {
            let (d_count, _) =
                take_within(&driver_lens, budget - service_total, MAX_FACTS - services.len());
            (services.len(), d_count)
        } else if driver_total <= half && drivers.len() <= half_count {
            let (s_count, _) =
                take_within(&service_lens, budget - driver_total, MAX_FACTS - drivers.len());
            (s_count, drivers.len())
        } else {
            let (s_count, s_used) = take_within(&service_lens, half, half_count);
            let (d_count, d_used) =
                take_within(&driver_lens, budget - s_used, MAX_FACTS - s_count);
            // 若驱动侧仍有未用完的字节和条数额度，回补给服务侧。
            let (s_extra, _) = take_within(
                &service_lens[s_count..],
                budget - s_used - d_used,
                MAX_FACTS - s_count - d_count,
            );
            (s_count + s_extra, d_count)
        }
    };
    if take_services < total_services || take_drivers < total_drivers {
        sample.truncated = true;
    }
    sample.facts.reserve(take_services + take_drivers);
    sample.facts.extend(services.into_iter().take(take_services));
    sample.facts.extend(drivers.into_iter().take(take_drivers));
    if !sample.valid() {
        return Err("invalid_record");
    }
    let encoded = serde_json::to_string(&sample).map_err(|_| "invalid_record")?;
    if encoded.len() > MAX_TRANSFER {
        return Err("resource_limit");
    }
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_transfer_budget_keeps_both_services_and_drivers_under_limit() {
        let long_path = format!(r"C:\Program Files\Vendor\{}.exe", "a".repeat(900));
        let mut facts = Vec::new();
        for i in 0..450 {
            facts.push(Fact {
                name: format!("svc-{i:04}"),
                kind: Kind::Service,
                state: RunState::Running,
                start_type: StartType::Auto,
                binary: Some(long_path.clone()),
                pid: Some(1000 + i),
                win32_exit: 0,
                service_exit: 0,
                config_error: None,
            });
        }
        for i in 0..250 {
            facts.push(Fact {
                name: format!("drv-{i:04}"),
                kind: Kind::Driver,
                state: RunState::Running,
                start_type: StartType::System,
                binary: Some(long_path.clone()),
                pid: None,
                win32_exit: 0,
                service_exit: 0,
                config_error: None,
            });
        }
        let snapshot = ServiceSnapshot {
            device: "dev".into(),
            boot: "boot:1".into(),
            sampled_unix_ns: 1_700_000_000_000_000_001,
            facts,
            coverage: Coverage::Complete,
            truncated: false,
            permission_denied: false,
            services_unreadable: false,
            driver_permission_denied: false,
            source_failure: None,
            evidence: "scm",
        };
        let body = encode_sample(7, snapshot).unwrap();
        assert!(body.len() <= MAX_TRANSFER);
        let parsed: ServiceSample = serde_json::from_str(&body).unwrap();
        assert!(parsed.valid());
        assert!(parsed.truncated);
        assert_eq!(parsed.total_services, 450);
        assert_eq!(parsed.total_drivers, 250);
        let kept_services = parsed.facts.iter().filter(|f| f.kind == "service").count();
        let kept_drivers = parsed.facts.iter().filter(|f| f.kind == "driver").count();
        assert!(kept_services > 0 && kept_drivers > 0);
        assert!(kept_services < 450 || kept_drivers < 250);
    }
}
