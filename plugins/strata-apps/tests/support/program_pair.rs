//! 软件与安全测试使用同一份真实进程程序，目录内外各有一份同名、独立的文件。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn compile_sample_app(dest_dir: &Path, stem: &str) -> PathBuf {
    fs::create_dir_all(dest_dir).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../strata-apps/tests/support/sample_app.rs");
    let exe = dest_dir.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new("rustc")
        .args(["--edition=2024", "-C", "debuginfo=0"])
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(exe.is_file());
    exe
}

pub(super) fn compile_pair(chosen: &Path, outside: &Path, stem: &str) -> (PathBuf, PathBuf) {
    let exe = compile_sample_app(chosen, stem);
    // Linux 在可执行文件仍被写打开时拒绝启动。并行测试中不要由宿主进程
    // 写入马上要执行的副本，让独立编译进程完成输出并退出后再启动。
    #[cfg(target_os = "linux")]
    let other = {
        use std::os::unix::fs::MetadataExt;
        let path = compile_sample_app(outside, stem);
        let a = fs::metadata(&exe).unwrap();
        let b = fs::metadata(&path).unwrap();
        assert_ne!((a.dev(), a.ino()), (b.dev(), b.ino()));
        path
    };
    #[cfg(not(target_os = "linux"))]
    let other = {
        let path = outside.join(exe.file_name().unwrap());
        fs::copy(&exe, &path).unwrap();
        path
    };
    assert_eq!(exe.file_name(), other.file_name());
    (exe, other)
}
