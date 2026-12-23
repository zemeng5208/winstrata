use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};
use winstrata_core::{CollectionScope, Core, PluginError, PluginHost};
const PLUGIN: &str = "strata.dependency";

struct TestDir(PathBuf);
impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = loop {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("ws-dep-{}-{serial}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test workspace: {e}"),
            }
        };
        for dir in ["locator", "workspace", "chosen"] {
            fs::create_dir(path.join(dir)).unwrap();
        }
        Self(path)
    }
    fn chosen(&self) -> PathBuf {
        self.0.join("chosen")
    }
    fn host(&self) -> (Core, PluginHost) {
        let mut core = Core::open_at(&self.0.join("locator"), None).unwrap();
        core.choose_location(&self.0.join("workspace"), None, true)
            .unwrap();
        core.skip_onboarding("plugins").unwrap();
        core.set_collection_scope(CollectionScope {
            roots: vec![self.chosen()],
            watch_processes: true,
            ..Default::default()
        })
        .unwrap();
        // 通过真实引导完成首次选择，之后才允许清空范围来撤销授权。
        for step in ["retention", "boot", "encryption", "mcp", "baseline"] {
            core.skip_onboarding(step).unwrap();
        }
        assert!(core.onboarding().unwrap().complete);
        let mut host = core.open_plugins(&runtime()).unwrap();
        let report = host.report(PLUGIN).unwrap();
        assert!(!report.enabled);
        assert_eq!(report.availability, "ready");
        assert_eq!(host.enable(PLUGIN).unwrap().phase, "running");
        (core, host)
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn runtime() -> PathBuf {
    let plugin = Path::new(env!("CARGO_BIN_EXE_winstrata-strata-dependency"));
    let host = plugin.with_file_name(format!("winstrata-runtime{}", std::env::consts::EXE_SUFFIX));
    // 单独构建本 crate 时以真实采集器定位安装目录；宿主仍通过标准 native 启动流程。
    if host.is_file() {
        host
    } else {
        plugin.to_owned()
    }
}

fn call(host: &mut PluginHost, v: Value) -> Result<Value, PluginError> {
    host.call(PLUGIN, "dependency.inspect", &v.to_string())
        .map(|s| serde_json::from_str(&s).unwrap())
}

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

struct Program(Child);
impl Drop for Program {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

fn build(dir: &Path) -> (PathBuf, PathBuf) {
    fs::create_dir(dir).unwrap();
    let support = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support");
    let library = dir.join(format!(
        "{}ws_dependency_sample{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    ));
    let program = dir.join(format!("observed{}", std::env::consts::EXE_SUFFIX));
    let run = |source: &str, args: &[&str]| {
        let out = Command::new("rustc")
            .args(["--edition=2024", "-C", "prefer-dynamic", "-C", "rpath"])
            .arg(support.join(source))
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(
        "shared.rs",
        &[
            "--crate-type=dylib",
            "--crate-name=ws_dependency_sample",
            "--out-dir",
            dir.to_str().unwrap(),
        ],
    );
    run(
        "program.rs",
        &[
            "--extern",
            &format!("ws_dependency_sample={}", library.display()),
            "-o",
            program.to_str().unwrap(),
        ],
    );
    assert!(library.is_file() && program.is_file());
    (program, library)
}

fn launch(program: &Path) -> Program {
    let mut child = Program(
        Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut pid = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut pid)
        .unwrap();
    assert_eq!(pid.trim(), child.0.id().to_string());
    child
}

fn trace(paths: &[PathBuf]) -> Value {
    json!({"op":"trace","paths":paths})
}

fn page(paths: &[PathBuf], result: &Value, offset: usize) -> Value {
    json!({"op":"page","paths":paths,"sample":result["sample"],"offset":offset})
}

fn read_all(host: &mut PluginHost, paths: &[PathBuf]) -> Vec<Value> {
    let first = call(host, trace(paths)).unwrap();
    let mut reply = first.clone();
    let mut rows = Vec::new();
    loop {
        assert_eq!(reply["sample"], first["sample"]);
        assert!(reply.to_string().len() <= 1024);
        for path in paths {
            assert!(
                !reply.to_string().contains(
                    path.parent()
                        .unwrap()
                        .file_name()
                        .unwrap()
                        .to_str()
                        .unwrap()
                )
            );
        }
        rows.extend(reply["rows"].as_array().unwrap().iter().cloned());
        let Some(next) = reply["next"].as_u64() else {
            break;
        };
        assert_eq!(next as usize, rows.len());
        assert!(next > 0 && next < 512);
        reply = call(host, page(paths, &first, rows.len())).unwrap();
    }
    assert_eq!(first["total"], rows.len());
    rows
}

#[test]
fn shared_graph_follows_the_process_sample_and_rechecks_access_on_every_page() {
    const PROCESS: &str = "strata.process";
    let temp = TestDir::new();
    let (one, lib) = build(&temp.chosen().join("first-private"));
    let (two, _) = build(&temp.chosen().join("second-private"));
    let (other, _) = build(&temp.0.join("not-chosen"));
    let (a, b, outside) = (launch(&one), launch(&two), launch(&other));
    let paths = [one, two];
    let (mut core, mut host) = temp.host();
    let mut scope = core.onboarding().unwrap().scope;
    scope.software = vec!["observed".into()];
    scope.processes = vec![paths[0].file_name().unwrap().to_str().unwrap().to_owned()];
    for n in 0..30 {
        scope.processes.push(format!("分帧传输时仍需核对实际进程名称-{n:02}"));
    }
    core.set_collection_scope(scope.clone()).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    host.set_collection_scope(scope.clone()).unwrap();
    let provision = host.monitor_candidate(PROCESS).unwrap();
    host.set_monitor_enabled(&provision, true).unwrap();
    let source = host.start_activity_view(PROCESS).unwrap().pid.unwrap();
    let consumer = host.monitor_candidate(PLUGIN).unwrap().pid.unwrap();
    assert!(host.call(PROCESS, "process.observe", "activity-v1/modules").is_err());
    assert!(host.call(PLUGIN, "dependency.inspect", "modules-v1/forged").is_err());
    assert!(call(&mut host, json!({"op":"shared","paths":paths})).is_err());
    assert!(call(&mut host, json!({"op":"prepare","selection":{
        "caller":PLUGIN, "paths":paths, "siblings":true
    }})).is_err());
    let read = |host: &mut PluginHost, request: Value| {
        host.shared_dependencies(source, consumer, &request.to_string()).map(|s| {
            assert!(s.len() <= 1024 && !s.contains("first-private") && !s.contains("not-chosen"));
            serde_json::from_str::<Value>(&s).unwrap()
        })
    };
    let listed = host.dependency_programs(source, consumer).unwrap();
    assert_eq!(listed.paths.len(), 2);
    assert!(listed.paths.iter().all(|p| !p.contains("not-chosen")));
    assert_eq!(listed.source_pid, source);
    assert_eq!(listed.dependency_pid, consumer);
    let query = trace(&paths);
    assert!(host.shared_dependencies(consumer, source, &query.to_string()).is_err());
    assert!(read(&mut host, trace(&[other])).is_err());
    let first = read(&mut host, query.clone()).unwrap();
    let seq = |v: &Value| v["processSequence"].as_str().unwrap().parse::<u64>().unwrap();
    assert!(seq(&first) > listed.sequence.parse::<u64>().unwrap() && first["next"].as_u64().is_some());
    let mut result = first.clone();
    let mut rows = Vec::new();
    loop {
        assert_eq!(result["sample"], first["sample"]);
        assert_eq!(result["sampledNs"], first["sampledNs"]);
        assert_eq!(seq(&result), seq(&first));
        rows.extend(result["rows"].as_array().unwrap().iter().cloned());
        let Some(next) = result["next"].as_u64() else { break };
        assert_eq!(next as usize, rows.len());
        assert!(next < 512);
        result = read(&mut host, page(&paths, &first, rows.len())).unwrap();
    }
    assert_eq!(first["total"], rows.len());
    let has = |pid: u32| rows.iter().any(|r| r["kind"] == "process" && r["pid"] == pid);
    assert!(has(a.0.id()) && has(b.0.id()) && !has(outside.0.id()));
    let name = lib.file_name().unwrap().to_str().unwrap();
    assert_eq!(rows.iter().filter(|r| r["kind"] == "module" && r["name"] == name
        && r["shared"] == false && r["nameCollision"] == true).count(), 2);
    assert!(rows.iter().any(|r| r["kind"] == "module" && r["shared"] == true));
    drop(a);
    let newer = read(&mut host, query.clone()).unwrap();
    assert!(seq(&newer) > seq(&first));
    assert!(read(&mut host, page(&paths, &first, 0)).is_err());
    host.release_shared_dependencies(source, consumer, first["sample"].as_str().unwrap()).unwrap();
    assert_eq!(read(&mut host, page(&paths, &newer, 0)).unwrap(), newer);
    host.release_shared_dependencies(source, consumer, newer["sample"].as_str().unwrap()).unwrap();
    assert!(read(&mut host, page(&paths, &newer, 0)).is_err());
    // 切换选择后迟到的旧续页不能释放新图，即使旧路径与当前选择不同。
    let narrowed = read(&mut host, trace(&paths[1..])).unwrap();
    assert_eq!(read(&mut host, page(&paths, &newer, 0)).unwrap_err().code(), "missing");
    assert_eq!(read(&mut host, page(&paths[1..], &narrowed, 0)).unwrap(), narrowed);
    let before_pause = read(&mut host, query.clone()).unwrap();
    host.pause(PROCESS).unwrap();
    assert!(read(&mut host, query.clone()).is_err());
    host.resume(PROCESS).unwrap();
    assert!(read(&mut host, page(&paths, &before_pause, 0)).is_err());
    let before_scope = read(&mut host, query.clone()).unwrap();
    let mut restricted = scope.clone();
    restricted.software = vec!["another".into()];
    core.set_collection_scope(restricted.clone()).unwrap();
    assert!(read(&mut host, page(&paths, &before_scope, 0)).is_err());
    host.set_collection_scope(restricted).unwrap();
    assert!(read(&mut host, query.clone()).is_err());
    core.set_collection_scope(scope.clone()).unwrap();
    host.set_collection_scope(scope).unwrap();
    assert!(read(&mut host, page(&paths, &before_scope, 0)).is_err());
    let before_opt_out = read(&mut host, query.clone()).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into(), "strata.apps".into()]).unwrap();
    assert_eq!(read(&mut host, page(&paths, &before_opt_out, 0)).unwrap(), before_opt_out);
    core.opt_in(&[PROCESS.into()]).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    assert!(read(&mut host, page(&paths, &before_opt_out, 0)).is_err(),
        "reselecting a provider revived an earlier graph");
    let before_revoke = read(&mut host, query.clone()).unwrap();
    host.revoke(PLUGIN, "history.read").unwrap();
    assert!(read(&mut host, page(&paths, &before_revoke, 0)).is_err());
    assert!(read(&mut host, query).is_err());
}

#[test]
fn concurrent_program_lists_and_graphs_keep_independent_readers() {
    use std::sync::Arc;

    const PROCESS: &str = "strata.process";
    let temp = TestDir::new();
    let (one, _) = build(&temp.chosen().join("reader-one"));
    let (two, _) = build(&temp.chosen().join("reader-two"));
    let (a, b) = (launch(&one), launch(&two));
    let paths = [one, two];
    let (mut core, mut host) = temp.host();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    let scope = core.onboarding().unwrap().scope;
    host.set_collection_scope(scope.clone()).unwrap();
    let provision = host.monitor_candidate(PROCESS).unwrap();
    host.set_monitor_enabled(&provision, true).unwrap();
    let source = host.start_activity_view(PROCESS).unwrap().pid.unwrap();
    let consumer = host.monitor_candidate(PLUGIN).unwrap().pid.unwrap();
    let intake = host.activity_requests();
    let programs = || intake.register_programs(source, consumer).unwrap();
    let trace_request = trace(&paths).to_string();
    let graph = || intake.register_dependencies(source, consumer, &trace_request).unwrap();
    let first_page = |host: &mut PluginHost, ticket| {
        let result = host.deliver_dependencies(ticket).unwrap();
        serde_json::from_str::<Value>(&result).unwrap()
    };
    let release = |host: &mut PluginHost, first: &Value| {
        host.release_dependency_reader(source, consumer, first["sample"].as_str().unwrap(),
            first["reader"].as_u64().map(|r| r as u8)).unwrap();
    };
    let read = |host: &mut PluginHost, first: &Value, offset: usize| {
        let mut request = page(&paths, first, offset);
        if let Some(id) = first.get("reader") { request["reader"] = id.clone(); }
        host.shared_dependencies(source, consumer, &request.to_string())
            .map(|data| serde_json::from_str::<Value>(&data).unwrap())
    };

    assert!(intake.register_dependencies(source, consumer, r#"{"op":"page"}"#).is_err());
    assert!(intake.register_dependencies(source, consumer, r#"{"op":"trace","paths":[]}"#).is_err());
    assert!(intake.register_dependencies(source, consumer, &"x".repeat(1025)).is_err());
    assert!(host.deliver_dependencies(programs()).is_err());
    assert!(host.deliver_programs(graph()).is_err());
    let full = (0..8).map(|_| (graph(), programs())).collect::<Vec<_>>();
    assert!(matches!(intake.register(source, consumer), Err(e) if e.code() == "resource_limit"));
    drop(full);
    let (one, two, cancelled) = (programs(), programs(), programs());
    drop(cancelled);
    let p = host.deliver_programs(one).unwrap();
    let next = programs();
    assert_eq!(p.requests, 2);
    assert_eq!(p.paths.len(), 2);
    let same = host.deliver_programs(two).unwrap();
    assert!(Arc::ptr_eq(&p, &same));
    let later = host.deliver_programs(next).unwrap();
    assert_eq!(later.requests, 1);
    assert!(later.sequence.parse::<u64>().unwrap() > p.sequence.parse::<u64>().unwrap());

    let (one, two, three, cancelled) = (graph(), graph(), graph(), graph());
    drop(cancelled);
    let first = first_page(&mut host, one);
    assert_eq!(first["requests"], 3);
    assert_eq!(first["reader"], 1);
    assert!(first["next"].as_u64().is_some());
    release(&mut host, &first);
    // 第一位读者已离开，尚未领取的读者仍有原来的图。重复取消不能影响他人。
    let second = first_page(&mut host, two);
    let third = first_page(&mut host, three);
    assert_eq!(second["reader"], 2);
    assert_eq!(third["reader"], 3);
    for field in ["sample", "processSequence", "sampledNs", "rows", "next", "requests"] {
        assert_eq!(first[field], second[field]);
        assert_eq!(second[field], third[field]);
    }
    release(&mut host, &first);
    assert_eq!(read(&mut host, &first, 0).unwrap_err().code(), "missing");
    let mut forged = first.clone();
    forged["reader"] = json!(4);
    assert_eq!(read(&mut host, &forged, 0).unwrap_err().code(), "missing");
    let raw = page(&paths, &first, 0).to_string();
    assert_eq!(host.shared_dependencies(source, consumer, &raw).unwrap_err().code(), "missing");
    host.release_shared_dependencies(source, consumer, first["sample"].as_str().unwrap()).unwrap();
    let next = second["next"].as_u64().unwrap() as usize;
    let continued = read(&mut host, &second, next).unwrap();
    assert_eq!(continued["reader"], 2);
    assert_eq!(read(&mut host, &third, 0).unwrap(), third);
    release(&mut host, &second);
    assert!(read(&mut host, &second, next).is_err());
    let mut result = third.clone();
    let mut rows = Vec::new();
    loop {
        assert_eq!(result["reader"], 3);
        assert_eq!(result["sample"], first["sample"]);
        rows.extend(result["rows"].as_array().unwrap().iter().cloned());
        let Some(next) = result["next"].as_u64() else { break };
        assert_eq!(next as usize, rows.len());
        result = read(&mut host, &third, rows.len()).unwrap();
    }
    assert_eq!(rows.len() as u64, first["total"]);
    for child in [&a, &b] {
        assert!(rows.iter().any(|r| r["kind"] == "process" && r["pid"] == child.0.id()));
    }
    release(&mut host, &third);
    assert!(read(&mut host, &third, 0).is_err());

    // 重新选择、迟到登记和权限代次变化都不能复用前次结果。
    let reverse = trace(&[paths[1].clone(), paths[0].clone()]).to_string();
    let reverse = intake.register_dependencies(source, consumer, &reverse).unwrap();
    let (newer, pending) = (graph(), graph());
    let before = first_page(&mut host, newer);
    let after = first_page(&mut host, reverse);
    assert!(after.get("reader").is_none());
    assert_ne!(after["sample"], before["sample"]);
    assert_ne!(after["processSequence"], before["processSequence"]);
    assert_eq!(host.deliver_dependencies(pending).unwrap_err().code(), "missing");
    release(&mut host, &before);
    release(&mut host, &after);

    let (one, last) = (graph(), graph());
    let old = first_page(&mut host, one);
    release(&mut host, &old);
    drop(last);
    host.reap_activity_providers().unwrap();
    assert!(read(&mut host, &old, 0).is_err());

    let (a_read, b_read) = (graph(), graph());
    let a_page = first_page(&mut host, a_read);
    let b_page = first_page(&mut host, b_read);
    assert_eq!(read(&mut host, &a_page, 512).unwrap_err().code(), "invalid_input");
    assert_eq!(read(&mut host, &b_page, 0).expect("one invalid page removed the other reader"), b_page);
    release(&mut host, &a_page);
    release(&mut host, &b_page);

    let (active, pending, pick) = (graph(), graph(), programs());
    let old = first_page(&mut host, active);
    host.pause(PLUGIN).unwrap();
    host.resume(PLUGIN).unwrap();
    assert!(host.deliver_dependencies(pending).is_err());
    assert!(host.deliver_programs(pick).is_err());
    assert!(read(&mut host, &old, 0).is_err());
    let (active, pending, pick) = (graph(), graph(), programs());
    let published = first_page(&mut host, active);
    core.opt_in(&[PROCESS.into()]).unwrap();
    core.opt_in(&[PROCESS.into(), PLUGIN.into()]).unwrap();
    assert!(host.deliver_dependencies(pending).is_err());
    assert!(host.deliver_programs(pick).is_err());
    let revoked = read(&mut host, &published, 0);
    assert!(revoked.is_err(), "reselecting a provider revived the released reader");
    let (pending, pick) = (graph(), programs());
    host.revoke(PLUGIN, "history.read").unwrap();
    let denied = graph();
    host.grant(PLUGIN, "history.read").unwrap();
    assert!(host.deliver_dependencies(pending).is_err());
    assert!(host.deliver_dependencies(denied).is_err());
    assert!(host.deliver_programs(pick).is_err());
    let pending = graph();
    drop(core);
    assert!(host.deliver_dependencies(pending).is_err());
    assert!(intake.register_programs(source, consumer).is_err());
}

#[test]
fn real_programs_keep_distinct_private_libraries_and_share_the_platform_runtime() {
    let temp = TestDir::new();
    let (first, lib1) = build(&temp.chosen().join("private-one"));
    let (second, lib2) = build(&temp.chosen().join("private-two"));
    let paths = [first, second];
    let a = launch(&paths[0]);
    let b = launch(&paths[1]);
    let (_core, mut host) = temp.host();
    let rows = read_all(&mut host, &paths);
    let library_name = lib1.file_name().unwrap().to_str().unwrap();
    let private: Vec<_> = rows
        .iter()
        .filter(|r| r["kind"] == "module" && r["name"] == library_name)
        .collect();
    assert_eq!(private.len(), 2, "{rows:?}");
    assert_ne!(private[0]["id"], private[1]["id"]);
    assert!(private.iter().all(|r| r["shared"] == false
        && r["nameCollision"] == true
        && r["localFile"] == "present"));
    assert!(
        rows.iter()
            .any(|r| r["kind"] == "module" && r["shared"] == true && r["runtimeHint"].is_string())
    );
    for (app, process) in [&a, &b].into_iter().enumerate() {
        let owner = rows
            .iter()
            .find(|r| r["kind"] == "process" && r["pid"] == process.0.id())
            .unwrap();
        assert_eq!(owner["app"], app);
        assert!(owner["startedNs"].is_string());
        let lib = private.iter().find(|r| r["users"] == json!([app])).unwrap();
        assert_eq!(lib["processes"], json!([owner["id"]]));
        assert!(
            rows.iter()
                .any(|r| r["kind"] == "image" && r["app"] == app && r["nameCollision"] == true)
        );
    }
    drop(a);
    drop(b);
    fs::remove_file(lib1).unwrap();
    let after = read_all(&mut host, &paths);
    assert!(after.iter().any(|r| r["kind"] == "prior_mapping"
        && r["app"] == 0
        && r["localFile"] == "missing"
        && r["remnantCandidate"] == false));
    assert!(after.iter().any(|r| r["kind"] == "prior_mapping"
        && r["app"] == 1
        && r["localFile"] == "present"
        && r["stillObserved"] == false));
    assert!(lib2.is_file());
    host.disable(PLUGIN).unwrap();
    assert!(!host.report(PLUGIN).unwrap().enabled);
}

#[test]
fn multi_program_trace_remains_pageable_near_the_request_limit() {
    let temp = TestDir::new();
    let root = fs::canonicalize(temp.chosen()).unwrap();
    #[cfg(windows)]
    let root = PathBuf::from(root.to_str().unwrap().trim_start_matches(r"\\?\"));
    let (program, _) = build(&root.join("installed"));
    let running = launch(&program);
    let (mut core, mut host) = temp.host();
    // 用展开后的实际目录授权。本例只测字节边界，短路径另由双程序测试覆盖。
    core.set_collection_scope(CollectionScope {
        roots: vec![root.clone()],
        watch_processes: true,
        ..Default::default()
    })
    .unwrap();
    let mut paths = vec![program.clone()];
    for n in 0..4 {
        paths.push(root.join(format!("app-{n}{}", std::env::consts::EXE_SUFFIX)));
    }
    // 实际文件名填充到接近协议上限，包含中文且每个文件名低于平台限制。
    while paths.len() > 3 && trace(&paths).to_string().len() + paths.len() > 942 {
        paths.pop();
    }
    let initial = trace(&paths).to_string().len();
    assert!(
        initial + paths.len() <= 942,
        "test directory exceeds the input budget"
    );
    let mut padding = 942 - initial;
    for n in 1..paths.len() {
        let bytes = padding / (paths.len() - n);
        let name = format!(
            "app-{n}-{}{}{}",
            "库".repeat((bytes - 1) / 3),
            "x".repeat((bytes - 1) % 3),
            std::env::consts::EXE_SUFFIX
        );
        paths[n] = root.join(name);
        fs::copy(&program, &paths[n]).unwrap();
        padding -= bytes;
    }
    let request = trace(&paths);
    assert_eq!(request.to_string().len(), 942);
    let first = call(&mut host, request).unwrap();
    let offset = first["next"].as_u64().unwrap() as usize;
    let next = page(&paths, &first, offset);
    assert!(next.to_string().len() <= 1024);
    let second = call(&mut host, next).unwrap();
    assert_eq!(second["sample"], first["sample"]);
    let rows = read_all(&mut host, &paths);
    assert_eq!(
        rows.iter().filter(|r| r["kind"] == "image").count(),
        paths.len()
    );
    let current = call(&mut host, trace(&paths)).unwrap();
    paths.swap(1, 2);
    assert_eq!(
        call(&mut host, page(&paths, &current, 0))
            .unwrap_err()
            .code(),
        "missing"
    );
    drop(running);
}

#[test]
fn scope_authorization_and_pages_are_bound_to_the_same_live_session() {
    let temp = TestDir::new();
    let path = temp.chosen().join("selected.bin");
    let outside = temp.0.join("unselected.bin");
    fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
    fs::write(&outside, b"not selected").unwrap();
    let paths = [path.clone()];
    let (mut core, mut host) = temp.host();
    for invalid in [
        json!({"op":"trace","paths":[]}),
        trace(&[path.clone(), path.clone()]),
        json!({"op":"trace","paths":paths,"caller":"strata.trust"}),
        json!({"op":"forget"}),
    ] {
        assert_eq!(
            call(&mut host, invalid).unwrap_err().code(),
            "invalid_input"
        );
    }
    assert_eq!(
        call(&mut host, trace(&[outside])).unwrap_err().code(),
        "permission_denied"
    );
    let scope = CollectionScope {
        roots: vec![temp.chosen()],
        watch_processes: true,
        ..Default::default()
    };
    let narrow = CollectionScope {
        processes: vec!["another.bin".into()],
        ..scope.clone()
    };
    core.set_collection_scope(narrow.clone()).unwrap();
    assert_eq!(
        call(&mut host, trace(&paths)).unwrap_err().code(),
        "permission_denied"
    );
    core.set_collection_scope(scope.clone()).unwrap();
    let first = call(&mut host, trace(&paths)).unwrap();
    assert_eq!(first["rows"][0]["observed"], 0);
    let old = page(&paths, &first, 0);
    assert_eq!(
        call(&mut host, page(&paths, &first, 999))
            .unwrap_err()
            .code(),
        "invalid_input"
    );
    let different = temp.chosen().join("other.bin");
    fs::write(&different, b"other").unwrap();
    let changed = [different.clone()];
    let other = call(&mut host, trace(&changed)).unwrap();
    // 旧路径仍在时和已经消失时，都只能拒绝旧页，不能清掉当前结果。
    assert_eq!(call(&mut host, old.clone()).unwrap_err().code(), "missing");
    assert_eq!(call(&mut host, page(&changed, &other, 0)).unwrap(), other);
    fs::remove_file(&different).unwrap();
    let fresh = call(&mut host, trace(&paths)).unwrap();
    assert_eq!(call(&mut host, page(&changed, &other, 0)).unwrap_err().code(), "missing");
    assert_ne!(first["sample"], fresh["sample"]);
    assert_eq!(call(&mut host, old).unwrap_err().code(), "missing");
    let cursor = page(&paths, &fresh, 0);
    assert_eq!(
        call(&mut host, cursor.clone()).unwrap()["sample"],
        fresh["sample"]
    );
    host.pause(PLUGIN).unwrap();
    assert_eq!(call(&mut host, trace(&paths)).unwrap_err().code(), "paused");
    host.resume(PLUGIN).unwrap();
    assert_eq!(call(&mut host, cursor).unwrap_err().code(), "missing");
    let active = call(&mut host, trace(&paths)).unwrap();
    host.revoke(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(&mut host, trace(&paths)).unwrap_err().code(),
        "permission_denied"
    );
    host.grant(PLUGIN, "history.read").unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &active, 0))
            .unwrap_err()
            .code(),
        "missing"
    );
    let active = call(&mut host, trace(&paths)).unwrap();
    core.set_collection_scope(narrow.clone()).unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &active, 0))
            .unwrap_err()
            .code(),
        "permission_denied"
    );
    core.set_collection_scope(scope.clone()).unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &active, 0))
            .unwrap_err()
            .code(),
        "missing"
    );
    host.set_collection_scope(narrow).unwrap();
    assert_eq!(
        call(&mut host, trace(&paths)).unwrap_err().code(),
        "permission_denied"
    );
    host.set_collection_scope(scope).unwrap();
    assert!(call(&mut host, trace(&paths)).is_ok());
}

#[test]
fn encryption_lock_prevents_page_reuse() {
    let temp = TestDir::new();
    let path = temp.chosen().join("program");
    fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
    let paths = [path];
    let (mut core, mut old) = temp.host();
    let password = "dependency-test-password";
    core.enable_encryption(password, 0).unwrap();
    assert_eq!(call(&mut old, trace(&paths)).unwrap_err().code(), "locked");
    drop(old);
    let mut host = core.open_plugins(&runtime()).unwrap();
    host.start(PLUGIN).unwrap();
    let sample = call(&mut host, trace(&paths)).unwrap();
    core.lock().unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &sample, 0))
            .unwrap_err()
            .code(),
        "locked"
    );
    core.unlock(password).unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &sample, 0))
            .unwrap_err()
            .code(),
        "missing"
    );
    assert!(call(&mut host, trace(&paths)).is_ok());
}

#[test]
fn replacing_a_selected_image_invalidates_its_cached_page() {
    let temp = TestDir::new();
    let selected = temp.chosen().join("selected.bin");
    fs::copy(std::env::current_exe().unwrap(), &selected).unwrap();
    let paths = [selected.clone()];
    let (_core, mut host) = temp.host();
    let first = call(&mut host, trace(&paths)).unwrap();
    fs::rename(&selected, temp.chosen().join("old.bin")).unwrap();
    fs::copy(std::env::current_exe().unwrap(), &selected).unwrap();
    assert_eq!(
        call(&mut host, page(&paths, &first, 0)).unwrap_err().code(),
        "missing"
    );
    assert!(call(&mut host, trace(&paths)).is_ok());
}

#[test]
fn a_missing_image_ends_the_sample_even_if_the_same_file_is_restored() {
    let temp = TestDir::new();
    let selected = temp.chosen().join("selected.bin");
    let away = temp.chosen().join("moved.bin");
    fs::copy(std::env::current_exe().unwrap(), &selected).unwrap();
    let paths = [selected.clone()];
    let (_core, mut host) = temp.host();
    let first = call(&mut host, trace(&paths)).unwrap();
    let cursor = page(&paths, &first, 0);
    fs::rename(&selected, &away).unwrap();
    assert_eq!(
        call(&mut host, cursor.clone()).unwrap_err().code(),
        "missing"
    );
    fs::rename(&away, &selected).unwrap();
    assert_eq!(call(&mut host, cursor).unwrap_err().code(), "missing");
    assert_ne!(
        call(&mut host, trace(&paths)).unwrap()["sample"],
        first["sample"]
    );
}
