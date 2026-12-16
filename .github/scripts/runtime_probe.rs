
// Hosted diagnostic only. Include the hint in the real cold-start timing.
fn trace_local_runtime() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY, PrefetchVirtualMemory, UnmapViewOfFile, WIN32_MEMORY_RANGE_ENTRY};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let start = std::time::Instant::now();
    let Ok(root) = std::env::var("ProgramFiles(x86)") else { return };
    let path = Path::new(&root).join(r"Microsoft\EdgeWebView\Application");
    let Ok(dirs) = std::fs::read_dir(path) else { return };
    for version in dirs.flatten() {
        let file = version.path().join("msedge.dll");
        let Ok(input) = std::fs::File::open(&file) else { continue };
        let len = input.metadata().unwrap().len() as usize;
        let _ = writeln!(std::io::stderr(), "WVRUNTIME {len}");
        if std::env::var("WS_MODE").unwrap_or_default().starts_with("hint") && len < 400*1024*1024 && len > 0 {
            unsafe {
                let mapping = CreateFileMappingW(input.as_raw_handle(),std::ptr::null(),PAGE_READONLY,0,0,std::ptr::null());
                if mapping.is_null() { return; }
                let view = MapViewOfFile(mapping, FILE_MAP_READ,0,0,0);
                if !view.Value.is_null() {
                    let mut region = WIN32_MEMORY_RANGE_ENTRY {VirtualAddress: view.Value, NumberOfBytes: len};
                    let ok = PrefetchVirtualMemory(GetCurrentProcess(),1, &mut region,0);
                    let _ = writeln!(std::io::stderr(), "WVHINT {ok} {:?}", start.elapsed());
                    UnmapViewOfFile(view);
                }
                CloseHandle(mapping);
            }
        }
        break;
    }
}
