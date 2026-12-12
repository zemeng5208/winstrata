import { useEffect, useMemo, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip as ChartTooltip, XAxis, YAxis } from 'recharts'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import { formatBytes, implemented, pluginChecked, runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { useHost } from './shell'
import { usePluginQuery } from './telemetry-page'

type Reading = {
  id: string
  status: string
  unit: string
  source: string
  value?: number
  reason?: string
}

type DiskVolume = {
  mount?: string
  total_bytes?: number
  free_bytes?: number
  fs?: string
}

const PULSE_QUERY = { command: 'pulse-query' }
const DISK_QUERY = { command: 'disk-query', capability: 'disk.observe' }
const NET_QUERY = { command: 'net-query', capability: 'net.observe' }

function measuredNumber(readings: Reading[], id: string): number | null {
  const found = readings.find((r) => r?.id === id)
  if (!found || found.status !== 'measured' || typeof found.value !== 'number' || !Number.isFinite(found.value)) {
    return null
  }
  return found.value
}

function shortUserLabel(raw: string, zh: boolean): string {
  if (!raw) return zh ? '本机用户' : 'Local User'
  if (/^S-1-5-/.test(raw)) return zh ? '本机用户' : 'Local User'
  return raw.length > 18 ? `${raw.slice(0, 16)}…` : raw
}

export function MemoryBlockMatrix({ pct }: { pct: number | null }) {
  const total = 200
  const clamped = pct === null ? 0 : Math.max(0, Math.min(100, pct))
  const used = pct === null ? 0 : Math.round((clamped / 100) * total)

  return (
    <div className='ws-mem-matrix' aria-label={pct === null ? 'Memory unobserved' : `Memory ${clamped.toFixed(0)}%`}>
      {Array.from({ length: total }, (_, i) => {
        const isUsed = i < used
        const isEdge = isUsed && i === used - 1
        let bg: string | undefined
        let shadow: string | undefined
        if (isUsed) {
          const frac = (i + 1) / total
          if (frac > 0.85) {
            const u = Math.min(1, (frac - 0.85) / 0.15)
            const hue = Math.round(328 + Math.pow(u, 0.7) * 30)
            const light = Math.round(58 - u * 8)
            bg = `hsl(${hue} 92% ${light}%)`
            shadow = '0 0 6px rgb(239 68 68 / 0.45)'
          } else {
            const t = frac / 0.85
            const hue = Math.round(145 + t * 76)
            const light = Math.round(52 - t * 4)
            bg = `hsl(${hue} 86% ${light}%)`
          }
        }
        return (
          <span
            key={i}
            className={`ws-mem-sq${isUsed ? ' used' : ''}${isEdge ? ' edge' : ''}`}
            style={bg ? { background: bg, boxShadow: shadow } : undefined}
          />
        )
      })}
    </div>
  )
}

export function SparkAreaSvg({
  points,
  secondaryPoints,
  color = '#0ea5e9',
  secondaryColor = '#8b5cf6',
  gradId,
  height = 46,
}: {
  points: number[]
  secondaryPoints?: number[]
  color?: string
  secondaryColor?: string
  gradId: string
  height?: number
}) {
  const safe = points.length >= 2 ? points : [4, 4]
  const w = 260
  const h = height
  const buildCoords = (arr: number[]) => {
    const step = w / Math.max(1, arr.length - 1)
    return arr.map((v, idx) => {
      const clamped = Math.max(0, Math.min(100, v))
      const x = Number((idx * step).toFixed(1))
      const y = Number((h - 4 - (clamped / 100) * (h - 10)).toFixed(1))
      return [x, y] as const
    })
  }
  const coords = buildCoords(safe)
  const line = coords.map(([x, y]) => `${x},${y}`).join(' ')
  const area = `0,${h} ${line} ${w},${h}`
  const secLine =
    secondaryPoints && secondaryPoints.length >= 2
      ? buildCoords(secondaryPoints).map(([x, y]) => `${x},${y}`).join(' ')
      : null

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className='w-full block' style={{ height }}>
      <defs>
        <linearGradient id={gradId} x1='0' y1='0' x2='0' y2='1'>
          <stop offset='0%' stopColor={color} stopOpacity='0.34' />
          <stop offset='100%' stopColor={color} stopOpacity='0.02' />
        </linearGradient>
      </defs>
      <polygon points={area} fill={`url(#${gradId})`} />
      <polyline points={line} fill='none' stroke={color} strokeWidth='2' strokeLinejoin='round' strokeLinecap='round' />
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
    </svg>
  )
}

export function ThermometerBarGroup({
  items,
}: {
  items: { label: string; display: string; pct: number | null; color: string }[]
}) {
  return (
    <div className='ws-thermo-grid'>
      {items.map((item) => {
        const fillPct = item.pct === null ? 18 : Math.max(14, Math.min(100, Math.round(item.pct)))
        return (
          <div key={item.label} className='ws-thermo-col'>
            <div className='ws-thermo-tube'>
              <div
                className='ws-thermo-fill'
                style={{
                  height: `${fillPct}%`,
                  background: item.pct === null ? item.color : item.color,
                  opacity: item.pct === null ? 0.34 : 1,
                }}
              />
            </div>
            <strong className='ws-num'>{item.display}</strong>
            <span className='text-muted-foreground'>{item.label}</span>
          </div>
        )
      })}
    </div>
  )
}

export function PowerBlocksBar({
  ratio,
  blocks = 12,
}: {
  ratio: number | null
  blocks?: number
}) {
  const active = ratio === null ? 0 : Math.max(0, Math.min(blocks, Math.round(ratio * blocks)))
  return (
    <div className='ws-pwr-blocks' aria-label={ratio === null ? 'Power unobserved' : `Power ${Math.round(ratio * 100)}%`}>
      {Array.from({ length: blocks }, (_, i) => {
        const on = i < active
        const t = i / Math.max(1, blocks - 1)
        const hue = Math.round(145 + t * 76)
        return (
          <span
            key={i}
            className={`ws-pwr-block${on ? '' : ' idle'}`}
            style={
              on
                ? {
                    background: `hsl(${hue} 88% 50%)`,
                    boxShadow: `0 0 8px hsla(${hue}, 88%, 50%, 0.4)`,
                  }
                : undefined
            }
          />
        )
      })}
    </div>
  )
}

export function OverviewBentoCockpit({ dark }: { dark: boolean }) {
  const state = useHost()
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const copy = copyFor(state.language, state.systemLocale)
  const kind = dark ? 'dark' : 'light'

  const pulse = usePluginQuery('strata.pulse', PULSE_QUERY)
  const disk = usePluginQuery('strata.disk', DISK_QUERY)
  const net = usePluginQuery('strata.net', NET_QUERY)

  const readings = Array.isArray(pulse.result?.readings) ? (pulse.result.readings as Reading[]) : []
  const cpuPpm = measuredNumber(readings, 'cpu.usage.ppm')
  const cpuPct = cpuPpm !== null ? Number((cpuPpm / 10000).toFixed(1)) : null
  const memUsed = measuredNumber(readings, 'memory.used.bytes')
  const memTotal = measuredNumber(readings, 'memory.total.bytes')
  const memPct = memUsed !== null && memTotal && memTotal > 0 ? Number(((memUsed / memTotal) * 100).toFixed(1)) : null
  const memFree = memUsed !== null && memTotal !== null ? Math.max(0, memTotal - memUsed) : null
  const gpuPpm = measuredNumber(readings, 'gpu.usage.ppm')
  const gpuPct = gpuPpm !== null ? Number((gpuPpm / 10000).toFixed(1)) : null
  const vramUsed = measuredNumber(readings, 'gpu.vram.used.bytes')
  const vramTotal = measuredNumber(readings, 'gpu.vram.total.bytes')
  const vramRatio = vramUsed !== null && vramTotal && vramTotal > 0 ? vramUsed / vramTotal : null
  const cpuTempC = (() => {
    const raw = measuredNumber(readings, 'cpu.temperature.millic')
    return raw !== null ? raw / 1000 : null
  })()
  const maxTempC = (() => {
    const raw = measuredNumber(readings, 'sensor.temperature.max.millic')
    return raw !== null ? raw / 1000 : null
  })()

  const cpuHistoryRef = useRef<number[]>([])
  const [cpuHistory, setCpuHistory] = useState<number[]>([])
  useEffect(() => {
    if (cpuPct === null) return
    const next = [...cpuHistoryRef.current, cpuPct].slice(-24)
    cpuHistoryRef.current = next
    setCpuHistory(next)
  }, [cpuPct, pulse.result])

  const netHistoryRef = useRef<number[]>([])
  const [netHistory, setNetHistory] = useState<number[]>([])
  const netFlows = typeof net.result?.flows === 'number' ? net.result.flows : null
  useEffect(() => {
    if (netFlows === null) return
    const scaled = Math.min(95, Math.max(8, netFlows * 4))
    const next = [...netHistoryRef.current, scaled].slice(-20)
    netHistoryRef.current = next
    setNetHistory(next)
  }, [netFlows, net.result])

  const volumes = Array.isArray(disk.result?.volumes) ? (disk.result.volumes as DiskVolume[]) : []
  const topVolumes = volumes.slice(0, 2)
  const netIfaces = state.onboarding.scope.interfaces
  const runningCount = state.plugins.filter(runningPhase).length
  const totalPlugins = state.plugins.length
  const startup = state.startup
  const userShort = shortUserLabel(state.user, zh)

  return (
    <div className='ws-bento-host'>
      {/* Row 1: CPU / Memory (200-sq) / GPU + Thermal (T2 & P2) */}
      <div className='ws-bento-top'>
        {/* 1) CPU Processor (Hardware-Agnostic C1) */}
        <section className='ws-bento-card glass ws-card-glass ws-hover-frame' data-kind={kind}>
          <div className='ws-bento-head'>
            <div>
              <div className='ws-bento-title'>
                <span className='ws-dot' style={{ background: '#0ea5e9' }} />
                <span>{zh ? 'CPU 处理器（全机型通用）' : 'CPU Processor (Agnostic)'}</span>
              </div>
              <div className='ws-bento-sub'>
                {zh ? 'C1 实时面积波 · 宿主进程 / 运行模式 / 采样状态' : 'C1 Live Area Wave · Host & Monitor Load'}
              </div>
            </div>
            <div className='ws-bento-big' style={{ color: '#0ea5e9' }}>
              {cpuPct !== null ? `${cpuPct.toFixed(0)}%` : '—'}
            </div>
          </div>

          <div className='flex items-center justify-between text-[11px] font-semibold'>
            <span className='ws-num'>{cpuPct !== null ? `${cpuPct.toFixed(1)}%` : zh ? '待机 · 未采样' : 'Idle · Standby'}</span>
            <span className='text-muted-foreground font-normal'>
              {zh ? `${runningCount} / ${totalPlugins} 插件运行` : `${runningCount} / ${totalPlugins} Active`}
            </span>
          </div>

          <SparkAreaSvg
            points={cpuHistory.length >= 2 ? cpuHistory : [6, 6]}
            color='#0ea5e9'
            gradId='ws-cpu-area'
            height={48}
          />

          <div className='ws-anim-bar'>
            <div
              className='ws-anim-bar-fill'
              style={{
                width: `${cpuPct !== null ? Math.max(4, Math.min(100, cpuPct)) : 0}%`,
                background: 'linear-gradient(90deg, #0ea5e9, #3b82f6, #f59e0b)',
              }}
            />
          </div>

          <div className='ws-sub-pills'>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{zh ? '宿主树进程' : 'Host Tree'}</span>
                <strong style={{ color: '#0ea5e9' }}>{startup?.treeProcesses ?? '—'}</strong>
              </div>
              <span className='text-muted-foreground text-[10px]'>
                {zh ? `采样缺口 ${startup?.treeGaps ?? '—'} · 耗时 ${startup?.elapsedUs != null ? `${(startup.elapsedUs / 1000).toFixed(0)} ms` : '—'}` : `Gaps ${startup?.treeGaps ?? '—'}`}
              </span>
            </div>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{zh ? '运行模式' : 'Run Mode'}</span>
                <strong style={{ color: state.run === 'live' ? '#10b981' : '#f59e0b' }}>
                  {state.run === 'live' ? (state.paused ? copy.paused : copy.live) : state.run === 'history' ? copy.history : copy.stopped}
                </strong>
              </div>
              <span className='text-muted-foreground text-[10px]'>
                {zh ? `权限: ${state.privilege || '普通用户'}` : `Priv: ${state.privilege || 'standard'}`}
              </span>
            </div>
          </div>

          <div className='ws-sub-pill'>
            <div className='ws-sub-pill-top'>
              <span>{zh ? '控制面与工作区' : 'Service & Workspace'}</span>
              <span className='ws-mono text-[10.5px]' style={{ color: '#2563eb' }}>{userShort}</span>
            </div>
            <span className='text-muted-foreground text-[10px] truncate'>
              {zh ? `服务: ${state.service || copy.serviceDown}` : `Service: ${state.service || copy.serviceDown}`}
            </span>
          </div>

          <div className='ws-bento-foot'>
            <span>{zh ? '自动适配任意核数 · 零布局偏移' : 'Auto-adapts to any core count'}</span>
            <Link to='/telemetry' className='ws-badge-blue'>
              {zh ? 'C1 全机型通用' : 'C1 Agnostic'}
            </Link>
          </div>
        </section>

        {/* 2) Memory Matrix (Dense 200-Square Grid: 0-85% Green->Blue, >85% Red) */}
        <section className='ws-bento-card glass ws-card-glass ws-hover-frame' data-kind={kind}>
          <div className='ws-bento-head'>
            <div>
              <div className='ws-bento-title'>
                <span className='ws-dot' style={{ background: '#22c55e' }} />
                <span>{zh ? '内存占用（密集渐变方块矩阵）' : 'Memory (200-Square Matrix)'}</span>
              </div>
              <div className='ws-bento-sub'>
                {memUsed !== null && memTotal !== null
                  ? `${formatBytes(memUsed)} / ${formatBytes(memTotal)} · 200 格 (每格 0.5%) · >85% 红警`
                  : zh ? '200 格 (每格 0.5%) · 启用 StrataPulse 实时点亮' : '200 cells (0.5% ea) · Enable StrataPulse'}
              </div>
            </div>
            <div className='ws-bento-big' style={{ color: memPct !== null && memPct > 85 ? '#ef4444' : '#0ea5e9' }}>
              {memPct !== null ? `${memPct.toFixed(0)}%` : '—'}
            </div>
          </div>

          <MemoryBlockMatrix pct={memPct} />

          <div className='ws-mem-pills'>
            <div className='ws-mem-pill'>
              <span>{zh ? '活跃已用' : 'Active Used'}</span>
              <strong style={{ color: '#10b981' }}>{formatBytes(memUsed)}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '空闲可用' : 'Available'}</span>
              <strong style={{ color: '#0ea5e9' }}>{formatBytes(memFree)}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '物理总量' : 'Physical'}</span>
              <strong>{formatBytes(memTotal)}</strong>
            </div>
          </div>

          <div className='ws-sub-pills'>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{zh ? '桌面 RSS' : 'Host RSS'}</span>
                <strong>{startup?.rssKiB != null ? formatBytes(startup.rssKiB * 1024) : '—'}</strong>
              </div>
            </div>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{zh ? '进程树' : 'Tree RSS'}</span>
                <strong>{startup?.treeRssKiB != null ? formatBytes(startup.treeRssKiB * 1024) : '—'}</strong>
              </div>
            </div>
          </div>

          <div className='ws-bento-foot'>
            <span>{zh ? '0-85% 绿→蓝 · >85% 渐红 · 空白可用' : '0-85% Green→Blue · >85% Red'}</span>
            <Link to='/telemetry' className='ws-badge-blue'>
              {zh ? '200 格密集矩阵' : '200-Cell Matrix'}
            </Link>
          </div>
        </section>

        {/* 3) Active GPU + Thermal (T2) + Floating Power Blocks (P2) */}
        <section className='ws-bento-card glass ws-card-glass ws-hover-frame' data-kind={kind}>
          <div className='ws-bento-head'>
            <div>
              <div className='ws-bento-title'>
                <span className='ws-dot' style={{ background: '#a855f7' }} />
                <span>{zh ? 'GPU · 温控与功耗' : 'GPU · Thermal & Power'}</span>
                <span className='ws-badge-green'>
                  {gpuPct !== null ? (zh ? '活跃主显' : 'Active GPU') : (zh ? 'PDH 传感器' : 'PDH Ready')}
                </span>
              </div>
              <div className='ws-bento-sub'>
                {vramUsed !== null && vramTotal !== null
                  ? `${zh ? '当前活跃主显 · 专用显存' : 'Active GPU · VRAM'} ${formatBytes(vramUsed)} / ${formatBytes(vramTotal)}`
                  : zh ? 'T2 竖向温度计 · P2 无槽方格能量条' : 'T2 Vertical Thermometers · P2 Power Blocks'}
              </div>
            </div>
            <div className='ws-bento-big' style={{ color: '#a855f7' }}>
              {gpuPct !== null ? `${gpuPct.toFixed(0)}%` : '—'}
            </div>
          </div>

          <ThermometerBarGroup
            items={[
              {
                label: 'CPU',
                display: cpuTempC !== null ? `${Math.round(cpuTempC)}°` : '—',
                pct: cpuTempC,
                color: 'linear-gradient(180deg,#f59e0b,#ef4444)',
              },
              {
                label: zh ? '热区' : 'Max',
                display: maxTempC !== null ? `${Math.round(maxTempC)}°` : '—',
                pct: maxTempC,
                color: 'linear-gradient(180deg,#ef4444,#ec4899)',
              },
              {
                label: 'GPU',
                display: gpuPct !== null ? `${Math.round(gpuPct)}%` : '—',
                pct: gpuPct,
                color: 'linear-gradient(180deg,#10b981,#06b6d4)',
              },
              {
                label: 'VRAM',
                display: vramRatio !== null ? `${Math.round(vramRatio * 100)}%` : '—',
                pct: vramRatio !== null ? vramRatio * 100 : null,
                color: 'linear-gradient(180deg,#3b82f6,#8b5cf6)',
              },
            ]}
          />

          <div className='flex items-center justify-between text-[11px]'>
            <span className='text-muted-foreground'>
              {zh ? 'P2 阶梯能量方块 · 无外槽' : 'P2 Floating Energy Blocks'}
            </span>
            <span className='ws-badge-blue'>
              {pulse.running ? (zh ? '实时均衡' : 'Live') : (zh ? '待机' : 'Standby')}
            </span>
          </div>

          <PowerBlocksBar ratio={gpuPct !== null ? gpuPct / 100 : null} blocks={12} />

          <div className='ws-sub-pill'>
            <div className='ws-sub-pill-top'>
              <span>{zh ? '当前主活跃显卡 · 显存' : 'Active GPU · Dedicated VRAM'}</span>
              <span style={{ color: '#a855f7' }}>
                {vramUsed !== null && vramTotal !== null ? `${formatBytes(vramUsed)} / ${formatBytes(vramTotal)}` : copy.unobserved}
              </span>
            </div>
            <div className='ws-anim-bar' style={{ height: 6, margin: '2px 0' }}>
              <div
                className='ws-anim-bar-fill'
                style={{
                  width: `${vramRatio !== null ? Math.max(4, Math.min(100, vramRatio * 100)) : 0}%`,
                  background: 'linear-gradient(90deg, #22c55e, #06b6d4, #3b82f6)',
                }}
              />
            </div>
            <span className='text-muted-foreground text-[10px]'>
              {zh
                ? `热区峰值: ${maxTempC !== null ? `${maxTempC.toFixed(1)} °C` : '未暴露'} · Windows PDH / D3DKMT`
                : `Thermal Max: ${maxTempC !== null ? `${maxTempC.toFixed(1)} °C` : 'N/A'} · PDH / D3DKMT`}
            </span>
          </div>

          <div className='ws-bento-foot'>
            <span>{pulse.running ? (zh ? 'StrataPulse 采集中' : 'StrataPulse Active') : (zh ? '启用 StrataPulse 点亮读数' : 'Enable StrataPulse')}</span>
            <Link to='/plugins' className='ws-badge-blue'>
              {zh ? '启用 / 管理插件' : 'Manage Plugins'}
            </Link>
          </div>
        </section>
      </div>

      {/* Row 2: Disks (D1 Pulse + Volumes) / Network (N2 Capsule Matrix + Dual Wave) */}
      <div className='ws-bento-mid'>
        {/* 4) Disk & Storage Bento Card */}
        <section className='ws-bento-card glass ws-card-glass ws-hover-frame' data-kind={kind}>
          <div className='ws-bento-head'>
            <div>
              <div className='ws-bento-title'>
                <span className='ws-dot' style={{ background: '#10b981' }} />
                <span>{zh ? '磁盘卷与存储守护（NVMe / SSD）' : 'Disk Volumes & Storage'}</span>
              </div>
              <div className='ws-bento-sub truncate max-w-[380px]'>
                {zh ? `工作区根目录: ${state.selectedRoot ?? copy.storageIdle}` : `Workspace: ${state.selectedRoot ?? copy.storageIdle}`}
              </div>
            </div>
            <div className='ws-bento-big' style={{ color: '#10b981' }}>
              {volumes.length > 0 ? `${volumes.length} ${zh ? '卷' : 'Vol'}` : '—'}
            </div>
          </div>

          <div className='ws-io-pulse' aria-hidden='true'>
            {[36, 62, 92, 54, 42, 74, 58, 84].map((h, idx) => (
              <i
                key={idx}
                style={{
                  height: `${disk.running ? h : Math.round(h * 0.55)}%`,
                  background: idx < 4 ? 'linear-gradient(180deg,#3b82f6,#60a5fa)' : 'linear-gradient(180deg,#10b981,#34d399)',
                  opacity: disk.running ? 1 : 0.45,
                }}
              />
            ))}
          </div>

          <div className='ws-sub-pills'>
            {topVolumes.length > 0 ? (
              topVolumes.map((vol, i) => {
                const total = vol.total_bytes ?? 0
                const free = vol.free_bytes ?? 0
                const used = Math.max(0, total - free)
                const pct = total > 0 ? Math.round((used / total) * 100) : 0
                return (
                  <div key={vol.mount ?? i} className='ws-sub-pill'>
                    <div className='ws-sub-pill-top'>
                      <span>{vol.mount ?? '-'} ({formatBytes(used)} / {formatBytes(total)})</span>
                      <strong>{pct}%</strong>
                    </div>
                    <div className='ws-anim-bar' style={{ height: 6 }}>
                      <div
                        className='ws-anim-bar-fill'
                        style={{
                          width: `${pct}%`,
                          background: i === 0 ? 'linear-gradient(90deg,#2563eb,#60a5fa)' : 'linear-gradient(90deg,#059669,#34d399)',
                        }}
                      />
                    </div>
                  </div>
                )
              })
            ) : (
              <>
                <div className='ws-sub-pill'>
                  <div className='ws-sub-pill-top'>
                    <span>{zh ? '风险抓包占用' : 'Capture Usage'}</span>
                    <strong>{formatBytes(state.storageSummary?.capture?.usage)}</strong>
                  </div>
                  <div className='ws-anim-bar' style={{ height: 6 }}>
                    <div className='ws-anim-bar-fill' style={{ width: '12%', background: 'linear-gradient(90deg,#2563eb,#60a5fa)' }} />
                  </div>
                </div>
                <div className='ws-sub-pill'>
                  <div className='ws-sub-pill-top'>
                    <span>{zh ? '诊断日志占用' : 'Logs Usage'}</span>
                    <strong>{formatBytes(state.storageSummary?.logs?.usage)}</strong>
                  </div>
                  <div className='ws-anim-bar' style={{ height: 6 }}>
                    <div className='ws-anim-bar-fill' style={{ width: '18%', background: 'linear-gradient(90deg,#059669,#34d399)' }} />
                  </div>
                </div>
              </>
            )}
          </div>

          <div className='ws-mem-pills'>
            <div className='ws-mem-pill'>
              <span>{zh ? '启动读取' : 'Startup Read'}</span>
              <strong style={{ color: '#2563eb' }}>{formatBytes(startup?.readBytes)}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '启动写入' : 'Startup Write'}</span>
              <strong style={{ color: '#10b981' }}>{formatBytes(startup?.writeBytes)}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '监控根目录' : 'Watched Roots'}</span>
              <strong>{state.settings.monitoredRoots.length}</strong>
            </div>
          </div>

          <div className='ws-sub-pill'>
            <div className='ws-sub-pill-top'>
              <span>{zh ? '加密保险库与存储阈值' : 'Vault & Storage Guard'}</span>
              <strong style={{ color: '#10b981' }}>
                {state.storageSummary?.pending ? copy.storagePending : copy.storageQuiet}
              </strong>
            </div>
            <span className='text-muted-foreground text-[10px] truncate'>
              {!state.protection
                ? copy.unobserved
                : state.protection.encrypted
                  ? state.protection.locked
                    ? copy.vaultLocked
                    : copy.vaultUnlocked
                  : copy.vaultUnencrypted}
              {` · ${zh ? '启用 StrataDisk 查看实时盘符与 I/O' : 'Enable StrataDisk for live volumes'}`}
            </span>
          </div>

          <div className='ws-bento-foot'>
            <span>{zh ? '磁盘卷、SMART 健康与受信任清理' : 'Volumes, SMART & Trusted Cleanup'}</span>
            <Link to='/disks' className='ws-badge-blue'>
              {zh ? 'D1 脉冲吞吐' : 'D1 Pulse I/O'}
            </Link>
          </div>
        </section>

        {/* 5) Network Bento Card (N2 Capsule Matrix) */}
        <section className='ws-bento-card glass ws-card-glass ws-hover-frame' data-kind={kind}>
          <div className='ws-bento-head'>
            <div>
              <div className='ws-bento-title'>
                <span className='ws-dot' style={{ background: '#ec4899' }} />
                <span>{zh ? '网络连接与主接口观测' : 'Network & Primary Interfaces'}</span>
              </div>
              <div className='ws-bento-sub truncate max-w-[380px]'>
                {netIfaces.length > 0
                  ? `${zh ? '已授权接口' : 'Scoped NICs'}: ${netIfaces.join(' · ')}`
                  : zh ? '在设置中配置监控网卡后可启用实时观测' : 'Configure scoped NICs in Settings'}
              </div>
            </div>
            <div className='ws-bento-big' style={{ color: '#ec4899' }}>
              {netFlows !== null ? `${netFlows} ${zh ? '流' : 'Flows'}` : '—'}
            </div>
          </div>

          <div className='ws-sub-pills'>
            <div className='ws-net-card-pink'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '↓ 实时观测流' : '↓ Observed Flows'}</span>
              <strong className='text-[16px] font-extrabold ws-num'>
                {netFlows !== null ? `${netFlows} ${zh ? '条' : ''}` : copy.unobserved}
              </strong>
              <span className='text-[10px] text-muted-foreground'>
                {typeof net.result?.capture === 'string' ? net.result.capture : zh ? '未标记报文严格留内存' : 'Untagged RAM-only'}
              </span>
            </div>
            <div className='ws-net-card-mint'>
              <span className='text-[10.5px] text-muted-foreground'>{zh ? '采集器与驱动' : 'Collectors & Drivers'}</span>
              <strong className='text-[16px] font-extrabold ws-num'>
                {state.collectors || copy.none}
              </strong>
              <span className='text-[10px] text-muted-foreground truncate'>
                {state.drivers || copy.serviceDown}
              </span>
            </div>
          </div>

          <SparkAreaSvg
            points={netHistory.length >= 2 ? netHistory : [10, 10]}
            secondaryPoints={netHistory.length >= 2 ? netHistory.map((v) => Math.max(4, Math.round(v * 0.45))) : [4, 4]}
            color='#ec4899'
            secondaryColor='#8b5cf6'
            gradId='ws-net-area'
            height={38}
          />

          <div className='ws-sub-pills'>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{netIfaces[0] ? netIfaces[0].slice(0, 18) : (zh ? '主网卡接口' : 'Primary NIC')}</span>
                <span style={{ color: '#6366f1' }}>{net.running ? (zh ? '观测中' : 'Live') : (zh ? '待机' : 'Idle')}</span>
              </div>
              <span className='text-muted-foreground text-[10px] truncate'>
                {netIfaces[0] || (zh ? '未配置接口' : 'Not configured')}
              </span>
            </div>
            <div className='ws-sub-pill'>
              <div className='ws-sub-pill-top'>
                <span>{netIfaces[1] ? netIfaces[1].slice(0, 18) : (zh ? '策略与发现' : 'Policy & Disc.')}</span>
                <span style={{ color: '#a855f7' }}>{zh ? '默认关闭' : 'Off by def'}</span>
              </div>
              <span className='text-muted-foreground text-[10px] truncate'>
                {netIfaces[1] || (zh ? '零主动扫描 · 按需触发' : 'Zero active scans')}
              </span>
            </div>
          </div>

          <div className='ws-mem-pills'>
            <div className='ws-mem-pill'>
              <span>{zh ? '授权接口数' : 'Interfaces'}</span>
              <strong style={{ color: '#6366f1' }}>{netIfaces.length}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '缺口标记' : 'Gap Markers'}</span>
              <strong style={{ color: '#10b981' }}>{state.markers.length}</strong>
            </div>
            <div className='ws-mem-pill'>
              <span>{zh ? '本机 MCP' : 'Local MCP'}</span>
              <strong>{state.onboarding.mcp ? copy.yes : copy.no}</strong>
            </div>
          </div>

          <div className='ws-bento-foot'>
            <span>{zh ? `已配置 ${netIfaces.length} 路网卡 · 支持流向拓扑图` : `${netIfaces.length} scoped NIC(s) · Flow Topology`}</span>
            <Link to='/network' className='ws-badge-blue'>
              {zh ? 'N2 胶囊矩阵' : 'N2 Capsules'}
            </Link>
          </div>
        </section>
      </div>
    </div>
  )
}

export function NetworkTopologySvg({
  interfaces,
  flows,
  captureState,
  running,
  zh,
  onSelectNode,
}: {
  interfaces: string[]
  flows: number | null
  captureState: string | null
  running: boolean
  zh: boolean
  onSelectNode: (node: { id: string; title: string; role: string; detail: string }) => void
}) {
  const nicLabel = interfaces[0] || (zh ? '本地默认接口' : 'Local NIC')
  const nodes = [
    {
      id: 'host',
      x: 110,
      y: 120,
      color: '#2563eb',
      title: zh ? '本机进程层' : 'Local Processes',
      sub: running ? (zh ? '已归因 PID' : 'PID Attributed') : zh ? '待机' : 'Idle',
      role: zh ? '源进程' : 'Process Layer',
      detail: zh
        ? '通过用户态 IP Helper 与进程句柄归因，仅在授权后采集，自身控制流量自动抑制。'
        : 'User-mode IP Helper + process attribution; self-traffic suppressed.',
    },
    {
      id: 'nic',
      x: 310,
      y: 120,
      color: '#0ea5e9',
      title: nicLabel,
      sub: `${interfaces.length} ${zh ? '个授权接口' : 'NICs'}`,
      role: zh ? '本地接口层' : 'Interface Layer',
      detail: `${zh ? '监控范围接口' : 'Scoped interfaces'}: ${interfaces.join(', ') || '—'}`,
    },
    {
      id: 'flow',
      x: 520,
      y: 72,
      color: '#10b981',
      title: zh ? '实时连接流' : 'Observed Flows',
      sub: flows !== null ? `${flows} ${zh ? '条流' : 'flows'}` : zh ? '未观测' : 'Unobserved',
      role: zh ? '传输层观测' : 'Flow Ledger',
      detail: zh
        ? '未标记原始报文与连接元数据严格留在内存，不落盘。'
        : 'Untagged raw packets and connection metadata stay strictly memory-only.',
    },
    {
      id: 'capture',
      x: 520,
      y: 170,
      color: '#ec4899',
      title: zh ? '抓包与风险出口' : 'Capture & Risk Gate',
      sub: captureState ?? (zh ? '仅标记导出 PCAPNG' : 'Tagged PCAPNG Only'),
      role: zh ? '策略边界' : 'Policy Boundary',
      detail: zh
        ? '默认 memory_only；仅标记风险连接可通过 Core::export_pcapng 导出标准 .pcapng。'
        : 'Default memory_only; only risk-tagged captures persist to PCAPNG.',
    },
  ]

  const edges = [
    { from: nodes[0], to: nodes[1], grad: 'ws-tg-1', dur: '2.2s' },
    { from: nodes[1], to: nodes[2], grad: 'ws-tg-2', dur: '1.9s' },
    { from: nodes[1], to: nodes[3], grad: 'ws-tg-3', dur: '2.5s' },
  ]

  return (
    <svg viewBox='0 0 650 240' className='w-full h-auto rounded-xl border border-border/60 bg-background/30'>
      <defs>
        <linearGradient id='ws-tg-1' x1='0%' y1='0%' x2='100%' y2='0%'>
          <stop offset='0%' stopColor='#2563eb' />
          <stop offset='100%' stopColor='#0ea5e9' />
        </linearGradient>
        <linearGradient id='ws-tg-2' x1='0%' y1='0%' x2='100%' y2='0%'>
          <stop offset='0%' stopColor='#0ea5e9' />
          <stop offset='100%' stopColor='#10b981' />
        </linearGradient>
        <linearGradient id='ws-tg-3' x1='0%' y1='0%' x2='100%' y2='0%'>
          <stop offset='0%' stopColor='#0ea5e9' />
          <stop offset='100%' stopColor='#ec4899' />
        </linearGradient>
      </defs>

      {edges.map((e, i) => {
        const pathId = `ws-topo-edge-${i}`
        const mx = (e.from.x + e.to.x) / 2
        const d = `M ${e.from.x} ${e.from.y} C ${mx} ${e.from.y}, ${mx} ${e.to.y}, ${e.to.x} ${e.to.y}`
        return (
          <g key={pathId}>
            <path d={d} fill='none' stroke={`url(#${e.grad})`} strokeWidth='4' opacity='0.18' />
            <path
              id={pathId}
              d={d}
              fill='none'
              stroke={`url(#${e.grad})`}
              strokeWidth='2.2'
              className={running ? 'ws-topo-stream' : undefined}
              opacity={running ? 0.95 : 0.45}
            />
            {running ? (
              <circle r='4.2' fill={e.to.color}>
                <animateMotion dur={e.dur} repeatCount='indefinite'>
                  <mpath href={`#${pathId}`} />
                </animateMotion>
              </circle>
            ) : null}
          </g>
        )
      })}

      {nodes.map((n) => (
        <g
          key={n.id}
          transform={`translate(${n.x}, ${n.y})`}
          style={{ cursor: 'pointer' }}
          onClick={() => onSelectNode(n)}
        >
          <circle r='28' fill={n.color} opacity='0.14' />
          <circle r='19' fill={n.color} opacity='0.92' />
          <circle r='7' fill='#ffffff' opacity='0.9' />
          <text y='36' textAnchor='middle' fontSize='12' fontWeight='700' fill='currentColor'>
            {n.title}
          </text>
          <text y='50' textAnchor='middle' fontSize='10' fill='var(--muted-foreground)'>
            {n.sub}
          </text>
        </g>
      ))}
    </svg>
  )
}

export function AnalyticsPage() {
  const state = useHost()
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const copy = copyFor(state.language, state.systemLocale)
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'

  const stats = useMemo(() => {
    const total = state.plugins.length
    const ready = state.plugins.filter(implemented).length
    const running = state.plugins.filter(runningPhase).length
    const opted = state.plugins.filter((p) => pluginChecked(state, p)).length
    const planned = state.plugins.filter((p) => p.availability === 'implementation_absent').length
    return {
      total,
      ready,
      running,
      opted,
      planned,
      chart: [
        { name: copy.pluginsCountImplemented, value: ready },
        { name: copy.pluginsCountRunning, value: running },
        { name: copy.pluginsCountOptedIn, value: opted },
        { name: copy.pluginsFilterPlanned, value: planned },
      ],
    }
  }, [state, copy])

  const storageChart = useMemo(() => {
    const cap = state.storageSummary?.capture?.usage ?? 0
    const logs = state.storageSummary?.logs?.usage ?? 0
    return [
      { name: zh ? '风险抓包' : 'Capture', bytes: cap },
      { name: zh ? '诊断日志' : 'Logs', bytes: logs },
    ]
  }, [state.storageSummary, zh])

  return (
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{zh ? '综合统计分析仪表盘' : 'Analytics Dashboard'}</h1>
        <p className='text-sm text-muted-foreground'>
          {zh
            ? '基于当前宿主真实状态、25 插件运行矩阵、启动资源实测与存储占用汇总。'
            : 'Aggregated from live host state, 25-plugin matrix, startup telemetry, and storage usage.'}
        </p>
      </div>

      <div className='grid grid-cols-2 gap-3 lg:grid-cols-4'>
        {[
          [zh ? '已实现插件' : 'Implemented', `${stats.ready} / ${stats.total}`],
          [zh ? '运行中监控' : 'Running Monitors', String(stats.running)],
          [zh ? '监控根目录' : 'Monitored Roots', String(state.settings.monitoredRoots.length)],
          [zh ? '模式缺口记录' : 'Gap Markers', String(state.markers.length)],
        ].map(([label, val]) => (
          <Card key={label} className='glass ws-card-glass py-4 gap-1' data-kind={cardKind}>
            <CardHeader>
              <CardDescription>{label}</CardDescription>
              <CardTitle className='ws-num text-2xl'>{val}</CardTitle>
            </CardHeader>
          </Card>
        ))}
      </div>

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{zh ? '官方 25 插件状态分布' : 'Official 25-Plugin Breakdown'}</CardTitle>
            <CardDescription>{zh ? '已实现 / 运行中 / 已勾选 / 规划中' : 'Implemented / Running / Opted-in / Planned'}</CardDescription>
          </CardHeader>
          <CardContent className='h-56'>
            <ResponsiveContainer width='100%' height='100%'>
              <BarChart data={stats.chart} margin={{ top: 8, right: 8, left: -12, bottom: 0 }}>
                <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                <YAxis allowDecimals={false} tick={{ fontSize: 11 }} />
                <ChartTooltip />
                <Bar dataKey='value' fill='#2563eb' radius={[6, 6, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{zh ? '存储占用与启动开销实测' : 'Storage & Startup Overhead'}</CardTitle>
            <CardDescription>
              {zh
                ? `启动延迟: ${state.startup?.elapsedUs != null ? `${(state.startup.elapsedUs / 1000).toFixed(1)} ms` : '—'} · 宿主峰值 RSS: ${state.startup?.peakRssKiB != null ? formatBytes(state.startup.peakRssKiB * 1024) : '—'}`
                : `Startup: ${state.startup?.elapsedUs != null ? `${(state.startup.elapsedUs / 1000).toFixed(1)} ms` : '—'} · Peak RSS: ${state.startup?.peakRssKiB != null ? formatBytes(state.startup.peakRssKiB * 1024) : '—'}`}
            </CardDescription>
          </CardHeader>
          <CardContent className='h-56'>
            <ResponsiveContainer width='100%' height='100%'>
              <BarChart data={storageChart} margin={{ top: 8, right: 8, left: 4, bottom: 0 }}>
                <CartesianGrid strokeDasharray='3 3' opacity={0.25} />
                <XAxis dataKey='name' tick={{ fontSize: 11 }} />
                <YAxis tick={{ fontSize: 11 }} />
                <ChartTooltip />
                <Bar dataKey='bytes' fill='#10b981' radius={[6, 6, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </div>
    </section>
  )
}
