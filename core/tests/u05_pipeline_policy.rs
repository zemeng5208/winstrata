use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use winstrata_core::{
    CaptureMode, CollectionScope, Core, MAX_CUSTOM_ITEMS, MAX_DIFF_PREVIEW_BYTES,
    MAX_PORTABLE_JSON_BYTES, MAX_RULES, MAX_VERSIONS, OFFICIAL_DEFAULT_ID, POLICY_FILE_NAME,
    PolicyDraft, PolicyRule, PolicyVersion, PreviewFactInput, PreviewPreset, PreviewSample,
    RuleAction, RuleField, SourcePolicy, compression_stats, evaluate_pipeline,
    evaluate_pipeline_bounded, is_unsupported_version, official_default_version,
    revision_conflict_current, validate_preview_sample,
};

struct TestDir(PathBuf);

impl TestDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("ws-u05-{tag}-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test dir: {e}"),
            }
        };
        for sub in ["locator", "workspace", "chosen", "outside"] {
            fs::create_dir(path.join(sub)).unwrap();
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

    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample_fact(provider: &str, sequence: u64, event: &str, path: PathBuf) -> PreviewFactInput {
    PreviewFactInput {
        device: "local-host".to_owned(),
        provider: provider.to_owned(),
        epoch: "ep-u05".to_owned(),
        sequence,
        timestamp_ns: 1_700_000_040_000_000_000 + (sequence as i64 * 100_000_000),
        event: event.to_owned(),
        path: path.to_string_lossy().into_owned(),
        process: "app.exe".to_owned(),
        app: "sample-app".to_owned(),
        protocol: String::new(),
        ip: String::new(),
        port: String::new(),
        iface: String::new(),
        result: "ok".to_owned(),
        bytes: 1024,
        value: 10,
        actor_self: false,
        raw_packet: false,
        risk_tagged: false,
        critical: false,
        diff_preview: None,
        full_text: None,
        sensitive_args: None,
        attribution: Some("observed".to_owned()),
        completeness: Some("complete".to_owned()),
    }
}

#[test]
fn standard_10043_exact_accounting_empty_scope_fallback_and_zero_stat_pollution() {
    let dir = TestDir::new("10043");
    let official = official_default_version();
    let sample = PreviewSample::Preset {
        preset: PreviewPreset::Standard10043,
    };

    let stats_before = compression_stats();

    // 1. 常规工作区范围
    let scope = CollectionScope {
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };
    let eval = evaluate_pipeline(&official, &scope, &sample).unwrap();
    let acc = &eval.result.accounting;
    assert_eq!(eval.result.policy_version_id, OFFICIAL_DEFAULT_ID);
    assert_eq!(eval.result.sample_kind, "preset:standard_10043");
    assert_eq!(acc.total_input, 10_043);
    assert_eq!(acc.protected_dropped, 0);
    assert_eq!(acc.duplicate_delivery, 2);
    assert_eq!(acc.key_conflicts, 0);
    assert_eq!(acc.excluded, 40);
    assert_eq!(acc.live_only, 0);
    assert_eq!(acc.aggregated_input, 10_000);
    assert_eq!(acc.aggregated_buckets, 60);
    assert_eq!(acc.distinct_changes, 1);
    assert_eq!(acc.lost, 0);
    assert_eq!(acc.dedup_evicted, 0);
    assert!(!acc.dedup_bounded);
    assert_eq!(eval.result.realtime_visible, 10_001);
    assert_eq!(eval.result.history_persisted_records, 61);
    assert!(eval.result.conflict_keys.is_empty());

    // 四项字节独立核算且呈合理递减
    assert!(acc.raw_bytes > acc.after_filter_bytes);
    assert!(acc.after_filter_bytes > acc.after_aggregate_bytes);
    assert!(acc.after_aggregate_bytes > acc.compressed_bytes);
    assert!(acc.compressed_bytes > 0);

    // 验证 10s 整分钟窗对齐与非空桶
    assert_eq!(eval.aggregate_buckets.len(), 60);
    let total_bucket_count: u64 = eval.aggregate_buckets.iter().map(|b| b.count).sum();
    assert_eq!(total_bucket_count, 10_000);
    for bucket in &eval.aggregate_buckets {
        assert!(bucket.count > 0);
        assert_eq!(bucket.window_secs, 10);
        assert_eq!(bucket.window_start_ns % 10_000_000_000, 0);
        assert!(bucket.first_ns <= bucket.last_ns);
        assert_eq!(bucket.min_value, 12_800);
        assert_eq!(bucket.max_value, 12_800);
    }

    // 2. #25 微调：scope.roots 为空时安全回退至确定性虚拟路径，不碰磁盘不 panic
    let empty_scope = CollectionScope::default();
    let empty_eval = evaluate_pipeline(&official, &empty_scope, &sample).unwrap();
    assert_eq!(empty_eval.result.accounting.total_input, 10_043);
    assert_eq!(empty_eval.result.accounting.aggregated_input, 10_000);
    assert_eq!(empty_eval.result.accounting.duplicate_delivery, 2);
    assert_eq!(empty_eval.result.accounting.excluded, 40);
    assert_eq!(empty_eval.result.accounting.distinct_changes, 1);
    assert_eq!(empty_eval.result.accounting.lost, 0);
    assert_eq!(empty_eval.result.accounting.key_conflicts, 0);

    // 3. small_mix 覆盖全部路径
    let small = evaluate_pipeline(
        &official,
        &empty_scope,
        &PreviewSample::Preset {
            preset: PreviewPreset::SmallMix,
        },
    )
    .unwrap();
    assert_eq!(small.result.accounting.total_input, 12);
    assert_eq!(small.result.accounting.protected_dropped, 2);
    assert_eq!(small.result.accounting.duplicate_delivery, 1);
    assert_eq!(small.result.accounting.excluded, 2);
    assert_eq!(small.result.accounting.aggregated_input, 4);
    assert_eq!(small.result.accounting.aggregated_buckets, 1);
    assert_eq!(small.result.accounting.distinct_changes, 3);
    assert_eq!(small.result.accounting.lost, 0);

    // 4. 严禁污染全局 STAT_* 压缩统计
    let stats_after = compression_stats();
    assert_eq!(stats_before, stats_after);
}

#[test]
fn dedup_detects_key_conflicts_preserves_distinct_sequences_and_bounds_memory() {
    let dir = TestDir::new("dedup");
    let official = official_default_version();
    let scope = CollectionScope {
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };
    let path = dir.chosen().join("cache").join("item.dat");

    // 同键同内容 -> duplicate_delivery；同键异内容 -> key_conflicts 且不覆盖原记录
    let first = sample_fact("strata.startup", 1, "startup.changed", path.clone());
    let dup = first.clone();
    let mut conflict = first.clone();
    conflict.result = "tampered".to_owned();
    conflict.bytes = 9999;

    let eval = evaluate_pipeline(
        &official,
        &scope,
        &PreviewSample::Custom {
            items: vec![first, dup, conflict],
        },
    )
    .unwrap();
    assert_eq!(eval.result.accounting.total_input, 3);
    assert_eq!(eval.result.accounting.duplicate_delivery, 1);
    assert_eq!(eval.result.accounting.key_conflicts, 1);
    assert_eq!(eval.result.accounting.distinct_changes, 1);
    assert_eq!(
        eval.result.conflict_keys,
        vec!["local-host/strata.startup/ep-u05/1".to_owned()]
    );
    assert_eq!(eval.summary_records.len(), 1);
    assert_eq!(eval.summary_records[0].result, "ok");

    // 相同动作、不同递增 seq 必须如实累计（绝不当作重投丢弃）
    let repeated: Vec<PreviewFactInput> = (1..=25)
        .map(|seq| sample_fact("strata.trace", seq, "file.cache_write", path.clone()))
        .collect();
    let rep_eval = evaluate_pipeline(
        &official,
        &scope,
        &PreviewSample::Custom { items: repeated },
    )
    .unwrap();
    assert_eq!(rep_eval.result.accounting.aggregated_input, 25);
    assert_eq!(rep_eval.result.accounting.duplicate_delivery, 0);
    // Empty defaults are omitted on the wire. Substantive fields still
    // count against the 12 KiB limit even below the 32-item ceiling.
    let mut oversized = sample_fact("strata.trace", 26, "file.cache_write", path.clone());
    oversized.full_text = Some("x".repeat(1024));
    let over = PreviewSample::Custom {
        items: vec![oversized; 13],
    };
    assert!(validate_preview_sample(&over).is_err());

    // 有界去重超限时显式驱逐并暴露 dedup_bounded / dedup_evicted
    let many: Vec<PreviewFactInput> = (1..=10)
        .map(|seq| sample_fact("strata.trace", seq, "file.cache_write", path.clone()))
        .collect();
    let bounded = evaluate_pipeline_bounded(&official, &scope, "custom", &many, 4).unwrap();
    assert!(bounded.result.accounting.dedup_bounded);
    assert_eq!(bounded.result.accounting.dedup_evicted, 6);
    assert_eq!(bounded.result.accounting.aggregated_input, 10);
}

#[test]
fn protect_keeps_external_winstrata_changes_and_critical_never_leaks_sensitive_data() {
    let dir = TestDir::new("protect");
    let scope = CollectionScope {
        interfaces: vec!["Ethernet".to_owned()],
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };

    // 即使策略显式 Include packet.raw 与 storage.write，前置 protect 仍不可被复活
    let draft = PolicyDraft {
        name: "Permissive".to_owned(),
        rules: vec![
            PolicyRule {
                id: "try-revive-raw".to_owned(),
                field: RuleField::Event,
                action: RuleAction::Include,
                pattern: "packet.raw".to_owned(),
                mode: CaptureMode::Detail,
                priority: 999,
            },
            PolicyRule {
                id: "try-revive-self".to_owned(),
                field: RuleField::Event,
                action: RuleAction::Include,
                pattern: "storage.write".to_owned(),
                mode: CaptureMode::Detail,
                priority: 998,
            },
            PolicyRule {
                id: "allow-mod".to_owned(),
                field: RuleField::Event,
                action: RuleAction::Include,
                pattern: "file.modified".to_owned(),
                mode: CaptureMode::Summary,
                priority: 500,
            },
        ],
        sources: official_default_version().sources,
    };
    let policy = PolicyVersion::from_draft("v-test".to_owned(), draft, 1).unwrap();

    // 1. 外部进程修改 WinStrata 路径 -> 放行
    let mut external_ws = sample_fact(
        "strata.security",
        1,
        "file.modified",
        dir.chosen().join("WinStrata").join("settings.json"),
    );
    external_ws.actor_self = false;
    external_ws.critical = true;
    external_ws.full_text = Some("FULL_DOCUMENT_SECRET_BODY".to_owned());
    external_ws.sensitive_args = Some("--api-key=SUPER_SECRET_TOKEN".to_owned());
    external_ws.diff_preview = Some("D".repeat(400));

    // 2. 自身进程即使标记 critical 仍被前置保护丢弃
    let mut self_event = sample_fact(
        "strata.trace",
        2,
        "storage.write",
        dir.chosen().join("WinStrata").join("segment.wsg"),
    );
    self_event.actor_self = true;
    self_event.critical = true;

    // 3. 未标记原包即使标记 critical 仍被前置保护丢弃
    let mut untagged_raw = sample_fact("strata.net", 3, "packet.raw", PathBuf::new());
    untagged_raw.iface = "Ethernet".to_owned();
    untagged_raw.raw_packet = true;
    untagged_raw.risk_tagged = false;
    untagged_raw.critical = true;

    // 4. 风险标记原包允许通过
    let mut tagged_raw = sample_fact("strata.net", 4, "packet.raw", PathBuf::new());
    tagged_raw.iface = "Ethernet".to_owned();
    tagged_raw.raw_packet = true;
    tagged_raw.risk_tagged = true;
    tagged_raw.critical = true;

    // 5. 范围外文件被 CollectionScope 丢弃
    let outside_file = sample_fact(
        "strata.security",
        5,
        "file.modified",
        dir.outside().join("other.txt"),
    );

    let eval = evaluate_pipeline(
        &policy,
        &scope,
        &PreviewSample::Custom {
            items: vec![
                external_ws,
                self_event,
                untagged_raw,
                tagged_raw,
                outside_file,
            ],
        },
    )
    .unwrap();

    assert_eq!(eval.result.accounting.total_input, 5);
    assert_eq!(eval.result.accounting.protected_dropped, 3);
    assert_eq!(eval.result.accounting.distinct_changes, 2);
    assert_eq!(eval.summary_records.len(), 2);

    // 验证 critical 事件绝不放行全文、敏感参数，且 diff_preview <= 256B
    let encoded_all = serde_json::to_string(&eval.summary_records).unwrap();
    assert!(!encoded_all.contains("FULL_DOCUMENT_SECRET_BODY"));
    assert!(!encoded_all.contains("SUPER_SECRET_TOKEN"));
    let ext_rec = &eval.summary_records[0];
    assert!(ext_rec.path.contains("WinStrata"));
    assert_eq!(
        ext_rec.diff_preview.as_ref().unwrap().len(),
        MAX_DIFF_PREVIEW_BYTES
    );
}

#[test]
fn eight_field_under_root_boundary_live_only_and_priority_tie_breaking() {
    let dir = TestDir::new("rules");
    let scope = CollectionScope {
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };
    let cache_dir = dir.chosen().join("Cache");
    let cache2_dir = dir.chosen().join("Cache2");

    let draft = PolicyDraft {
        name: "Routing".to_owned(),
        rules: vec![
            PolicyRule {
                id: "exclude-cache".to_owned(),
                field: RuleField::Path,
                action: RuleAction::Exclude,
                pattern: cache_dir.to_string_lossy().into_owned(),
                mode: CaptureMode::LiveOnly,
                priority: 10, // 即使优先级低于 Include，Exclude 仍优先
            },
            PolicyRule {
                id: "inc-proc-z".to_owned(),
                field: RuleField::Process,
                action: RuleAction::Include,
                pattern: "worker.exe".to_owned(),
                mode: CaptureMode::Aggregate,
                priority: 100,
            },
            PolicyRule {
                id: "inc-event-a".to_owned(),
                field: RuleField::Event,
                action: RuleAction::Include,
                pattern: "file.modified".to_owned(),
                mode: CaptureMode::Summary,
                priority: 100, // 同优先级按稳定 ID 升序，"inc-event-a" 胜过 "inc-proc-z"
            },
            PolicyRule {
                id: "inc-event-live".to_owned(),
                field: RuleField::Event,
                action: RuleAction::Include,
                pattern: "debug.trace".to_owned(),
                mode: CaptureMode::LiveOnly,
                priority: 200,
            },
        ],
        sources: official_default_version().sources,
    };
    let policy = PolicyVersion::from_draft("v-route".to_owned(), draft, 1).unwrap();

    // 1. Cache/a.dat 命中 Exclude
    let mut in_cache = sample_fact("strata.trace", 1, "file.modified", cache_dir.join("a.dat"));
    in_cache.process = "worker.exe".to_owned();

    // 2. Cache2/a.dat 不能被 Cache 前缀误排除（under_root 组件级边界）
    let mut in_cache2 = sample_fact("strata.trace", 2, "file.modified", cache2_dir.join("a.dat"));
    in_cache2.process = "worker.exe".to_owned();

    // 3. debug.trace 匹配同字段 Event OR + 跨字段 Process AND -> LiveOnly (0 落盘字节)
    let mut live_item = sample_fact("strata.trace", 3, "debug.trace", cache2_dir.join("b.dat"));
    live_item.process = "worker.exe".to_owned();

    // 4. 进程不匹配 Process Include -> 被跨字段 AND 排除
    let mut wrong_proc = sample_fact("strata.trace", 4, "file.modified", cache2_dir.join("c.dat"));
    wrong_proc.process = "other.exe".to_owned();

    let eval = evaluate_pipeline(
        &policy,
        &scope,
        &PreviewSample::Custom {
            items: vec![in_cache, in_cache2, live_item, wrong_proc],
        },
    )
    .unwrap();
    assert_eq!(eval.result.accounting.excluded, 2);
    assert_eq!(eval.result.accounting.distinct_changes, 1);
    assert_eq!(eval.result.accounting.live_only, 1);
    assert_eq!(eval.result.realtime_visible, 2);
    assert_eq!(eval.result.history_persisted_records, 1);
    assert_eq!(eval.summary_records[0].matched_rule_id, "inc-event-a");
    assert_eq!(eval.summary_records[0].mode, CaptureMode::Summary);

    // 验证自定义样本上下界校验
    assert!(validate_preview_sample(&PreviewSample::Custom { items: Vec::new() }).is_err());
    let too_many: Vec<PreviewFactInput> = (0..=MAX_CUSTOM_ITEMS)
        .map(|i| {
            sample_fact(
                "strata.trace",
                i as u64 + 1,
                "file.modified",
                cache2_dir.join("x.dat"),
            )
        })
        .collect();
    assert!(validate_preview_sample(&PreviewSample::Custom { items: too_many }).is_err());
}

#[test]
fn policy_persistence_versions_unknown_schema_vault_lock_and_portable_redaction() {
    let dir = TestDir::new("store");

    // 1. 空工作区零落盘
    let mut core = Core::open_at(&dir.locator(), None).unwrap();
    assert_eq!(
        core.capture_policy().unwrap_err().kind(),
        ErrorKind::NotFound
    );

    // 2. 选择工作区后，老用户无 capture-policy.json：只读返回官方默认（revision:0, persisted:false）且不写盘
    core.choose_location(&dir.workspace(), Some("zh-CN"), false)
        .unwrap();
    let user_dir = dir.workspace().join(core.current_user());
    let policy_file = user_dir.join(POLICY_FILE_NAME);
    assert!(!policy_file.exists());

    let initial = core.capture_policy().unwrap();
    assert_eq!(initial.schema_version, 1);
    assert_eq!(initial.revision, 0);
    assert!(!initial.persisted);
    assert_eq!(initial.active_version_id, OFFICIAL_DEFAULT_ID);
    assert!(initial.last_healthy_version_id.is_none());
    assert!(!policy_file.exists());

    // 预览也不写盘
    let prev = core
        .preview_capture_policy(
            None,
            &PreviewSample::Preset {
                preset: PreviewPreset::Standard10043,
            },
        )
        .unwrap();
    assert_eq!(prev.accounting.total_input, 10_043);
    assert!(!policy_file.exists());

    // 3. 拒绝 strata.rescue 与超 64 条规则
    let bad_rescue = PolicyDraft {
        name: "Bad".to_owned(),
        rules: Vec::new(),
        sources: vec![SourcePolicy {
            source: "strata.rescue".to_owned(),
            mode: CaptureMode::Summary,
            aggregate_window_secs: 10,
            flush_interval_secs: 300,
        }],
    };
    assert_eq!(
        core.save_capture_policy(0, bad_rescue, false)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidInput
    );
    let too_many_rules = PolicyDraft {
        name: "Many".to_owned(),
        rules: (0..=MAX_RULES)
            .map(|i| PolicyRule {
                id: format!("r-{i}"),
                field: RuleField::Event,
                action: RuleAction::Exclude,
                pattern: format!("ev.{i}"),
                mode: CaptureMode::LiveOnly,
                priority: 1,
            })
            .collect(),
        sources: Vec::new(),
    };
    assert_eq!(
        core.save_capture_policy(0, too_many_rules, false)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidInput
    );

    // 4. 全部写动作强校验 expected_revision
    let mut base_draft = PolicyDraft {
        name: format!("Custom for {}", core.current_user()),
        rules: vec![PolicyRule {
            id: "local-cache".to_owned(),
            field: RuleField::Path,
            action: RuleAction::Exclude,
            pattern: user_dir.join("cache").to_string_lossy().into_owned(),
            mode: CaptureMode::LiveOnly,
            priority: 100,
        }],
        sources: official_default_version().sources,
    };
    let conflict = core
        .save_capture_policy(99, base_draft.clone(), true)
        .unwrap_err();
    assert_eq!(conflict.kind(), ErrorKind::AlreadyExists);
    assert_eq!(revision_conflict_current(&conflict), Some(0));

    let s1 = core
        .save_capture_policy(0, base_draft.clone(), true)
        .unwrap();
    assert!(s1.persisted);
    assert_eq!(s1.revision, 1);
    assert_eq!(s1.active_version_id, "v1");
    assert_eq!(
        s1.last_healthy_version_id.as_deref(),
        Some(OFFICIAL_DEFAULT_ID)
    );
    assert!(policy_file.is_file());

    // 5. 脱敏导出剥离 user / workspace / 本机绝对路径
    let exported = core.export_portable_capture_policy(Some("v1")).unwrap();
    assert!(exported.redacted);
    assert_eq!(exported.schema_version, 1);
    assert!(!exported.portable_json.contains(core.current_user()));
    assert!(
        !exported
            .portable_json
            .contains(&dir.workspace().to_string_lossy().to_string())
    );
    assert!(exported.portable_json.contains("<local-path>"));

    // 6. 导入差异预览（零写盘）+ 拒绝保护覆盖 + apply:true 存为新版本
    let mut injected: serde_json::Value = serde_json::from_str(&exported.portable_json).unwrap();
    injected["rules"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "bad-raw",
            "field": "event",
            "action": "include",
            "pattern": "packet.raw",
            "mode": "detail",
            "priority": 500
        }));
    injected["sources"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "source": "strata.rescue",
            "mode": "detail",
            "aggregate_window_secs": 10,
            "flush_interval_secs": 300
        }));
    let injected_text = serde_json::to_string(&injected).unwrap();
    let preview_import = core
        .import_portable_capture_policy(&injected_text, false, None)
        .unwrap();
    assert!(!preview_import.applied);
    assert!(preview_import.store.is_none());
    assert_eq!(preview_import.diff.protected_overrides_rejected, 2);
    assert!(!preview_import.diff.scope_warnings.is_empty());
    assert_eq!(core.capture_policy().unwrap().revision, 1);

    // 超 12 KiB 导入被拒绝
    let oversized = " ".repeat(MAX_PORTABLE_JSON_BYTES + 1);
    assert_eq!(
        core.import_portable_capture_policy(&oversized, false, None)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidInput
    );

    // apply: true 校验 expected_revision 并存为新版本
    let import_conflict = core
        .import_portable_capture_policy(&injected_text, true, Some(0))
        .unwrap_err();
    assert_eq!(revision_conflict_current(&import_conflict), Some(1));
    let applied = core
        .import_portable_capture_policy(&injected_text, true, Some(1))
        .unwrap();
    assert!(applied.applied);
    let s2 = applied.store.unwrap();
    assert_eq!(s2.revision, 2);

    // 7. 激活、回退与恢复官方默认
    let s3 = core.activate_capture_policy(2, "v2").unwrap();
    assert_eq!(s3.active_version_id, "v2");
    assert_eq!(s3.last_healthy_version_id.as_deref(), Some("v1"));
    let s4 = core.rollback_capture_policy(3).unwrap();
    assert_eq!(s4.active_version_id, "v1");
    assert!(s4.last_healthy_version_id.is_none());
    assert_eq!(
        core.rollback_capture_policy(4).unwrap_err().kind(),
        ErrorKind::NotFound
    );
    let s5 = core.restore_official_capture_policy(4).unwrap();
    assert_eq!(s5.active_version_id, OFFICIAL_DEFAULT_ID);
    assert_eq!(s5.last_healthy_version_id.as_deref(), Some("v1"));

    // 8. MAX_VERSIONS = 16 满额淘汰（保留 official-default、active、last_healthy）
    let mut rev = s5.revision;
    let s_act = core.activate_capture_policy(rev, "v1").unwrap();
    rev = s_act.revision;
    let s_act2 = core.activate_capture_policy(rev, "v2").unwrap();
    rev = s_act2.revision;
    // 当前 active = v2, last_healthy = v1
    base_draft.rules.clear();
    for i in 0..18 {
        base_draft.name = format!("Ver {i}");
        let saved = core
            .save_capture_policy(rev, base_draft.clone(), false)
            .unwrap();
        rev = saved.revision;
        assert!(saved.versions.len() <= MAX_VERSIONS);
        assert!(saved.version(OFFICIAL_DEFAULT_ID).is_some());
        assert!(saved.version("v1").is_some());
        assert!(saved.version("v2").is_some());
    }

    // 9. 保险库锁定时全部读写与预览返回 vault::locked_error()
    core.enable_encryption("policy-vault-key", 0).unwrap();
    core.lock().unwrap();
    let locked_err = core.capture_policy().unwrap_err();
    assert_eq!(locked_err.kind(), ErrorKind::PermissionDenied);
    assert_eq!(locked_err.to_string(), "storage is locked");
    assert_eq!(
        core.preview_capture_policy(
            None,
            &PreviewSample::Preset {
                preset: PreviewPreset::SmallMix,
            },
        )
        .unwrap_err()
        .to_string(),
        "storage is locked"
    );
    assert_eq!(
        core.save_capture_policy(rev, base_draft.clone(), false)
            .unwrap_err()
            .to_string(),
        "storage is locked"
    );
    assert_eq!(
        core.export_portable_capture_policy(None)
            .unwrap_err()
            .to_string(),
        "storage is locked"
    );

    core.unlock("policy-vault-key").unwrap();
    assert_eq!(core.capture_policy().unwrap().revision, rev);

    // 10. 未知高 schema_version 拒绝读取与覆盖
    let future_payload = r#"{"schema_version":99,"future_field":true}"#;
    fs::write(&policy_file, future_payload).unwrap();
    let unsup_get = core.capture_policy().unwrap_err();
    assert!(is_unsupported_version(&unsup_get));
    let unsup_save = core.save_capture_policy(0, base_draft, false).unwrap_err();
    assert!(is_unsupported_version(&unsup_save));
    assert_eq!(fs::read_to_string(&policy_file).unwrap(), future_payload);
}
#[test]
fn exact_redelivery_checks_every_field_without_retaining_sensitive_values() {
    let dir = TestDir::new("conflict");
    let scope = CollectionScope {
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };
    let first = sample_fact(
        "strata.startup",
        3,
        "startup.changed",
        dir.chosen().join("entry.dat"),
    );
    let mut text = first.clone();
    text.full_text = Some("private-full-text".into());
    let mut args = first.clone();
    args.sensitive_args = Some("private-args".into());
    let mut empty = first.clone();
    empty.diff_preview = Some(String::new());
    let mut other_epoch = first.clone();
    other_epoch.epoch = "epoch-b".into();
    let mut other_host = first.clone();
    other_host.device = "another-host".into();
    let items = vec![
        first.clone(),
        text,
        args,
        empty,
        other_epoch,
        other_host,
        first,
    ];
    let len: u64 = items
        .iter()
        .map(|x| serde_json::to_vec(x).unwrap().len() as u64 + 1)
        .sum();
    let result = evaluate_pipeline(
        &official_default_version(),
        &scope,
        &PreviewSample::Custom { items },
    )
    .unwrap();
    let counts = &result.result.accounting;
    assert_eq!(counts.raw_bytes, len);
    assert_eq!(counts.key_conflicts, 3);
    assert_eq!(counts.duplicate_delivery, 1);
    assert_eq!(counts.distinct_changes, 3);
    let encoded = serde_json::to_string(&(
        &result.result,
        &result.summary_records,
        &result.aggregate_buckets,
    ))
    .unwrap();
    assert!(!encoded.contains("private-"));
}

#[test]
fn denied_provider_and_missing_network_scope_cannot_be_overridden() {
    let dir = TestDir::new("scope");
    let scope = CollectionScope {
        roots: vec![dir.chosen()],
        ..CollectionScope::default()
    };
    let mut net = sample_fact("strata.net", 1, "flow", PathBuf::new());
    net.iface = "Ethernet".to_owned();
    net.critical = true;
    let mut rescue = net.clone();
    rescue.provider = "Strata.Rescue".to_owned();
    rescue.iface.clear();
    let sample = PreviewSample::Custom {
        items: vec![net, rescue],
    };
    let result = evaluate_pipeline(&official_default_version(), &scope, &sample)
        .unwrap()
        .result;
    assert_eq!(result.accounting.protected_dropped, 2);
    assert_eq!(result.history_persisted_records, 0);
    let allowed = CollectionScope {
        interfaces: vec!["Ethernet".into()],
        ..scope
    };
    let result = evaluate_pipeline(&official_default_version(), &allowed, &sample)
        .unwrap()
        .result;
    assert_eq!(result.accounting.protected_dropped, 1);
    assert_eq!(result.history_persisted_records, 1);
}
