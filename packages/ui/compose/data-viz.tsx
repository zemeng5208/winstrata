import { useEffect, useMemo, useRef, useState } from 'react'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip as ChartTooltip, XAxis, YAxis } from 'recharts'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { formatBytes } from './api'

export function SparkAreaSvg({
  points,
  secondaryPoints,
  color = '#0ea5e9',
  secondaryColor = '#8b5cf6',
  gradId,
  height = 46,
  minSpan = 6,
  live = false,
}: {
  points: number[]
  secondaryPoints?: number[]
  color?: string
  secondaryColor?: string
  gradId: string
  height?: number
  minSpan?: number
  live?: boolean
}) {
  const safe = points.length >= 2 ? points : points.length === 1 ? [points[0], points[0]] : [0, 0]
  const secSafe =
    secondaryPoints && secondaryPoints.length >= 2
      ? secondaryPoints
      : secondaryPoints && secondaryPoints.length === 1
        ? [secondaryPoints[0], secondaryPoints[0]]
        : null
  const allValues = secSafe ? [...safe, ...secSafe] : safe
  const rawMin = Math.min(...allValues)
  const rawMax = Math.max(...allValues)
  const span = Math.max(rawMax - rawMin, minSpan)
  const domainMin = Math.max(0, rawMin - span * 0.22)
  const domainMax = domainMin + span * 1.44

  const w = 260
  const h = height
  const padTop = 6
  const padBottom = 5
  const usableH = Math.max(8, h - padTop - padBottom)
  const buildCoords = (arr: number[]) => {
    const step = w / Math.max(1, arr.length - 1)
    return arr.map((v, idx) => {
      const ratio = Math.max(0, Math.min(1, (v - domainMin) / Math.max(0.001, domainMax - domainMin)))
      const x = Number((idx * step).toFixed(1))
      const y = Number((h - padBottom - ratio * usableH).toFixed(1))
      return [x, y] as const
    })
  }
  const coords = buildCoords(safe)
  const line = coords.map(([x, y]) => `${x},${y}`).join(' ')
  const area = `0,${h} ${line} ${w},${h}`
  const last = coords[coords.length - 1]
  const secLine = secSafe
    ? buildCoords(secSafe)
        .map(([x, y]) => `${x},${y}`)
        .join(' ')
    : null

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className='w-full block' style={{ height }}>
      <defs>
        <linearGradient id={gradId} x1='0' y1='0' x2='0' y2='1'>
          <stop offset='0%' stopColor={color} stopOpacity='0.36' />
          <stop offset='100%' stopColor={color} stopOpacity='0.03' />
        </linearGradient>
      </defs>
      <line x1='0' y1={h * 0.35} x2={w} y2={h * 0.35} stroke='currentColor' strokeOpacity='0.09' strokeDasharray='3 4' />
      <line x1='0' y1={h * 0.7} x2={w} y2={h * 0.7} stroke='currentColor' strokeOpacity='0.09' strokeDasharray='3 4' />
      <polygon points={area} fill={`url(#${gradId})`} />
      {secLine ? (
        <polyline
          points={secLine}
          fill='none'
          stroke={secondaryColor}
          strokeWidth='1.5'
          strokeDasharray='4 3'
          strokeLinejoin='round'
          strokeLinecap='round'
          opacity='0.82'
        />
      ) : null}
      <polyline points={line} fill='none' stroke={color} strokeWidth='2.1' strokeLinejoin='round' strokeLinecap='round' />
      {live && last ? (
        <>
          <circle cx={last[0]} cy={last[1]} r='5.5' fill={color} opacity='0.24' />
          <circle cx={last[0]} cy={last[1]} r='2.8' fill={color} stroke='#ffffff' strokeWidth='1.1' />
        </>
      ) : null}
    </svg>
  )
}

type MetricValObj = { s?: string; v?: number | string | null; e?: number | string | null }

function isMetricVal(val: unknown): val is MetricValObj {
  if (!val || typeof val !== 'object' || Array.isArray(val)) return false
  const keys = Object.keys(val as Record<string, unknown>)
  return keys.length > 0 && keys.length <= 4 && 's' in (val as Record<string, unknown>) && ('v' in (val as Record<string, unknown>) || 'e' in (val as Record<string, unknown>))
}

const KEY_LABELS_ZH: Record<string, string> = {
  bus: '总线类型',
  cap_b: '物理容量',
  drives: '物理磁盘数',
  enabled: '启用状态',
  found: '已探测到设备',
  health: '健康状态',
  id: '设备标识',
  index: '磁盘序号',
  life_pct: '剩余寿命',
  temp_c: '当前温度',
  wear_pct: '磨损度',
  read_bytes: '读取总量',
  write_bytes: '写入总量',
  read_ops: '读取次数',
  write_ops: '写入次数',
  flows: '实时观测流数',
  capture: '抓包留存策略',
  mode: '运行模式',
  status: '当前状态',
  discovery: '主动发现状态',
  discovered: '已发现节点',
  routes: '路由表条目',
  arp: 'ARP 邻接表',
  neighbors: '邻接设备',
  interfaces: '监控接口',
  proxy: '系统代理',
  firewall: '防火墙状态',
  elevated: '管理员提权',
  dropped: '丢弃/限流计数',
  queue: '队列深度',
  latency_ms: '响应延迟',
  rss_bytes: '内存占用',
  cpu_pct: 'CPU 占比',
  budget_ok: '预算合规',
  kept: '保留事件数',
  avoided: '已过滤降噪',
  overhead: '过滤开销',
  rules: '生效规则数',
  code: '返回码',
  volume_count: '逻辑卷总数',
  vol_free: '可用总空间',
  smart_cooldown: 'SMART 冷却周期',
  media: '介质类型',
  model: '设备型号',
  serial: '序列号',
  protocol: '协议',
  packets: '报文数',
  bytes: '字节数',
  self_suppressed: '自监视抑制流',
  tagged: '已标记流',
  untagged: '未标记(仅内存)',
  source: '数据来源',
  reason: '说明原因',
  apps: '本机活跃网络应用',
  flow_samples: '实时连接流抽样明细',
  iface_details: '系统网卡详情',
  outbound: '出站流',
  inbound: '入站流',
  listening: '监听端口',
  transports: '协议',
  ifaces: '经过网卡',
  remotes: '远端目标',
  pids: '关联 PID',
  app: '应用程序',
  pid: '进程 PID',
  transport: '协议',
  direction: '方向',
  local: '本地端点',
  remote: '远端端点',
  iface: '所属网卡',
  privilege: '采集权限',
  suppressed_self: '自流量抑制数',
  filtered: '规则过滤数',
  budget_lost: '预算限流数',
  unselected: '范围外跳过数',
  capture_state: '抓包状态',
  capture_os_code: '系统返回码',
  proxy_enabled: '代理已开启',
  firewall_profiles: '防火墙配置档',
  policy: '留存策略',
  cap_bytes: '内存环上限',
  dns: 'DNS 服务器',
  gateways: '默认网关',
  observed_links: '实测链路',
  inferred_links: '推断链路',
  nodes: '拓扑节点数',
  edges: '拓扑边数',
  retained_bytes: '已留存字节',
  staged: '内存暂存包',
  discarded: '已丢弃包',
  name: '名称',
  kind: '类型',
  up: '已启用',
  ips: 'IP 地址',
}

function prettyKey(key: string, zh: boolean): string {
  if (zh && KEY_LABELS_ZH[key]) return KEY_LABELS_ZH[key]
  return key.replace(/_/g, ' ')
}

function metricStatusBadge(status: string, err: unknown, zh: boolean): { text: string; tone: 'ok' | 'warn' | 'muted' } {
  if (status === 'ok' || status === 'measured' || status === 'healthy') {
    return { text: zh ? '正常' : 'OK', tone: 'ok' }
  }
  if (status === 'inaccessible') {
    const errSuffix = err != null ? (zh ? ` (错误 ${err} · 需管理员权限)` : ` (err ${err} · admin required)`) : ''
    return { text: (zh ? '权限受限' : 'Inaccessible') + errSuffix, tone: 'warn' }
  }
  if (status === 'unsupported') {
    return { text: zh ? '硬件/接口不支持' : 'Unsupported', tone: 'muted' }
  }
  return { text: status, tone: 'muted' }
}

function formatSmartValue(key: string, val: unknown, zh: boolean): string {
  if (val === null || val === undefined) return '—'
  if (typeof val === 'boolean') return val ? (zh ? '是' : 'Yes') : zh ? '否' : 'No'
  if (typeof val === 'number') {
    if (key.endsWith('_bytes') || key.endsWith('_b') || key === 'bytes' || key === 'vol_free') {
      return formatBytes(val)
    }
    if (key.endsWith('_pct')) return `${val}%`
    if (key.endsWith('_c')) return `${val} °C`
    if (key.endsWith('_ms')) return `${val} ms`
    return String(val)
  }
  return String(val)
}

function isSmartPayload(data: Record<string, unknown>): boolean {
  return ('bus' in data && 'health' in data) || 'life_pct' in data || (typeof data.id === 'string' && data.id.includes('PhysicalDrive'))
}

function DiskSmartCard({ data, zh }: { data: Record<string, unknown>; zh: boolean }) {
  const bus = typeof data.bus === 'string' ? data.bus.toUpperCase() : 'DISK'
  const health = typeof data.health === 'string' ? data.health : 'unknown'
  const deviceId = typeof data.id === 'string' ? data.id : 'PhysicalDrive0'
  const drivesCount = typeof data.drives === 'number' ? data.drives : 1
  const lifeObj = isMetricVal(data.life_pct) ? data.life_pct : null
  const lifeVal = typeof lifeObj?.v === 'number' ? lifeObj.v : typeof data.life_pct === 'number' ? data.life_pct : null
  const tempObj = isMetricVal(data.temp_c) ? data.temp_c : null
  const tempVal = typeof tempObj?.v === 'number' ? tempObj.v : typeof data.temp_c === 'number' ? data.temp_c : null
  const capObj = isMetricVal(data.cap_b) ? data.cap_b : null
  const capVal = typeof capObj?.v === 'number' ? capObj.v : typeof data.cap_b === 'number' ? data.cap_b : null

  const healthy = health.toLowerCase() === 'healthy' || health.toLowerCase() === 'ok'
  const diskIndex = typeof data.index === 'number' ? data.index : 0
  const otherEntries = Object.entries(data).filter(
    ([k]) => !['ok', 'enabled', 'found', 'bus', 'health', 'id', 'index', 'drives', 'life_pct', 'temp_c', 'cap_b'].includes(k),
  )

  return (
    <div className='flex flex-col gap-3'>
      <div className='grid grid-cols-1 gap-3 md:grid-cols-3'>
        <div className='ws-sub-pill p-3 gap-2'>
          <div className='flex items-center justify-between gap-2'>
            <span className='text-xs text-muted-foreground'>{zh ? '物理磁盘健康' : 'Physical Drive Health'}</span>
            <span className='ws-badge-green'>{bus} · #{diskIndex}</span>
          </div>
          <div className='flex items-baseline justify-between gap-2'>
            <strong className='text-lg font-extrabold' style={{ color: healthy ? '#10b981' : '#f59e0b' }}>
              {healthy ? (zh ? '健康 · Healthy' : 'Healthy') : health}
            </strong>
            <span className='ws-mono text-[11px] text-muted-foreground'>{drivesCount} {zh ? '块物理盘' : 'drive(s)'}</span>
          </div>
          <span className='ws-mono text-[11px] text-muted-foreground truncate' title={deviceId}>{deviceId}</span>
        </div>

        <div className='ws-sub-pill p-3 gap-2'>
          <div className='flex items-center justify-between gap-2'>
            <span className='text-xs text-muted-foreground'>{zh ? '闪存剩余寿命 (SMART)' : 'Remaining Life (SMART)'}</span>
            {lifeObj ? (
              <span className='ws-badge-blue'>{metricStatusBadge(lifeObj.s ?? 'ok', lifeObj.e, zh).text}</span>
            ) : null}
          </div>
          <div className='flex items-baseline justify-between'>
            <strong className='text-lg font-extrabold ws-num' style={{ color: lifeVal != null && lifeVal < 20 ? '#ef4444' : '#0ea5e9' }}>
              {lifeVal != null ? `${lifeVal}%` : '—'}
            </strong>
            <span className='text-[11px] text-muted-foreground'>{zh ? 'NVMe 健康日志页' : 'NVMe Health Log'}</span>
          </div>
          <div className='ws-anim-bar' style={{ height: 8 }}>
            <div
              className='ws-anim-bar-fill'
              style={{
                width: `${lifeVal != null ? Math.max(4, Math.min(100, lifeVal)) : 0}%`,
                background: lifeVal != null && lifeVal < 20 ? '#ef4444' : 'linear-gradient(90deg,#10b981,#0ea5e9)',
              }}
            />
          </div>
        </div>

        <div className='ws-sub-pill p-3 gap-2'>
          <div className='flex items-center justify-between gap-2'>
            <span className='text-xs text-muted-foreground'>{zh ? '温度与物理容量探测' : 'Thermal & Raw Capacity'}</span>
            {capObj && capObj.s !== 'ok' ? (
              <Badge variant='outline' className='text-[10px] px-1.5 py-0'>
                {metricStatusBadge(capObj.s ?? '', capObj.e, zh).text}
              </Badge>
            ) : null}
          </div>
          <div className='grid grid-cols-2 gap-2 pt-0.5'>
            <div>
              <div className='text-[10.5px] text-muted-foreground'>{zh ? '磁盘温度' : 'Temp'}</div>
              <strong className='text-base ws-num' style={{ color: '#f59e0b' }}>
                {tempVal != null ? `${tempVal} °C` : tempObj ? metricStatusBadge(tempObj.s ?? '', tempObj.e, zh).text : '—'}
              </strong>
            </div>
            <div>
              <div className='text-[10.5px] text-muted-foreground'>{zh ? '物理总容量' : 'Raw Capacity'}</div>
              <strong className='text-sm ws-num'>
                {capVal != null ? formatBytes(capVal) : (zh ? '普通权限受限' : 'Restricted')}
              </strong>
            </div>
          </div>
        </div>
      </div>

      {otherEntries.length > 0 ? (
        <div className='grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4'>
          {otherEntries.map(([k, v]) => {
            if (isMetricVal(v)) {
              const st = metricStatusBadge(v.s ?? 'unknown', v.e, zh)
              return (
                <div key={k} className='ws-mem-pill'>
                  <span>{prettyKey(k, zh)}</span>
                  <strong>{v.v != null ? formatSmartValue(k, v.v, zh) : st.text}</strong>
                </div>
              )
            }
            return (
              <div key={k} className='ws-mem-pill'>
                <span>{prettyKey(k, zh)}</span>
                <strong className='truncate' title={String(v)}>{formatSmartValue(k, v, zh)}</strong>
              </div>
            )
          })}
        </div>
      ) : null}
    </div>
  )
}

export function StructuredDataView({
  data,
  zh,
  title,
}: {
  data: unknown
  zh: boolean
  title?: string
}) {
  if (!data || typeof data !== 'object') return null
  const record = data as Record<string, unknown>

  const scalars: [string, unknown][] = []
  const metrics: [string, MetricValObj][] = []
  const arrays: [string, unknown[]][] = []
  const nested: [string, Record<string, unknown>][] = []

  for (const [k, v] of Object.entries(record)) {
    if (k === 'ok' || k === 'enabled') continue
    if (isMetricVal(v)) {
      metrics.push([k, v])
    } else if (Array.isArray(v)) {
      arrays.push([k, v])
    } else if (v && typeof v === 'object') {
      nested.push([k, v as Record<string, unknown>])
    } else {
      scalars.push([k, v])
    }
  }

  return (
    <div className='flex flex-col gap-3'>
      {title ? <div className='text-xs font-semibold text-muted-foreground'>{title}</div> : null}

      {isSmartPayload(record) ? (
        <DiskSmartCard data={record} zh={zh} />
      ) : (
        <>
          {scalars.length > 0 || metrics.length > 0 ? (
            <div className='grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4'>
              {scalars.map(([k, v]) => {
                const isPct = k.endsWith('_pct') && typeof v === 'number'
                return (
                  <div key={k} className='ws-sub-pill p-2.5 gap-1'>
                    <span className='text-[10.5px] text-muted-foreground'>{prettyKey(k, zh)}</span>
                    <strong className='text-sm ws-num truncate' title={String(v ?? '')}>
                      {formatSmartValue(k, v, zh)}
                    </strong>
                    {isPct ? (
                      <div className='ws-anim-bar mt-0.5' style={{ height: 5 }}>
                        <div
                          className='ws-anim-bar-fill'
                          style={{
                            width: `${Math.max(2, Math.min(100, v as number))}%`,
                            background: 'linear-gradient(90deg,#0ea5e9,#10b981)',
                          }}
                        />
                      </div>
                    ) : null}
                  </div>
                )
              })}
              {metrics.map(([k, m]) => {
                const badge = metricStatusBadge(m.s ?? 'unknown', m.e, zh)
                return (
                  <div key={k} className='ws-sub-pill p-2.5 gap-1'>
                    <div className='flex items-center justify-between gap-1'>
                      <span className='text-[10.5px] text-muted-foreground'>{prettyKey(k, zh)}</span>
                      <span className={badge.tone === 'ok' ? 'ws-badge-green' : 'ws-badge-blue'}>{badge.text}</span>
                    </div>
                    <strong className='text-sm ws-num'>
                      {m.v != null ? formatSmartValue(k, m.v, zh) : '—'}
                    </strong>
                  </div>
                )
              })}
            </div>
          ) : null}

          {nested.map(([k, obj]) => (
            <div key={k} className='ws-sub-pill p-3 gap-2'>
              <div className='text-xs font-bold'>{prettyKey(k, zh)}</div>
              <div className='grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4'>
                {Object.entries(obj).map(([subK, subV]) => (
                  <div key={subK} className='ws-mem-pill'>
                    <span>{prettyKey(subK, zh)}</span>
                    <strong className='truncate' title={typeof subV === 'object' ? JSON.stringify(subV) : String(subV ?? '')}>
                      {isMetricVal(subV)
                        ? subV.v != null
                          ? formatSmartValue(subK, subV.v, zh)
                          : metricStatusBadge(subV.s ?? '', subV.e, zh).text
                        : typeof subV === 'object' && subV !== null
                          ? JSON.stringify(subV)
                          : formatSmartValue(subK, subV, zh)}
                    </strong>
                  </div>
                ))}
              </div>
            </div>
          ))}

          {arrays.map(([k, arr]) => {
            if (arr.length === 0) {
              return (
                <div key={k} className='ws-sub-pill p-2.5 flex-row items-center justify-between'>
                  <span className='text-xs font-semibold'>{prettyKey(k, zh)}</span>
                  <span className='text-xs text-muted-foreground'>{zh ? '0 条记录' : '0 items'}</span>
                </div>
              )
            }
            const first = arr[0]
            if (first && typeof first === 'object' && !Array.isArray(first)) {
              const cols = Object.keys(first as Record<string, unknown>).slice(0, 6)
              const numCol = cols.find((c) => typeof (first as Record<string, unknown>)[c] === 'number' && !c.includes('pid'))
              const nameCol = cols.find((c) => typeof (first as Record<string, unknown>)[c] === 'string') ?? cols[0]
              const chartRows =
                numCol && arr.length <= 16
                  ? arr.slice(0, 8).map((row, idx) => ({
                      name: String((row as Record<string, unknown>)[nameCol] ?? idx).slice(0, 14),
                      value: Number((row as Record<string, unknown>)[numCol] ?? 0),
                    }))
                  : []
              return (
                <div key={k} className='flex flex-col gap-2'>
                  <div className='flex items-center justify-between'>
                    <span className='text-xs font-bold'>{prettyKey(k, zh)}</span>
                    <span className='ws-badge-blue'>{arr.length} {zh ? '条' : 'rows'}</span>
                  </div>
                  {chartRows.length >= 2 ? (
                    <div className='h-40 w-full min-w-0 ws-sub-pill p-2'>
                      <ResponsiveContainer width='100%' height={144} minWidth={1}>
                        <BarChart data={chartRows} margin={{ top: 6, right: 8, left: -12, bottom: 0 }}>
                          <CartesianGrid strokeDasharray='3 3' opacity={0.22} />
                          <XAxis dataKey='name' tick={{ fontSize: 10 }} />
                          <YAxis tick={{ fontSize: 10 }} />
                          <ChartTooltip />
                          <Bar dataKey='value' fill='#2563eb' radius={[4, 4, 0, 0]} />
                        </BarChart>
                      </ResponsiveContainer>
                    </div>
                  ) : null}
                  <div className='ws-scroll-x'>
                    <Table>
                      <TableHeader>
                        <TableRow>
                          {cols.map((col) => (
                            <TableHead key={col} className='text-xs'>{prettyKey(col, zh)}</TableHead>
                          ))}
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {arr.slice(0, 20).map((row, idx) => (
                          <TableRow key={idx}>
                            {cols.map((col) => {
                              const cell = (row as Record<string, unknown>)[col]
                              return (
                                <TableCell key={col} className='ws-mono text-xs'>
                                  {isMetricVal(cell)
                                    ? cell.v != null
                                      ? formatSmartValue(col, cell.v, zh)
                                      : metricStatusBadge(cell.s ?? '', cell.e, zh).text
                                    : typeof cell === 'object' && cell !== null
                                      ? JSON.stringify(cell)
                                      : formatSmartValue(col, cell, zh)}
                                </TableCell>
                              )
                            })}
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                  </div>
                </div>
              )
            }
            return (
              <div key={k} className='ws-sub-pill p-2.5 gap-1.5'>
                <div className='text-xs font-semibold'>{prettyKey(k, zh)} ({arr.length})</div>
                <div className='flex flex-wrap gap-1.5'>
                  {arr.slice(0, 24).map((item, idx) => (
                    <Badge key={idx} variant='secondary' className='ws-mono text-[11px]'>
                      {String(item)}
                    </Badge>
                  ))}
                </div>
              </div>
            )
          })}
        </>
      )}

      <details className='text-xs'>
        <summary className='cursor-pointer text-muted-foreground hover:text-foreground select-none'>
          {zh ? '展开原始 JSON 调试载荷' : 'Inspect raw JSON payload'}
        </summary>
        <pre className='ws-pre ws-mono mt-2 whitespace-pre-wrap [overflow-wrap:anywhere]'>{JSON.stringify(record, null, 2)}</pre>
      </details>
    </div>
  )
}

export type TopoNodeInfo = {
  id: string
  layer: string
  title: string
  sub: string
  role: string
  color: string
  status: string
  metrics: [string, string][]
  detail: string
}

type TopoNode3D = TopoNodeInfo & {
  x: number
  y: number
  x3: number
  y3: number
  z3: number
  radius: number
  group: 'data' | 'policy'
}

export function ProfessionalNetworkTopology({
  interfaces,
  processes,
  software = [],
  activeApps = [],
  flows,
  captureState,
  result,
  running,
  zh,
  selectedId,
  onSelectNode,
}: {
  interfaces: string[]
  processes: string[]
  software?: string[]
  activeApps?: { name: string; id: string; pid: number | null }[]
  flows: number | null
  captureState: string | null
  result: Record<string, unknown> | undefined
  running: boolean
  zh: boolean
  selectedId: string | null
  onSelectNode: (node: TopoNodeInfo) => void
}) {
  const [viewMode, setViewMode] = useState<'3d' | '2d'>('3d')
  const [layerFilter, setLayerFilter] = useState<'all' | 'data' | 'policy'>('all')
  const [animate, setAnimate] = useState(true)
  const [yaw, setYaw] = useState(-0.48)
  const [pitch, setPitch] = useState(0.42)
  const [zoom, setZoom] = useState(1.0)
  const [pulsePhase, setPulsePhase] = useState(0)
  const dragRef = useRef<{ x: number; y: number; yaw: number; pitch: number } | null>(null)

  useEffect(() => {
    if (!animate || viewMode !== '3d') return
    let raf = 0
    let last = performance.now()
    const tick = (now: number) => {
      const dt = Math.min(0.08, (now - last) / 1000)
      last = now
      if (!dragRef.current) {
        setYaw((prev) => prev + dt * 0.14)
      }
      setPulsePhase((prev) => (prev + dt * 0.48) % 1)
      raf = window.requestAnimationFrame(tick)
    }
    raf = window.requestAnimationFrame(tick)
    return () => window.cancelAnimationFrame(raf)
  }, [animate, viewMode])

  const nicList = interfaces.length > 0 ? interfaces.slice(0, 4) : [zh ? '默认本地网卡' : 'Default NIC']
  const routeCount = Array.isArray(result?.routes)
    ? result.routes.length
    : typeof result?.routes === 'number'
      ? result.routes
      : null
  const arpCount = Array.isArray(result?.arp)
    ? result.arp.length
    : Array.isArray(result?.neighbors)
      ? result.neighbors.length
      : typeof result?.neighbors === 'number'
        ? result.neighbors
        : null
  const discoveryText =
    typeof result?.discovery === 'string'
      ? result.discovery
      : typeof result?.status === 'string'
        ? result.status
        : zh
          ? '默认关闭 · 0 主动扫描'
          : 'Off · 0 active scans'

  // Build detailed per-app (real computer applications from strata.net flows!) / per-interface / per-gateway nodes
  const { nodes, edges, viewH2D } = useMemo(() => {
    type ObservedAppRow = {
      name?: string
      pids?: number[]
      flows?: number
      outbound?: number
      inbound?: number
      listening?: number
      transports?: string[]
      ifaces?: string[]
      remotes?: string[]
    }
    type IfaceDetailRow = {
      name?: string
      kind?: string
      up?: boolean
      ips?: string[]
      gateways?: string[]
    }

    const rawApps = Array.isArray(result?.apps) ? (result.apps as ObservedAppRow[]) : []
    const rawIfaces = Array.isArray(result?.iface_details) ? (result.iface_details as IfaceDetailRow[]) : []
    const appPalette = ['#2563eb', '#0284c7', '#4f46e5', '#7c3aed', '#0891b2', '#0d9488', '#d97706', '#db2777']

    const detailedApps: {
      id: string
      title: string
      sub: string
      kind: string
      color: string
      flows: number | null
      outbound: number
      inbound: number
      listening: number
      pids: number[]
      transports: string[]
      ifaces: string[]
      remotes: string[]
    }[] = []

    rawApps.slice(0, 8).forEach((app, idx) => {
      const appName = (app.name ?? '').trim() || `App #${idx + 1}`
      const pids = Array.isArray(app.pids) ? app.pids : []
      const appFlows = typeof app.flows === 'number' ? app.flows : 0
      const transports = Array.isArray(app.transports) ? app.transports : []
      const ifaces = Array.isArray(app.ifaces) ? app.ifaces : []
      const remotes = Array.isArray(app.remotes) ? app.remotes : []
      detailedApps.push({
        id: `pc-app-${idx}-${appName.replace(/[^a-zA-Z0-9_-]/g, '_')}`,
        title: appName,
        sub: `${appFlows} ${zh ? '条流' : 'flows'}${transports.length > 0 ? ` · ${transports.join('/').toUpperCase()}` : ''}`,
        kind: zh ? '本机联网应用进程' : 'Observed Local Application',
        color: appPalette[idx % appPalette.length],
        flows: appFlows,
        outbound: typeof app.outbound === 'number' ? app.outbound : 0,
        inbound: typeof app.inbound === 'number' ? app.inbound : 0,
        listening: typeof app.listening === 'number' ? app.listening : 0,
        pids,
        transports,
        ifaces,
        remotes,
      })
    })

    // Fallback only if strata.net hasn't returned real observed apps yet
    if (detailedApps.length === 0) {
      for (const proc of [...software, ...processes].slice(0, 4)) {
        if (detailedApps.some((a) => a.title === proc)) continue
        detailedApps.push({
          id: `scope-app-${proc}`,
          title: proc,
          sub: zh ? '范围监控应用' : 'Scoped App',
          kind: zh ? '用户授权监控目标' : 'User-Scoped Target',
          color: '#3b82f6',
          flows: null,
          outbound: 0,
          inbound: 0,
          listening: 0,
          pids: [],
          transports: [],
          ifaces: [],
          remotes: [],
        })
      }
    }
    if (detailedApps.length === 0) {
      for (const app of activeApps.slice(0, 4)) {
        detailedApps.push({
          id: `app-${app.id}`,
          title: app.name,
          sub: app.pid != null ? `PID ${app.pid}` : app.id,
          kind: zh ? '采集插件进程（等待网络流采样）' : 'Monitor Process (Awaiting flows)',
          color: '#64748b',
          flows: null,
          outbound: 0,
          inbound: 0,
          listening: 0,
          pids: app.pid != null ? [app.pid] : [],
          transports: [],
          ifaces: [],
          remotes: [],
        })
      }
    }
    if (detailedApps.length === 0) {
      detailedApps.push({
        id: 'app-host',
        title: zh ? '本机应用层' : 'Local Applications',
        sub: zh ? '等待实测网络流' : 'Awaiting live flows',
        kind: zh ? '本机应用层' : 'Local App Layer',
        color: '#2563eb',
        flows: null,
        outbound: 0,
        inbound: 0,
        listening: 0,
        pids: [],
        transports: [],
        ifaces: [],
        remotes: [],
      })
    }

    const n: TopoNode3D[] = []
    const e: {
      id: string
      from: string
      to: string
      label: string
      c1: string
      c2: string
      dur: string
      group: 'data' | 'policy'
    }[] = []

    // L1: Real Computer Applications (zero vertical overlap in 2D + spacious 3D orbital arc)
    const appCount = detailedApps.length
    const rowStep = 64
    const topStart = 72
    const selfY = topStart + appCount * rowStep + 14
    const viewH2D = Math.max(440, selfY + 56)

    detailedApps.forEach((app, idx) => {
      const angle = ((idx / Math.max(1, appCount)) - 0.5) * Math.PI * 0.96
      const y2 = topStart + idx * rowStep
      const matchedNicIndex = Math.max(
        0,
        nicList.findIndex((nic) => app.ifaces.some((i) => i.toLowerCase() === nic.toLowerCase())),
      )
      const targetNicId = `nic-${matchedNicIndex >= 0 ? matchedNicIndex : idx % nicList.length}`
      const nodeRadius = app.flows != null ? Math.max(14, Math.min(22, 13 + Math.sqrt(app.flows) * 1.4)) : 15
      const metricPairs: [string, string][] = [
        [zh ? '本机应用程序' : 'Application', app.title],
        [zh ? '关联进程 PID' : 'PIDs', app.pids.length > 0 ? app.pids.join(', ') : '—'],
        [
          zh ? '活跃连接流' : 'Active Flows',
          app.flows != null
            ? `${app.flows}（${zh ? '出站' : 'Out'} ${app.outbound} · ${zh ? '入站' : 'In'} ${app.inbound} · ${zh ? '监听' : 'Listen'} ${app.listening}）`
            : zh ? '等待采样' : 'Pending',
        ],
        [zh ? '传输协议' : 'Transports', app.transports.length > 0 ? app.transports.join(' / ').toUpperCase() : 'TCP / UDP'],
        [zh ? '经过网卡' : 'Interfaces', app.ifaces.length > 0 ? app.ifaces.join(', ') : nicList[0]],
      ]
      if (app.remotes.length > 0) {
        metricPairs.push([zh ? '通信远端端点' : 'Remote Endpoints', app.remotes.join(' · ')])
      }
      n.push({
        id: app.id,
        x: 114,
        y: y2,
        x3: -245 + Math.cos(angle) * 42,
        y3: -76 + (idx - (appCount - 1) / 2) * (152 / Math.max(1, appCount - 1)),
        z3: Math.sin(angle) * 155,
        radius: nodeRadius,
        color: app.color,
        layer: zh ? 'L1 电脑具体应用层' : 'L1 Computer Applications',
        title: app.title,
        sub: app.sub,
        role: app.kind,
        status: app.flows != null ? `${app.flows} ${zh ? '条流' : 'flows'}` : running ? (zh ? '已监控' : 'Watched') : zh ? '待机' : 'Idle',
        group: 'data',
        metrics: metricPairs,
        detail: zh
          ? `本机真实应用程序 ${app.title}（${app.pids.length > 0 ? `PID ${app.pids.join(', ')}` : '系统级归因'}），当前观测到 ${app.flows ?? 0} 条网络流，经由 Windows IP Helper 只读归因，零进程注入。`
          : `Observed local application ${app.title} with ${app.flows ?? 0} active flow(s), attributed read-only via IP Helper.`,
      })
      e.push({
        id: `e-${app.id}-${targetNicId}`,
        from: app.id,
        to: targetNicId,
        label: app.flows != null ? `${app.flows} ${zh ? '流' : 'fl'}` : idx === 0 ? 'PID ↔ Socket' : '',
        c1: app.color,
        c2: '#0ea5e9',
        dur: `${Math.max(1.2, 2.5 - Math.min(1.1, (app.flows ?? 1) * 0.06)).toFixed(2)}s`,
        group: 'data',
      })
    })

    // Self-traffic suppression node
    n.push({
      id: 'self-suppress',
      x: 114,
      y: selfY,
      x3: -175,
      y3: 98,
      z3: -125,
      radius: 14,
      color: '#6366f1',
      layer: zh ? 'L1 电脑具体应用层' : 'L1 Computer Applications',
      title: zh ? '自流量抑制引擎' : 'Self-Traffic Filter',
      sub: zh ? '剔除环回控制面' : 'Control excluded',
      role: zh ? '防观测放大保护' : 'Loop Suppression',
      status: zh ? '强制生效' : 'Enforced',
      group: 'policy',
      metrics: [
        [zh ? '已抑制自流量' : 'Suppressed', typeof result?.suppressed_self === 'number' ? String(result.suppressed_self) : '—'],
        [zh ? '过滤目标' : 'Target', zh ? '本机桥接 & IPC 管道' : 'Loopback bridge & IPC'],
        [zh ? '防放大机制' : 'Protection', zh ? '零自激写盘' : 'Zero self-amplification'],
      ],
      detail: zh
        ? '自动识别并剔除 WinStrata 桌面桥接与插件间本地通信，避免“观测行为本身制造额外日志”。'
        : 'Suppresses WinStrata local bridge and IPC traffic from flow accounting.',
    })
    e.push({
      id: 'e-self-nic',
      from: 'self-suppress',
      to: 'nic-0',
      label: zh ? '剔除自流量' : 'Suppress',
      c1: '#6366f1',
      c2: '#0ea5e9',
      dur: '2.8s',
      group: 'policy',
    })

    // L2: Scoped NICs (enriched with real iface_details!) + Route/ARP Node
    const midY = Math.round(viewH2D * 0.44)
    nicList.forEach((nic, i) => {
      const zOff = nicList.length === 1 ? 0 : (i - (nicList.length - 1) / 2) * 130
      const info = rawIfaces.find((item) => (item.name ?? '').toLowerCase() === nic.toLowerCase())
      const ipStr = info?.ips && info.ips.length > 0 ? info.ips.join(', ') : null
      const gwStr = info?.gateways && info.gateways.length > 0 ? info.gateways.join(', ') : null
      n.push({
        id: `nic-${i}`,
        x: 348,
        y: nicList.length === 1 ? midY - 40 : 108 + i * 96,
        x3: -50,
        y3: -28 + i * 38,
        z3: zOff,
        radius: 19,
        color: '#0ea5e9',
        layer: zh ? 'L2 网卡与系统栈' : 'L2 NIC & OS Stack',
        title: nic.length > 20 ? `${nic.slice(0, 18)}…` : nic,
        sub: ipStr ? ipStr : zh ? `授权接口 #${i + 1}` : `Scoped NIC #${i + 1}`,
        role: info?.kind ? `${info.kind.toUpperCase()} · ${zh ? '授权接口' : 'Scoped NIC'}` : zh ? '授权采集边界' : 'Scoped Interface',
        status: running ? (zh ? '观测中' : 'Observing') : zh ? '待机' : 'Idle',
        group: 'data',
        metrics: [
          [zh ? '完整接口名' : 'Interface', nic],
          [zh ? '接口类型' : 'Kind', info?.kind ?? '—'],
          [zh ? '本机 IP 地址' : 'IP Addresses', ipStr ?? '—'],
          [zh ? '默认网关' : 'Gateway', gwStr ?? '—'],
          [zh ? '抓包留存策略' : 'Capture', captureState ?? 'memory_only'],
        ],
        detail: zh
          ? `授权网卡接口节点（${nic}），仅在用户授权范围内执行只读统计与连接快照。`
          : `User-scoped NIC node (${nic}) performing read-only observation.`,
      })
      e.push({
        id: `e-nic-${i}-flow`,
        from: `nic-${i}`,
        to: 'flow-ledger',
        label: i === 0 ? (flows !== null ? `${flows} flows` : 'TCP/UDP') : '',
        c1: '#0ea5e9',
        c2: '#10b981',
        dur: `${1.6 + i * 0.3}s`,
        group: 'data',
      })
    })

    n.push({
      id: 'route-arp',
      x: 348,
      y: selfY,
      x3: -42,
      y3: 92,
      z3: 105,
      radius: 16,
      color: '#14b8a6',
      layer: zh ? 'L2 网卡与系统栈' : 'L2 NIC & OS Stack',
      title: zh ? '路由 · ARP · 代理' : 'Routes · ARP · Proxy',
      sub:
        routeCount !== null || arpCount !== null
          ? `${zh ? '路由' : 'Routes'} ${routeCount ?? '—'} · ARP ${arpCount ?? '—'}`
          : 'GetIpForward / IpNet',
      role: zh ? 'L2/L3 系统拓扑元数据' : 'L2/L3 Metadata',
      status: routeCount !== null ? (zh ? '已采样' : 'Sampled') : zh ? '按需查询' : 'On demand',
      group: 'policy',
      metrics: [
        [zh ? '路由条目' : 'Routes', routeCount !== null ? String(routeCount) : zh ? '点击“查询拓扑状态”' : 'Click Topology'],
        [zh ? 'ARP 邻接' : 'ARP Table', arpCount !== null ? String(arpCount) : '—'],
        [zh ? '代理/防火墙' : 'Proxy/FW', zh ? 'HKCU / HKLM 只读' : 'HKCU / HKLM read-only'],
      ],
      detail: zh
        ? '通过 GetIpForwardTable、GetIpNetTable 及系统代理/防火墙只读键构建网关与局域网邻接关系。'
        : 'Reads forwarding tables, ARP neighbors, and proxy/firewall settings read-only.',
    })

    // L3: Central Flow Ledger Hub + Bounded RAM Ring
    n.push({
      id: 'flow-ledger',
      x: 585,
      y: midY - 45,
      x3: 105,
      y3: -22,
      z3: 0,
      radius: 24,
      color: '#10b981',
      layer: zh ? 'L3 传输与流表核心' : 'L3 Flow Core',
      title: zh ? '实时活跃连接流表' : 'Active Flow Ledger',
      sub: flows !== null ? `${flows} ${zh ? '条活跃流' : 'active flows'}` : zh ? '等待采样' : 'Pending',
      role: zh ? 'TCP/UDP 五元组枢纽' : '5-Tuple Hub',
      status: flows !== null ? `${flows} ${zh ? '条' : ''}` : zh ? '待机' : 'Idle',
      group: 'data',
      metrics: [
        [zh ? '当前活跃流数' : 'Observed Flows', flows !== null ? String(flows) : '—'],
        [zh ? '汇总统计文件' : 'Stats File', 'stats.json (Protected DACL)'],
        [zh ? '内存留存边界' : 'Retention', zh ? '未标记流仅留内存' : 'Untagged RAM-only'],
      ],
      detail: zh
        ? '3D 拓扑核心枢纽：汇总各应用与授权接口的 TCP/UDP 五元组流表；未标记原始报文严格停留内存不落盘。'
        : 'Central hub aggregating TCP/UDP 5-tuple flows across apps and interfaces.',
    })

    n.push({
      id: 'mem-ring',
      x: 585,
      y: midY + 95,
      x3: 105,
      y3: 88,
      z3: -115,
      radius: 16,
      color: '#f59e0b',
      layer: zh ? 'L3 传输与流表核心' : 'L3 Flow Core',
      title: zh ? '有界内存环形缓冲' : 'Bounded RAM Ring',
      sub: zh ? '零静默落盘 · 有界配额' : 'Zero silent disk write',
      role: zh ? '内存防爆与缺口审计' : 'Memory Guard',
      status: zh ? '有界隔离' : 'Bounded',
      group: 'policy',
      metrics: [
        [zh ? '溢出策略' : 'Overflow', zh ? '记录显式缺口标记' : 'Explicit gap markers'],
        [zh ? '原始报文落盘' : 'Raw Disk', zh ? '默认禁止' : 'Denied by default'],
      ],
      detail: zh
        ? '固定上限内存环承载原始报文头，超额时按策略释放并写入诚实缺口标记。'
        : 'Fixed-capacity memory ring recording honest gap markers under burst.',
    })

    // L4: Policy, PCAPNG Export & LAN Discovery Boundary
    n.push({
      id: 'pcap-gate',
      x: 812,
      y: midY - 45,
      x3: 240,
      y3: -58,
      z3: 85,
      radius: 18,
      color: '#ec4899',
      layer: zh ? 'L4 策略与导出出口' : 'L4 Policy & Export',
      title: zh ? '标记风险 PCAPNG 出口' : 'Tagged PCAPNG Gate',
      sub: captureState ?? (zh ? '仅标记风险可导出' : 'Tagged risk only'),
      role: zh ? '受控取证留存策略' : 'Forensic Export Gate',
      status: captureState ?? 'memory_only',
      group: 'policy',
      metrics: [
        [zh ? '当前策略' : 'Policy', captureState ?? 'memory_only'],
        [zh ? '导出格式' : 'Format', 'Wireshark .pcapng (已核验)'],
        [zh ? '删除确认' : 'Deletion', zh ? '受信任宿主确认' : 'Trusted host confirm'],
      ],
      detail: zh
        ? '只有显式标记为风险的连接才允许经 Core::export_pcapng 导出标准 .pcapng 文件。'
        : 'Only risk-tagged flows are eligible for standard .pcapng export.',
    })

    n.push({
      id: 'lan-discovery',
      x: 812,
      y: midY + 95,
      x3: 240,
      y3: 75,
      z3: -85,
      radius: 17,
      color: '#a855f7',
      layer: zh ? 'L4 策略与导出出口' : 'L4 Policy & Export',
      title: zh ? '局域网发现控制闸' : 'LAN Discovery Gate',
      sub: discoveryText,
      role: zh ? '零静默扫描边界' : 'Zero Silent Scan',
      status: zh ? '默认关闭' : 'Off by default',
      group: 'policy',
      metrics: [
        [zh ? '发现状态' : 'Discovery', discoveryText],
        [zh ? '主动发包' : 'Active Probe', zh ? '未经授权严禁发包' : 'Opt-in only'],
      ],
      detail: zh
        ? '局域网发现默认关闭且扫描计数为 0；仅在用户显式触发授权后运行。'
        : 'LAN discovery remains disabled with zero scans unless explicitly triggered.',
    })

    e.push(
      { id: 'e-nic-ring', from: 'nic-0', to: 'mem-ring', label: zh ? '报文头' : 'Headers', c1: '#0ea5e9', c2: '#f59e0b', dur: '2.4s', group: 'policy' },
      { id: 'e-route-flow', from: 'route-arp', to: 'flow-ledger', label: zh ? '网关/ARP' : 'L2/L3', c1: '#14b8a6', c2: '#10b981', dur: '2.7s', group: 'policy' },
      { id: 'e-flow-pcap', from: 'flow-ledger', to: 'pcap-gate', label: zh ? '标记导出' : 'Tagged', c1: '#10b981', c2: '#ec4899', dur: '2.1s', group: 'data' },
      { id: 'e-ring-pcap', from: 'mem-ring', to: 'pcap-gate', label: 'PCAPNG', c1: '#f59e0b', c2: '#ec4899', dur: '2.5s', group: 'policy' },
      { id: 'e-route-disc', from: 'route-arp', to: 'lan-discovery', label: zh ? '邻接边界' : 'Scope', c1: '#14b8a6', c2: '#a855f7', dur: '3.0s', group: 'policy' },
    )

    return { nodes: n, edges: e, viewH2D }
  }, [activeApps, software, processes, nicList, interfaces.length, flows, captureState, routeCount, arpCount, discoveryText, result, running, zh])

  const byId = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes])

  // 3D Perspective Projection
  const project3D = (x3: number, y3: number, z3: number) => {
    const cy = Math.cos(yaw)
    const sy = Math.sin(yaw)
    const cp = Math.cos(pitch)
    const sp = Math.sin(pitch)
    // Rotate around Y (yaw)
    const rx = x3 * cy - z3 * sy
    const rz1 = x3 * sy + z3 * cy
    // Rotate around X (pitch)
    const ry = y3 * cp - rz1 * sp
    const rz = y3 * sp + rz1 * cp
    const fov = 780
    const dist = 840
    const scale = (fov / Math.max(240, dist + rz)) * zoom
    return {
      sx: 463 + rx * scale,
      sy: 214 + ry * scale,
      z: rz,
      scale,
    }
  }

  const projectedNodes = useMemo(() => {
    return nodes
      .map((node) => ({ node, p: project3D(node.x3, node.y3, node.z3) }))
      .sort((a, b) => b.p.z - a.p.z) // Painter's algorithm: far -> near
  }, [nodes, yaw, pitch, zoom])

  const projectedById = useMemo(() => new Map(projectedNodes.map((item) => [item.node.id, item.p])), [projectedNodes])

  const floorLines = useMemo(() => {
    const lines: { x1: number; y1: number; x2: number; y2: number }[] = []
    const yFloor = 138
    for (let i = -280; i <= 280; i += 70) {
      const a = project3D(i, yFloor, -200)
      const b = project3D(i, yFloor, 200)
      lines.push({ x1: a.sx, y1: a.sy, x2: b.sx, y2: b.sy })
    }
    for (let j = -200; j <= 200; j += 50) {
      const a = project3D(-280, yFloor, j)
      const b = project3D(280, yFloor, j)
      lines.push({ x1: a.sx, y1: a.sy, x2: b.sx, y2: b.sy })
    }
    return lines
  }, [yaw, pitch, zoom])

  const lanes = [
    { x: 18, w: 194, label: zh ? 'L1 · 应用与进程归因层' : 'L1 · Apps & Attribution', tint: 'rgb(37 99 235 / 0.06)' },
    { x: 224, w: 242, label: zh ? 'L2 · 系统网络栈与授权网卡' : 'L2 · OS Stack & Scoped NICs', tint: 'rgb(14 165 233 / 0.06)' },
    { x: 478, w: 214, label: zh ? 'L3 · 传输流表与内存环' : 'L3 · Flow Ledger & RAM Ring', tint: 'rgb(16 185 129 / 0.06)' },
    { x: 704, w: 204, label: zh ? 'L4 · 策略边界与导出出口' : 'L4 · Policy & Export Gate', tint: 'rgb(236 72 153 / 0.06)' },
  ]

  return (
    <div className='flex flex-col gap-2.5'>
      {/* Professional 3D / 2D Topology Toolbar */}
      <div className='flex flex-wrap items-center justify-between gap-2 text-xs'>
        <div className='flex flex-wrap items-center gap-2'>
          <div className='ws-seg'>
            <button type='button' className={`ws-seg-btn${viewMode === '3d' ? ' active' : ''}`} onClick={() => setViewMode('3d')}>
              {zh ? '✦ 3D 立体交互拓扑' : '✦ 3D Interactive'}
            </button>
            <button type='button' className={`ws-seg-btn${viewMode === '2d' ? ' active' : ''}`} onClick={() => setViewMode('2d')}>
              {zh ? '2D 四层泳道图' : '2D 4-Layer Map'}
            </button>
          </div>
          <div className='ws-seg'>
            {(['all', 'data', 'policy'] as const).map((mode) => (
              <button
                key={mode}
                type='button'
                className={`ws-seg-btn${layerFilter === mode ? ' active' : ''}`}
                onClick={() => setLayerFilter(mode)}
              >
                {mode === 'all'
                  ? zh ? '全链路' : 'All'
                  : mode === 'data'
                    ? zh ? '实时数据流' : 'Data Path'
                    : zh ? '安全边界' : 'Policy'}
              </button>
            ))}
          </div>
        </div>
        <div className='flex flex-wrap items-center gap-1.5'>
          <span className='ws-badge-blue'>{nodes.length} {zh ? '节点' : 'Nodes'} · {edges.length} {zh ? '链路' : 'Links'}</span>
          {viewMode === '3d' ? (
            <button
              type='button'
              className='ws-pill-btn'
              onClick={() => {
                setYaw(-0.48)
                setPitch(0.42)
                setZoom(1.0)
              }}
            >
              {zh ? '复位视角' : 'Reset 3D'}
            </button>
          ) : null}
          <button type='button' className='ws-pill-btn' onClick={() => setAnimate((v) => !v)}>
            {animate ? (zh ? '⏸ 暂停动效' : '⏸ Pause') : (zh ? '▶ 恢复动效' : '▶ Play')}
          </button>
        </div>
      </div>

      {viewMode === '3d' ? (
        <div
          className='ws-topo-3d-stage rounded-2xl border border-border/60 bg-background/25 p-1.5 overflow-hidden relative'
          onPointerDown={(event) => {
            if ((event.target as HTMLElement).closest('[data-topo-node]')) return
            dragRef.current = { x: event.clientX, y: event.clientY, yaw, pitch }
          }}
          onPointerMove={(event) => {
            const drag = dragRef.current
            if (!drag) return
            const dx = event.clientX - drag.x
            const dy = event.clientY - drag.y
            setYaw(drag.yaw + dx * 0.008)
            setPitch(Math.max(-0.9, Math.min(1.05, drag.pitch + dy * 0.007)))
          }}
          onPointerUp={() => { dragRef.current = null }}
          onPointerLeave={() => { dragRef.current = null }}
          onWheel={(event) => {
            event.preventDefault()
            setZoom((prev) => Math.max(0.65, Math.min(1.65, prev - event.deltaY * 0.0008)))
          }}
        >
          <div className='absolute top-2.5 left-3 z-10 pointer-events-none flex items-center gap-2 text-[10.5px] text-muted-foreground'>
            <span className='ws-badge-blue'>{zh ? '鼠标左键拖拽 360° 旋转 · 滚轮缩放 · 点击任意立体节点深度分析' : 'Drag to orbit 360° · Scroll to zoom · Click any 3D node'}</span>
          </div>

          <svg viewBox='0 0 926 408' className='w-full h-auto block'>
            <defs>
              {edges.map((edge) => {
                const a = projectedById.get(edge.from)
                const b = projectedById.get(edge.to)
                if (!a || !b) return null
                return (
                  <linearGradient
                    key={`g3-${edge.id}`}
                    id={`ws-g3-${edge.id}`}
                    gradientUnits='userSpaceOnUse'
                    x1={a.sx}
                    y1={a.sy}
                    x2={b.sx}
                    y2={b.sy}
                  >
                    <stop offset='0%' stopColor={edge.c1} />
                    <stop offset='100%' stopColor={edge.c2} />
                  </linearGradient>
                )
              })}
            </defs>

            {/* 3D Perspective Floor Grid */}
            {floorLines.map((l, i) => (
              <line
                key={i}
                x1={l.x1}
                y1={l.y1}
                x2={l.x2}
                y2={l.y2}
                stroke='currentColor'
                strokeOpacity='0.1'
                strokeWidth='1'
              />
            ))}

            {/* 3D Curved Data-Exchange Links + Real-Time Orbiting Packets */}
            {edges.map((edge, idx) => {
              const a = projectedById.get(edge.from)
              const b = projectedById.get(edge.to)
              if (!a || !b) return null
              const dimmed = layerFilter !== 'all' && edge.group !== layerFilter
              const mx = (a.sx + b.sx) / 2
              const my = (a.sy + b.sy) / 2 - 26 * ((a.scale + b.scale) / 2)
              const d = `M ${a.sx.toFixed(1)} ${a.sy.toFixed(1)} Q ${mx.toFixed(1)} ${my.toFixed(1)} ${b.sx.toFixed(1)} ${b.sy.toFixed(1)}`
              // Compute quadratic bezier particle position at t
              const t = (pulsePhase + idx * 0.13) % 1
              const inv = 1 - t
              const px = inv * inv * a.sx + 2 * inv * t * mx + t * t * b.sx
              const py = inv * inv * a.sy + 2 * inv * t * my + t * t * b.sy
              return (
                <g key={edge.id} opacity={dimmed ? 0.14 : 0.92}>
                  <path d={d} fill='none' stroke={`url(#ws-g3-${edge.id})`} strokeWidth='4.5' opacity='0.16' />
                  <path
                    d={d}
                    fill='none'
                    stroke={`url(#ws-g3-${edge.id})`}
                    strokeWidth={Math.max(1.4, 2.2 * ((a.scale + b.scale) / 2))}
                    strokeDasharray={edge.group === 'policy' ? '5 4' : undefined}
                  />
                  {running && !dimmed ? (
                    <circle
                      cx={px}
                      cy={py}
                      r={Math.max(2.6, 4.2 * ((a.scale + b.scale) / 2))}
                      fill={edge.c2}
                      stroke='#ffffff'
                      strokeWidth='1.1'
                    />
                  ) : null}
                </g>
              )
            })}

            {/* Depth-Sorted 3D Floating Sphere + Glass Label Nodes */}
            {projectedNodes.map(({ node, p }) => {
              const dimmed = layerFilter !== 'all' && node.group !== layerFilter
              const active = selectedId === node.id
              const r = Math.max(11, node.radius * p.scale)
              const floorShadow = project3D(node.x3, 138, node.z3)
              return (
                <g
                  key={node.id}
                  data-topo-node={node.id}
                  style={{ cursor: 'pointer' }}
                  opacity={dimmed ? 0.24 : Math.max(0.58, Math.min(1, p.scale * 1.05))}
                  onClick={() => onSelectNode(node)}
                >
                  {/* Vertical drop stem to 3D floor for depth perception */}
                  <line
                    x1={p.sx}
                    y1={p.sy + r}
                    x2={floorShadow.sx}
                    y2={floorShadow.sy}
                    stroke={node.color}
                    strokeOpacity='0.22'
                    strokeDasharray='2 3'
                  />
                  <ellipse
                    cx={floorShadow.sx}
                    cy={floorShadow.sy}
                    rx={r * 0.72}
                    ry={r * 0.26}
                    fill={node.color}
                    opacity='0.16'
                  />
                  {/* Outer halo + 3D sphere */}
                  <circle cx={p.sx} cy={p.sy} r={r * 1.48} fill={node.color} opacity={active ? 0.28 : 0.13} />
                  <circle
                    cx={p.sx}
                    cy={p.sy}
                    r={r}
                    fill={node.color}
                    stroke={active ? '#ffffff' : 'rgb(255 255 255 / 0.78)'}
                    strokeWidth={active ? 2.6 : 1.5}
                  />
                  {/* Specular 3D highlight on sphere */}
                  <circle cx={p.sx - r * 0.3} cy={p.sy - r * 0.3} r={r * 0.28} fill='#ffffff' opacity='0.58' />
                  {/* Crisp node title & sub-metric */}
                  <text
                    x={p.sx}
                    y={p.sy + r + 13}
                    textAnchor='middle'
                    fontSize={Math.max(9.5, Math.min(12.5, 11 * p.scale))}
                    fontWeight='700'
                    fill='currentColor'
                  >
                    {node.title.length > 16 ? `${node.title.slice(0, 15)}…` : node.title}
                  </text>
                  <text
                    x={p.sx}
                    y={p.sy + r + 25}
                    textAnchor='middle'
                    fontSize={Math.max(8.5, Math.min(10.5, 9.5 * p.scale))}
                    fill='var(--muted-foreground)'
                  >
                    {node.sub.length > 20 ? `${node.sub.slice(0, 19)}…` : node.sub}
                  </text>
                </g>
              )
            })}
          </svg>
        </div>
      ) : (
        <div className='rounded-2xl border border-border/60 bg-background/25 p-2 overflow-hidden'>
          <svg viewBox={`0 0 926 ${viewH2D}`} className='w-full h-auto block'>
            <defs>
              <pattern id='ws-topo-grid' width='24' height='24' patternUnits='userSpaceOnUse'>
                <path d='M 24 0 L 0 0 0 24' fill='none' stroke='currentColor' strokeOpacity='0.06' strokeWidth='1' />
              </pattern>
              {edges.map((edge) => {
                const a = byId.get(edge.from)
                const b = byId.get(edge.to)
                if (!a || !b) return null
                return (
                  <linearGradient
                    key={`grad-${edge.id}`}
                    id={`ws-grad-${edge.id}`}
                    gradientUnits='userSpaceOnUse'
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                  >
                    <stop offset='0%' stopColor={edge.c1} />
                    <stop offset='100%' stopColor={edge.c2} />
                  </linearGradient>
                )
              })}
            </defs>

            <rect x='0' y='0' width='926' height={viewH2D} rx='14' fill='url(#ws-topo-grid)' />

            {lanes.map((lane) => (
              <g key={lane.label}>
                <rect
                  x={lane.x}
                  y='12'
                  width={lane.w}
                  height={viewH2D - 24}
                  rx='14'
                  fill={lane.tint}
                  stroke='currentColor'
                  strokeOpacity='0.1'
                  strokeDasharray='4 4'
                />
                <text
                  x={lane.x + lane.w / 2}
                  y='34'
                  textAnchor='middle'
                  fontSize='11'
                  fontWeight='700'
                  fill='currentColor'
                  opacity='0.72'
                >
                  {lane.label}
                </text>
              </g>
            ))}

            {edges.map((edge) => {
              const a = byId.get(edge.from)
              const b = byId.get(edge.to)
              if (!a || !b) return null
              const dimmed = layerFilter !== 'all' && edge.group !== layerFilter
              const x1 = a.x + 76
              const x2 = b.x - 76
              const mx = (x1 + x2) / 2
              const d = `M ${x1} ${a.y} C ${mx} ${a.y}, ${mx} ${b.y}, ${x2} ${b.y}`
              const midY = (a.y + b.y) / 2 - 7
              return (
                <g key={edge.id} opacity={dimmed ? 0.16 : 1}>
                  <path d={d} fill='none' stroke={`url(#ws-grad-${edge.id})`} strokeWidth='4.5' opacity='0.18' />
                  <path
                    id={`ws-path-${edge.id}`}
                    d={d}
                    fill='none'
                    stroke={`url(#ws-grad-${edge.id})`}
                    strokeWidth='2'
                    className={running && animate && !dimmed ? 'ws-topo-stream' : undefined}
                  />
                  {edge.label ? (
                    <text x={mx} y={midY} textAnchor='middle' fontSize='9.5' fontWeight='600' fill='currentColor' opacity='0.72'>
                      {edge.label}
                    </text>
                  ) : null}
                  {running && animate && !dimmed ? (
                    <circle r='3.8' fill={edge.c2} stroke='#ffffff' strokeWidth='1.1'>
                      <animateMotion dur={edge.dur} repeatCount='indefinite'>
                        <mpath href={`#ws-path-${edge.id}`} />
                      </animateMotion>
                    </circle>
                  ) : null}
                </g>
              )
            })}

            {nodes.map((node) => {
              const dimmed = layerFilter !== 'all' && node.group !== layerFilter
              const active = selectedId === node.id
              return (
                <g
                  key={node.id}
                  transform={`translate(${node.x - 76}, ${node.y - 26})`}
                  style={{ cursor: 'pointer' }}
                  opacity={dimmed ? 0.28 : 1}
                  onClick={() => onSelectNode(node)}
                >
                  <rect
                    width='152'
                    height='52'
                    rx='11'
                    fill='var(--ws-panel-bg)'
                    stroke={active ? '#2563eb' : node.color}
                    strokeWidth={active ? '2.4' : '1.4'}
                    strokeOpacity={active ? '1' : '0.68'}
                  />
                  <rect x='0' y='0' width='5' height='52' rx='2.5' fill={node.color} />
                  <circle cx='16' cy='15' r='4.2' fill={node.color} />
                  <text x='26' y='18.5' fontSize='10.5' fontWeight='700' fill='currentColor'>
                    {node.title.length > 14 ? `${node.title.slice(0, 13)}…` : node.title}
                  </text>
                  <text x='14' y='32.5' fontSize='9' fill='var(--muted-foreground)'>
                    {node.sub.length > 19 ? `${node.sub.slice(0, 18)}…` : node.sub}
                  </text>
                  <text x='14' y='45' fontSize='8.5' fontWeight='700' fill={node.color}>
                    ● {node.status}
                  </text>
                </g>
              )
            })}
          </svg>
        </div>
      )}
    </div>
  )
}
