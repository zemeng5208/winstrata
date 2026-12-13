use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use winstrata_core::{CollectionScope, Core, PerfBudget, run_core_perf_suite};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("ws-perf-{}-{n}", process::id()));
            match fs::create_dir(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("mkdir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(d)).unwrap();
        }
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn setup_core(scratch: &Scratch, encrypted: bool) -> Core {
    let mut core = Core::open_at(&scratch.0.join("locator"), None).unwrap();
    core.choose_location(&scratch.0.join("workspace"), None, true)
        .unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![scratch.0.join("chosen")],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    if encrypted {
        core.enable_encryption("perf-budget-passphrase-048", 0)
            .unwrap();
    }
    core
}

#[test]
fn core_perf_io_storage_and_budget_invariants_pass_plaintext_and_encrypted() {
    for encrypted in [false, true] {
        let scratch = Scratch::new();
        let mut core = setup_core(&scratch, encrypted);
        let stub = scratch.0.join("stub-runtime");
        fs::write(&stub, b"stub").unwrap();

        let report = run_core_perf_suite(
            &mut core,
            &scratch.0.join("workspace"),
            &stub,
            encrypted,
            PerfBudget::default(),
        )
        .unwrap();
        let json = serde_json::to_string_pretty(&report).unwrap();
        eprintln!("WINSTRATA_PERF_BENCHMARK={json}");

        assert!(report.budget_passed, "budget failed: {json}");
        assert_eq!(report.objects_committed, 60);
        assert_eq!(report.events_committed, 240);
        assert_eq!(report.untagged_disk_bytes, 0);
        assert_eq!(report.disabled_plugin_catalog, 25);
        assert_eq!(report.disabled_live_plugins, 0);
        assert_eq!(report.refresh_write_delta_bytes, 0);
        assert!(
            report.bus_delivered + (report.bus_dropped as usize) >= report.bus_published,
            "every burst event must be either delivered or accounted as dropped"
        );
        assert!(
            report.bus_dropped > 0,
            "bounded queue burst must surface explicit drop accounting"
        );
    }
}
