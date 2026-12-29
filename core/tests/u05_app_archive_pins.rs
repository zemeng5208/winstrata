use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, json};
use winstrata_core::{
    AppArchiveInput, AppDetailQuery, AppSegmentInput, AppSessionInput, AppsListQuery, ArchiveError,
    ArchiveTailView, Batch, CollectionScope, Core, FileRelationsQuery, KIND_APP_SEGMENT,
    KIND_RELATION_FACT, KIND_SHARED_FILE, MAX_PINS, MAX_PINS_WRITE_BYTES, ObjectRecord, PINS_FILE,
    ParentProcessEvidence, PinCreateRequest, PinPreviewRequest, PinReleaseRequest,
    REL_CREATES_FILE, REL_DELETES_FILE, REL_MODIFIES_FILE, REL_USES_SHARED_FILE, RecordStatus,
    SearchQuery, SharedFileRelationInput, SharedFilesQuery, file_identity,
};
use winstrata_protocols::{
    Attribution, Completeness, Counter, Event, EventTime, Id, ObjectRef, Record, SignedNanos,
    Source, Version,
};

struct TestDir(PathBuf);

impl TestDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-u05c-{tag}-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test dir: {e}"),
            }
        };
        for d in ["locator", "workspace", "chosen", "chosen_b", "outside"] {
            fs::create_dir(path.join(d)).unwrap();
        }
        Self(path)
    }

    fn locator(&self) -> PathBuf {
        self.0.join("locator")
    }

    fn workspace(&self) -> PathBuf {
        self.0.join("workspace")
    }

    fn chosen(&self) -> PathBuf {
        self.0.join("chosen")
    }

    fn chosen_b(&self) -> PathBuf {
        self.0.join("chosen_b")
    }

    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open_ready_core(dir: &TestDir, roots: Vec<PathBuf>, password: Option<&str>) -> Core {
    let mut core = Core::open_at(&dir.locator(), None).unwrap();
    core.choose_location(&dir.workspace(), None, true).unwrap();
    core.skip_onboarding("plugins").unwrap();
    core.set_collection_scope(CollectionScope {
        roots,
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
        core.skip_onboarding(step).unwrap();
    }
    if let Some(pw) = password {
        core.enable_encryption(pw, 0).unwrap();
    }
    core
}

fn obs_event(provider: &str, seq: u64, ev_type: &str, subj_kind: &str, subj_id: &str, t: i64) -> Event {
    Event {
        version: Version::CURRENT,
        source: Source {
            device: Id::new("local-host").unwrap(),
            provider: Id::new(provider).unwrap(),
            epoch: Id::new("ep-u05c").unwrap(),
        },
        sequence: Counter::new(seq).unwrap(),
        time: EventTime {
            unix_ns: SignedNanos::new(t),
            precision_ns: Some(Counter::new(100).unwrap()),
        },
        record: Record::Observation {
            event_type: Id::new(ev_type).unwrap(),
            subject: Some(ObjectRef {
                kind: Id::new(subj_kind).unwrap(),
                id: Id::new(subj_id).unwrap(),
            }),
            user: None,
            process: None,
            attribution: Attribution::Observed {
                evidence: Id::new(format!("ev-{provider}-{seq}")).unwrap(),
            },
            completeness: Completeness::Complete,
        },
    }
}

#[test]
fn real_shared_dll_hardlink_reverse_lookup_single_accounting_delete_and_recreate() {
    let dir = TestDir::new("shared-dll");
    let app_a_dir = dir.chosen().join("app_a");
    let app_b_dir = dir.chosen().join("app_b");
    let common_dir = dir.chosen().join("common");
    for d in [&app_a_dir, &app_b_dir, &common_dir] {
        fs::create_dir(d).unwrap();
    }
    let exe_a = app_a_dir.join("alpha.exe");
    let exe_b = app_b_dir.join("beta.exe");
    let dll_path = common_dir.join("shared_helper.dll");
    let dll_alias = common_dir.join("shared_helper_alias.dll");
    let outside_dll = dir.outside().join("secret_outside.dll");

    fs::write(&exe_a, b"MZ-alpha-binary").unwrap();
    fs::write(&exe_b, b"MZ-beta-binary").unwrap();
    let dll_bytes = vec![0x5Au8; 4096];
    fs::write(&dll_path, &dll_bytes).unwrap();
    fs::hard_link(&dll_path, &dll_alias).unwrap();
    fs::write(&outside_dll, b"MZ-outside-secret").unwrap();

    // 直接核对跨平台 file_identity 读出的真实 (volume_serial, file_id_128) 与硬链接计数。
    let (id_primary, nlink_primary) = file_identity(&File::open(&dll_path).unwrap()).unwrap();
    let (id_alias, nlink_alias) = file_identity(&File::open(&dll_alias).unwrap()).unwrap();
    assert_eq!(id_primary, id_alias);
    assert!(nlink_primary >= 2 && nlink_alias >= 2);

    let mut core = open_ready_core(&dir, vec![dir.chosen()], None);

    let app_a = core
        .record_app_archive(&AppArchiveInput {
            name: "AlphaApp".into(),
            install_root: app_a_dir.clone(),
            exe_path: Some(exe_a),
            package_id: Some("pkg.alpha.suite".into()),
            install_instance_id: None,
            version: Some("1.0.0".into()),
            exclusive_bytes: 1024,
            observed_at_ns: 1_000_000,
            source: "strata.apps".into(),
            evidence: "uninstall-key-alpha".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    let app_b = core
        .record_app_archive(&AppArchiveInput {
            name: "BetaApp".into(),
            install_root: app_b_dir.clone(),
            exe_path: Some(exe_b),
            package_id: Some("pkg.beta.suite".into()),
            install_instance_id: None,
            version: Some("2.0.0".into()),
            exclusive_bytes: 2048,
            observed_at_ns: 1_100_000,
            source: "strata.apps".into(),
            evidence: "uninstall-key-beta".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    assert_ne!(app_a, app_b);

    // 越权路径绝不探测或入库。
    let mut denied_paths = vec![outside_dll.clone(), dir.chosen_b().join("same-prefix.dll")];
    denied_paths.push(common_dir.join("..").join("Common").join("secret.dll"));
    #[cfg(unix)]
    {
        let escaped = common_dir.join("redirect.dll");
        std::os::unix::fs::symlink(&outside_dll, &escaped).unwrap();
        denied_paths.push(escaped);
    }
    for file_path in denied_paths {
        let denied = core
            .record_shared_file_relation(&SharedFileRelationInput {
                app_id: app_a.clone(),
                file_path,
                verb: REL_USES_SHARED_FILE.into(),
                actual_bytes: Some(4096),
                runtime_hint: None,
                observed_at_ns: 1_200_000,
                action_count: 1,
                source: "strata.dependency".into(),
                confidence: "observed".into(),
                evidence: "outside-probe".into(),
                override_identity: None,
            })
            .unwrap_err();
        assert_eq!(denied.code(), "permission_denied");
    }

    // AppA 加载主路径，AppB 加载硬链接别名；底层必须合并为同一份 shared-file + 两条独立 relation-fact。
    let (file_id_a, rf_a) = core
        .record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_a.clone(),
            file_path: dll_path.clone(),
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(4096),
            runtime_hint: Some("vcruntime".into()),
            observed_at_ns: 1_500_000,
            action_count: 3,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "toolhelp-alpha".into(),
            override_identity: None,
        })
        .unwrap();
    let (file_id_b, rf_b) = core
        .record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_b.clone(),
            file_path: dll_alias.clone(),
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(4096),
            runtime_hint: Some("vcruntime".into()),
            observed_at_ns: 1_600_000,
            action_count: 2,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "toolhelp-beta".into(),
            override_identity: None,
        })
        .unwrap();
    assert_eq!(file_id_a, file_id_b, "hard-linked DLL must share one object version");
    assert_ne!(rf_a, rf_b, "each app must have its own relation-fact");

    // 核对底层 Hybrid 仅存 1 份 shared-file、2 份 relation-fact，且均带 path 授权锚点。
    let hybrid = core.open_hybrid().unwrap();
    let all_objs = hybrid.list_objects(1000).unwrap();
    let shared_objs: Vec<_> = all_objs
        .iter()
        .filter(|o| o.kind.as_str() == KIND_SHARED_FILE)
        .collect();
    let rf_objs: Vec<_> = all_objs
        .iter()
        .filter(|o| o.kind.as_str() == KIND_RELATION_FACT)
        .collect();
    assert_eq!(shared_objs.len(), 1);
    assert_eq!(rf_objs.len(), 2);
    assert!(shared_objs[0].body.get("path").and_then(|v| v.as_str()).is_some());
    for rf in &rf_objs {
        assert!(rf.body.get("path").and_then(|v| v.as_str()).is_some());
    }
    drop(hybrid);

    // 全局共享占用严格只计 1 次（4096 字节，绝不计 8192）。
    let apps = core
        .archive_apps_list(&AppsListQuery {
            limit: 20,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(apps.apps.len(), 2);
    assert_eq!(apps.global_shared_file_count, 1);
    assert_eq!(apps.global_shared_logical_bytes, 4096);
    assert_eq!(apps.global_shared_actual_bytes, Some(4096));
    for item in &apps.apps {
        assert_eq!(item.shared_file_count, 1);
        assert_eq!(item.shared_referenced_bytes, 4096);
    }

    // 正查 AppA / AppB 与反查 shared_helper.dll。
    let detail_a = core
        .archive_app_detail(&AppDetailQuery {
            app_id: app_a.clone(),
            sessions_cursor: None,
            sessions_limit: 10,
            facts_limit: 10,
        })
        .unwrap();
    assert_eq!(detail_a.files.len(), 1);
    assert!(detail_a.files[0].shared);
    assert_eq!(detail_a.files[0].shared_app_count, 2);
    assert_eq!(detail_a.files[0].direction, "out");
    assert_eq!(detail_a.profile.shared_referenced_bytes, 4096);

    let shared_list = core
        .archive_shared_files(&SharedFilesQuery {
            text: Some("shared_helper".into()),
            shared_only: true,
            include_deleted: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(shared_list.global_shared_file_count, 1);
    assert_eq!(shared_list.global_shared_logical_bytes, 4096);
    assert_eq!(shared_list.files.len(), 1);
    assert_eq!(shared_list.files[0].app_count, 2);
    assert!(shared_list.files[0].shared);
    assert_eq!(shared_list.files[0].path_aliases.len(), 1);

    let reverse = core
        .archive_file_relations(&FileRelationsQuery {
            file_obj_id: file_id_a.clone(),
            direction: Some("in".into()),
            verb: Some(REL_USES_SHARED_FILE.into()),
            include_stale: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(reverse.relations.len(), 2);
    assert!(reverse.relations.iter().any(|r| r.app_id == app_a && r.action_count == 3));
    assert!(reverse.relations.iter().any(|r| r.app_id == app_b && r.action_count == 2));

    // 删除真实文件后标记 deleted，保留失效历史引用，正反查依然可见。
    fs::remove_file(&dll_path).unwrap();
    fs::remove_file(&dll_alias).unwrap();
    core.mark_shared_file_deleted(&file_id_a, 5_000_000).unwrap();

    let after_del = core
        .archive_shared_files(&SharedFilesQuery {
            text: None,
            shared_only: true,
            include_deleted: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(after_del.files.len(), 1);
    assert_eq!(after_del.files[0].file_state, "deleted");
    assert_eq!(after_del.files[0].deleted_at_ns.as_deref(), Some("5000000"));
    assert_eq!(after_del.files[0].active_ref_count, 0);
    assert_eq!(after_del.files[0].stale_ref_count, 2);

    let reverse_stale = core
        .archive_file_relations(&FileRelationsQuery {
            file_obj_id: file_id_a.clone(),
            direction: Some("both".into()),
            verb: None,
            include_stale: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(reverse_stale.file.file_state, "deleted");
    assert_eq!(reverse_stale.relations.len(), 2);
    assert!(reverse_stale.relations.iter().all(|r| r.state == "stale_deleted"));

    let reverse_active_only = core
        .archive_file_relations(&FileRelationsQuery {
            file_obj_id: file_id_a.clone(),
            direction: Some("both".into()),
            verb: None,
            include_stale: false,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert!(reverse_active_only.relations.is_empty());

    // 同路径重建新文件，不得与已删历史版本误合并；若底层 file_id 复用必须递增 lifecycle_gen。
    fs::write(&dll_path, vec![0xA5u8; 6144]).unwrap();
    let (recreated_real_id, _) = core
        .record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_a.clone(),
            file_path: dll_path.clone(),
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(6144),
            runtime_hint: None,
            observed_at_ns: 6_000_000,
            action_count: 1,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "recreated-real".into(),
            override_identity: None,
        })
        .unwrap();
    assert_ne!(recreated_real_id, file_id_a);

    // 显式模拟同 (volume_serial, file_id_128) 被操作系统复用的边界：lifecycle_gen 必须从 0 增至 1。
    let (recreated_same_fid, _) = core
        .record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_b,
            file_path: dll_path,
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(6144),
            runtime_hint: None,
            observed_at_ns: 6_100_000,
            action_count: 1,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "recreated-same-fid".into(),
            override_identity: Some(id_primary),
        })
        .unwrap();
    assert_ne!(recreated_same_fid, file_id_a);
    assert!(
        recreated_same_fid.ends_with(":1"),
        "reused file_id after deletion must increment lifecycle_gen: {recreated_same_fid}"
    );
}

#[test]
fn identity_anti_mismerge_sessions_segments_amendments_verbs_and_tail_merge() {
    let dir = TestDir::new("identity-sessions");
    let root1 = dir.chosen().join("dir_1");
    let root2 = dir.chosen().join("dir_2");
    for d in [&root1, &root2] {
        fs::create_dir(d).unwrap();
    }
    let exe1 = root1.join("worker.exe");
    let exe2 = root2.join("worker.exe");
    let exe1_reinstall = root1.join("worker_v2.exe");
    let target_file = dir.chosen().join("shared_data.dat");
    fs::write(&exe1, b"MZ-worker-1").unwrap();
    fs::write(&exe2, b"MZ-worker-2").unwrap();
    fs::write(&exe1_reinstall, b"MZ-worker-reinstall").unwrap();
    fs::write(&target_file, b"payload-data-bytes").unwrap();

    let mut core = open_ready_core(&dir, vec![dir.chosen()], None);

    // 1. 同名不同目录：绝不合并。
    let app1 = core
        .record_app_archive(&AppArchiveInput {
            name: "WorkerTool".into(),
            install_root: root1.clone(),
            exe_path: Some(exe1.clone()),
            package_id: None,
            install_instance_id: None,
            version: Some("1.0".into()),
            exclusive_bytes: 500,
            observed_at_ns: 1_000,
            source: "strata.apps".into(),
            evidence: "dir1-exe".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    let app2 = core
        .record_app_archive(&AppArchiveInput {
            name: "WorkerTool".into(),
            install_root: root2.clone(),
            exe_path: Some(exe2),
            package_id: None,
            install_instance_id: None,
            version: Some("1.0".into()),
            exclusive_bytes: 500,
            observed_at_ns: 1_000,
            source: "strata.apps".into(),
            evidence: "dir2-exe".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    assert_ne!(app1, app2, "same name in different install roots must not merge");

    // 2. 卸载重装（无同 package_id 且主程序 file_id 变化）：新建独立 archive_id，绝不误合并。
    let app1_reinstalled = core
        .record_app_archive(&AppArchiveInput {
            name: "WorkerTool".into(),
            install_root: root1.clone(),
            exe_path: Some(exe1_reinstall),
            package_id: None,
            install_instance_id: None,
            version: Some("2.0".into()),
            exclusive_bytes: 600,
            observed_at_ns: 2_000,
            source: "strata.apps".into(),
            evidence: "reinstall-no-pkg".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    assert_ne!(
        app1, app1_reinstalled,
        "reinstall without matching package_id must not merge"
    );

    // 3. 具备同一 package_id 的版本升级：保留同 archive_id 且 version 写入历史属性数组。
    let pkg_v1 = core
        .record_app_archive(&AppArchiveInput {
            name: "PackagedTool".into(),
            install_root: root1.clone(),
            exe_path: Some(exe1.clone()),
            package_id: Some("msix.packaged.tool".into()),
            install_instance_id: None,
            version: Some("1.0.0".into()),
            exclusive_bytes: 800,
            observed_at_ns: 1_000,
            source: "strata.apps".into(),
            evidence: "msix-v1".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    let pkg_v2 = core
        .record_app_archive(&AppArchiveInput {
            name: "PackagedTool".into(),
            install_root: root1.clone(),
            exe_path: Some(exe1),
            package_id: Some("msix.packaged.tool".into()),
            install_instance_id: None,
            version: Some("1.1.0".into()),
            exclusive_bytes: 900,
            observed_at_ns: 3_000,
            source: "strata.apps".into(),
            evidence: "msix-v2".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    assert_eq!(pkg_v1, pkg_v2);
    let pkg_detail = core
        .archive_app_detail(&AppDetailQuery {
            app_id: pkg_v1.clone(),
            sessions_cursor: None,
            sessions_limit: 10,
            facts_limit: 10,
        })
        .unwrap();
    assert_eq!(pkg_detail.profile.versions.len(), 2);

    // 4. 缺乏包/文件身份证据：显式标 inferred / unknown 且不并入实测档案。
    let inferred_app = core
        .record_app_archive(&AppArchiveInput {
            name: "WorkerTool".into(),
            install_root: root1.clone(),
            exe_path: None,
            package_id: None,
            install_instance_id: None,
            version: None,
            exclusive_bytes: 0,
            observed_at_ns: 4_000,
            source: "strata.process".into(),
            evidence: "proc-name-only".into(),
            disambiguator: Some("hint-1".into()),
            identity_confidence_override: None,
        })
        .unwrap();
    let unknown_app = core
        .record_app_archive(&AppArchiveInput {
            name: "WorkerTool".into(),
            install_root: root1,
            exe_path: None,
            package_id: None,
            install_instance_id: None,
            version: None,
            exclusive_bytes: 0,
            observed_at_ns: 4_100,
            source: "strata.process".into(),
            evidence: "".into(),
            disambiguator: Some("hint-2".into()),
            identity_confidence_override: None,
        })
        .unwrap();
    assert_ne!(inferred_app, app1);
    assert_ne!(unknown_app, inferred_app);
    assert_eq!(
        core.archive_app_detail(&AppDetailQuery {
            app_id: inferred_app,
            sessions_cursor: None,
            sessions_limit: 10,
            facts_limit: 10,
        })
        .unwrap()
        .profile
        .identity_confidence,
        "inferred"
    );
    assert_eq!(
        core.archive_app_detail(&AppDetailQuery {
            app_id: unknown_app,
            sessions_cursor: None,
            sessions_limit: 10,
            facts_limit: 10,
        })
        .unwrap()
        .profile
        .identity_confidence,
        "unknown"
    );

    // 5. PID 复用（同 boot_id + 同 PID 4242 + 不同 started_unix_ns）：必开两个独立会话。
    let sess_first = core
        .record_app_session(&AppSessionInput {
            app_id: pkg_v1.clone(),
            boot_id: "boot-01".into(),
            pid: 4242,
            started_unix_ns: 10_000,
            ended_unix_ns: Some(20_000),
            monotonic_duration_ms: 100,
            sealed: true,
            parent: None,
            attribution_confidence: None,
            source: "strata.process".into(),
            evidence: "proc-first".into(),
        })
        .unwrap();
    let sess_reused_pid = core
        .record_app_session(&AppSessionInput {
            app_id: pkg_v1.clone(),
            boot_id: "boot-01".into(),
            pid: 4242,
            started_unix_ns: 50_000,
            ended_unix_ns: None,
            monotonic_duration_ms: 500,
            sealed: false,
            parent: None,
            attribution_confidence: None,
            source: "strata.process".into(),
            evidence: "proc-reused".into(),
        })
        .unwrap();
    assert_ne!(sess_first, sess_reused_pid, "PID reuse must create a distinct session");

    // 6. 子进程归属：实证匹配父进程建立 spawned_child；未匹配则不误挂并标 inferred。
    let child_verified = core
        .record_app_session(&AppSessionInput {
            app_id: pkg_v1.clone(),
            boot_id: "boot-01".into(),
            pid: 4243,
            started_unix_ns: 55_000,
            ended_unix_ns: Some(56_000),
            monotonic_duration_ms: 10,
            sealed: true,
            parent: Some(ParentProcessEvidence {
                boot_id: "boot-01".into(),
                pid: 4242,
                started_unix_ns: 50_000,
            }),
            attribution_confidence: None,
            source: "strata.process".into(),
            evidence: "child-verified".into(),
        })
        .unwrap();
    let child_unmatched = core
        .record_app_session(&AppSessionInput {
            app_id: pkg_v1.clone(),
            boot_id: "boot-01".into(),
            pid: 4244,
            started_unix_ns: 57_000,
            ended_unix_ns: Some(58_000),
            monotonic_duration_ms: 10,
            sealed: true,
            parent: Some(ParentProcessEvidence {
                boot_id: "boot-01".into(),
                pid: 9999,
                started_unix_ns: 1,
            }),
            attribution_confidence: None,
            source: "strata.process".into(),
            evidence: "child-unmatched".into(),
        })
        .unwrap();

    // 7. 长任务按窗追加 + 正常/异常分开 + 封口后迟到修正禁止覆写旧段。
    let seg1 = core
        .append_app_segment(&AppSegmentInput {
            app_id: pkg_v1.clone(),
            session_id: sess_first.clone(),
            window_start_ns: 10_000,
            window_end_ns: 20_000,
            seq: 1,
            monotonic_duration_ms: 100,
            action_category: "file_io".into(),
            count: 5,
            read_bytes: 1000,
            write_bytes: 200,
            outcome: "normal".into(),
            peak_or_delta: Some("+200B".into()),
            key_fact_refs: vec!["ev-1".into()],
            overflow_ref_count: 0,
            is_amendment: false,
            amendment_of: None,
            policy_version: "u05-v1".into(),
            precision_ns: Some(100),
            gap_reason: None,
            source: "strata.trace".into(),
            confidence: "observed".into(),
            evidence: "sealed-seg".into(),
        })
        .unwrap();

    // 禁止覆写同 seq 旧段。
    let overwrite_err = core
        .append_app_segment(&AppSegmentInput {
            app_id: pkg_v1.clone(),
            session_id: sess_first.clone(),
            window_start_ns: 10_000,
            window_end_ns: 20_000,
            seq: 1,
            monotonic_duration_ms: 100,
            action_category: "file_io".into(),
            count: 99,
            read_bytes: 1000,
            write_bytes: 200,
            outcome: "normal".into(),
            peak_or_delta: None,
            key_fact_refs: vec![],
            overflow_ref_count: 0,
            is_amendment: false,
            amendment_of: None,
            policy_version: "u05-v1".into(),
            precision_ns: None,
            gap_reason: None,
            source: "strata.trace".into(),
            confidence: "observed".into(),
            evidence: "illegal-overwrite".into(),
        })
        .unwrap_err();
    assert_eq!(overwrite_err.code(), "invalid_input");

    // 迟到修正段以新 seq + is_amendment = true 追加，保留旧段完整。
    let amend_seg = core
        .append_app_segment(&AppSegmentInput {
            app_id: pkg_v1.clone(),
            session_id: sess_first.clone(),
            window_start_ns: 10_000,
            window_end_ns: 20_000,
            seq: 2,
            monotonic_duration_ms: 10,
            action_category: "file_io".into(),
            count: 2,
            read_bytes: 0,
            write_bytes: 300,
            outcome: "error".into(),
            peak_or_delta: None,
            key_fact_refs: vec![],
            overflow_ref_count: 0,
            is_amendment: true,
            amendment_of: Some(seg1.clone()),
            policy_version: "u05-v1".into(),
            precision_ns: Some(100),
            gap_reason: None,
            source: "strata.trace".into(),
            confidence: "observed".into(),
            evidence: "late-amendment".into(),
        })
        .unwrap();
    assert_ne!(amend_seg, seg1);

    let detail = core
        .archive_app_detail(&AppDetailQuery {
            app_id: pkg_v1.clone(),
            sessions_cursor: None,
            sessions_limit: 20,
            facts_limit: 20,
        })
        .unwrap();
    assert_eq!(detail.sessions.len(), 4);
    assert_eq!(detail.profile.amendment_count, 1);
    let parent_view = detail
        .sessions
        .iter()
        .find(|s| s.session_id == sess_reused_pid)
        .unwrap();
    assert!(parent_view.child_session_ids.contains(&child_verified));
    let unmatched_view = detail
        .sessions
        .iter()
        .find(|s| s.session_id == child_unmatched)
        .unwrap();
    assert!(unmatched_view.parent_session_id.is_none());
    assert_eq!(unmatched_view.attribution_confidence, "inferred");

    // 8. 同端点 4 种文件动词分立不混淆。
    let mut rf_ids = Vec::new();
    let mut target_file_id = String::new();
    for verb in [
        REL_CREATES_FILE,
        REL_USES_SHARED_FILE,
        REL_MODIFIES_FILE,
        REL_DELETES_FILE,
    ] {
        let (fid, rf_id) = core
            .record_shared_file_relation(&SharedFileRelationInput {
                app_id: pkg_v1.clone(),
                file_path: target_file.clone(),
                verb: verb.into(),
                actual_bytes: None,
                runtime_hint: None,
                observed_at_ns: 70_000,
                action_count: 1,
                source: "strata.trace".into(),
                confidence: "observed".into(),
                evidence: format!("verb-{verb}"),
                override_identity: None,
            })
            .unwrap();
        target_file_id = fid;
        rf_ids.push(rf_id);
    }
    rf_ids.sort();
    rf_ids.dedup();
    assert_eq!(rf_ids.len(), 4, "all 4 file verbs must remain distinct");
    let file_rels = core
        .archive_file_relations(&FileRelationsQuery {
            file_obj_id: target_file_id,
            direction: Some("both".into()),
            verb: None,
            include_stale: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(file_rels.relations.len(), 4);

    // 9. 同代 U05-B ArchiveTailView 实时合并与跨提交去重。
    let hybrid = core.open_hybrid().unwrap();
    let cur_commit = hybrid.commits();
    let committed_app = hybrid.get_object(&Id::new(&pkg_v1).unwrap()).unwrap().unwrap();
    drop(hybrid);

    let mut pending_seg_body: Map<String, serde_json::Value> = Map::new();
    pending_seg_body.insert("device".into(), committed_app.body["device"].clone());
    pending_seg_body.insert("user".into(), committed_app.body["user"].clone());
    pending_seg_body.insert("workspace".into(), committed_app.body["workspace"].clone());
    pending_seg_body.insert("app_id".into(), json!(pkg_v1));
    pending_seg_body.insert("session_id".into(), json!(sess_reused_pid));
    pending_seg_body.insert("path".into(), committed_app.body["path"].clone());
    pending_seg_body.insert("window_start_ns".into(), json!("80000"));
    pending_seg_body.insert("window_end_ns".into(), json!("90000"));
    pending_seg_body.insert("monotonic_duration_ms".into(), json!(100));
    pending_seg_body.insert("action_category".into(), json!("file_io"));
    pending_seg_body.insert("count".into(), json!(4));
    pending_seg_body.insert("read_bytes".into(), json!(512));
    pending_seg_body.insert("write_bytes".into(), json!(256));
    pending_seg_body.insert("outcome".into(), json!("normal"));
    pending_seg_body.insert("is_amendment".into(), json!(false));
    pending_seg_body.insert("policy_version".into(), json!("u05-v1"));
    pending_seg_body.insert("overflow_ref_count".into(), json!(0));
    pending_seg_body.insert("source".into(), json!("strata.trace"));
    pending_seg_body.insert("confidence".into(), json!("observed"));
    pending_seg_body.insert("evidence".into(), json!("pending-tail"));

    let pending_seg_obj = ObjectRecord {
        id: Id::new(format!(
            "appseg:{}:80000:9",
            sess_reused_pid.strip_prefix("appsess:").unwrap()
        ))
        .unwrap(),
        kind: Id::new(KIND_APP_SEGMENT).unwrap(),
        body: pending_seg_body,
    };
    let tail = ArchiveTailView {
        base_commit: cur_commit,
        // 故意重复放入已提交的 committed_app，验证严格去重不重复计数。
        objects: vec![committed_app.clone(), pending_seg_obj],
        relations: vec![],
        events: vec![obs_event(
            "strata.apps",
            1,
            "app.tail.check",
            "app-archive",
            &pkg_v1,
            85_000,
        )],
    };
    let with_tail = core
        .archive_apps_list_with_tail(
            &AppsListQuery {
                text: Some("PackagedTool".into()),
                limit: 10,
                ..Default::default()
            },
            Some(&tail),
            100_000,
        )
        .unwrap();
    assert!(with_tail.pending_included);
    assert_eq!(with_tail.pending_count, 2, "duplicate committed app must be deduplicated");
    assert_eq!(with_tail.apps.len(), 1);
    assert_eq!(with_tail.apps[0].status, RecordStatus::Pending);
    assert_eq!(with_tail.apps[0].total_actions, 5 + 2 + 4);

    // 旧读端 search_index 兼容可读，且撤权后 fail-closed 零泄露。
    let legacy_hits = core
        .search_index(&SearchQuery {
            text: "PackagedTool".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(!legacy_hits.hits.is_empty());
    let hit = &legacy_hits.hits[0].id;
    assert!(core.object_profile(hit).unwrap().is_some());
    assert!(core.relation_graph(hit, 2).is_ok());
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.chosen_b()],
        ..Default::default()
    })
    .unwrap();
    assert!(core.search_index(&SearchQuery {
        text: "PackagedTool".into(),
        ..Default::default()
    }).unwrap().hits.is_empty());
    assert_eq!(core.object_profile(hit).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(core.relation_graph(hit, 2).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn pin_preview_create_conflict_budget_version_lock_scope_and_oi024_zero_delete() {
    let dir = TestDir::new("pin-lifecycle");
    let app_a_dir = dir.chosen().join("app_a");
    let app_b_dir = dir.chosen_b().join("app_b");
    let dll_path = dir.chosen().join("shared.dll");
    fs::create_dir(&app_a_dir).unwrap();
    fs::create_dir(&app_b_dir).unwrap();
    let exe_a = app_a_dir.join("a.exe");
    let exe_b = app_b_dir.join("b.exe");
    fs::write(&exe_a, b"MZ-A").unwrap();
    fs::write(&exe_b, b"MZ-B").unwrap();
    fs::write(&dll_path, vec![0x11u8; 2048]).unwrap();

    // 1. 空工作区（未选择存储目录）：零落盘、零 pins.json、零 plugins/。
    {
        let mut empty_core = Core::open_at(&dir.locator(), None).unwrap();
        assert_eq!(empty_core.pin_list().unwrap_err().code(), "unavailable");
        assert_eq!(
            empty_core
                .archive_apps_list(&AppsListQuery {
                    limit: 10,
                    ..Default::default()
                })
                .unwrap_err()
                .code(),
            "unavailable"
        );
        assert!(!dir.locator().join("WinStrata").join(PINS_FILE).exists());
        assert!(!dir.locator().join("WinStrata").join("plugins").exists());
    }

    let mut core = open_ready_core(
        &dir,
        vec![dir.chosen(), dir.chosen_b()],
        Some("u05c-vault-passphrase"),
    );
    let user_dir = dir.workspace().join(core.current_user());
    let pins_path = user_dir.join(PINS_FILE);

    // 2. 老用户/新工作区无 pins.json：pin_list 纯只读返回 revision=0, persisted=false, 零写盘。
    let initial_pins = core.pin_list_at(1_000).unwrap();
    assert_eq!(initial_pins.schema_version, 1);
    assert_eq!(initial_pins.revision, 0);
    assert!(!initial_pins.persisted);
    assert!(initial_pins.pins.is_empty());
    assert!(!pins_path.exists(), "pin_list must not create pins.json");

    let app_a = core
        .record_app_archive(&AppArchiveInput {
            name: "PinAlpha".into(),
            install_root: app_a_dir,
            exe_path: Some(exe_a),
            package_id: Some("pkg.pin.alpha".into()),
            install_instance_id: None,
            version: Some("1.0".into()),
            exclusive_bytes: 100,
            observed_at_ns: 1_000,
            source: "strata.apps".into(),
            evidence: "ev-a".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    let app_b = core
        .record_app_archive(&AppArchiveInput {
            name: "PinBeta".into(),
            install_root: app_b_dir,
            exe_path: Some(exe_b),
            package_id: Some("pkg.pin.beta".into()),
            install_instance_id: None,
            version: Some("1.0".into()),
            exclusive_bytes: 100,
            observed_at_ns: 1_000,
            source: "strata.apps".into(),
            evidence: "ev-b".into(),
            disambiguator: None,
            identity_confidence_override: None,
        })
        .unwrap();
    let (file_id, _) = core
        .record_shared_file_relation(&SharedFileRelationInput {
            app_id: app_a.clone(),
            file_path: dll_path.clone(),
            verb: REL_USES_SHARED_FILE.into(),
            actual_bytes: Some(2048),
            runtime_hint: None,
            observed_at_ns: 1_500,
            action_count: 1,
            source: "strata.dependency".into(),
            confidence: "observed".into(),
            evidence: "ev-dll-a".into(),
            override_identity: None,
        })
        .unwrap();
    core.record_shared_file_relation(&SharedFileRelationInput {
        app_id: app_b.clone(),
        file_path: dll_path,
        verb: REL_USES_SHARED_FILE.into(),
        actual_bytes: Some(2048),
        runtime_hint: None,
        observed_at_ns: 1_600,
        action_count: 1,
        source: "strata.dependency".into(),
        confidence: "observed".into(),
        evidence: "ev-dll-b".into(),
        override_identity: None,
    })
    .unwrap();

    let mut hybrid = core.open_hybrid().unwrap();
    let mut ev_batch = Batch::new();
    ev_batch
        .append_event(obs_event(
            "strata.apps",
            1,
            "app.started",
            "app-archive",
            &app_a,
            2_000,
        ))
        .unwrap();
    core.commit_hybrid(&mut hybrid, ev_batch).unwrap();
    let cur_commit = hybrid.commits();
    drop(hybrid);

    // 3. pin_preview 纯只读零写盘，且正确汇总 saved_bytes + pending_bytes。
    let tail = ArchiveTailView {
        base_commit: cur_commit,
        objects: vec![],
        relations: vec![],
        events: vec![obs_event(
            "strata.apps",
            2,
            "app.pending",
            "app-archive",
            &app_a,
            2_500,
        )],
    };
    let preview_req = PinPreviewRequest {
        root_id: app_a.clone(),
        depth: 2,
        relation_kinds: vec![],
        min_unix_ns: None,
        max_unix_ns: None,
        expires_at_ns: Some(10_000),
    };
    let preview = core
        .pin_preview_with_tail(&preview_req, Some(&tail), 3_000)
        .unwrap();
    assert!(!pins_path.exists(), "pin_preview must not write pins.json");
    assert!(preview.cannot_recover_dropped);
    assert!(preview.does_not_grant_delete_or_capture);
    assert!(preview.saved_bytes > 0);
    assert!(preview.pending_bytes > 0);
    assert_eq!(preview.estimated_bytes, preview.saved_bytes + preview.pending_bytes);
    assert_eq!(preview.preview_hash.len(), 16);

    // 4. 预览后底层数据变化导致 preview_hash 漂移 -> stale_preview。
    let stale_err = core
        .pin_create_with_tail(
            &PinCreateRequest {
                expected_revision: 0,
                preview_hash: preview.preview_hash.clone(),
                root_id: app_a.clone(),
                depth: 2,
                relation_kinds: vec![],
                min_unix_ns: None,
                max_unix_ns: None,
                expires_at_ns: Some(10_000),
                note: Some("stale attempt".into()),
            },
            None,
            3_000,
        )
        .unwrap_err();
    assert_eq!(stale_err, ArchiveError::StalePreview);
    assert!(!pins_path.exists());

    // 5. 基于无尾部的最新预览创建成功 -> 落盘受保护 pins.json。
    let fresh_preview = core.pin_preview_with_tail(&preview_req, None, 3_000).unwrap();
    let created = core
        .pin_create_with_tail(
            &PinCreateRequest {
                expected_revision: 0,
                preview_hash: fresh_preview.preview_hash.clone(),
                root_id: app_a.clone(),
                depth: 2,
                relation_kinds: vec![],
                min_unix_ns: None,
                max_unix_ns: None,
                expires_at_ns: Some(10_000),
                note: Some("keep alpha evidence".into()),
            },
            None,
            3_000,
        )
        .unwrap();
    assert!(pins_path.exists());
    assert_eq!(created.store.revision, 1);
    assert_eq!(created.store.active_count, 1);

    // 并发冲突：旧 expected_revision=0 必返 RevisionConflict { current_revision: 1 }。
    let conflict = core
        .pin_create_with_tail(
            &PinCreateRequest {
                expected_revision: 0,
                preview_hash: fresh_preview.preview_hash,
                root_id: app_a.clone(),
                depth: 2,
                relation_kinds: vec![],
                min_unix_ns: None,
                max_unix_ns: None,
                expires_at_ns: Some(10_000),
                note: None,
            },
            None,
            3_000,
        )
        .unwrap_err();
    assert_eq!(
        conflict,
        ArchiveError::RevisionConflict {
            current_revision: 1
        }
    );

    // 到期前后核查（OI-024 零删除）。
    let pieces_before = core.open_hybrid().unwrap().pieces().unwrap().len();
    let inspect_active = core.pin_inspect_with_tail(&app_a, None, 4_000).unwrap();
    assert!(inspect_active.pinned);
    assert_eq!(inspect_active.nearest_expiry_ns.as_deref(), Some("10000"));
    assert!(core.active_pinned_ids(4_000).unwrap().contains(&app_a));

    let expired_view = core.pin_list_at(20_000).unwrap();
    assert_eq!(expired_view.active_count, 0);
    assert_eq!(expired_view.expired_count, 1);
    assert!(!core.active_pinned_ids(20_000).unwrap().contains(&app_a));
    assert_eq!(
        core.open_hybrid().unwrap().pieces().unwrap().len(),
        pieces_before,
        "pin expiration must not delete any history record (OI-024)"
    );

    // pin_release 仅改状态，deleted_history_records == 0。
    let released = core
        .pin_release_at(
            &PinReleaseRequest {
                expected_revision: 1,
                pin_id: created.created_pin_id.clone(),
            },
            5_000,
        )
        .unwrap();
    assert_eq!(released.deleted_history_records, 0);
    assert_eq!(released.store.revision, 2);
    assert_eq!(released.store.released_count, 1);
    assert_eq!(
        core.open_hybrid().unwrap().pieces().unwrap().len(),
        pieces_before,
        "pin release must not delete any history record (OI-024)"
    );

    // 6. 撤权边界：缩小 CollectionScope 移除 chosen_b 后，AppB 与关联关系被过滤且 pin_preview/pin_inspect 拒访。
    core.set_collection_scope(CollectionScope {
        roots: vec![dir.chosen()],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    let after_revoke = core
        .archive_apps_list(&AppsListQuery {
            limit: 20,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(after_revoke.apps.len(), 1);
    assert_eq!(after_revoke.apps[0].app_id, app_a);
    assert!(after_revoke.unauthorized_excluded >= 2);
    assert_eq!(
        core.pin_preview(&PinPreviewRequest {
            root_id: app_b.clone(),
            depth: 1,
            relation_kinds: vec![],
            min_unix_ns: None,
            max_unix_ns: None,
            expires_at_ns: None,
        })
        .unwrap_err()
        .code(),
        "permission_denied"
    );
    assert_eq!(
        core.pin_inspect(&app_b).unwrap_err().code(),
        "permission_denied"
    );
    let rev_after_revoke = core
        .archive_file_relations(&FileRelationsQuery {
            file_obj_id: file_id.clone(),
            direction: Some("both".into()),
            verb: None,
            include_stale: true,
            cursor: None,
            limit: 20,
        })
        .unwrap();
    assert_eq!(rev_after_revoke.relations.len(), 1);
    assert_eq!(rev_after_revoke.relations[0].app_id, app_a);

    // 7. 锁库拒读/拒预览/拒写。
    core.lock().unwrap();
    assert_eq!(core.pin_list().unwrap_err(), ArchiveError::Locked);
    assert_eq!(
        core.pin_preview(&preview_req).unwrap_err(),
        ArchiveError::Locked
    );
    assert_eq!(
        core.pin_inspect(&app_a).unwrap_err(),
        ArchiveError::Locked
    );
    assert_eq!(
        core.pin_release(&PinReleaseRequest {
            expected_revision: 2,
            pin_id: created.created_pin_id.clone(),
        })
        .unwrap_err(),
        ArchiveError::Locked
    );
    assert_eq!(
        core.archive_apps_list(&AppsListQuery {
            limit: 10,
            ..Default::default()
        })
        .unwrap_err(),
        ArchiveError::Locked
    );
    core.unlock("u05c-vault-passphrase").unwrap();

    // 8. MAX_PINS = 32 与 60 KiB 预算上限：第 33 条必返 resource_limit，零半写且保留释放余量。
    let mut rev = 2u64;
    let p_a = core
        .pin_preview(&PinPreviewRequest {
            root_id: app_a.clone(),
            depth: 0,
            relation_kinds: vec![],
            min_unix_ns: None,
            max_unix_ns: None,
            expires_at_ns: None,
        })
        .unwrap();
    let mut last_pin_id = created.created_pin_id;
    for i in 1..MAX_PINS {
        let created_i = core
            .pin_create_with_tail(
                &PinCreateRequest {
                    expected_revision: rev,
                    preview_hash: p_a.preview_hash.clone(),
                    root_id: app_a.clone(),
                    depth: 0,
                    relation_kinds: vec![],
                    min_unix_ns: None,
                    max_unix_ns: None,
                    expires_at_ns: None,
                    note: Some(format!("pin-slot-{i:02}-{}", "x".repeat(80))),
                },
                None,
                30_000 + i as i64,
            )
            .unwrap();
        rev = created_i.store.revision;
        last_pin_id = created_i.created_pin_id;
    }
    let full_bytes = fs::read(&pins_path).unwrap();
    assert!(
        full_bytes.len() <= MAX_PINS_WRITE_BYTES,
        "32 pins must stay under 60 KiB write budget, got {}",
        full_bytes.len()
    );
    let over_limit = core
        .pin_create_with_tail(
            &PinCreateRequest {
                expected_revision: rev,
                preview_hash: p_a.preview_hash.clone(),
                root_id: app_a.clone(),
                depth: 0,
                relation_kinds: vec![],
                min_unix_ns: None,
                max_unix_ns: None,
                expires_at_ns: None,
                note: Some("overflow-33".into()),
            },
            None,
            40_000,
        )
        .unwrap_err();
    assert_eq!(over_limit.code(), "resource_limit");
    assert_eq!(
        fs::read(&pins_path).unwrap(),
        full_bytes,
        "resource_limit must not partially overwrite pins.json"
    );
    // 满容后 pin_release 仍能依托 4 KiB 预留空间成功解除。
    let rel_full = core
        .pin_release_at(
            &PinReleaseRequest {
                expected_revision: rev,
                pin_id: last_pin_id,
            },
            41_000,
        )
        .unwrap();
    assert_eq!(rel_full.deleted_history_records, 0);

    // 9. 未知 schema_version: 99 -> 全动作统一返 unsupported_version 且零覆写。
    let future_payload = br#"{"schema_version":99,"revision":77,"pins":[]}"#;
    {
        // 原地覆写已有的私有 pins.json，保留原文件 0o600 / Windows 私有 DACL。
        let mut f = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&pins_path)
            .unwrap();
        f.write_all(future_payload).unwrap();
        f.sync_all().unwrap();
    }
    assert_eq!(
        core.pin_list().unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.pin_preview(&preview_req).unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.pin_create(&PinCreateRequest {
            expected_revision: 77,
            preview_hash: p_a.preview_hash,
            root_id: app_a.clone(),
            depth: 0,
            relation_kinds: vec![],
            min_unix_ns: None,
            max_unix_ns: None,
            expires_at_ns: None,
            note: None,
        })
        .unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.pin_release(&PinReleaseRequest {
            expected_revision: 77,
            pin_id: "pin-0000000000000000".into(),
        })
        .unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.pin_inspect(&app_a).unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.archive_apps_list(&AppsListQuery {
            limit: 10,
            ..Default::default()
        })
        .unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.archive_shared_files(&SharedFilesQuery {
            text: None,
            shared_only: false,
            include_deleted: true,
            cursor: None,
            limit: 10,
        })
        .unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        core.archive_file_relations(&FileRelationsQuery {
            file_obj_id: file_id,
            direction: None,
            verb: None,
            include_stale: true,
            cursor: None,
            limit: 10,
        })
        .unwrap_err(),
        ArchiveError::UnsupportedVersion(99)
    );
    assert_eq!(
        fs::read(&pins_path).unwrap(),
        future_payload,
        "unsupported_version must never overwrite pins.json"
    );
}

#[test]
fn pin_create_enforces_60_kib_prewrite_budget_with_zero_partial_write() {
    let dir = TestDir::new("pin-60k-budget");
    let chosen = dir.chosen();
    let mut core = open_ready_core(&dir, vec![chosen.clone()], None);
    let user_dir = dir.workspace().join(core.current_user());
    let pins_path = user_dir.join(PINS_FILE);

    // 构造 1 个根对象和 35 个长 ID（115 B）关联对象，使单条 Pin 接近 ~4.5 KiB，
    // 在达到 MAX_PINS(32) 之前触发 60 KiB 写前预算预检。
    let root_id = "budget-root-node".to_owned();
    let root_file = chosen.join("root.txt");
    fs::write(&root_file, b"root").unwrap();
    let mut hybrid = core.open_hybrid().unwrap();
    let mut batch = Batch::new();
    let mut root_body = Map::new();
    root_body.insert("name".into(), json!("BudgetRoot"));
    root_body.insert("path".into(), json!(root_file.to_string_lossy()));
    root_body.insert("source".into(), json!("strata.apps"));
    root_body.insert("confidence".into(), json!("observed"));
    root_body.insert("evidence".into(), json!("budget-test"));
    batch
        .put_object(ObjectRecord {
            id: Id::new(&root_id).unwrap(),
            kind: Id::new("application").unwrap(),
            body: root_body,
        })
        .unwrap();
    for idx in 0..35usize {
        let leaf_file = chosen.join(format!("leaf-{idx:02}.txt"));
        fs::write(&leaf_file, b"leaf").unwrap();
        let long_id = format!("leaf-obj-{idx:02}-{}", "k".repeat(100));
        assert!(long_id.len() <= 128);
        let mut leaf_body = Map::new();
        leaf_body.insert("name".into(), json!(format!("Leaf{idx:02}")));
        leaf_body.insert("path".into(), json!(leaf_file.to_string_lossy()));
        leaf_body.insert("source".into(), json!("strata.apps"));
        leaf_body.insert("confidence".into(), json!("observed"));
        leaf_body.insert("evidence".into(), json!("leaf-test"));
        batch
            .put_object(ObjectRecord {
                id: Id::new(&long_id).unwrap(),
                kind: Id::new("file").unwrap(),
                body: leaf_body,
            })
            .unwrap();
        batch
            .put_relation(winstrata_core::Relation {
                from: Id::new(&root_id).unwrap(),
                kind: Id::new("uses_shared_file").unwrap(),
                to: Id::new(&long_id).unwrap(),
            })
            .unwrap();
    }
    core.commit_hybrid(&mut hybrid, batch).unwrap();
    drop(hybrid);

    let preview = core
        .pin_preview(&PinPreviewRequest {
            root_id: root_id.clone(),
            depth: 1,
            relation_kinds: vec![],
            min_unix_ns: None,
            max_unix_ns: None,
            expires_at_ns: None,
        })
        .unwrap();
    assert!(preview.matched_objects >= 32);

    let mut rev = 0u64;
    let mut created_ids = Vec::new();
    let mut hit_budget = false;
    let mut before_limit_bytes = Vec::new();
    for slot in 0..MAX_PINS {
        let res = core.pin_create_with_tail(
            &PinCreateRequest {
                expected_revision: rev,
                preview_hash: preview.preview_hash.clone(),
                root_id: root_id.clone(),
                depth: 1,
                relation_kinds: vec![],
                min_unix_ns: None,
                max_unix_ns: None,
                expires_at_ns: None,
                note: Some(format!("budget-{slot:02}-{}", "n".repeat(100))),
            },
            None,
            100_000 + slot as i64,
        );
        match res {
            Ok(ok) => {
                rev = ok.store.revision;
                created_ids.push(ok.created_pin_id);
                before_limit_bytes = fs::read(&pins_path).unwrap();
                assert!(before_limit_bytes.len() <= MAX_PINS_WRITE_BYTES);
            }
            Err(err) => {
                assert_eq!(err.code(), "resource_limit");
                assert!(
                    created_ids.len() < MAX_PINS,
                    "expected 60 KiB byte budget to trigger before MAX_PINS(32)"
                );
                assert_eq!(
                    fs::read(&pins_path).unwrap(),
                    before_limit_bytes,
                    "60 KiB limit hit must leave existing pins.json untouched"
                );
                hit_budget = true;
                break;
            }
        }
    }
    assert!(hit_budget, "must hit 60 KiB write budget");

    // 依托 4 KiB 预留空间，满预算后 pin_release 仍可安全解除且零删除历史记录。
    let released = core
        .pin_release_at(
            &PinReleaseRequest {
                expected_revision: rev,
                pin_id: created_ids.pop().unwrap(),
            },
            200_000,
        )
        .unwrap();
    assert_eq!(released.deleted_history_records, 0);
}
