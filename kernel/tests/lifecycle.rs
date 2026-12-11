//! 单独的测试进程。只读当前进程的资源计数，不保存端点、进程名或报文。
use std::time::{Duration, Instant};
use winstrata_kernel::{Observer, capture};

#[cfg(target_os = "linux")]
fn handles() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

#[cfg(windows)]
fn handles() -> usize {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
    let mut count = 0;
    // SAFETY: 当前进程伪句柄无需关闭，输出在调用期间有效。
    assert_ne!(
        unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) },
        0
    );
    count as usize
}

fn sample() {
    let system = capture().unwrap();
    assert!(
        system
            .processes
            .iter()
            .any(|row| row.pid == std::process::id())
    );
    drop(system);
    let snapshot = Observer::open().collect(Duration::ZERO, 0).unwrap();
    assert!(snapshot.packets.is_empty());
}

#[test]
fn repeated_sampling_releases_process_and_network_handles() {
    // 先完成运行库和系统网络提供程序的一次性初始化。
    sample();
    sample();
    let baseline = handles();
    let mut last = baseline;
    for cycle in 1..=32 {
        let start = Instant::now();
        sample();
        last = handles();
        eprintln!(
            "cycle={cycle} elapsed_us={} handles={last} baseline={baseline}",
            start.elapsed().as_micros()
        );
    }
    assert!(last <= baseline, "handles grew from {baseline} to {last}");
}
