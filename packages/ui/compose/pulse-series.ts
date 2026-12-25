// 只保留界面实际见到的帧。采样序号来自同一个 Pulse 实例，时间和值都可能相同。
// 采集器启动和恢复都是异步的。只有实测尚未就绪的空帧需要短暂补读。
// null 表示无需等待，0 表示已达上限。手动刷新拿到第一帧后不再轮询。
const firstFrameDelays = [200, 400, 800, 1000]

export function firstFrameDelay(sample: unknown, readings: unknown, attempt: number): number | null {
  if (sample !== null || !Array.isArray(readings) || readings.length) return null
  return firstFrameDelays[attempt] ?? 0
}

export type LiveSample = { sequence: string; sampledNs: string }

export type ResourceIds = { sourcePid: number; healthPid: number; budgetPid: number }
export type ResourcePreview = ResourceIds & LiveSample & {
  requests: number
  checkedNs: string
  health: Record<string, string>
  budget: Record<string, string>
}

// 保持纳秒和计数器为原始十进制串。缺席、首次基线与零值分别显示。
export function resourcePreview(value: unknown, ids: ResourceIds): ResourcePreview | null {
  const data = value as ResourcePreview
  const uint = (s: unknown) => typeof s === 'string' && /^(0|[1-9]\d{0,19})$/.test(s) &&
    (s.length < 20 || s <= '18446744073709551615')
  const instant = (s: string) => uint(s) && BigInt(s) <= 9223372036854775807n
  const pids = [ids.sourcePid, ids.healthPid, ids.budgetPid]
  if (!data || new Set(pids).size !== 3 || pids.some(n => !Number.isInteger(n) || n < 1 || n > 0xffffffff) ||
      data.sourcePid !== ids.sourcePid || data.healthPid !== ids.healthPid || data.budgetPid !== ids.budgetPid ||
      !Number.isInteger(data.requests) || data.requests < 1 || data.requests > 16 ||
      !uint(data.sequence) || data.sequence === '0' || !instant(data.sampledNs) || !instant(data.checkedNs)) return null
  const { health: h, budget: b } = data
  if (!h || !b || ![h.faults, h.measured, h.cached, h.unavailable, b.mem_kib, b.cpu_ppm, b.queue].every(uint) ||
      Number(h.cached) > 2 || Number(h.measured) + Number(h.cached) + Number(h.unavailable) !== pulseMetrics.length ||
      [h.loss, h.queues, b.system_mem_ppm].some(s => s !== 'absent' && !uint(s)) ||
      Number(b.system_mem_ppm) > 1000000 || Number(b.cpu_ppm) > 1000000 ||
      Number(b.mem_kib) > 4194304 || Number(b.queue) > 65536 ||
      !['pause', 'hold', 'resume'].includes(b.action) ||
      !['queue', 'memory', 'cpu', 'plugin', 'none'].includes(b.reason) ||
      (b.action === 'pause') !== (b.reason !== 'none')) return null
  if (b.cpu === 'measured' ? !uint(b.cpu_used_ppm)
    : !['baseline', 'absent'].includes(b.cpu) || b.cpu_used_ppm !== undefined) return null
  if (b.rss === 'measured' ? !uint(b.rss_kib)
    : b.rss !== 'absent' || b.rss_kib !== undefined) return null
  return data
}
export type CpuTrend = { pid: number; sample?: LiveSample; points: number[] }

export function appendCpu(previous: CpuTrend | undefined, pid: number, sample: LiveSample | undefined, value: number): CpuTrend {
  let points: number[] = []
  if (previous?.pid === pid && !!previous.sample === !!sample) {
    if (sample && previous.sample) {
      if (previous.sample.sequence === sample.sequence && previous.sample.sampledNs === sample.sampledNs) return previous
      if (BigInt(sample.sequence) > BigInt(previous.sample.sequence)) points = previous.points
    } else {
      // 旧采集器只支持按界面刷新作图，不构造序号或采样时间。
      points = previous.points
    }
  }
  return { pid, sample, points: [...points, value].slice(-24) }
}

// 总览和实时查询仅展示现有八项。历史可按序列检索全部指标。
export const pulseMetrics = [
  ['cpu.usage.ppm', 'CPU usage', 'CPU 使用率'],
  ['memory.used.bytes', 'Memory used', '已用内存'],
  ['memory.total.bytes', 'Total memory', '内存总量'],
  ['gpu.usage.ppm', 'GPU usage', 'GPU 使用率'],
  ['gpu.vram.used.bytes', 'Video memory used', '已用显存'],
  ['gpu.vram.total.bytes', 'Total video memory', '显存总量'],
  ['cpu.temperature.millic', 'CPU temperature', 'CPU 温度'],
  ['sensor.temperature.max.millic', 'Highest sensor temperature', '传感器最高温度'],
]

export const pulseSeries = [
  ...pulseMetrics,
  ['cpu.logical', 'Logical processors', '逻辑处理器数'],
  ['cpu.frequency.min.khz', 'Lowest CPU frequency', 'CPU 最低频率'],
  ['cpu.frequency.max.khz', 'Highest CPU frequency', 'CPU 最高频率'],
  ['memory.available.bytes', 'Available memory', '可用内存'],
  ['memory.swap.total.bytes', 'Total swap space', '交换空间总量'],
  ['load.1m.milli', 'One-minute load', '一分钟负载'],
  ['battery.capacity.percent', 'Battery level', '电池电量'],
  ['battery.power.microwatts', 'Battery power', '电池功率'],
  ['rapl.energy.uj', 'Energy since last sample', '采样间隔能耗'],
  ['perf.cycles', 'CPU cycles', 'CPU 周期数'],
  ['perf.instructions', 'Instructions', '指令数'],
  ['perf.cpus', 'CPUs with performance counters', '可用性能计数器 CPU 数'],
  ['process.count', 'Process count', '进程数'],
]

export function pulseUnit(name: string) {
  switch (name.split('.').at(-1)) {
    case 'ppm': return 'ppm'
    case 'millic': return 'm°C'
    case 'bytes': return 'B'
    case 'khz': return 'kHz'
    case 'milli': return '× 0.001'
    case 'percent': return '%'
    case 'microwatts': return 'µW'
    case 'uj': return 'µJ'
    default: return ''
  }
}

// 保留原始整数和量纲。缩放使用十进制，防止大计数器舍入后变为另一条实测值。
export function pulseValue(series: string, raw: string) {
  const unit = pulseUnit(series)
  const scale = ({
    'ppm': [4, '%'], 'm°C': [3, '°C'], 'kHz': [3, 'MHz'], '× 0.001': [3, ''],
    'B': [6, 'MB'], 'µW': [6, 'W'], 'µJ': [6, 'J'],
  } as Record<string, [number, string]>)[unit]
  if (!scale) return unit ? raw + ' ' + unit : raw
  const [digits, display] = scale
  const sign = raw.startsWith('-') ? '-' : ''
  const value = raw.slice(sign.length).padStart(digits + 1, '0')
  const fraction = value.slice(-digits).replace(/0+$/, '')
  return sign + value.slice(0, -digits) + (fraction ? '.' + fraction : '') + (display ? ' ' + display : '')
}
