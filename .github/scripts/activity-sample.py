import os, sys, time, math, statistics, psutil, json
from pathlib import Path

phase, scope, *ids = sys.argv[1:]
root = psutil.Process().parent()
out = Path(os.environ['PERF_OUT'])
count = int(os.getenv('PERF_SECONDS', '60'))
children = [p for p in root.children(recursive=True) if p.pid != os.getpid()]
external = [p.pid for p in children if p.ppid()==root.pid and p.name().lower()=='view-probe.exe']
assert len(external)==5
workers = [root] + [p for p in children if p.pid not in external]
assert set(map(int, ids)) <= {p.pid for p in workers}
names = {p.pid:p.name() for p in workers}
def snap():
    stats = {}
    for p in workers:
        assert p.is_running()
        cpu = p.cpu_times()
        io = p.io_counters()
        mem = p.memory_info()
        stats[p.pid] = (cpu.user+cpu.system, io.write_bytes, io.read_bytes, mem.rss, mem.private)
    return time.perf_counter_ns(), stats, psutil.disk_io_counters()

# 只观察整份原子替换文件的修改时间和大小。间隔内多次替换会漏计。
state, = (Path(scope).parent / 'data').glob('*/plugins/state')
user_dir = state.parent.parent
tracked = [(state / ('strata.'+plugin) / filename) for plugin, filename in [
    ('process', 'tree.json'), ('startup', 'inventory.json'), ('startup', 'state.json'),
    ('services', 'state.json'), ('security', 'security.json'), ('pulse', 'latest.json'),
    ('pulse', 'peaks.json'), ('disk', 'stats.json')]] + [user_dir / 'storage-alerts.json']
observed = {p:[None, 0, 0, 0] for p in tracked}
def observe_files():
    for p, info in observed.items():
        try:
            meta = p.stat()
        except OSError:
            info[3] += 1
            continue
        if info[0] is not None and info[0] != meta.st_mtime_ns:
            info[1] += 1
            info[2] += meta.st_size
        info[0] = meta.st_mtime_ns

def data_size():
    total=0
    for folder, sub, files in os.walk(Path(scope).parent / 'data'):
        for name in files:
            try: total+=(Path(folder)/name).stat().st_size
            except FileNotFoundError: pass
    return total

time.sleep(5)
observe_files()
before=data_size()
start, prev, disk=snap()
last=start
initial_disk=disk
(out/(phase+'.ready')).touch()
totals=[]
intervals=[]
details={pid:[] for pid in prev}
for i in range(count):
    # Observe all 60 intervals in full, even when a disk counter stalls.
    deadline=last+1_000_000_000
    while (left:=deadline-time.perf_counter_ns())>0:
        time.sleep(min(0.05,left/1e9))
        observe_files()
    now, cur, d=snap()
    tick=[]
    for pid,(cpu,w,r,rss,private) in cur.items():
        a,b,c,_,_=prev[pid]
        values=[cpu-a,rss/1e6,(w-b)/1e6,(r-c)/1e6,private/1e6]
        tick.append(values)
        details[pid].append(values)
    assert now-last >= 1_000_000_000
    totals.append([*map(sum,zip(*tick)),(now-last)/1e9])
    intervals.append((i+1,(d.write_bytes-disk.write_bytes)/1e6,totals[-1][2]))
    last,prev,disk=now,cur,d
after=data_size()
cpu,ram,w,r,private,sec=zip(*totals)
cores=[c/s for c,s in zip(cpu,sec)]
logical=psutil.cpu_count(logical=True)
avg=sum(cpu)/sum(sec)
p95=lambda ns:sorted(ns)[math.ceil(len(ns)*.95)-1]
print('U04_ENV',logical,psutil.virtual_memory().total/1e6,'tracked',len(workers))
result=dict(phase=phase,seconds=sum(sec),cpu_s=sum(cpu),cores=avg,cores_p95=p95(cores),cores_peak=max(cores),pct=100*avg/logical,rss=statistics.mean(ram),rss_p95=p95(ram),rss_peak=max(ram),private_committed=statistics.mean(private),logical_read=sum(r),logical_write=sum(w),vm_read=(disk.read_bytes-initial_disk.read_bytes)/1e6,vm_write=(disk.write_bytes-initial_disk.write_bytes)/1e6,data_before=before/1e6,net_growth=(after-before)/1e6)
print('U04_SUMMARY',json.dumps(result))
print('U04_INTERVAL',phase,'top five by VM write (second, VM MB, process logical MB)',sorted(intervals,key=lambda x:x[1],reverse=True)[:5])
for pid,values in details.items():
    c,m,w,r,private=zip(*values)
    print("U04_PID",phase,names[pid],sum(c)/sum(sec),statistics.mean(m),sum(r),sum(w))
for p, (stamp,updates,size,missing) in observed.items():
    print("U01FILE",phase,p.parent.name,p.name,updates,size,missing,stamp is not None)
