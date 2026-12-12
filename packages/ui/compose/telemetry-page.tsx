import { useEffect, useRef, useState } from 'react'
import { Alert, AlertDescription } from '../vendor/shadcn-admin/src/components/ui/alert'
import { Badge } from '../vendor/shadcn-admin/src/components/ui/badge'
import { Button } from '../vendor/shadcn-admin/src/components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../vendor/shadcn-admin/src/components/ui/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '../vendor/shadcn-admin/src/components/ui/table'
import { formatBytes, normalizeDashboard, postCommand, runningPhase } from './api'
import { copyFor, resolveLanguage } from './copy'
import { StructuredDataView } from './data-viz'
import { useHost } from './shell'
import type { PluginQueryResult } from './types'

type Query = { command: string; capability?: string }
type Reply = { pid: number; busy: boolean; result?: PluginQueryResult; error?: string; idle?: boolean }

// Only a fixed read-only request may poll. Manual queries suspend that poll so
// the next tick cannot replace the user's selected result.
export function usePluginQuery(id: string, automatic?: Query) {
  const state = useHost()
  const plugin = state.plugins.find((item) => item.id === id)
  const active = state.run === 'live' && !state.paused && !state.protection?.locked &&
    runningPhase(plugin) === 'running' &&
    (id !== 'strata.net' || state.onboarding.scope.interfaces.length > 0)
  const pid = active ? plugin?.pid : null
  // Network observation also updates the plugin's aggregate statistics file.
  const once = id === 'strata.net'
  const refreshMs = automatic && !once ? normalizeDashboard(state.dashboard).refreshMs : 0
  const [reply, setReply] = useState<Reply | null>(null)
  const send = useRef<(request: Query) => void>(() => {})

  useEffect(() => {
    setReply(null)
    if (pid == null) return
    const instance = pid
    let timer: number | undefined
    let pending: AbortController | undefined
    let stopped = false
    let settled = false

    async function query(request: Query) {
      if (pending || document.hidden || stopped) return
      window.clearTimeout(timer)
      const controller = new AbortController()
      pending = controller
      settled = false
      setReply((last) => ({
        pid: instance, busy: true, result: request === automatic ? last?.result : undefined,
      }))
      const { ok, data, error } = await postCommand<PluginQueryResult>(request, controller.signal)
      if (stopped || controller.signal.aborted) return
      pending = undefined
      settled = true
      const next: Reply = { pid: instance, busy: false }
      // Discovery status has its own enabled flag, independent of the process.
      if (ok && data?.enabled === false && data.status === 'idle') next.idle = true
      else if (!ok || data?.ok !== true) next.error = error ?? data?.code ?? 'invalid_record'
      else next.result = data
      setReply(next)
      if (request === automatic && refreshMs > 0 && !document.hidden && !next.idle) {
        timer = window.setTimeout(() => void query(request), refreshMs)
      }
    }

    function visibility() {
      if (once && settled) return
      window.clearTimeout(timer)
      pending?.abort()
      pending = undefined
      setReply(null)
      if (!document.hidden && automatic) void query(automatic)
    }
    send.current = query
    document.addEventListener('visibilitychange', visibility)
    if (automatic) void query(automatic)
    return () => {
      stopped = true
      pending?.abort()
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', visibility)
    }
  }, [pid, automatic, refreshMs, once])

  const current = reply?.pid === pid ? reply : null
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const copy = copyFor(state.language, state.systemLocale)
  const running = pid != null && !current?.idle
  const busy = running && (current?.busy ?? !!automatic)
  const notice = !running ? (zh ? '没有运行中的插件实例' : 'No running plugin instance')
    : current?.error ? (zh ? '查询失败' : 'Query failed') + ' · ' + current.error
    : busy && !current?.result ? copy.loading : null
  return {
    plugin, running, busy, notice, failed: !!current?.error, result: current?.result,
    query: (request: Query) => send.current(request),
  }
}

const pulseQuery = { command: 'pulse-query' }
const pulseMetrics = [
  ['cpu.usage.ppm', 'CPU usage', 'CPU 使用率'],
  ['memory.used.bytes', 'Memory used', '已用内存'],
  ['memory.total.bytes', 'Total memory', '内存总量'],
  ['gpu.usage.ppm', 'GPU usage', 'GPU 使用率'],
  ['gpu.vram.used.bytes', 'Video memory used', '已用显存'],
  ['gpu.vram.total.bytes', 'Total video memory', '显存总量'],
  ['cpu.temperature.millic', 'CPU temperature', 'CPU 温度'],
  ['sensor.temperature.max.millic', 'Highest sensor temperature', '传感器最高温度'],
]

type Reading = { id: string; status: string; unit: string; source: string; value?: number; reason?: string }

function displayReading(item: Reading | undefined, zh: boolean, unavailable: string) {
  if (!item) return unavailable
  const { value, unit, status, reason } = item
  if (status === 'baseline') return zh ? '正在采集基线' : 'Collecting baseline'
  if (status !== 'measured' || typeof value !== 'number' || !Number.isFinite(value)) {
    const message = status === 'unsupported' ? (zh ? '不支持' : 'Unsupported')
      : status === 'failed' ? (zh ? '采集失败' : 'Failed') : unavailable
    return reason ? message + ' · ' + reason : message
  }
  if (unit === 'ppm') return (value / 10000).toFixed(1) + '%'
  if (unit === 'millic') return (value / 1000).toFixed(1) + ' °C'
  if (unit === 'bytes') return formatBytes(value)
  return value + ' ' + unit
}

export function TelemetryPage() {
  const state = useHost()
  const copy = copyFor(state.language, state.systemLocale)
  const zh = resolveLanguage(state.language, state.systemLocale) === 'zh-CN'
  const cardKind = state.theme === 'black-acrylic' ? 'dark' : 'light'
  const pulse = usePluginQuery('strata.pulse', pulseQuery)
  const healthQuery = usePluginQuery('strata.health')
  const budgetQuery = usePluginQuery('strata.budget')
  const health = healthQuery.result
  const budget = budgetQuery.result
  const readings = Array.isArray(pulse.result?.readings) ? pulse.result.readings as Reading[] : []

  const startup = state.startup
  const duration = (us: number | null) => us == null ? '—' : (us / 1000).toFixed(2) + ' ms'
  const memory = (kib: number | null) => kib == null ? '—' : formatBytes(kib * 1024)

  return (
    <section className='flex flex-col gap-3'>
      <div className='ws-page-head glass ws-card-glass' data-kind={cardKind}>
        <div className='min-w-0'>
          <div className='flex flex-wrap items-center gap-2'>
            <h1 className='text-lg font-bold tracking-tight'>{copy.telemetryTitle}</h1>
            <Badge variant={pulse.running ? 'default' : 'secondary'}>Pulse: {pulse.plugin?.phase ?? 'stopped'}</Badge>
            <Badge variant={healthQuery.running ? 'default' : 'secondary'}>Health: {healthQuery.plugin?.phase ?? 'stopped'}</Badge>
            <Badge variant={budgetQuery.running ? 'default' : 'secondary'}>Budget: {budgetQuery.plugin?.phase ?? 'stopped'}</Badge>
          </div>
          <p className='text-xs text-muted-foreground mt-0.5'>{copy.telemetryBody}</p>
        </div>
        <div className='flex flex-wrap items-center gap-1.5 shrink-0'>
          <Button type='button' size='sm' disabled={!pulse.running || pulse.busy} onClick={() => pulse.query(pulseQuery)}>
            {copy.refresh}
          </Button>
          <Button type='button' size='sm' variant='outline' disabled={!healthQuery.running || healthQuery.busy} onClick={() => healthQuery.query({ command: 'health-query' })}>
            {copy.telemetryHealthAction}
          </Button>
          <Button type='button' size='sm' variant='outline' disabled={!budgetQuery.running || budgetQuery.busy} onClick={() => budgetQuery.query({ command: 'budget-query' })}>
            {copy.telemetryBudgetAction}
          </Button>
        </div>
      </div>

      {/* Animated Visual Telemetry Hero (True 3-Column Grid: Health Ring + Oscilloscope + Budget Bars) */}
      <div className='ws-grid-telem'>
        <Card className='glass ws-card-glass py-4 gap-2 items-center text-center' data-kind={cardKind}>
          <CardHeader className='pb-0 w-full flex flex-col items-center'>
            <CardTitle className='text-sm whitespace-nowrap'>{zh ? '健康评分环' : 'Health Ring'}</CardTitle>
          </CardHeader>
          <CardContent className='flex flex-col items-center gap-2'>
            <div className='ws-pulse-ring'>
              <div className='text-center'>
                <div className='ws-num text-2xl font-extrabold text-emerald-500'>
                  {pulse.running ? 'OK' : '—'}
                </div>
                <div className='text-[10px] text-muted-foreground whitespace-nowrap'>
                  {pulse.running ? (zh ? '采集正常' : 'Healthy') : copy.unobserved}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader className='pb-1'>
            <div className='flex items-center justify-between gap-2'>
              <CardTitle className='text-sm'>{zh ? '实时遥测示波器' : 'Live Telemetry Oscilloscope'}</CardTitle>
              <span className='ws-badge-green'>{pulse.running ? (zh ? '采样活跃' : 'Streaming') : (zh ? '待机' : 'Idle')}</span>
            </div>
            <CardDescription className='text-xs'>
              {pulse.running ? (zh ? 'StrataPulse 硬件与热区连续遥测通道' : 'StrataPulse live hardware telemetry stream') : copy.telemetryIdleHint}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <svg viewBox='0 0 400 84' className='w-full h-24 block'>
              <defs>
                <linearGradient id='ws-telem-grad' x1='0%' y1='0%' x2='100%' y2='0%'>
                  <stop offset='0%' stopColor='#10b981' />
                  <stop offset='50%' stopColor='#0ea5e9' />
                  <stop offset='100%' stopColor='#6366f1' />
                </linearGradient>
                <linearGradient id='ws-telem-fill' x1='0%' y1='0%' x2='0%' y2='100%'>
                  <stop offset='0%' stopColor='#0ea5e9' stopOpacity='0.28' />
                  <stop offset='100%' stopColor='#0ea5e9' stopOpacity='0.02' />
                </linearGradient>
              </defs>
              <line x1='0' y1='26' x2='400' y2='26' stroke='currentColor' strokeOpacity='0.08' strokeDasharray='4 4' />
              <line x1='0' y1='56' x2='400' y2='56' stroke='currentColor' strokeOpacity='0.08' strokeDasharray='4 4' />
              <path
                d='M0,54 Q30,24 60,44 T120,34 T180,50 T240,26 T300,46 T360,30 T400,42 L400,84 L0,84 Z'
                fill='url(#ws-telem-fill)'
                opacity={pulse.running ? 0.9 : 0.35}
              />
              <path
                d='M0,54 Q30,24 60,44 T120,34 T180,50 T240,26 T300,46 T360,30 T400,42'
                fill='none'
                stroke='url(#ws-telem-grad)'
                strokeWidth='2.5'
                strokeLinecap='round'
                opacity={pulse.running ? 1 : 0.45}
              />
            </svg>
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass py-4 gap-2' data-kind={cardKind}>
          <CardHeader className='pb-1'>
            <CardTitle className='text-sm'>{zh ? '资源预算条' : 'Resource Budgets'}</CardTitle>
            <CardDescription>{zh ? '宿主 RSS / CPU / 丢包边界' : 'Host RSS / CPU / Loss guard'}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-2.5 text-xs'>
            <div className='flex flex-col gap-1'>
              <div className='flex justify-between'>
                <span>{copy.startupRss}</span>
                <strong className='ws-num'>{memory(startup?.rssKiB ?? null)}</strong>
              </div>
              <div className='ws-anim-bar'>
                <div
                  className='ws-anim-bar-fill'
                  style={{
                    width: `${startup?.rssKiB ? Math.min(100, Math.round((startup.rssKiB / (350 * 1024)) * 100)) : 8}%`,
                    background: 'linear-gradient(90deg,#10b981,#0ea5e9)',
                  }}
                />
              </div>
            </div>
            <div className='flex flex-col gap-1'>
              <div className='flex justify-between'>
                <span>{copy.startupTree}</span>
                <strong className='ws-num'>{memory(startup?.treeRssKiB ?? null)}</strong>
              </div>
              <div className='ws-anim-bar'>
                <div
                  className='ws-anim-bar-fill'
                  style={{
                    width: `${startup?.treeRssKiB ? Math.min(100, Math.round((startup.treeRssKiB / (350 * 1024)) * 100)) : 12}%`,
                    background: 'linear-gradient(90deg,#3b82f6,#8b5cf6)',
                  }}
                />
              </div>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card className='glass ws-card-glass' data-kind={cardKind}>
        <CardHeader>
          <CardTitle>StrataPulse</CardTitle>
          {!pulse.running ? <CardDescription>{copy.telemetryIdleHint}</CardDescription> : null}
        </CardHeader>
        <CardContent className='flex flex-col gap-3'>
          <div>
            <Button type='button' size='sm' disabled={!pulse.running || pulse.busy}
              onClick={() => pulse.query(pulseQuery)}>{copy.refresh}</Button>
          </div>
          {pulse.notice ? <p role={pulse.failed ? 'alert' : 'status'} className='text-sm'>{pulse.notice}</p> : null}
          {readings.length ? (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{copy.telemetryKey}</TableHead>
                  <TableHead>{copy.telemetryValue}</TableHead>
                  <TableHead>{zh ? '数据来源' : 'Source'}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {pulseMetrics.map(([id, en, cn]) => {
                  const item = readings.find((reading) => reading?.id === id)
                  return (
                    <TableRow key={id}>
                      <TableCell>{zh ? cn : en}</TableCell>
                      <TableCell className='ws-num'>{displayReading(item, zh, copy.unobserved)}</TableCell>
                      <TableCell className='ws-mono text-xs'>{item?.source ?? '—'}</TableCell>
                    </TableRow>
                  )
                })}
              </TableBody>
            </Table>
          ) : pulse.result ? <p role='status'>{copy.unobserved}</p> : null}
        </CardContent>
      </Card>

      {startup ? (
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>{copy.startupTitle}</CardTitle>
            <CardDescription>{copy.startupBody}</CardDescription>
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <dl className='grid grid-cols-2 gap-3 lg:grid-cols-5'>
              {[
                [copy.startupLatency, duration(startup.elapsedUs)],
                [copy.startupCpu, duration(startup.cpuUs)],
                [copy.startupRss, memory(startup.rssKiB)],
                [copy.startupPeak, memory(startup.peakRssKiB)],
                [copy.startupIo, formatBytes(startup.readBytes) + ' / ' + formatBytes(startup.writeBytes)],
              ].map(([label, value]) => (
                <div key={label}>
                  <dt className='text-xs text-muted-foreground'>{label}</dt>
                  <dd className='ws-num font-medium'>{value}</dd>
                </div>
              ))}
            </dl>
            <h2 className='font-medium'>{copy.startupTree}</h2>
            <dl className='grid grid-cols-2 gap-3 lg:grid-cols-5'>
              {[
                [copy.startupCount, startup.treeProcesses ?? '—'],
                [copy.startupCpu, duration(startup.treeCpuUs)],
                [copy.startupRss, memory(startup.treeRssKiB)],
                [copy.startupMissed, startup.treeGaps ?? '—'],
                [copy.startupIo, formatBytes(startup.treeReadBytes) + ' / ' + formatBytes(startup.treeWriteBytes)],
              ].map(([label, value]) => (
                <div key={label}>
                  <dt className='text-xs text-muted-foreground'>{label}</dt>
                  <dd className='ws-num font-medium'>{value}</dd>
                </div>
              ))}
            </dl>
            <p className='text-sm'>
              {copy.startupService} · {copy.startupRss} {memory(startup.serviceRssKiB)} · {copy.startupCpu} {duration(startup.serviceCpuUs)}
            </p>
            <p className='text-sm text-muted-foreground'>{copy.startupScope}</p>
            {startup.status === 'failed'
              ? <p role='alert' className='text-sm text-destructive'>{copy.startupFailed}</p>
              : <p className='text-sm text-muted-foreground'>
                  {startup.status === 'saved' ? copy.startupSaved : copy.startupPending}
                </p>}
          </CardContent>
        </Card>
      ) : null}

      {!healthQuery.running || !budgetQuery.running ? <Alert>
        <AlertDescription>{copy.telemetryIdleHint}</AlertDescription>
      </Alert> : null}

      <div className='grid grid-cols-1 gap-4 md:grid-cols-3'>
        {[pulse.plugin, healthQuery.plugin, budgetQuery.plugin].map((plugin, index) => (
          <Card key={plugin?.id ?? index} className='glass ws-card-glass' data-kind={cardKind}>
            <CardHeader>
              <CardTitle className='text-base'>{plugin?.name ?? 'Plugin'}</CardTitle>
              <CardDescription className='ws-mono text-xs'>{plugin?.id ?? '-'}</CardDescription>
            </CardHeader>
            <CardContent className='flex flex-wrap gap-2'>
              <Badge variant='outline'>{plugin?.availability ?? 'not_observed'}</Badge>
              <Badge variant={plugin?.phase === 'running' ? 'default' : 'secondary'}>
                {plugin?.phase ?? 'stopped'}
              </Badge>
            </CardContent>
          </Card>
        ))}
      </div>

      <div className='grid grid-cols-1 gap-4 lg:grid-cols-2'>
        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>StrataHealth</CardTitle>
            {healthQuery.notice ? <CardDescription role={healthQuery.failed ? 'alert' : 'status'}>{healthQuery.notice}</CardDescription> : null}
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div>
              <Button type='button' size='sm' disabled={!healthQuery.running || healthQuery.busy}
                onClick={() => healthQuery.query({ command: 'health-query' })}>
                {copy.telemetryHealthAction}
              </Button>
            </div>
            {health?.fields && Object.keys(health.fields).length > 0 ? (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{copy.telemetryKey}</TableHead>
                    <TableHead>{copy.telemetryValue}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {Object.entries(health.fields).map(([key, value]) => (
                    <TableRow key={key}>
                      <TableCell className='ws-mono text-xs'>{key}</TableCell>
                      <TableCell className='ws-mono text-xs'>{value}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            ) : health ? (
              <StructuredDataView data={health} zh={zh} />
            ) : null}
          </CardContent>
        </Card>

        <Card className='glass ws-card-glass' data-kind={cardKind}>
          <CardHeader>
            <CardTitle>StrataBudget</CardTitle>
            {budgetQuery.notice ? <CardDescription role={budgetQuery.failed ? 'alert' : 'status'}>{budgetQuery.notice}</CardDescription> : null}
          </CardHeader>
          <CardContent className='flex flex-col gap-3'>
            <div>
              <Button type='button' size='sm' disabled={!budgetQuery.running || budgetQuery.busy}
                onClick={() => budgetQuery.query({ command: 'budget-query' })}>
                {copy.telemetryBudgetAction}
              </Button>
            </div>
            {budget?.fields && Object.keys(budget.fields).length > 0 ? (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{copy.telemetryKey}</TableHead>
                    <TableHead>{copy.telemetryValue}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {Object.entries(budget.fields).map(([key, value]) => (
                    <TableRow key={key}>
                      <TableCell className='ws-mono text-xs'>{key}</TableCell>
                      <TableCell className='ws-mono text-xs'>{value}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            ) : budget ? (
              <StructuredDataView data={budget} zh={zh} />
            ) : null}
          </CardContent>
        </Card>
      </div>
    </section>
  )
}
