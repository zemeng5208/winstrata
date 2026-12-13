//! 计划 048：可重复的 Core 性能、I/O、存储与持续稳定性基准及预算核验（零新增依赖）。

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, json};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};

use crate::{
    Batch, Core, DiskPolicy, EventBus, Filter, Limits, ObjectRecord, PacketClass, PacketLedger,
    ProcessResources, SearchQuery,
};

/// `ACCEPTANCE.md §10` 背景监测与 I/O 预算阈值。
#[derive(Debug, Clone, Copy, Serialize)]
pub struct PerfBudget {
    pub max_background_rss_kib: u64,
    pub max_untagged_disk_bytes: u64,
    pub max_disabled_live_plugins: usize,
    pub max_search_p95_ms: u64,
}

impl Default for PerfBudget {
    fn default() -> Self {
        Self {
            max_background_rss_kib: 150 * 1024, // 150 MiB
            max_untagged_disk_bytes: 0,
            max_disabled_live_plugins: 0,
            max_search_p95_ms: 1500,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PerfReport {
    pub os: &'static str,
    pub encrypted: bool,
    pub objects_committed: usize,
    pub events_committed: usize,
    pub commit_elapsed_ms: u64,
    pub search_queries: usize,
    pub search_median_us: u64,
    pub search_p95_ms: u64,
    pub bus_published: usize,
    pub bus_delivered: usize,
    pub bus_dropped: u64,
    pub untagged_packets_staged: usize,
    pub untagged_disk_bytes: u64,
    pub disabled_plugin_catalog: usize,
    pub disabled_live_plugins: usize,
    pub refresh_write_delta_bytes: u64,
    pub rss_kib: Option<u64>,
    pub peak_rss_kib: Option<u64>,
    pub cpu_delta_us: Option<u64>,
    pub budget_passed: bool,
}

fn dir_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = fs::symlink_metadata(&p) {
            if meta.is_dir() {
                total = total.saturating_add(dir_bytes(&p));
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// 在给定隔离工作区上执行 Core 持续写入、查询、总线突发背压、未标记报文零落盘与禁用插件零开销基准。
pub fn run_core_perf_suite(
    core: &mut Core,
    workspace_root: &Path,
    runtime_stub: &Path,
    encrypted: bool,
    budget: PerfBudget,
) -> Result<PerfReport, String> {
    let before_res = ProcessResources::current();

    // 1. Sustained Hybrid commit + shared-index search workload
    let objects_target = 60usize;
    let events_target = 240usize;
    let commit_start = Instant::now();
    {
        let mut hybrid = core.open_hybrid().map_err(|e| format!("open_hybrid: {e}"))?;
        let mut seq = 0u64;
        for batch_idx in 0..6usize {
            let mut batch = Batch::new();
            for j in 0..10usize {
                let idx = batch_idx * 10 + j;
                let mut body = Map::new();
                body.insert("name".into(), json!(format!("BenchApp-{idx:03}")));
                body.insert("publisher".into(), json!("WinStrata Bench"));
                batch
                    .put_object(ObjectRecord {
                        id: Id::new(format!("app.bench-{idx:03}")).unwrap(),
                        kind: Id::new("application").unwrap(),
                        body,
                    })
                    .map_err(|e| format!("put_object: {e}"))?;
                for k in 0..4usize {
                    seq += 1;
                    batch
                        .append_event(Event {
                            version: Version { major: 1, minor: 0 },
                            source: Source {
                                device: Id::new("bench-host").unwrap(),
                                provider: Id::new("strata.apps").unwrap(),
                                epoch: Id::new("ep-bench").unwrap(),
                            },
                            sequence: Counter::new(seq).unwrap(),
                            time: EventTime {
                                unix_ns: SignedNanos::new(1_000_000 + (seq as i64) * 1000),
                                precision_ns: None,
                            },
                            record: Record::Observation {
                                event_type: Id::new(if k % 2 == 0 {
                                    "app.started"
                                } else {
                                    "app.io"
                                })
                                .unwrap(),
                                subject: Some(ObjectRef {
                                    kind: Id::new("application").unwrap(),
                                    id: Id::new(format!("app.bench-{idx:03}")).unwrap(),
                                }),
                                user: None,
                                process: None,
                                attribution: Attribution::Observed {
                                    evidence: Id::new(format!("ev-b-{seq}")).unwrap(),
                                },
                                completeness: Completeness::Complete,
                            },
                        })
                        .map_err(|e| format!("append_event: {e}"))?;
                }
            }
            hybrid.commit(batch).map_err(|e| format!("commit: {e}"))?;
        }
    }
    let commit_elapsed_ms = commit_start.elapsed().as_millis() as u64;

    let mut query_us = Vec::with_capacity(20);
    for q in 0..20usize {
        let t0 = Instant::now();
        let res = core
            .search_index(&SearchQuery {
                text: format!("BenchApp-{:03}", q * 2),
                limit: 16,
                ..Default::default()
            })
            .map_err(|e| format!("search_index: {e}"))?;
        query_us.push(t0.elapsed().as_micros() as u64);
        if res.hits.is_empty() {
            return Err(format!("expected bench hit for query {q}"));
        }
    }
    query_us.sort_unstable();
    let search_median_us = query_us[query_us.len() / 2];
    let search_p95_us = query_us[(query_us.len() * 95) / 100];
    let search_p95_ms = search_p95_us / 1000;

    // 2. EventBus burst & bounded backpressure loss accounting (REQ-08.03)
    let mut limits = Limits::standard();
    limits.event_queue = 64;
    limits.global_queue = 64;
    let bus = EventBus::new(limits).map_err(|e| format!("bus: {e}"))?;
    let sub = bus
        .subscribe(1, Filter::default())
        .map_err(|e| format!("subscribe: {e}"))?;
    let bus_published = 192usize;
    for seq in 1..=(bus_published as u64) {
        let ev = Event {
            version: Version { major: 1, minor: 0 },
            source: Source {
                device: Id::new("bench-host").unwrap(),
                provider: Id::new("strata.pulse").unwrap(),
                epoch: Id::new("ep-bus").unwrap(),
            },
            sequence: Counter::new(seq).unwrap(),
            time: EventTime {
                unix_ns: SignedNanos::new(seq as i64 * 100),
                precision_ns: None,
            },
            record: Record::Observation {
                event_type: Id::new("pulse.sample").unwrap(),
                subject: None,
                user: None,
                process: None,
                attribution: Attribution::Observed {
                    evidence: Id::new(format!("bus-{seq}")).unwrap(),
                },
                completeness: Completeness::Complete,
            },
        };
        let _ = bus.publish(ev);
    }
    let received = sub
        .recv_batch(bus_published, Duration::from_millis(20))
        .map_err(|e| format!("recv_batch: {e}"))?;
    let stats = bus.stats();

    // 3. Untagged packet zero-disk-write invariant (REQ-27.03)
    let disk_before_packets = dir_bytes(workspace_root);
    let mut ledger = PacketLedger::new(DiskPolicy::MemoryOnly, 256 * 1024);
    let untagged_packets_staged = 64usize;
    for idx in 0..untagged_packets_staged {
        let payload = vec![(idx & 0xFF) as u8; 128];
        let _ = ledger.stage(PacketClass::Plain, payload);
    }
    let disk_after_packets = dir_bytes(workspace_root);
    let untagged_disk_bytes = disk_after_packets.saturating_sub(disk_before_packets);

    // 4. Disabled plugins near-zero resource & zero refresh write check (REQ-27.03)
    let host = core
        .open_plugins(runtime_stub)
        .map_err(|e| format!("open_plugins: {e}"))?;
    let catalog = host.list();
    let disabled_plugin_catalog = catalog.len();
    let disabled_live_plugins = catalog.iter().filter(|r| r.phase == "running").count();

    let disk_before_refresh = dir_bytes(workspace_root);
    for _ in 0..30 {
        let _ = host.list();
    }
    let disk_after_refresh = dir_bytes(workspace_root);
    let refresh_write_delta_bytes = disk_after_refresh.saturating_sub(disk_before_refresh);
    drop(host);

    let after_res = ProcessResources::current();
    let cpu_delta_us = match (before_res.cpu_us, after_res.cpu_us) {
        (Some(a), Some(b)) => Some(b.saturating_sub(a)),
        _ => None,
    };

    let rss_ok = after_res
        .rss_kib
        .is_none_or(|rss| rss <= budget.max_background_rss_kib);
    let budget_passed = rss_ok
        && untagged_disk_bytes <= budget.max_untagged_disk_bytes
        && disabled_live_plugins <= budget.max_disabled_live_plugins
        && search_p95_ms <= budget.max_search_p95_ms
        && refresh_write_delta_bytes == 0;

    Ok(PerfReport {
        os: std::env::consts::OS,
        encrypted,
        objects_committed: objects_target,
        events_committed: events_target,
        commit_elapsed_ms,
        search_queries: query_us.len(),
        search_median_us,
        search_p95_ms,
        bus_published,
        bus_delivered: received.len(),
        bus_dropped: stats.lost.saturating_add(stats.queue_rejects),
        untagged_packets_staged,
        untagged_disk_bytes,
        disabled_plugin_catalog,
        disabled_live_plugins,
        refresh_write_delta_bytes,
        rss_kib: after_res.rss_kib,
        peak_rss_kib: after_res.peak_rss_kib,
        cpu_delta_us,
        budget_passed,
    })
}
