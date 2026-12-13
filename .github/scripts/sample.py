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

time.sleep(5)
start, prev, disk = snap()
last = start
rows = []
totals = []
for i in range(count):
    for j in range({'light':2, 'heavy':100}.get(phase,0)):
        (Path(scope)/f'item-{j}.txt').write_bytes(bytes([i%256])*4096)
    time.sleep(max(0, start+i+1-time.monotonic()))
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
