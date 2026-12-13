import os, sys, time, csv, statistics, psutil
from pathlib import Path

phase, scope, *ids = sys.argv[1:]
root = psutil.Process().parent()
out = Path(os.environ['PERF_OUT'])
count = int(os.getenv('PERF_SECONDS', '60'))
workers = [root] + [p for p in root.children(recursive=True) if p.pid != os.getpid()]
assert set(map(int, ids)) <= {p.pid for p in workers}
names = {p.pid:p.name() for p in workers}
def snap():
    stats = {}
    for p in workers:
        assert p.is_running()
        cpu = p.cpu_times()
        io = p.io_counters()
        stats[p.pid] = (cpu.user+cpu.system, io.write_bytes, io.read_bytes, p.memory_info().rss)
    return time.monotonic(), stats, psutil.disk_io_counters().write_bytes

# 只观察整份原子替换文件的修改时间和大小。间隔内多次替换会漏计。
state, = (Path(scope).parent / 'data').glob('*/plugins/state')
tracked = [(state / ('strata.'+plugin) / filename) for plugin, filename in [
    ('process', 'tree.json'), ('startup', 'inventory.json'), ('startup','state.json'),
    ('services', 'state.json'), ('pulse', 'latest.json'), ('pulse', 'peaks.json')]]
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

time.sleep(5)
observe_files()
start, prev, disk = snap()
last = start
rows = []
totals = []
for i in range(count):
    for j in range({'light':2, 'heavy':100}.get(phase,0)):
        (Path(scope)/f'item-{j}.txt').write_bytes(bytes([i%256])*4096)
    deadline = start+i+1
    while (left := deadline-time.monotonic()) > 0:
        time.sleep(min(0.05, left))
        observe_files()
    now, cur, d = snap()
    tick = []
    for pid, (cpu,w,r,rss) in cur.items():
        a,b,c,_ = prev[pid]
        tick.append([(cpu-a)*100/(now-last)/100, rss/1000000, w-b, r-c])
        rows.append([phase,i,pid,names[pid],*tick[-1],'',now-last])
    totals.append(list(map(sum,zip(*tick))))
    rows.append([phase,i,0,'TOTAL',*totals[-1],d-disk,now-last])
    last, prev, disk = now, cur, d
with (out/f'{phase}.csv').open('w',newline='') as f:
    writer = csv.writer(f)
    writer.writerow(['phase','second','pid','process','cpu_cores','rss_MB','io_write_bytes','io_read_bytes','vm_disk_write_bytes','elapsed_s'])
    writer.writerows(rows)
cpu,ram,w,r = zip(*totals)
print(phase, 'seconds',last-start,'cpu_mean_peak',statistics.mean(cpu),max(cpu),'rss_MB_mean_peak',statistics.mean(ram),max(ram),'write',sum(w),'read',sum(r),'vm_write',sum(row[-2] for row in rows if row[2]==0))

for p, (stamp,updates,size,missing) in observed.items():
    print("U01FILE",phase,p.parent.name,p.name,updates,size,missing,stamp is not None)
