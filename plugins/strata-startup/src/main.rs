#![forbid(unsafe_code)]

//! StrataStartup 采集进程。
//!
//! 宿主沿用现有帧协议。常规模式写插件私有目录，桌面实时模式仅在内存中记录计数和来源状态。
//! 禁用和停止会先结束采样线程，再以 0 退出。采集过程不改启动项，也不改计划任务。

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

use winstrata_protocols::persistence_view::{
    MAX_FACTS, MAX_TRANSFER, MAX_UNREADABLE_SCOPES, StartupFact, StartupSample,
};
use winstrata_protocols::{
    Manifest, PluginFrame, PluginKind, Startup, Version, read_plugin_frame, write_plugin_frame,
};
use winstrata_strata_startup::{Coverage, Fact, Kind, Origin, StartupSnapshot};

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
    if manifest.id.as_str() != "strata.startup"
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
            if capability == "startup.observe"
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

fn clean_field(raw: &str, max: usize) -> (String, bool) {
    let mut cleaned = String::with_capacity(raw.len().min(max));
    let mut truncated = false;
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if cleaned.len() + ch.len_utf8() > max {
            truncated = true;
            break;
        }
        cleaned.push(ch);
    }
    (cleaned.trim().to_owned(), truncated)
}

fn clean_opt(raw: Option<String>, max: usize) -> Option<String> {
    let text = raw?;
    let (cleaned, _) = clean_field(&text, max);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn convert_fact(fact: Fact) -> Option<StartupFact> {
    let (id, id_cut) = clean_field(&fact.id, 256);
    if id.is_empty() {
        return None;
    }
    let (scope, scope_cut) = clean_field(&fact.scope, 64);
    if scope.is_empty() {
        return None;
    }
    let (location, loc_cut) = clean_field(&fact.location, 512);
    let (command, cmd_cut) = clean_field(&fact.command, 512);
    let (schedule, sch_cut) = clean_field(&fact.schedule, 128);
    let (principal, pri_cut) = clean_field(&fact.principal, 128);
    let cut = id_cut || scope_cut || loc_cut || cmd_cut || sch_cut || pri_cut;
    let partial = clean_opt(fact.partial, 64)
        .or_else(|| cut.then(|| "field-truncated".to_owned()));
    let kind = match fact.kind {
        Kind::Startup => "startup",
        Kind::Task => "task",
    };
    let origin = match fact.origin {
        Origin::Folder => "folder",
        Origin::Run => "run",
        Origin::RunOnce => "run-once",
        Origin::PolicyRun => "policy-run",
        Origin::Autostart => "autostart",
        Origin::Cron => "cron",
        Origin::Timer => "timer",
        Origin::ScheduledTask => "scheduled-task",
    };
    Some(StartupFact {
        id,
        kind: kind.to_owned(),
        origin: origin.to_owned(),
        scope,
        location,
        command,
        schedule,
        enabled: fact.enabled,
        principal,
        partial,
    })
}

// 启动项与计划任务共享传输预算。两类各保有一半额度并互济余量，防止任一类被挤空。
fn encode_sample(sequence: u64, snapshot: StartupSnapshot) -> Result<String, &'static str> {
    if sequence == 0 || snapshot.sampled_unix_ns <= 0 {
        return Err("invalid_record");
    }
    let mut startup = Vec::new();
    let mut tasks = Vec::new();
    for fact in snapshot.facts {
        let Some(item) = convert_fact(fact) else { continue };
        if item.kind == "startup" {
            startup.push(item);
        } else {
            tasks.push(item);
        }
    }
    startup.sort_by(|a, b| a.id.cmp(&b.id));
    startup.dedup_by(|a, b| a.id == b.id);
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    tasks.dedup_by(|a, b| a.id == b.id);
    let total_startup = startup.len();
    let total_tasks = tasks.len();
    let mut unreadable_scopes = Vec::new();
    let mut truncated = snapshot.truncated;
    for scope in snapshot.unreadable_scopes {
        if unreadable_scopes.len() == MAX_UNREADABLE_SCOPES {
            truncated = true;
            break;
        }
        let (cleaned, _) = clean_field(&scope, 64);
        if !cleaned.is_empty() {
            unreadable_scopes.push(cleaned);
        }
    }
    let coverage = match snapshot.coverage {
        Coverage::Windows => "windows",
        Coverage::HostFiles => "host_files",
    };
    let mut sample = StartupSample {
        sequence: sequence.to_string(),
        sampled_ns: snapshot.sampled_unix_ns.to_string(),
        evidence: snapshot.evidence.to_owned(),
        coverage: coverage.to_owned(),
        truncated,
        unreadable_scopes,
        source_failure: clean_opt(snapshot.source_failure, 240),
        total_startup,
        total_tasks,
        facts: Vec::new(),
    };
    let base_len = serde_json::to_string(&sample)
        .map_err(|_| "invalid_record")?
        .len();
    if base_len > MAX_TRANSFER {
        return Err("resource_limit");
    }
    let budget = MAX_TRANSFER - base_len;
    let measure = |items: &[StartupFact]| -> Result<Vec<usize>, &'static str> {
        items
            .iter()
            .map(|item| {
                serde_json::to_string(item)
                    .map(|text| text.len() + 1)
                    .map_err(|_| "invalid_record")
            })
            .collect()
    };
    let startup_lens = measure(&startup)?;
    let task_lens = measure(&tasks)?;
    let startup_total: usize = startup_lens.iter().sum();
    let task_total: usize = task_lens.iter().sum();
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
    let (take_startup, take_tasks) =
        if startup_total + task_total <= budget && startup.len() + tasks.len() <= MAX_FACTS {
            (startup.len(), tasks.len())
        } else {
            sample.truncated = true;
            let half = budget / 2;
            let half_count = MAX_FACTS / 2;
            if startup_total <= half && startup.len() <= half_count {
                let (t_count, _) =
                    take_within(&task_lens, budget - startup_total, MAX_FACTS - startup.len());
                (startup.len(), t_count)
            } else if task_total <= half && tasks.len() <= half_count {
                let (s_count, _) =
                    take_within(&startup_lens, budget - task_total, MAX_FACTS - tasks.len());
                (s_count, tasks.len())
            } else {
                let (s_count, s_used) = take_within(&startup_lens, half, half_count);
                let (t_count, t_used) =
                    take_within(&task_lens, budget - s_used, MAX_FACTS - s_count);
                let (s_extra, _) = take_within(
                    &startup_lens[s_count..],
                    budget - s_used - t_used,
                    MAX_FACTS - s_count - t_count,
                );
                (s_count + s_extra, t_count)
            }
        };
    if take_startup < total_startup || take_tasks < total_tasks {
        sample.truncated = true;
    }
    sample.facts.reserve(take_startup + take_tasks);
    sample.facts.extend(startup.into_iter().take(take_startup));
    sample.facts.extend(tasks.into_iter().take(take_tasks));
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
    use std::collections::BTreeSet;

    #[test]
    fn startup_view_truncates_overlong_utf8_fields_and_balances_transfer_budget() {
        let wide_cmd = format!("C:\\Apps\\{}.exe", "中".repeat(250));
        let mut facts = Vec::new();
        for i in 0..320 {
            facts.push(Fact {
                id: format!("hkcu-run:item-{i:04}"),
                kind: Kind::Startup,
                origin: Origin::Run,
                scope: "hkcu-run".into(),
                location: format!(r"HKCU\Software\Demo\{}", "x".repeat(480)),
                command: wide_cmd.clone(),
                schedule: String::new(),
                enabled: true,
                principal: "hkcu".into(),
                partial: None,
            });
        }
        for i in 0..320 {
            facts.push(Fact {
                id: format!("task:job-{i:04}"),
                kind: Kind::Task,
                origin: Origin::ScheduledTask,
                scope: "tasks".into(),
                location: format!(r"C:\Windows\System32\Tasks\{}", "y".repeat(480)),
                command: wide_cmd.clone(),
                schedule: "LogonTrigger".into(),
                enabled: true,
                principal: "system".into(),
                partial: None,
            });
        }
        let snapshot = StartupSnapshot {
            device: "dev".into(),
            boot: "boot:1".into(),
            sampled_unix_ns: 1_700_000_000_000_000_002,
            facts,
            coverage: Coverage::Windows,
            truncated: false,
            unreadable_scopes: BTreeSet::new(),
            source_failure: None,
            evidence: "windows",
        };
        let body = encode_sample(4, snapshot).unwrap();
        assert!(body.len() <= MAX_TRANSFER);
        let parsed: StartupSample = serde_json::from_str(&body).unwrap();
        assert!(parsed.valid());
        assert!(parsed.truncated);
        assert_eq!(parsed.total_startup, 320);
        assert_eq!(parsed.total_tasks, 320);
        let kept_startup = parsed.facts.iter().filter(|f| f.kind == "startup").count();
        let kept_tasks = parsed.facts.iter().filter(|f| f.kind == "task").count();
        assert!(kept_startup > 0 && kept_tasks > 0);
        assert!(parsed.facts.iter().all(|f| {
            f.command.len() <= 512 && f.partial.as_deref() == Some("field-truncated")
        }));
    }
}
