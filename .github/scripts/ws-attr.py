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
assert s.count("def run_observe(")==1, "def run_observe("
s=s.replace("def run_observe(","def ws_directory_state(base):\n    import os,stat\n    out={}\n    bad=0\n    def walk_failed(exc):\n        nonlocal bad\n        bad+=1\n        print('WS_SCAN_ERROR walk',getattr(exc,'winerror',None),flush=True)\n    if not base.exists():\n        return out,0\n    for root,subdirs,names in os.walk(base,followlinks=False,onerror=walk_failed):\n        for name in names:\n            try:\n                p=Path(root)/name\n                a=p.stat(follow_symlinks=False)\n                if not stat.S_ISREG(a.st_mode) or not a.st_ino or (a.st_file_attributes&0x400):\n                    bad+=1\n                    continue\n                key=(a.st_dev,a.st_ino)\n                if key in out:\n                    bad+=1\n                out[key]=(a.st_size,a.st_mtime_ns,str(p))\n            except OSError as ex:\n                print('WS_SCAN_ERROR stat',getattr(ex,'winerror',None),flush=True)\n                bad+=1\n    return out,bad\n\nclass WsProgress:\n    def __init__(self,base):\n        self.base=base\n        self.files,self.bad=ws_directory_state(base)\n        self.initial=sum(a[0] for a in self.files.values())\n        self.plus=self.minus=self.created=self.removed=self.grow=self.shrink=self.moved=self.rewrite=0\n        self.rewrite_files=0\n        self.observations=1\n        self.retries=0\n    def tick(self):\n        after,errors=ws_directory_state(self.base)\n        if errors:\n            self.retries+=1\n            after,errors=ws_directory_state(self.base)\n        self.observations+=1\n        self.bad+=errors\n        for k,(size,time_ns,name) in self.files.items():\n            if k not in after:\n                self.removed+=1\n                self.minus+=size\n                continue\n            n,ts,newname=after[k]\n            if name!=newname:\n                self.moved+=1\n            if n>size:\n                self.grow+=n-size\n            elif size>n:\n                self.shrink+=size-n\n            elif time_ns!=ts:\n                self.rewrite_files+=1\n                self.rewrite+=n\n        for k,(size,time_ns,name) in after.items():\n            if k not in self.files:\n                self.created+=1\n                self.plus+=size\n        self.files=after\n    def summary(self):\n        total=sum(a[0] for a in self.files.values())\n        assert self.initial+self.plus+self.grow-self.minus-self.shrink==total\n        return dict(start=self.initial,end=total,count=len(self.files),samples=self.observations,created=self.created,\n            deleted=self.removed,created_bytes=self.plus,deleted_bytes=self.minus,increased=self.grow,\n            truncated=self.shrink,renames=self.moved,same_size_changes=self.rewrite_files,errors=self.bad,retries=self.retries)\n\ndef ws_change_feed(base):\n    import threading,ctypes\n    from ctypes import wintypes as w\n    k=ctypes.WinDLL(\"kernel32\",use_last_error=True)\n    create=k.CreateFileW\n    create.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,w.LPVOID,w.DWORD,w.DWORD,w.HANDLE]\n    create.restype=w.HANDLE\n    h=create(str(base),1,7,None,3,0x02000000,None)\n    if h in (None,ctypes.c_void_p(-1).value):\n        raise ctypes.WinError(ctypes.get_last_error())\n    read=k.ReadDirectoryChangesW\n    read.argtypes=[w.HANDLE,w.LPVOID,w.DWORD,w.BOOL,w.DWORD,w.LPDWORD,w.LPVOID,w.LPVOID]\n    read.restype=w.BOOL\n    counts=[0]*6\n    def pump():\n        import struct\n        data=ctypes.create_string_buffer(65536)\n        n=w.DWORD()\n        while True:\n            if not read(h,data,len(data),True,1,ctypes.byref(n),None,None) or not n.value:\n                counts[0]+=1\n                return\n            i=0\n            while i+12<=n.value:\n                delta,action,size=struct.unpack_from(\"<III\",data,i)\n                if action not in range(1,6) or i+12+size>n.value:\n                    counts[0]+=1\n                    return\n                counts[action]+=1\n                if delta==0:\n                    break\n                i+=delta\n    t=threading.Thread(target=pump,daemon=True)\n    t.start()\n    def stop():\n        events=list(counts)\n        k.CancelIoEx(w.HANDLE(h),None)\n        k.CloseHandle(w.HANDLE(h))\n        return events\n    return stop\n\ndef run_observe(")
assert s.count("    size0 = footprint()")==1, "    size0 = footprint()"
s=s.replace("    size0 = footprint()","    churn=[WsProgress(data_dir),WsProgress(webview_profile_dir)]\n    feeds=[ws_change_feed(r.base) for r in churn]\n    size0 = footprint()")
assert s.count("        now_mono = time.monotonic()")==1, "        now_mono = time.monotonic()"
s=s.replace("        now_mono = time.monotonic()","        if sec:\n            for r in churn:\n                r.tick()\n        now_mono = time.monotonic()")
assert s.count("    mark1 = ticks()")==1, "    mark1 = ticks()"
s=s.replace("    mark1 = ticks()","    mark1 = ticks()\n    print(\"WS_CHURN\",json.dumps([r.summary() for r in churn]),flush=True)\n    print(\"WS_CHANGES\",json.dumps([fn() for fn in feeds]),flush=True)")
assert s.count("    own_profile_exists = webview_profile_dir.exists()")==1, "    own_profile_exists = webview_profile_dir.exists()"
s=s.replace("    own_profile_exists = webview_profile_dir.exists()","    own_profile_exists = webview_profile_dir.exists()\n    print(\"WS_EXIT_GROWTH\",json.dumps([WsProgress(r).summary() for r in (Path(meta[\"data_dir\"]), webview_profile_dir)]),flush=True)")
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
