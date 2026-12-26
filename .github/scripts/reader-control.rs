// Windows benchmark for Plan 092 shared persistence views & cross-consumer dependency reuse.
// AG-65 PLATFORM_ISOLATION.md reviewed at df9ca8a5b0381ebdb63a91a7a143351f186ef5df.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    process::Command,
    time::Duration,
};
use winstrata_core::{CollectionScope, Core, EventBus, Limits, OFFICIAL};
use winstrata_protocols::Id;
use winstrata_protocols::persistence_view::{PERSISTENCE_FLAGS, PersistencePage};

#[test]
#[ignore = "requires all release binaries and isolated benchmark host"]
fn all_live() {
    let root = std::env::temp_dir().join(format!("all-live-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let scope = root.join("scope");
    for d in ["scope", "state", "data"] {
        fs::create_dir(root.join(d)).unwrap();
    }
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    core.choose_location(&root.join("data"), Some("en"), false).unwrap();
    let ids = OFFICIAL
        .iter()
        .filter(|item| item.id != "strata.rescue")
        .map(|x| x.id.to_string())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 24);
    core.opt_in(&ids).unwrap();
    let target = CollectionScope {
        watch_processes: true,
        software: vec!["view-probe".into()],
        roots: vec![scope.clone()],
        interfaces: vec!["Loopback Pseudo-Interface 1".into()],
        ..Default::default()
    };
    core.set_collection_scope(target.clone()).unwrap();
    core.build_baseline().unwrap();
    let original = PathBuf::from(std::env::var_os("PERF_PROBE").unwrap());
    let allowed = scope.join("view-probe.exe");
    let other = root.join("view-probe.exe");
    fs::copy(&original, &allowed).unwrap();
    fs::copy(&original, &other).unwrap();
    let mut fixtures = Vec::new();
    let mut expected = Vec::new();
    for i in 0..5 {
        let probe = Command::new(if i == 4 { &other } else { &allowed })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        if i < 4 {
            expected.push(probe.id());
        }
        fixtures.push(probe);
    }
    expected.sort_unstable();
    let mut host = core
        .open_plugins(&PathBuf::from(std::env::var_os("PERF_RUNTIME").unwrap()))
        .unwrap();
    host.attach_bus(EventBus::new(Limits::standard()).unwrap());
    host.set_collection_scope(target).unwrap();
    host.set_trace_scope(std::slice::from_ref(&scope)).unwrap();
    assert_eq!(OFFICIAL.len(), 25);
    let mut pids = vec![];
    for item in OFFICIAL {
        let r = if matches!(
            item.id,
            "strata.process" | "strata.services" | "strata.startup" | "strata.apps"
        ) {
            let report = host.monitor_candidate(item.id).unwrap();
            if !report.enabled {
                host.set_monitor_enabled(&report, true).unwrap();
            }
            host.start_activity_view(item.id)
        } else {
            host.enable(item.id)
        }
        .unwrap_or_else(|e| panic!("{}: {:?}", item.id, e));
        println!("{} {} {:?} {}", item.id, r.phase, r.pid, r.availability);
        assert_eq!(r.phase, "running");
        if let Some(pid) = r.pid {
            pids.push(pid.to_string());
        }
    }
    pids.sort();
    pids.dedup();
    assert_eq!(pids.len(), 22);

    // Public PluginHost::call must reject all internal host-only transfer prefixes.
    for (plugin, capability, payload) in [
        ("strata.process", "process.observe", "activity-v1/take"),
        ("strata.services", "services.observe", "activity-v1/take"),
        ("strata.startup", "startup.observe", "activity-v1/take"),
        ("strata.security", "security.observe", "persistence-v1/build/all"),
        ("strata.dependency", "dependency.inspect", "services-v1/{}"),
        ("strata.dependency", "dependency.inspect", "startup-v1/{}"),
    ] {
        let err = host.call(plugin, capability, payload).unwrap_err();
        assert_eq!(
            err.code(),
            "permission_denied",
            "expected permission_denied for {plugin} {payload}, got {}",
            err.code()
        );
    }

    let status = |host: &mut winstrata_core::PluginHost| {
        ["process", "startup", "services", "pulse"].map(|name| {
            let text = host
                .call(
                    &format!("strata.{name}"),
                    &format!("{name}.observe"),
                    "status",
                )
                .unwrap();
            text.split_whitespace()
                .next()
                .unwrap()
                .strip_prefix("samples=")
                .unwrap()
                .parse::<u64>()
                .unwrap()
        })
    };
    let source_pid = host.report("strata.process").unwrap().pid.unwrap();
    let services_pid = host.report("strata.services").unwrap().pid.unwrap();
    let startup_pid = host.report("strata.startup").unwrap().pid.unwrap();
    let security_pid = host.report("strata.security").unwrap().pid.unwrap();
    let dependency_pid = host.report("strata.dependency").unwrap().pid.unwrap();
    let apps_pid = host.report("strata.apps").unwrap().pid.unwrap();
    let inbox = host.activity_requests();
    let trace_payload = serde_json::json!({ "op": "trace", "paths": [&allowed] }).to_string();
    let phases = [
        "regular", "one", "two", "six", "six2", "two2", "one2", "burst", "paired",
    ];
    let reader_kinds = ["all", "service", "driver", "startup", "task", "all"];

    let user_dir = root.join("data").join(core.current_user());
    let private = user_dir.join("plugins/state");
    let storage_alerts_path = user_dir.join("storage-alerts.json");
    let storage_alerts_baseline = fs::read(&storage_alerts_path).ok();
    let initial_files = || {
        let mut files = Vec::new();
        for id in [
            "strata.apps",
            "strata.dependency",
            "strata.health",
            "strata.budget",
            "strata.security",
            "strata.services",
            "strata.startup",
        ] {
            let dir = private.join(id);
            if !dir.exists() {
                continue;
            }
            for f in fs::read_dir(dir).unwrap() {
                let p = f.unwrap().path();
                if p.is_file() {
                    files.push((p.clone(), fs::read(p).unwrap()));
                }
            }
        }
        files.sort();
        files
    };
    let baseline = initial_files();
    let check_private = || {
        for f in ["tree.json", "events.jsonl", "samples", "released"] {
            assert!(
                !private.join("strata.process").join(f).exists(),
                "strata.process leaked {f}"
            );
        }
        for f in ["state.json", "events.jsonl", "samples", "released"] {
            assert!(
                !private.join("strata.services").join(f).exists(),
                "strata.services leaked {f}"
            );
        }
        for f in [
            "inventory.json",
            "state.json",
            "events.jsonl",
            "samples",
            "released",
        ] {
            assert!(
                !private.join("strata.startup").join(f).exists(),
                "strata.startup leaked {f}"
            );
        }
        assert_eq!(
            fs::read(&storage_alerts_path).ok(),
            storage_alerts_baseline,
            "storage-alerts.json was modified"
        );
    };

    let marker = PathBuf::from(std::env::var_os("PERF_OUT").unwrap());
    let series = Id::new("pulse.memory.total.bytes").unwrap();
    let mut prev_svc_seq = 0u64;
    let mut prev_st_seq = 0u64;
    let mut total_batches = 0usize;
    let mut total_delivered = 0usize;
    let mut total_paired_batches = 0usize;
    let mut total_pages_read = 0usize;

    for phase in phases {
        let first = core
            .open_hybrid()
            .unwrap()
            .metrics(&series, 0, i64::MAX)
            .unwrap()
            .len();
        let mut live_checks = 0;
        let initial = status(&mut host);
        let mut child = Command::new("python")
            .arg(std::env::var_os("PERF_SCRIPT").unwrap())
            .arg(phase)
            .arg(&scope)
            .args(&pids)
            .spawn()
            .unwrap();
        let mut times = Vec::new();
        let mut ticks = 0;
        let mut codes: BTreeMap<&str, usize> = BTreeMap::new();
        let key = marker.join(format!("{phase}.ready"));
        let width: usize = match phase {
            "one" | "one2" => 1,
            "two" | "two2" => 2,
            "six" | "six2" | "burst" => 6,
            _ => 0,
        };
        let spacing = if phase == "burst" { 1 } else { width };
        let mut delivered = 0usize;
        let mut phase_svc_seqs = BTreeSet::new();
        let mut phase_st_seqs = BTreeSet::new();
        let mut phase_pages = 0usize;
        let mut paired_batches = 0usize;
        let mut paired_svc_matches = 0usize;
        let mut paired_st_matches = 0usize;
        let mut max_dep_page_len = 0usize;

        loop {
            let tick = std::time::Instant::now();
            host.reap_activity_providers().unwrap();
            for item in OFFICIAL {
                let r = host.report(item.id).unwrap();
                assert!(r.enabled && r.phase == "running", "{} {}", item.id, r.phase);
                *codes.entry(item.id).or_default() += 1;
            }
            assert_eq!(host.report("strata.process").unwrap().pid, Some(source_pid));
            assert_eq!(host.report("strata.apps").unwrap().pid, Some(apps_pid));
            assert_eq!(
                host.report("strata.services").unwrap().pid,
                Some(services_pid)
            );
            assert_eq!(
                host.report("strata.startup").unwrap().pid,
                Some(startup_pid)
            );
            assert_eq!(
                host.report("strata.security").unwrap().pid,
                Some(security_pid)
            );
            assert_eq!(
                host.report("strata.dependency").unwrap().pid,
                Some(dependency_pid)
            );
            if let Some(exit_status) = child.try_wait().unwrap() {
                assert!(exit_status.success());
                break;
            }
            live_checks += 1;
            check_private();
            if key.exists() {
                ticks += 1;
                if width > 0 && ticks <= 48 && (ticks - 1) % spacing == 0 {
                    let start = std::time::Instant::now();
                    let tickets = std::thread::scope(|s| {
                        let inbox_ref = &inbox;
                        let readers = (0..width)
                            .map(|idx| {
                                let k = reader_kinds[idx];
                                s.spawn(move || {
                                    (
                                        k,
                                        inbox_ref
                                            .register_persistence(
                                                Some(services_pid),
                                                Some(startup_pid),
                                                security_pid,
                                                k,
                                            )
                                            .unwrap(),
                                    )
                                })
                            })
                            .collect::<Vec<_>>();
                        readers
                            .into_iter()
                            .map(|t| t.join().unwrap())
                            .collect::<Vec<_>>()
                    });
                    let mut pages = Vec::with_capacity(width);
                    for (k, ticket) in tickets {
                        let raw = host.deliver_persistence(ticket, k).unwrap();
                        let page: PersistencePage = serde_json::from_str(&raw).unwrap();
                        assert!(page.valid(), "invalid persistence page for kind={k}");
                        assert_eq!(page.kind, k);
                        assert!(!page.flagged_only);
                        assert_eq!(page.offset, 0);
                        assert!(page.rows.len() <= 24);
                        for row in &page.rows {
                            assert!(row.flags.iter().all(|f| PERSISTENCE_FLAGS.contains(&f.as_str())));
                        }
                        pages.push(page);
                    }
                    times.push(start.elapsed().as_micros());

                    let first_page = &pages[0];
                    let sample_id = first_page.sample.clone();
                    let svc_seq_str = first_page.services_sequence.as_deref().unwrap();
                    let svc_ns_str = first_page.services_sampled_ns.as_deref().unwrap();
                    let st_seq_str = first_page.startup_sequence.as_deref().unwrap();
                    let st_ns_str = first_page.startup_sampled_ns.as_deref().unwrap();
                    let svc_seq = svc_seq_str.parse::<u64>().unwrap();
                    let st_seq = st_seq_str.parse::<u64>().unwrap();
                    assert!(svc_seq > prev_svc_seq, "expected advancing servicesSequence");
                    assert!(st_seq > prev_st_seq, "expected advancing startupSequence");
                    prev_svc_seq = svc_seq;
                    prev_st_seq = st_seq;
                    assert!(phase_svc_seqs.insert(svc_seq));
                    assert!(phase_st_seqs.insert(st_seq));

                    let mut seen_readers = BTreeSet::new();
                    for p in &pages {
                        assert_eq!(p.sample, sample_id);
                        assert_eq!(p.services_sequence.as_deref(), Some(svc_seq_str));
                        assert_eq!(p.services_sampled_ns.as_deref(), Some(svc_ns_str));
                        assert_eq!(p.startup_sequence.as_deref(), Some(st_seq_str));
                        assert_eq!(p.startup_sampled_ns.as_deref(), Some(st_ns_str));
                        assert_eq!(p.services_pid, Some(services_pid));
                        assert_eq!(p.startup_pid, Some(startup_pid));
                        assert_eq!(p.security_pid, security_pid);
                        if width == 1 {
                            assert!(p.reader.is_none() && p.requests.is_none());
                        } else {
                            assert_eq!(p.requests, Some(width));
                            assert!(seen_readers.insert(p.reader.unwrap()));
                        }
                    }
                    if width > 1 {
                        assert_eq!(seen_readers.len(), width);
                    }

                    // Server-side 24-row pagination & filtering (0 -> 24 -> 48 + filtered): zero extra sampling.
                    let mut next_off = first_page.next_offset;
                    for _ in 0..2 {
                        let Some(off) = next_off else { break };
                        let raw = host
                            .persistence_page(
                                Some(services_pid),
                                Some(startup_pid),
                                security_pid,
                                &sample_id,
                                "all",
                                false,
                                off,
                                first_page.reader,
                            )
                            .unwrap();
                        let pg: PersistencePage = serde_json::from_str(&raw).unwrap();
                        assert!(pg.valid());
                        assert_eq!(pg.sample, sample_id);
                        assert_eq!(pg.offset, off);
                        assert_eq!(pg.services_sequence.as_deref(), Some(svc_seq_str));
                        assert_eq!(pg.startup_sequence.as_deref(), Some(st_seq_str));
                        phase_pages += 1;
                        next_off = pg.next_offset;
                    }
                    let flagged_raw = host
                        .persistence_page(
                            Some(services_pid),
                            Some(startup_pid),
                            security_pid,
                            &sample_id,
                            "all",
                            true,
                            0,
                            first_page.reader,
                        )
                        .unwrap();
                    let flagged_pg: PersistencePage = serde_json::from_str(&flagged_raw).unwrap();
                    assert!(flagged_pg.valid() && flagged_pg.flagged_only);
                    assert_eq!(flagged_pg.services_sequence.as_deref(), Some(svc_seq_str));
                    assert_eq!(flagged_pg.startup_sequence.as_deref(), Some(st_seq_str));
                    phase_pages += 1;

                    // Independent release: release 0..width-1 first, verify last reader still reads, then release last.
                    for p in &pages[..width - 1] {
                        host.release_persistence_reader(
                            Some(services_pid),
                            Some(startup_pid),
                            security_pid,
                            &sample_id,
                            p.reader,
                        )
                        .unwrap();
                    }
                    let last_reader = pages[width - 1].reader;
                    if width > 1 {
                        let still_live = host
                            .persistence_page(
                                Some(services_pid),
                                Some(startup_pid),
                                security_pid,
                                &sample_id,
                                "service",
                                false,
                                0,
                                last_reader,
                            )
                            .unwrap();
                        let live_pg: PersistencePage = serde_json::from_str(&still_live).unwrap();
                        assert_eq!(live_pg.services_sequence.as_deref(), Some(svc_seq_str));
                        phase_pages += 1;
                    }
                    host.release_persistence_reader(
                        Some(services_pid),
                        Some(startup_pid),
                        security_pid,
                        &sample_id,
                        last_reader,
                    )
                    .unwrap();
                    // Idempotent repeat clear.
                    host.release_persistence_reader(
                        Some(services_pid),
                        Some(startup_pid),
                        security_pid,
                        &sample_id,
                        last_reader,
                    )
                    .unwrap();
                    let gone = host
                        .persistence_page(
                            Some(services_pid),
                            Some(startup_pid),
                            security_pid,
                            &sample_id,
                            "all",
                            false,
                            0,
                            last_reader,
                        )
                        .unwrap_err();
                    assert_eq!(gone.code(), "missing");

                    delivered += pages.len();
                    total_batches += 1;
                    total_delivered += pages.len();
                } else if phase == "paired" && ticks <= 48 {
                    let start = std::time::Instant::now();
                    let per_first = ticks % 2 == 1;
                    let (raw_per, raw_dep) = if per_first {
                        let per_ticket = inbox
                            .register_persistence(
                                Some(services_pid),
                                Some(startup_pid),
                                security_pid,
                                "all",
                            )
                            .unwrap();
                        let dep_ticket = inbox
                            .register_dependencies_with_persistence(
                                source_pid,
                                dependency_pid,
                                &trace_payload,
                                Some(services_pid),
                                Some(startup_pid),
                            )
                            .unwrap();
                        let rp = host.deliver_persistence(per_ticket, "all").unwrap();
                        let rd = host.deliver_dependencies(dep_ticket).unwrap();
                        (rp, rd)
                    } else {
                        let dep_ticket = inbox
                            .register_dependencies_with_persistence(
                                source_pid,
                                dependency_pid,
                                &trace_payload,
                                Some(services_pid),
                                Some(startup_pid),
                            )
                            .unwrap();
                        let per_ticket = inbox
                            .register_persistence(
                                Some(services_pid),
                                Some(startup_pid),
                                security_pid,
                                "all",
                            )
                            .unwrap();
                        let rd = host.deliver_dependencies(dep_ticket).unwrap();
                        let rp = host.deliver_persistence(per_ticket, "all").unwrap();
                        (rp, rd)
                    };
                    times.push(start.elapsed().as_micros());
                    assert!(
                        raw_dep.len() <= 1024,
                        "dependency page exceeded 1024 B: {}",
                        raw_dep.len()
                    );
                    max_dep_page_len = max_dep_page_len.max(raw_dep.len());

                    let per: PersistencePage = serde_json::from_str(&raw_per).unwrap();
                    let dep: serde_json::Value = serde_json::from_str(&raw_dep).unwrap();
                    assert!(per.valid());
                    assert_eq!(
                        dep["servicesSequence"].as_str(),
                        per.services_sequence.as_deref(),
                        "paired Security+Dependency must share identical servicesSequence"
                    );
                    assert_eq!(
                        dep["startupSequence"].as_str(),
                        per.startup_sequence.as_deref(),
                        "paired Security+Dependency must share identical startupSequence"
                    );
                    assert!(matches!(
                        dep["startup"].as_str(),
                        Some("windows" | "host_files" | "partial")
                    ));
                    assert!(
                        dep["processSequence"]
                            .as_str()
                            .unwrap()
                            .parse::<u64>()
                            .unwrap()
                            > 0
                    );
                    paired_svc_matches += 1;
                    paired_st_matches += 1;

                    if let Some(next_off) = per.next_offset {
                        let raw_pg = host
                            .persistence_page(
                                Some(services_pid),
                                Some(startup_pid),
                                security_pid,
                                &per.sample,
                                "all",
                                false,
                                next_off,
                                per.reader,
                            )
                            .unwrap();
                        let pg: PersistencePage = serde_json::from_str(&raw_pg).unwrap();
                        assert_eq!(pg.services_sequence, per.services_sequence);
                        assert_eq!(pg.startup_sequence, per.startup_sequence);
                        phase_pages += 1;
                    }
                    host.release_persistence_reader(
                        Some(services_pid),
                        Some(startup_pid),
                        security_pid,
                        &per.sample,
                        per.reader,
                    )
                    .unwrap();
                    host.release_dependency_reader(
                        source_pid,
                        dependency_pid,
                        dep["sample"].as_str().unwrap(),
                        None,
                    )
                    .unwrap();
                    let gone = host
                        .persistence_page(
                            Some(services_pid),
                            Some(startup_pid),
                            security_pid,
                            &per.sample,
                            "all",
                            false,
                            0,
                            per.reader,
                        )
                        .unwrap_err();
                    assert_eq!(gone.code(), "missing");
                    paired_batches += 1;
                    total_paired_batches += 1;
                }
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(tick.elapsed()));
        }

        assert_eq!(codes.len(), 25);
        assert!(codes.values().all(|count| *count >= 60));
        total_pages_read += phase_pages;
        if width > 0 {
            let batches = 48 / spacing;
            assert_eq!(times.len(), batches);
            assert_eq!(delivered, width * batches);
            assert_eq!(
                phase_svc_seqs.len(),
                batches,
                "underlying Services samples must converge for phase {phase}"
            );
            assert_eq!(
                phase_st_seqs.len(),
                batches,
                "underlying Startup samples must converge for phase {phase}"
            );
            assert_eq!(initial_files(), baseline);
            assert_eq!(fs::read(&storage_alerts_path).ok(), storage_alerts_baseline);
            let mut d = times.clone();
            d.sort_unstable();
            let median = (d[d.len() / 2 - 1] + d[d.len() / 2]) / 2;
            let p95 = d[(95 * d.len()).div_ceil(100) - 1];
            println!(
                "U04_PERSISTENCE phase={phase} width={width} observations={batches} requests={delivered} unique_services_samples={} unique_startup_samples={} pages_read={phase_pages} page_extra_samples=0 zero_writes=true median_us={median} p95_us={p95} max_us={} times={times:?}",
                phase_svc_seqs.len(),
                phase_st_seqs.len(),
                d.last().unwrap()
            );
        }
        if phase == "paired" {
            assert_eq!(paired_batches, 48);
            assert_eq!(paired_svc_matches, 48);
            assert_eq!(paired_st_matches, 48);
            assert_eq!(initial_files(), baseline);
            let mut d = times.clone();
            d.sort_unstable();
            let median = (d[d.len() / 2 - 1] + d[d.len() / 2]) / 2;
            let p95 = d[(95 * d.len()).div_ceil(100) - 1];
            println!(
                "U04_PERSISTENCE phase=paired observations={paired_batches} requests={} shared_services_matches={paired_svc_matches} shared_startup_matches={paired_st_matches} pages_read={phase_pages} page_extra_samples=0 max_dep_page_bytes={max_dep_page_len} zero_writes=true median_us={median} p95_us={p95} max_us={}",
                paired_batches * 2,
                d.last().unwrap()
            );
        }
        println!("U04_ROUNDS {phase} ticks={ticks} reports={codes:?}");
        assert!(live_checks >= 60);
        println!("U04_LIVE {phase} {live_checks} rounds x 25 running");
        let final_count = status(&mut host);
        let counts: Vec<_> = final_count
            .iter()
            .zip(initial)
            .map(|(end, start)| end - start)
            .collect();
        assert!(counts.iter().all(|count| *count > 0));
        println!("U04_COUNTERS {phase} {counts:?}");
        let found = core
            .open_hybrid()
            .unwrap()
            .metrics(&series, 0, i64::MAX)
            .unwrap()
            .len();
        assert!(found > first);
        println!("U04_POINTS {phase} new_memory_points={}", found - first);
    }

    // one(48)+two(24)+six(8)+six2(8)+two2(24)+one2(48)+burst(48) == 208 batches, 576 requests; paired == 48 batches.
    assert_eq!(total_batches, 208);
    assert_eq!(total_delivered, 576);
    assert_eq!(total_paired_batches, 48);
    assert!(total_pages_read > 0);
    check_private();
    for mut probe in fixtures {
        drop(probe.stdin.take());
        assert!(probe.wait().unwrap().success());
    }
    let state = user_dir.join("plugins/state/strata.pulse");
    let start = std::time::Instant::now();
    host.disable("strata.pulse").unwrap();
    let pulse_us = start.elapsed().as_micros();
    assert_eq!(fs::read(state.join("released")).unwrap(), b"joined");
    for item in OFFICIAL.iter().rev().filter(|item| item.id != "strata.pulse") {
        host.disable(item.id).unwrap();
    }
    drop(host);
    check_private();
    let all_us = start.elapsed().as_micros();
    drop(core);
    let mut core = Core::open_at(&root.join("state"), None).unwrap();
    assert_eq!(core.onboarding().unwrap().opted_in, ids);
    let logged = core
        .open_hybrid()
        .unwrap()
        .metrics(&series, 0, i64::MAX)
        .unwrap();
    let got = logged.len();
    assert!(got > 1);
    println!(
        "U04_PROVEN shared_persistence_deliveries={total_delivered} underlying_batches={total_batches} paired_batches={total_paired_batches} total_pages_read={total_pages_read} page_extra_samples=0 services_startup_writes=0 public_calls_blocked=6"
    );
    println!(
        "U04_DRAIN pulse_us={pulse_us} all_us={all_us} verified {got} actual memory points and reopened settings"
    );
}
