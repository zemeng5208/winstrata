//! U07-B integration tests: on-demand sleep/wake without losing the first event,
//! deterministic exponential-backoff fault isolation, built-in recovery vs third-party
//! quarantine, sibling non-interference, and per-plugin resource budgets.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use winstrata_core::{
    BudgetLevel, BudgetUsage, CollectionScope, Core, EventBus, Limits, PluginBudget,
    ProcessResources,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, GapReason, Id, Record, SignedNanos,
    Source, Version,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!(
                "ws-u07b-{tag}-{}-{n}",
                std::process::id()
            ));
            match fs::create_dir(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("mkdir {}: {e}", p.display()),
            }
        };
        for d in ["locator", "workspace", "bin", "pkg-alpha", "pkg-beta", "scope"] {
            fs::create_dir(root.join(d)).unwrap();
        }
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Compile a tiny std-only native plugin speaking WinStrata's 4-byte LE JSON frame protocol.
fn build_stub_runtime(out_dir: &Path) -> PathBuf {
    let src = out_dir.join("stub_plugin.rs");
    let exe_name = if cfg!(windows) {
        "winstrata-runtime-stub.exe"
    } else {
        "winstrata-runtime-stub"
    };
    let bin = out_dir.join(exe_name);
    fs::write(
        &src,
        r##"
use std::io::{self, Read, Write};
use std::process;

fn read_frame(r: &mut impl Read) -> io::Result<String> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn write_frame(w: &mut impl Write, body: &str) -> io::Result<()> {
    let b = body.as_bytes();
    w.write_all(&(b.len() as u32).to_le_bytes())?;
    w.write_all(b)?;
    w.flush()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut state_dir = String::new();
    let mut i = 1;
    while i + 1 < args.len() {
        if args[i] == "--state" { state_dir = args[i + 1].clone(); }
        i += 1;
    }
    let pid = process::id();
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    while let Ok(req) = read_frame(&mut stdin) {
        let op = req
            .split("\"op\":\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("");
        if !state_dir.is_empty() && std::path::Path::new(&state_dir).join("fail-ping").exists() && op == "ping" {
            process::exit(9);
        }
        match op {
            "ping" => {
                let _ = write_frame(&mut stdout, &format!(
                    r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid},"plugin_version":{{"major":1,"minor":0,"patch":0}}}}"#
                ));
            }
            "invoke" => {
                let has_pending = !state_dir.is_empty()
                    && req.contains("buffer-v1/status")
                    && std::path::Path::new(&state_dir).join("pulse-pending").exists();
                if has_pending {
                    let detail = r#"{"seconds":300,"frames":1,"points":2,"bytes":64,"since":"100","confirmed":"0","commit":null,"issue":"none","uncertainSince":null,"uncertainFrames":"0","uncertainPoints":"0","missedSince":null,"missedFrames":"0","missedPoints":"0"}"#;
                    let escaped = detail.replace('"', "\\\"");
                    let _ = write_frame(&mut stdout, &format!(
                        r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid},"detail":"{escaped}"}}"#
                    ));
                } else {
                    let _ = write_frame(&mut stdout, &format!(
                        r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid},"detail":"ok"}}"#
                    ));
                }
            }
            "emit" => {
                let _ = write_frame(&mut stdout, &format!(
                    r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid}}}"#
                ));
            }
            "stop" => {
                let _ = write_frame(&mut stdout, &format!(
                    r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid}}}"#
                ));
                process::exit(0);
            }
            "fault" => {
                let _ = write_frame(&mut stdout, &format!(
                    r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid}}}"#
                ));
                process::exit(7);
            }
            _ => {
                let _ = write_frame(&mut stdout, &format!(
                    r#"{{"version":{{"major":1,"minor":0}},"op":"reply","ok":true,"pid":{pid}}}"#
                ));
            }
        }
    }
}
"##,
    )
    .unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .status()
        .expect("invoke rustc for stub plugin");
    assert!(status.success(), "stub plugin failed to compile");
    bin
}

fn copy_beside(stub: &Path, stem: &str) {
    let name = if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    };
    fs::copy(stub, stub.parent().unwrap().join(name)).unwrap();
}

fn write_third_party_pkg(dir: &Path, id: &str, name: &str, event_type: &str) {
    let manifest = serde_json::json!({
        "version": {"major": 1, "minor": 0},
        "id": id,
        "name": name,
        "plugin_version": {"major": 1, "minor": 0, "patch": 0},
        "kind": "third_party",
        "runtime": "native",
        "capabilities": [format!("{id}.cap")],
        "permissions": ["event.subscribe", "event.publish", "storage.private"],
        "dependencies": [],
        "events": [event_type],
        "rescue": false
    });
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

fn make_event(epoch: &str, provider: &str, seq: u64, event_type: &str) -> Event {
    Event {
        version: Version::CURRENT,
        source: Source {
            device: Id::new("local-plugin-host").unwrap(),
            provider: Id::new(provider).unwrap(),
            epoch: Id::new(epoch).unwrap(),
        },
        sequence: Counter::new(seq).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(1_700_000_000_000_000_000 + i64::try_from(seq).unwrap()),
            precision_ns: None,
        },
        record: Record::Observation {
            event_type: Id::new(event_type).unwrap(),
            subject: None,
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new("test").unwrap(),
            },
            completeness: Completeness::Complete,
        },
    }
}

fn open_core(scratch: &Scratch) -> Core {
    let mut core = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    core.choose_location(&scratch.0.join("workspace"), Some("en"), false)
        .unwrap();
    core
}

#[test]
fn sleep_and_wake_preserve_first_event_and_record_overflow_gap() {
    let scratch = Scratch::new("sleep");
    let stub = build_stub_runtime(&scratch.0.join("bin"));
    let mut core = open_core(&scratch);
    let mut host = core.open_plugins(&stub).unwrap();

    let mut limits = Limits::standard();
    limits.event_queue = 2;
    limits.admission_wait = Duration::from_millis(5);
    let bus = EventBus::new(limits).unwrap();
    host.attach_bus(bus.clone());

    write_third_party_pkg(&scratch.0.join("pkg-alpha"), "fixture.alpha", "Alpha", "alpha.tick");
    host.install(&scratch.0.join("pkg-alpha")).unwrap();
    host.grant("fixture.alpha", "event.subscribe").unwrap();
    host.grant("fixture.alpha", "event.publish").unwrap();
    host.enable("fixture.alpha").unwrap();

    let first_pid = host.report("fixture.alpha").unwrap().pid.unwrap();
    let slept = host.sleep_plugin("fixture.alpha").unwrap();
    assert!(slept.sleeping);
    assert_eq!(slept.state, "sleeping");
    // Compatible top-level report phase stays "stopped" (not a breaking string).
    let report = host.report("fixture.alpha").unwrap();
    assert_eq!(report.phase, "stopped");
    assert_eq!(report.pid, None);

    // Subscription stays alive on the EventBus while asleep.
    assert_eq!(host.subscriber_count(), 1);

    // Publish first event while asleep, then overflow queue to verify honest GapReason::Lost.
    bus.publish(make_event("ep1", "fixture.alpha", 1, "alpha.tick")).unwrap();
    bus.publish(make_event("ep1", "fixture.alpha", 2, "alpha.tick")).unwrap();
    let _ = bus.publish(make_event("ep1", "fixture.alpha", 3, "alpha.tick"));

    let pending_status = host.lifecycle_status("fixture.alpha").unwrap();
    assert!(pending_status.buffered_events >= 1);

    // wake_pending wakes the plugin without losing the very first event.
    let woken = host.wake_pending().unwrap();
    assert_eq!(woken, vec!["fixture.alpha"]);
    let after_wake = host.report("fixture.alpha").unwrap();
    assert_eq!(after_wake.phase, "running");
    assert_ne!(after_wake.pid, Some(first_pid));

    let received = host.poll("fixture.alpha").unwrap();
    assert!(received.iter().any(|e| e.sequence.get() == 1), "first event lost across sleep/wake");
    let has_gap = received.iter().any(|e| {
        matches!(e.record, Record::Gap { reason: GapReason::Lost, .. })
    });
    assert!(has_gap || bus.stats().lost > 0, "queue overflow must record GapReason::Lost");

    // Revoking event.subscribe clears dormant subscriptions immediately.
    host.sleep_plugin("fixture.alpha").unwrap();
    assert_eq!(host.subscriber_count(), 1);
    host.revoke("fixture.alpha", "event.subscribe").unwrap();
    assert_eq!(host.subscriber_count(), 0);
}

#[test]
fn sleep_excludes_rescue_and_in_process_and_clears_on_disable_uninstall_and_scope() {
    let scratch = Scratch::new("guards");
    let stub = build_stub_runtime(&scratch.0.join("bin"));
    copy_beside(&stub, "winstrata-strata-rescue");
    let mut core = open_core(&scratch);
    let mut host = core.open_plugins(&stub).unwrap();
    let bus = EventBus::new(Limits::standard()).unwrap();
    host.attach_bus(bus);

    // Hard exclusion: strata.rescue and in-process plugins.
    assert_eq!(host.sleep_plugin("strata.rescue").unwrap_err().code(), "rescue_excluded");
    assert_eq!(host.sleep_plugin("strata.registry").unwrap_err().code(), "in_process_unsupported");
    assert_eq!(host.sleep_plugin("strata.env").unwrap_err().code(), "in_process_unsupported");
    assert_eq!(host.sleep_plugin("strata.trace").unwrap_err().code(), "in_process_unsupported");

    write_third_party_pkg(&scratch.0.join("pkg-alpha"), "fixture.alpha", "Alpha", "alpha.tick");
    host.install(&scratch.0.join("pkg-alpha")).unwrap();
    host.grant("fixture.alpha", "event.subscribe").unwrap();
    host.enable("fixture.alpha").unwrap();

    // Disable drops dormant subscription.
    host.sleep_plugin("fixture.alpha").unwrap();
    assert_eq!(host.subscriber_count(), 1);
    host.disable("fixture.alpha").unwrap();
    assert_eq!(host.subscriber_count(), 0);

    // Scope change clears dormant subscriptions.
    host.enable("fixture.alpha").unwrap();
    host.sleep_plugin("fixture.alpha").unwrap();
    assert_eq!(host.subscriber_count(), 1);
    host.set_collection_scope(CollectionScope {
        roots: vec![scratch.0.join("scope")],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(host.subscriber_count(), 0);

    // Clear dormant (vault lock) and uninstall leave zero residue.
    host.enable("fixture.alpha").unwrap();
    host.sleep_plugin("fixture.alpha").unwrap();
    host.clear_dormant();
    assert_eq!(host.subscriber_count(), 0);
    host.uninstall("fixture.alpha").unwrap();
    assert_eq!(host.subscriber_count(), 0);
}

#[test]
fn fault_backoff_builtin_recovery_third_party_quarantine_and_sibling_isolation() {
    let scratch = Scratch::new("faults");
    let stub = build_stub_runtime(&scratch.0.join("bin"));
    copy_beside(&stub, "winstrata-strata-health");
    let mut core = open_core(&scratch);
    let mut host = core.open_plugins(&stub).unwrap();
    let bus = EventBus::new(Limits::standard()).unwrap();
    host.attach_bus(bus);

    write_third_party_pkg(&scratch.0.join("pkg-alpha"), "fixture.alpha", "Alpha", "alpha.tick");
    write_third_party_pkg(&scratch.0.join("pkg-beta"), "fixture.beta", "Beta", "beta.tick");
    host.install(&scratch.0.join("pkg-alpha")).unwrap();
    host.install(&scratch.0.join("pkg-beta")).unwrap();
    host.grant("fixture.beta", "event.publish").unwrap();
    host.enable("fixture.alpha").unwrap();
    host.enable("fixture.beta").unwrap();
    host.enable("strata.health").unwrap();

    let t0 = Instant::now();
    // Third-party hits 5 faults -> directly quarantined without recovery.
    for i in 1..=4 {
        let s = host.record_plugin_fault("fixture.alpha", "crash", t0).unwrap();
        assert_eq!(s.state, "isolated");
        assert_eq!(s.fault_attempts, i);
    }
    let s5 = host.record_plugin_fault("fixture.alpha", "crash", t0).unwrap();
    assert_eq!(s5.state, "quarantined");
    assert!(!s5.recovery_attempted);
    assert_eq!(host.report("fixture.alpha").unwrap().phase, "faulted");

    // Sibling plugin remains running and publishing undisturbed!
    assert_eq!(host.report("fixture.beta").unwrap().phase, "running");
    host.emit("fixture.beta", "beta.tick").unwrap();

    // Built-in strata.health hits 5 faults -> recovery_pending, calls recover() once.
    for _ in 1..=4 {
        assert_eq!(host.record_plugin_fault("strata.health", "exit=1", t0).unwrap().state, "isolated");
    }
    let pending = host.record_plugin_fault("strata.health", "exit=1", t0).unwrap();
    assert_eq!(pending.state, "recovery_pending");
    let after_recover = host.poll_fault_recovery("strata.health", t0 + Duration::from_secs(1)).unwrap();
    assert!(after_recover.recovery_attempted);
    assert_eq!(host.report("strata.health").unwrap().phase, "running");

    // Crash again right after single recovery attempt -> quarantined immediately.
    let quarantined = host.record_plugin_fault("strata.health", "exit=2", t0 + Duration::from_secs(2)).unwrap();
    assert_eq!(quarantined.state, "quarantined");

    // Manual reset clears quarantine and records history without altering grants.
    let grants_before = host.report("fixture.alpha").unwrap().grants;
    let reset = host.reset_fault("fixture.alpha").unwrap();
    assert_eq!(reset.state, "healthy");
    assert_eq!(host.report("fixture.alpha").unwrap().grants, grants_before);
    let hist = host.history("fixture.alpha").unwrap().join("\n");
    assert!(hist.contains("reset_fault"));
}

#[test]
fn per_plugin_budget_persists_pauses_only_offender_and_checks_pid_counters() {
    let scratch = Scratch::new("budget");
    let stub = build_stub_runtime(&scratch.0.join("bin"));
    let mut core = open_core(&scratch);
    let mut host = core.open_plugins(&stub).unwrap();
    let bus = EventBus::new(Limits::standard()).unwrap();
    host.attach_bus(bus);

    write_third_party_pkg(&scratch.0.join("pkg-alpha"), "fixture.alpha", "Alpha", "alpha.tick");
    write_third_party_pkg(&scratch.0.join("pkg-beta"), "fixture.beta", "Beta", "beta.tick");
    host.install(&scratch.0.join("pkg-alpha")).unwrap();
    host.install(&scratch.0.join("pkg-beta")).unwrap();
    host.grant("fixture.alpha", "event.publish").unwrap();
    host.grant("fixture.beta", "event.publish").unwrap();
    host.enable("fixture.alpha").unwrap();
    host.enable("fixture.beta").unwrap();

    // Reject values above Plan 026 ceilings.
    let over = PluginBudget {
        mem_kib: Some(4_194_305),
        ..Default::default()
    };
    assert_eq!(host.set_plugin_budget("fixture.alpha", over).unwrap_err().code(), "invalid_limit");

    // Set valid budget for alpha only.
    host.set_plugin_budget(
        "fixture.alpha",
        PluginBudget {
            mem_kib: Some(1024),
            ..Default::default()
        },
    )
    .unwrap();
    let loaded = host.plugin_budget("fixture.alpha").unwrap();
    assert_eq!(loaded.mem_kib, Some(1024));
    assert_eq!(loaded.sleep_idle_secs, None);

    let now = Instant::now();
    // 80% -> warn only, emit still allowed.
    let warn = host
        .evaluate_plugin_budget_with_usage(
            "fixture.alpha",
            BudgetUsage { rss_kib: Some(820), ..Default::default() },
            now,
        )
        .unwrap();
    assert_eq!(warn.level, BudgetLevel::Warn);
    host.emit("fixture.alpha", "alpha.tick").unwrap();

    // >100% -> pause ONLY fixture.alpha; sibling fixture.beta keeps emitting!
    let pause = host
        .evaluate_plugin_budget_with_usage(
            "fixture.alpha",
            BudgetUsage { rss_kib: Some(2048), ..Default::default() },
            now,
        )
        .unwrap();
    assert_eq!(pause.level, BudgetLevel::Pause);
    assert!(pause.paused);
    assert_eq!(host.emit("fixture.alpha", "alpha.tick").unwrap_err().code(), "budget_paused");
    host.emit("fixture.beta", "beta.tick").unwrap();

    // Clearing budget restores alpha.
    host.clear_plugin_budget("fixture.alpha").unwrap();
    host.emit("fixture.alpha", "alpha.tick").unwrap();

    // Single-PID counters return real memory for self and None for PID 0 (never fake 0).
    let self_res = ProcessResources::for_pid(std::process::id());
    assert!(self_res.rss_kib.is_some_and(|k| k > 0));
    let absent = ProcessResources::for_pid(0);
    assert_eq!(absent.rss_kib, None);
    assert_eq!(absent.cpu_us, None);
    assert_eq!(absent.read_bytes, None);
}

#[test]
fn sleep_rejects_active_activity_reader_and_unencrypted_pulse_buffer() {
    let scratch = Scratch::new("busy");
    let stub = build_stub_runtime(&scratch.0.join("bin"));
    copy_beside(&stub, "winstrata-strata-process");
    copy_beside(&stub, "winstrata-strata-apps");
    copy_beside(&stub, "winstrata-strata-pulse");
    let mut core = open_core(&scratch);
    core.opt_in(&[
        "strata.process".to_owned(),
        "strata.apps".to_owned(),
        "strata.pulse".to_owned(),
    ])
    .unwrap();
    let scope = CollectionScope {
        roots: vec![scratch.0.join("scope")],
        watch_processes: true,
        ..Default::default()
    };
    core.set_collection_scope(scope.clone()).unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    let user = core.current_user().to_owned();
    let mut host = core.open_plugins(&stub).unwrap();
    host.set_collection_scope(scope).unwrap();
    let bus = EventBus::new(Limits::standard()).unwrap();
    host.attach_bus(bus);

    // Register an active activity reader referencing strata.process and verify sleep returns busy.
    host.enable("strata.process").unwrap();
    host.enable("strata.apps").unwrap();
    let proc_pid = host.report("strata.process").unwrap().pid.unwrap();
    let apps_pid = host.report("strata.apps").unwrap().pid.unwrap();
    let reader = host
        .activity_requests()
        .register(proc_pid, apps_pid)
        .unwrap();
    assert_eq!(host.sleep_plugin("strata.process").unwrap_err().code(), "busy");
    drop(reader);
    assert!(host.sleep_plugin("strata.process").unwrap().sleeping);

    // Verify unencrypted strata.pulse with pending buffered points refuses sleep with busy.
    host.enable("strata.pulse").unwrap();
    let pulse_state = scratch
        .0
        .join("workspace")
        .join(user)
        .join("plugins")
        .join("state")
        .join("strata.pulse");
    assert!(pulse_state.is_dir(), "expected pulse state dir at {}", pulse_state.display());
    fs::write(pulse_state.join("pulse-pending"), b"1").unwrap();
    assert_eq!(host.sleep_plugin("strata.pulse").unwrap_err().code(), "busy");
    fs::remove_file(pulse_state.join("pulse-pending")).unwrap();
}
