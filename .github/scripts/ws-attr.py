from pathlib import Path
import sys
root=Path(sys.argv[1])
file = root / "measure_fullgui.py"
s = file.read_text(encoding="utf-8")
a, b = "    exclude_pids = {self_pid}", "    meter_pid = int(meta['meter_pid'])\n    assert meter_pid not in extra_known_pids and meter_pid != host_pid\n    exclude_pids = {self_pid,meter_pid}\n    def ticks():\n        t = ctypes.c_longlong()\n        if not ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(t)):\n            raise OSError(\"QPC unavailable\")\n        return t.value\n    def footprint():\n        return [scan_directory(root)['total_bytes'] for root in (data_dir,webview_profile_dir)]"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "    machine0 = psutil.disk_io_counters()", "    size0 = footprint()\n    meter0 = query_process_counters(meter_pid)\n    machine0 = psutil.disk_io_counters()\n    mark0 = ticks()"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "    machine1 = psutil.disk_io_counters()", "    mark1 = ticks()\n    machine1 = psutil.disk_io_counters()\n    elapsed = time.monotonic()-start_mono\n    meter1 = query_process_counters(meter_pid)\n    size1 = footprint()\n    print('WS_25_QPC',mark0,mark1,flush=True)\n    print('WS_FOOTPRINT',json.dumps(dict(initial=size0,final=size1,delta=[y-x for x,y in zip(size0,size1)],\n          meter_cpu_s=meter1[\"cpu_s\"]-meter0[\"cpu_s\"],meter_rss=meter1[\"rss_bytes\"])),flush=True)"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "samples=len(series), seconds=time.monotonic()-start_mono", "samples=len(series), seconds=elapsed"
assert s.count(a)==1, a
s = s.replace(a,b)
assert s.count("    assert len(extra_known_pids) == 22 and len(meta[\"in_process_plugins\"]) == 3")==1
s=s.replace("    assert len(extra_known_pids) == 22 and len(meta[\"in_process_plugins\"]) == 3","    assert len(extra_known_pids) == 22 and len(meta[\"in_process_plugins\"]) == 3\n    kernel32.GetExitCodeProcess.argtypes=[wintypes.HANDLE,ctypes.POINTER(wintypes.DWORD)]\n    kernel32.GetExitCodeProcess.restype=wintypes.BOOL\n    kernel32.WaitForSingleObject.argtypes=[wintypes.HANDLE,wintypes.DWORD]\n    kernel32.WaitForSingleObject.restype=wintypes.DWORD\n    watched = {p:kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x100000,False,p) for p in extra_known_pids}\n    labels = {pid:plugin for plugin,pid in plugin_pids_map.items()}\n    labels[int(meta['isolated_idle_pid'])]=\"strata.rescue\"\n    def state_of(pid):\n        h=watched[pid]\n        result=wintypes.DWORD()\n        ok=h and kernel32.GetExitCodeProcess(h,ctypes.byref(result))\n        return [labels[pid],pid,kernel32.WaitForSingleObject(h,0) if h else None, result.value if ok else None]\n    print(\"WS_STARTED\",json.dumps([state_of(p) for p in sorted(watched)]),flush=True)\n    assert all(watched.values())\n")
assert s.count("        assert extra_known_pids.issubset(procs), \"one or more plugin processes disappeared\"")==1
s=s.replace("        assert extra_known_pids.issubset(procs), \"one or more plugin processes disappeared\"","        if sec%120==0:\n            print(\"WS_PROGRESS\",sec,len(procs),sum(1 for p,h in watched.items() if kernel32.WaitForSingleObject(h,0)==258),flush=True)\n        missing=extra_known_pids.difference(procs)\n        if missing:\n            current=snapshot_processes()\n            print(\"WS_EXIT_CHECK\",sec, len(procs),len(current),json.dumps([[state_of(p),p in current] for p in sorted(missing)]),flush=True)\n        assert extra_known_pids.issubset(procs), \"one or more plugin processes disappeared\"\n        if sec == duration_s:\n            print(\"WS_FINISHED\",sec,json.dumps([state_of(p) for p in sorted(watched)]),flush=True)\n            assert all(kernel32.WaitForSingleObject(h,0)==258 for h in watched.values())\n            for h in watched.values():\n                kernel32.CloseHandle(h)\n")
file.write_text(s,encoding="utf-8")
file = root / "pr093_fullgui_bench.rs"
s = file.read_text(encoding="utf-8")
a, b = "    let host_pid = std::process::id();", "    use std::io::{BufRead, BufReader};\n    use std::process::Stdio;\n    let host_pid = std::process::id();\n    let mut meter=Command::new(std::env::var_os(\"WS_METER\").expect(\"fixture meter\"))\n        .arg(\"fixture\").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect(\"file counters\");\n    let mut output=BufReader::new(meter.stdout.take().unwrap());\n    let mut meter_in=meter.stdin.take().unwrap();\n    fn wait_for(m:&mut impl BufRead, want:&str){\n        let mut msg=String::new();m.read_line(&mut msg).unwrap();\n        assert_eq!(msg.trim(),want);\n    }\n    wait_for(&mut output, \"READY\");"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "        \"host_pid\": host_pid,", "        \"host_pid\": host_pid,\n        \"meter_pid\":meter.id(),"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "    let observe_status = Command::new(\"python\")", "    writeln!(meter_in,\"observe\").unwrap();\n    wait_for(&mut output, \"OBSERVING\");\n    let observed = Command::new(\"python\")"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "        .status()\n        .expect(\"failed executing measure_fullgui.py --mode observe\");", "        .stderr(Stdio::inherit()).output()\n        .expect(\"failed executing measure_fullgui.py --mode observe\");\n    let observe_status=observed.status;\n    let stdout=String::from_utf8(observed.stdout).expect(\"observer log\");\n    print!(\"{stdout}\");\n    let bounds=stdout.lines().find_map(|l|l.strip_prefix(\"WS_25_QPC \")).expect(\"measurement timestamps\");\n    writeln!(meter_in,\"exit {bounds}\").unwrap();\n    wait_for(&mut output, \"DRAINING\");"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "    drop(bridge);\n\n    // Finalize report", "    drop(bridge);\n    writeln!(meter_in,\"done\").unwrap();\n    drop(meter_in);\n    let mut counts=String::new();\n    output.read_to_string(&mut counts).unwrap();\n    print!(\"{counts}\");\n    let meter_status=meter.wait().unwrap();\n\n    // Finalize report"
assert s.count(a)==1, a
s = s.replace(a,b)
a, b = "    assert!(\n        observe_status.success(),", "    assert!(meter_status.success(),\"file meter failed {meter_status}\");\n    assert!(\n        observe_status.success(),"
assert s.count(a)==1, a
s = s.replace(a,b)
file.write_text(s,encoding="utf-8")
