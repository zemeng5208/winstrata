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
    <section className='flex flex-col gap-4'>
      <div>
        <h1 className='text-2xl font-semibold'>{copy.telemetryTitle}</h1>
        <p className='text-sm text-muted-foreground'>{copy.telemetryBody}</p>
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
              <pre className='ws-pre ws-mono'>{JSON.stringify(health, null, 2)}</pre>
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
              <pre className='ws-pre ws-mono'>{JSON.stringify(budget, null, 2)}</pre>
            ) : null}
          </CardContent>
        </Card>
      </div>
    </section>
  )
}
