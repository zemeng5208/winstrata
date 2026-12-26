// Isolated GitHub desktop workspace for Plan 092 shared persistence & dependency view validation.
use std::{env, fs, path::PathBuf};
use winstrata_core::{CollectionScope, Core};
#[test]
#[ignore]
fn setup_saved_history() {
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let dir = PathBuf::from(env::var_os("RUNNER_TEMP").unwrap());
    #[cfg(windows)]
    let locator = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
    #[cfg(not(windows))]
    let locator = dir.join("scratch");
    assert!(!locator.join("WinStrata").exists());
    fs::create_dir_all(&locator).unwrap();
    let folder = dir.join("saved-history");
    let scope = dir.join("view-scope");
    fs::create_dir(&folder).unwrap();
    fs::create_dir(&scope).unwrap();
    let for_dependencies = env::var("TEST_ROUTE").as_deref() == Ok("dependencies");
    let mut core = Core::open_at(&locator, None).unwrap();
    core.choose_location(&folder, Some("en"), false).unwrap();
    core.opt_in(&[]).unwrap();
    core.set_collection_scope(CollectionScope {
        roots: vec![scope],
        watch_processes: for_dependencies,
        software: if for_dependencies {
            vec![String::from("view-probe")]
        } else {
            Vec::new()
        },
        ..Default::default()
    })
    .unwrap();
    core.build_baseline().unwrap();
}
